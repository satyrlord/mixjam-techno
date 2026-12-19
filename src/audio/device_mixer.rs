//! The device's mixer: what the output callback plays. The window prepares
//! each playback as a voice and hands it to the callback through a wait-free
//! handoff; its stop switch, pause, volume, and position are atomics that
//! the voice shares with the window's handle. Ended voices go back through
//! a second handoff to the retired playback thread, which frees them. The
//! callback renders the voices into a buffer allocated with the mixer,
//! converting each to the device's rate and channels, so it never locks,
//! waits, allocates, or frees.
use super::{
    flight,
    handoff::{Consumer, Producer, handoff},
    output::fill_into,
    source::PlaybackSource,
};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering},
    },
    time::Duration,
};

/// The primary playback, a momentary audition, and replaced voices that
/// play out their block or wait to be freed.
const VOICES: usize = 8;
/// New playback on its way to the callback.
const INCOMING: usize = 16;
/// Ended playback on its way to be freed.
const RETIRED: usize = 64;
/// Frames that the mixer renders at a time; a larger request renders several.
const CHUNK_FRAMES: usize = 1024;
/// How often the retired playback thread looks for playback to free.
const SWEEP: Duration = Duration::from_millis(20);

/// What a voice and the window's handle share.
struct Shared {
    stop: AtomicBool,
    fade: AtomicBool,
    paused: AtomicBool,
    release_loop: AtomicBool,
    /// The unwrapped song frame at which the last loop ends, or MAX
    /// while no release has reached this voice.
    loop_exit: AtomicU64,
    /// The gain, as f32 bits.
    volume: AtomicU32,
    /// Frames that the voice has read from its source.
    played: AtomicU64,
    ended: AtomicBool,
}

/// Lock-free read-only cursor into a voice's played sample counter.
#[derive(Clone)]
pub(crate) struct PlaybackCursor(Arc<Shared>);

impl PlaybackCursor {
    pub(crate) fn is_playing(&self) -> bool {
        !self.0.ended.load(Ordering::Acquire) && !self.0.paused.load(Ordering::Relaxed)
    }

    pub(crate) fn played_frames(&self) -> u64 {
        // A position beyond the exit must see the boundary published
        // before the mixer advanced the played count.
        self.0.played.load(Ordering::Acquire)
    }

    pub(super) fn loop_exit(&self) -> u64 {
        self.0.loop_exit.load(Ordering::Relaxed)
    }

    #[cfg(test)]
    pub(super) fn for_test(playing: bool, played: u64) -> Self {
        Self(Arc::new(Shared {
            stop: AtomicBool::new(false),
            fade: AtomicBool::new(false),
            paused: AtomicBool::new(!playing),
            release_loop: AtomicBool::new(false),
            loop_exit: AtomicU64::new(u64::MAX),
            volume: AtomicU32::new(1.0_f32.to_bits()),
            played: AtomicU64::new(played),
            ended: AtomicBool::new(false),
        }))
    }
}

/// The window's handle on a playback. Dropping it stops the playback.
pub(super) struct Playback {
    shared: Arc<Shared>,
}

impl Playback {
    pub(super) fn cursor(&self) -> PlaybackCursor {
        PlaybackCursor(Arc::clone(&self.shared))
    }
    /// Set the gain, which the callback takes at its next buffer.
    pub(super) fn set_volume(&self, volume: f32) {
        self.shared
            .volume
            .store(volume.to_bits(), Ordering::Relaxed);
    }

    /// Hold the playback where it is, in silence.
    pub(super) fn pause(&self) {
        self.shared.paused.store(true, Ordering::Relaxed);
    }

    pub(super) fn release_loop(&self) {
        self.shared.release_loop.store(true, Ordering::Relaxed);
    }

    #[cfg(test)]
    pub(super) fn is_paused(&self) -> bool {
        self.shared.paused.load(Ordering::Relaxed)
    }

    /// Whether the source has sound left and the playback is not paused.
    #[cfg(test)]
    pub(super) fn is_playing(&self) -> bool {
        !self.shared.ended.load(Ordering::Acquire) && !self.is_paused()
    }

    /// Release a replaced audition while the new note starts.
    pub(super) fn fade_out(&self) {
        self.shared.fade.store(true, Ordering::Relaxed);
    }

    /// A primary playback finishes its current block. An explicit stop
    /// silences an audition, including any release, at the next buffer.
    pub(super) fn end(&self) {
        self.shared.stop.store(true, Ordering::Release);
    }
}

impl Drop for Playback {
    fn drop(&mut self) {
        self.end();
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum VoiceKind {
    Primary,
    Audition,
}

/// One playback inside the mixer: its source, read at the device's rate.
pub(super) struct Voice {
    source: PlaybackSource,
    shared: Arc<Shared>,
    kind: VoiceKind,
    /// Device frames, so the release lasts 3 ms after rate conversion.
    fade_frames: u32,
    fade_left: Option<u32>,
    /// The source's frames per device frame, as a reduced ratio `from / to`.
    from: u64,
    to: u64,
    /// The source frames on either side of the next device frame, and where
    /// the next device frame and the left source frame fall in the ratio's
    /// cycle. `right` is `None` after the source's last frame.
    left: [f32; 2],
    right: Option<[f32; 2]>,
    output_step: u64,
    input_step: u64,
    started: bool,
    /// Whether the source's last frame has played.
    drained: bool,
    played: u64,
    ended: bool,
}

impl Voice {
    fn new(source: PlaybackSource, shared: Arc<Shared>, device_rate: u32, kind: VoiceKind) -> Self {
        let rate = u64::from(source.sample_rate().max(1));
        let device = u64::from(device_rate.max(1));
        let common = gcd(rate, device);
        Self {
            source,
            shared,
            kind,
            fade_frames: (f64::from(device_rate) * 0.003).round().max(1.0) as u32,
            fade_left: None,
            from: rate / common,
            to: device / common,
            left: [0.0; 2],
            right: None,
            output_step: 0,
            input_step: 0,
            started: false,
            drained: false,
            played: 0,
            ended: false,
        }
    }

    /// The next frame of the source, both channels (a mono source's twice).
    fn read(&mut self) -> Option<[f32; 2]> {
        let frame = self
            .source
            .next_frame(self.shared.stop.load(Ordering::Acquire));
        self.played += u64::from(frame.is_some());
        frame
    }

    /// Move the left source frame on by one.
    fn step(&mut self) {
        self.input_step += 1;
        if let Some(right) = self.right {
            self.left = right;
        }
        self.right = self.read();
    }

    /// The next device frame, read between source frames along a straight
    /// line, or `None` when the voice ends.
    fn next_frame(&mut self) -> Option<[f32; 2]> {
        if self.from == self.to {
            return self.read();
        }
        if !self.started {
            self.started = true;
            self.left = self.read()?;
            self.right = self.read();
        }
        if self.output_step == self.to {
            self.output_step = 0;
            self.step();
            while self.input_step != self.from {
                self.step();
            }
            self.input_step = 0;
        } else {
            let wanted = (self.from * self.output_step / self.to) % self.from;
            while self.input_step != wanted {
                self.step();
            }
        }
        // After the source's last frame, that frame plays once more.
        let Some(right) = self.right else {
            if self.drained {
                return None;
            }
            self.drained = true;
            return Some(self.left);
        };
        let share = ((self.from * self.output_step) % self.to) as f32 / self.to as f32;
        self.output_step += 1;
        Some(
            [0, 1]
                .map(|channel| self.left[channel] + (right[channel] - self.left[channel]) * share),
        )
    }

    fn apply_loop_release(&mut self) {
        if self.shared.release_loop.load(Ordering::Relaxed) {
            self.shared.release_loop.store(false, Ordering::Relaxed);
            if let Some(exit) = self.source.release_loop() {
                self.shared.loop_exit.store(exit, Ordering::Relaxed);
            }
        }
    }

    fn ready(&mut self) -> bool {
        let stopping = self.shared.stop.load(Ordering::Acquire);
        let paused = self.shared.paused.load(Ordering::Relaxed);
        if stopping && (paused || self.kind == VoiceKind::Audition) {
            self.end();
        } else if self.kind == VoiceKind::Audition && self.shared.fade.load(Ordering::Relaxed) {
            if self.played == 0 {
                // Replaced before admission. There is no sound to release.
                self.end();
            } else {
                self.fade_left.get_or_insert(self.fade_frames);
            }
        }
        !paused && !self.ended
    }

    fn frame_volume(&mut self, volume: f32) -> f32 {
        let Some(left) = &mut self.fade_left else {
            return volume;
        };
        *left -= 1;
        volume * (*left as f32 / self.fade_frames as f32)
    }

    /// Return the number of frames contributed by this voice.
    fn add_to(&mut self, mixed: &mut [f32], channels: usize, overlap: usize) -> usize {
        if !self.ready() {
            return 0;
        }
        self.apply_loop_release();
        let volume = f32::from_bits(self.shared.volume.load(Ordering::Relaxed));
        let mut written = 0;
        for frame in mixed.chunks_exact_mut(channels) {
            let Some(samples) = self.next_frame() else {
                self.end();
                break;
            };
            let gain = self.frame_volume(volume);
            // Only the primary voices blend during the overlap of a seek.
            for (output, sample) in frame.iter_mut().zip(samples) {
                let sum = *output + sample * gain;
                *output = if written < overlap { sum * 0.5 } else { sum };
            }
            written += 1;
            if self.fade_left == Some(0) {
                self.end();
                break;
            }
        }
        self.shared.played.store(self.played, Ordering::Release);
        if self.kind == VoiceKind::Audition && volume == 0.0 {
            0
        } else {
            written
        }
    }

    fn end(&mut self) {
        self.ended = true;
        self.shared.played.store(self.played, Ordering::Release);
        self.shared.ended.store(true, Ordering::Release);
    }
}

fn gcd(a: u64, b: u64) -> u64 {
    if b == 0 { a.max(1) } else { gcd(b, a % b) }
}

/// The callback's side: the voices it plays and their buffer.
pub(super) struct DeviceMixer {
    channels: usize,
    voices: [Option<Box<Voice>>; VOICES],
    incoming: Consumer<Box<Voice>>,
    retired: Producer<Box<Voice>>,
    mixed: Box<[f32]>,
    /// The voices that the mixer holds, for captures.
    held: Arc<AtomicUsize>,
}

/// The window's side: it hands new playback to the callback.
pub(super) struct MixerInput {
    rate: u32,
    incoming: Producer<Box<Voice>>,
}

/// A mixer for a device of `channels` channels at `rate`, and its input.
/// `held` counts the voices that the mixer holds. This starts the thread
/// that frees retired playback; it ends after the mixer.
pub(super) fn device_mixer(
    channels: u16,
    rate: u32,
    held: Arc<AtomicUsize>,
) -> (DeviceMixer, MixerInput) {
    let channels = usize::from(channels.max(1));
    let (input, incoming) = handoff(INCOMING);
    let (retired, freeing) = handoff(RETIRED);
    // If the thread cannot start, its side of the handoff is gone, and the
    // mixer frees ended voices in place.
    let _ = std::thread::Builder::new()
        .name("retired playback".into())
        .spawn(move || free_retired(freeing));
    (
        DeviceMixer {
            channels,
            voices: std::array::from_fn(|_| None),
            incoming,
            retired,
            mixed: vec![0.0; CHUNK_FRAMES * channels].into_boxed_slice(),
            held,
        },
        MixerInput {
            rate,
            incoming: input,
        },
    )
}

/// Free retired playback as it arrives, until the mixer has gone. A
/// replaced mix can hold hundreds of megabytes of samples.
fn free_retired(mut retired: Consumer<Box<Voice>>) {
    loop {
        let abandoned = retired.abandoned();
        while let Some(voice) = retired.pop() {
            drop(voice);
        }
        if abandoned {
            return;
        }
        std::thread::sleep(SWEEP);
    }
}

impl MixerInput {
    /// Hand `source` to the callback, at `volume`. The callback starts it at
    /// its next buffer. Stop any playback it replaces first.
    pub(super) fn start(
        &mut self,
        source: PlaybackSource,
        volume: f32,
    ) -> Result<Playback, String> {
        self.enqueue(source, volume, VoiceKind::Primary)
    }

    pub(super) fn audition(
        &mut self,
        source: PlaybackSource,
        volume: f32,
    ) -> Result<Playback, String> {
        self.enqueue(source, volume, VoiceKind::Audition)
    }

    fn enqueue(
        &mut self,
        source: PlaybackSource,
        volume: f32,
        kind: VoiceKind,
    ) -> Result<Playback, String> {
        let shared = Arc::new(Shared {
            stop: AtomicBool::new(false),
            fade: AtomicBool::new(false),
            paused: AtomicBool::new(false),
            release_loop: AtomicBool::new(false),
            loop_exit: AtomicU64::new(u64::MAX),
            volume: AtomicU32::new(volume.to_bits()),
            played: AtomicU64::new(0),
            ended: AtomicBool::new(false),
        });
        let voice = Box::new(Voice::new(source, Arc::clone(&shared), self.rate, kind));
        self.incoming
            .push(voice)
            .map_err(|_| "The audio output does not take new playback.".to_owned())?;
        Ok(Playback { shared })
    }
}

/// A freed slot can place an audition before the song. Finish the seek
/// blend first, then sum both sides of any audition crossfade at full gain.
fn mix_voices(voices: &mut [Option<Box<Voice>>], mixed: &mut [f32], channels: usize) {
    let mut overlap = 0;
    for voice in voices
        .iter_mut()
        .flatten()
        .filter(|v| v.kind == VoiceKind::Primary)
    {
        overlap = overlap.max(voice.add_to(mixed, channels, overlap));
    }
    let mut heard = 0;
    for voice in voices
        .iter_mut()
        .flatten()
        .filter(|v| v.kind == VoiceKind::Audition)
    {
        heard = heard.max(voice.add_to(mixed, channels, 0));
    }
    // Clip only the complete sum. Leave invalid samples for the output
    // diagnostics and leave every primary-only frame unchanged.
    for sample in &mut mixed[..heard * channels] {
        if sample.is_finite() {
            *sample = sample.clamp(-1.0, 1.0);
        }
    }
}

impl DeviceMixer {
    /// Write the device buffer: the sum of the voices, or silence when there
    /// are none. `tap` records each sample, as `fill_into` describes.
    pub(super) fn fill<T>(&mut self, output: &mut [T], tap: &mut impl flight::Tap)
    where
        T: cpal::Sample + cpal::FromSample<f32>,
        f32: cpal::FromSample<T>,
    {
        self.admit();
        if self.voices.iter().flatten().all(|voice| voice.ended) {
            fill_into(output, &mut std::iter::empty(), tap);
        } else {
            for chunk in output.chunks_mut(self.mixed.len()) {
                let mixed = &mut self.mixed[..chunk.len()];
                mixed.fill(0.0);
                mix_voices(&mut self.voices, mixed, self.channels);
                fill_into(chunk, &mut mixed.iter().copied(), tap);
            }
        }
        self.retire();
    }

    /// Retire ended voices and take new ones into free places. A new voice
    /// waits in the handoff while every place is taken.
    fn admit(&mut self) {
        self.retire();
        for place in &mut self.voices {
            if place.is_none() {
                match self.incoming.pop() {
                    Some(voice) => *place = Some(voice),
                    None => break,
                }
            }
        }
        self.count();
    }

    /// Hand ended voices to the retired playback thread. A full handoff
    /// keeps them for the next buffer; without that thread they are freed
    /// here, as nothing else can free them.
    fn retire(&mut self) {
        let abandoned = self.retired.abandoned();
        for place in &mut self.voices {
            let Some(voice) = place.take_if(|voice| voice.ended) else {
                continue;
            };
            if abandoned {
                drop(voice);
            } else if let Err(voice) = self.retired.push(voice) {
                *place = Some(voice);
            }
        }
        self.count();
    }

    fn count(&self) {
        let held = self.voices.iter().flatten().count();
        self.held.store(held, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests;
