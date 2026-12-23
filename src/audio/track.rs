//! A track's sound: its clips resolved to voices, and the chain that
//! shapes them before they join the mix.
use super::{
    Mix, Pcm,
    frames::{ChainState, Ramp},
    resample,
};
use crate::{
    automation::{Envelope, FilterSlope},
    engine::{FadeCurve, TRACK_MONO_BELOW},
    eq::Curve,
    fx::{BUSES, RenderQuality},
    master::dsp::{Biquad, Coefficients},
};
use std::{ops::Range, sync::Arc};

/// One clip, resolved to output frames and its decoded source.
#[derive(Clone)]
pub(super) struct Voice {
    pub(super) track: usize,
    pub(super) source: Arc<Pcm>,
    pub(super) start: u64,
    pub(super) end: u64,
    pub(super) offset_frames: u32,
    pub(super) step: f64,
    /// The clip gain for the left and right outputs; `None` for a disabled
    /// output. The track's level comes in at mix time.
    pub(super) channel_gains: [Option<f32>; 2],
    /// The track's sends, applied after its level.
    pub(super) sends: [f32; BUSES],
    /// Fade lengths in frames. The fade out ends at `sound_end`, the clip's
    /// end or the earlier end of its source audio.
    pub(super) fade_in: u64,
    pub(super) fade_out: u64,
    pub(super) curves: [FadeCurve; 2],
    pub(super) sound_end: u64,
    /// Play the clip backwards: each frame reads where the forward clip's
    /// mirror frame within `start..end` reads, so the result is a pure
    /// function of the source and never of what played before.
    pub(super) reverse: bool,
    /// The track's Pitch lane, which moves the read at its own speed.
    pub(super) varispeed: Option<Arc<crate::automation::Varispeed>>,
    /// Read the source through the band-limited kernel (`resample`) rather
    /// than in a straight line between two frames. Only a clip that plays
    /// at its source's own rate and tempo, without a Pitch lane, reads
    /// whole frames and needs neither.
    pub(super) band_limited: bool,
}

impl Voice {
    /// The frames on each side of a frame over which a Pitch lane's speed is
    /// averaged to set the band-limited kernel's cutoff there. A jump in the
    /// lane's speed then moves the cutoff over 64 frames rather than at one,
    /// and the cutoff stays a function of the frame alone, so playback from
    /// any frame and in any block size reads what export reads.
    const SPEED_SPAN: u64 = 32;

    /// The kernel's scale at `frame` under the Pitch lane `clock`.
    fn scale_at(clock: &crate::automation::Varispeed, step: f64, frame: u64) -> f32 {
        let (low, high) = (
            frame.saturating_sub(Self::SPEED_SPAN),
            frame + Self::SPEED_SPAN,
        );
        let speed = (clock.at(high) - clock.at(low)) / (high - low) as f64;
        resample::scale(step * speed)
    }

    /// Add the voice at `level` to `out`, stereo frames from `first_frame`,
    /// and to `sends` when given, returning peak absolute sample amplitude added.
    pub(super) fn add(
        &self,
        first_frame: u64,
        out: &mut [f32],
        mut sends: Option<&mut [f32]>,
        level: &Ramp,
    ) -> f32 {
        let block_end = first_frame + (out.len() / 2) as u64;
        let from = self.start.max(first_frame);
        let to = self.end.min(block_end);
        if from >= to {
            return 0.0;
        }
        let mut peak = 0.0_f32;
        let source_channels = self.source.channels as usize;
        let sending = sends.is_some() && self.sends.iter().any(|send| *send > 0.0);
        let fixed_scale = resample::scale(self.step);
        // The band-limited read hears only the clip's slice of its source,
        // as the straight-line read does: a trim cuts the sound before it.
        let slice = &self.source.samples
            [(self.offset_frames as usize * source_channels).min(self.source.samples.len())..];
        // Under a Pitch lane, the read moves by the lane's clock instead of
        // the frames. Reversed, it reaches the clip's offset at its end.
        let origin = self.varispeed_origin();
        let source_frames = self.source.frames() as usize;
        for frame in from..to {
            let Some(read) =
                self.read_frame_sample(frame, origin, slice, fixed_scale, source_frames)
            else {
                // Reversed, the frames past the source's end come first.
                if self.reverse {
                    continue;
                }
                break;
            };
            let at = (frame - first_frame) as usize;
            let frame_sends = if sending { sends.as_deref_mut() } else { None };
            let frame_peak = self.mix_frame(frame, at, read, out, frame_sends, level);
            peak = peak.max(frame_peak);
        }
        peak
    }

    #[inline]
    fn varispeed_origin(&self) -> Option<f64> {
        self.varispeed.as_ref().map(|clock| {
            if self.reverse {
                clock.at(self.end - 1)
            } else {
                clock.at(self.start)
            }
        })
    }

    #[inline]
    fn frame_along(&self, frame: u64, origin: Option<f64>) -> f64 {
        match (&self.varispeed, origin) {
            (Some(clock), Some(origin)) if self.reverse => origin - clock.at(frame),
            (Some(clock), Some(origin)) => clock.at(frame) - origin,
            _ if self.reverse => (self.end - 1 - frame) as f64,
            _ => (frame - self.start) as f64,
        }
    }

    #[inline]
    fn read_frame_sample(
        &self,
        frame: u64,
        origin: Option<f64>,
        slice: &[f32],
        fixed_scale: f32,
        source_frames: usize,
    ) -> Option<[f32; 2]> {
        let source = &*self.source;
        let source_channels = source.channels as usize;
        let along = self.frame_along(frame, origin);
        let pos = self.offset_frames as f64 + along * self.step;
        let index = pos.floor() as usize;
        if index >= source_frames {
            return None;
        }
        if self.band_limited {
            let scale = match &self.varispeed {
                Some(clock) => Self::scale_at(clock, self.step, frame),
                None => fixed_scale,
            };
            return Some(resample::read(
                slice,
                source_channels,
                along * self.step,
                scale,
            ));
        }
        let next = (index + 1).min(source_frames - 1);
        let fraction = (pos - index as f64) as f32;
        Some(std::array::from_fn(|ch| {
            let ch = ch.min(source_channels - 1);
            let a = source.samples[index * source_channels + ch];
            let b = source.samples[next * source_channels + ch];
            a + (b - a) * fraction
        }))
    }

    #[inline]
    fn mix_frame(
        &self,
        frame: u64,
        at: usize,
        read: [f32; 2],
        out: &mut [f32],
        mut sends: Option<&mut [f32]>,
        level: &Ramp,
    ) -> f32 {
        let source_channels = self.source.channels as usize;
        let fade = self.fade(frame);
        let mut peak = 0.0_f32;
        for (channel, channel_gain) in self.channel_gains.iter().enumerate() {
            let Some(channel_gain) = channel_gain else {
                continue;
            };
            let ch = if source_channels == 1 { 0 } else { channel };
            let value = read[ch] * channel_gain * fade * level.at(frame, channel);
            peak = peak.max(value.abs());
            out[at * 2 + channel] += value;
            if let Some(sends) = sends.as_deref_mut() {
                self.add_channel_sends(sends, at, channel, value);
            }
        }
        peak
    }

    #[inline]
    fn add_channel_sends(&self, sends: &mut [f32], at: usize, channel: usize, value: f32) {
        // A bus at zero gets nothing: its sum stays as it is.
        for (bus, send) in self.sends.iter().enumerate() {
            if *send > 0.0 {
                sends[at * 2 * BUSES + bus * 2 + channel] += value * send;
            }
        }
    }

    /// The fade gain at an output frame within the clip.
    pub(super) fn fade(&self, frame: u64) -> f32 {
        let mut gain = 1.0;
        let since = frame - self.start;
        if since < self.fade_in {
            gain = self.curves[0].gain((since as f32 + 0.5) / self.fade_in as f32);
        }
        let left = self.sound_end.saturating_sub(frame);
        if left <= self.fade_out {
            gain *= self.curves[1].gain((left as f32 - 0.5) / self.fade_out as f32);
        }
        gain
    }
}

/// A track send: the knob's fixed amount, or its automation lane.
enum SendLevel {
    Fixed(f32),
    Moving(Envelope),
}

impl SendLevel {
    /// The knob, or else the lane. A lane that never rises above zero
    /// sends nothing, as a knob at zero.
    fn new(knob: f32, lane: &[crate::automation::Point], frames_per_tick: f64) -> Self {
        match Envelope::new(lane, frames_per_tick) {
            Some(envelope) if !envelope.any_positive() => Self::Fixed(0.0),
            Some(envelope) => Self::Moving(envelope),
            None => Self::Fixed(knob),
        }
    }

    fn at(&self, frame: u64) -> f32 {
        match self {
            Self::Fixed(level) => *level,
            Self::Moving(envelope) => envelope.at(frame),
        }
    }

    /// Whether the send ever rises above zero.
    fn sends(&self) -> bool {
        match self {
            Self::Fixed(level) => *level > 0.0,
            Self::Moving(_) => true,
        }
    }
}

/// A track with its EQ, drive, or compressor on, a width other than 100%,
/// with automation, with its ducker on, or that keys a ducker. Its voices,
/// which read their sources at its Pitch lane's speed (`Voice::varispeed`),
/// mix into a short buffer, through its Repeat lane, that its EQ, drive,
/// compressor, width, filter, volume, ducker, level and pan, and sends then
/// shape, in that order.
pub(super) struct TrackChain {
    pub(super) track: usize,
    pub(super) voices: Vec<Voice>,
    /// The Repeat lane, which reads the voices at other frames.
    repeat: Option<crate::automation::Repeat>,
    eq: Option<Curve>,
    /// The drive and the slot of its history among the mix's drives. The
    /// chain reads its sound `run.latency()` frames ahead of the drive, so
    /// offline output lines up with the song (`0` in live mode).
    pub(super) drive: Option<(crate::drive::Run, usize)>,
    pub(super) compressor: Option<crate::compressor::Run>,
    /// The Compression lane, in percent of the compressor: only with the
    /// compressor on.
    compression: Option<Envelope>,
    /// The side's gain: the width as a fraction of 100%.
    width: Option<f32>,
    /// Fourth-order Linkwitz-Riley side high-pass for sub-mono summing.
    width_hpf: Option<[Coefficients; 2]>,
    volume: Option<Envelope>,
    sends: [SendLevel; BUSES],
    filter: Option<Envelope>,
    filter_resonance: f32,
    filter_slope: FilterSlope,
    /// The pan lane, which replaces the pan knob: the track's level then
    /// holds no pan, and the lane's balance gains apply at each frame.
    pan: Option<Envelope>,
    /// The ducker and the slot of its key among the mix's keys.
    pub(super) ducker: Option<(crate::ducker::Run, usize)>,
}

impl TrackChain {
    /// The stack buffer used to sum voices before frame-by-frame automation.
    pub(super) const CHUNK: usize = 128;

    pub(super) fn new(
        index: usize,
        track: &crate::engine::Track,
        frames_per_tick: f64,
        quality: crate::playback_quality::PlaybackQuality,
        render_quality: RenderQuality,
    ) -> Self {
        let automation = &track.automation;
        let widens = track.widens();
        let width_hpf = (widens && track.mono_below_hz > TRACK_MONO_BELOW.low + 0.5).then(|| {
            [Coefficients::high_pass(
                f64::from(track.mono_below_hz),
                std::f64::consts::FRAC_1_SQRT_2,
            ); 2]
        });
        Self {
            track: index,
            voices: Vec::new(),
            repeat: crate::automation::Repeat::new(
                &automation.repeat,
                &automation.repeat_gate,
                frames_per_tick,
            ),
            eq: Curve::of(&track.eq),
            // The mix gives each drive its slot.
            drive: track.drive.on.then(|| {
                (
                    crate::drive::Run::with_quality(&track.drive, quality.drive, render_quality),
                    0,
                )
            }),
            compressor: track
                .compressor
                .on
                .then(|| crate::compressor::Run::new(&track.compressor)),
            compression: track
                .compressor
                .on
                .then(|| Envelope::new(&automation.compression, frames_per_tick))
                .flatten(),
            width: widens.then_some(track.width / 100.0),
            width_hpf,
            volume: Envelope::new(&automation.volume, frames_per_tick),
            sends: std::array::from_fn(|bus| {
                SendLevel::new(track.sends[bus], &automation.sends[bus], frames_per_tick)
            }),
            filter: Envelope::new(&automation.filter, frames_per_tick),
            filter_resonance: track.filter_resonance,
            filter_slope: track.filter_slope,
            pan: Envelope::new(&automation.pan, frames_per_tick),
            ducker: None,
        }
    }

    /// Whether the track ever sends to a bus.
    pub(super) fn feeds(&self, bus: usize) -> bool {
        self.sends[bus].sends()
    }

    /// Fill `buffer` with the track's voices from `span.start`, as its
    /// Repeat lane reads them. Frames at or past `span.end` stay silent:
    /// a drive's lookahead must not read sound beyond the playback loop.
    /// `buffer` holds at most `CHUNK` frames: the Repeat taps live on the
    /// stack. False when no clip reaches the frames, so all are silent.
    fn sound(&self, span: Range<u64>, buffer: &mut [f32]) -> bool {
        debug_assert!(buffer.len() / 2 <= Self::CHUNK);
        buffer.fill(0.0);
        let count = span
            .end
            .saturating_sub(span.start)
            .min((buffer.len() / 2) as u64) as usize;
        let buffer = &mut buffer[..count * 2];
        let at = span.start;
        let Some(repeat) = &self.repeat else {
            let mut sounds = false;
            let end = at + count as u64;
            for voice in self
                .voices
                .iter()
                .filter(|voice| voice.start < end && voice.end > at)
            {
                voice.add(at, buffer, None, &Ramp::UNITY);
                sounds = true;
            }
            return sounds;
        };
        self.sound_repeated(repeat, at, buffer);
        true
    }

    /// Fill `buffer`, which is silent, with the voices as the Repeat lane
    /// reads them from frame `at`.
    fn sound_repeated(&self, repeat: &crate::automation::Repeat, at: u64, buffer: &mut [f32]) {
        let count = buffer.len() / 2;
        let mut taps = [crate::automation::Tap {
            main: (0, 0.0),
            tail: None,
        }; Self::CHUNK];
        for (index, tap) in taps[..count].iter_mut().enumerate() {
            *tap = repeat.tap(at + index as u64);
        }
        let taps = &taps[..count];
        self.add_taps(taps, |tap| Some(tap.main), buffer);
        self.add_taps(taps, |tap| tap.tail, buffer);
    }

    /// Add to each frame of `buffer` the voices at the frame and the weight
    /// that `read` gives for its tap. Runs of frames whose taps keep the same
    /// distance from them read one contiguous stretch.
    fn add_taps(
        &self,
        taps: &[crate::automation::Tap],
        read: fn(&crate::automation::Tap) -> Option<(u64, f32)>,
        buffer: &mut [f32],
    ) {
        let distance =
            |index: usize| read(&taps[index]).map(|(from, _)| from as i64 - index as i64);
        let mut first = 0;
        while first < taps.len() {
            let Some(offset) = distance(first) else {
                first += 1;
                continue;
            };
            let same = (first + 1..taps.len()).take_while(|&index| distance(index) == Some(offset));
            let last = first + 1 + same.count();
            let weights = taps[first..last]
                .iter()
                .map(|tap| read(tap).map_or(0.0, |(_, weight)| weight));
            let from = (first as i64 + offset) as u64;
            self.add_stretch(from, &mut buffer[first * 2..last * 2], weights);
            first = last;
        }
    }

    /// Add the voices from frame `from` to `buffer`, each frame by its weight.
    fn add_stretch(&self, from: u64, buffer: &mut [f32], weights: impl Iterator<Item = f32>) {
        let mut stretch = [0.0_f32; Self::CHUNK * 2];
        let stretch = &mut stretch[..buffer.len()];
        for voice in &self.voices {
            voice.add(from, stretch, None, &Ramp::UNITY);
        }
        let frames = buffer.as_chunks_mut::<2>().0.iter_mut();
        for ((frame, pair), weight) in frames.zip(stretch.as_chunks::<2>().0).zip(weights) {
            frame[0] += pair[0] * weight;
            frame[1] += pair[1] * weight;
        }
    }

    /// Fill `buffer`, stereo frames from `span.start`, with the track as it sounds:
    /// its voices through its Repeat lane, EQ, drive, compressor, width,
    /// filter, volume, ducker, level, and pan lane. `drive` is the drive's
    /// history, and `duck` the key's level at each frame and the ducker's
    /// history. `span.end` bounds the source reads at the loop end. False when
    /// `buffer` stays silent.
    pub(super) fn shape(
        &self,
        span: Range<u64>,
        buffer: &mut [f32],
        level: &Ramp,
        duck: Option<(&[f32], &mut crate::ducker::State)>,
        state: &mut ChainState,
        drive: Option<&mut crate::drive::State>,
    ) -> bool {
        let at = span.start;
        let mut silent = !self.sound_through_drive(span, buffer, &mut state.eq, drive);
        // A stage whose history is at rest leaves silence as it is, so it has
        // no work. The compressor's and the ducker's levels move on.
        self.compress(at, buffer, &mut state.compressor);
        if let Some(width) = self.width {
            silent &= state.width_hpf.iter().all(Biquad::is_at_rest);
            if !silent {
                widen(buffer, width, self.width_hpf, &mut state.width_hpf);
            }
        }
        silent &= self.filter.is_none() && self.ducker.is_none();
        if !silent {
            self.apply_automation(at, buffer, &mut state.filter, level, duck);
        }
        !silent
    }

    /// False when `buffer` stays silent.
    fn sound_through_drive(
        &self,
        span: Range<u64>,
        buffer: &mut [f32],
        eq: &mut crate::eq::Filters,
        history: Option<&mut crate::drive::State>,
    ) -> bool {
        let mut shaped_sound = |span, buffer: &mut [f32]| {
            let mut sounds = self.sound(span, buffer);
            if let Some(curve) = &self.eq {
                sounds |= !eq.is_at_rest();
                if sounds {
                    eq.process(buffer, curve);
                }
            }
            sounds
        };
        if let (Some((run, _)), Some(history)) = (&self.drive, history) {
            // Offline output follows input by `run.latency()` (`71`) frames so
            // linear-phase 8× oversampling lines up with zero cross-track PDC;
            // Live modes (`2×` polyphase IIR or `Off`) run at zero lookahead.
            let lead = run.latency();
            let at = span.start;
            if history.next != Some(at + lead as u64) {
                history.reset(run);
                if lead > 0 {
                    let mut lead_buf = [0.0_f32; crate::drive::MAX_LATENCY * 2];
                    let prime = &mut lead_buf[..lead * 2];
                    shaped_sound(span.clone(), prime);
                    run.process(prime, history);
                }
            }
            shaped_sound(at + lead as u64..span.end, buffer);
            run.process(buffer, history);
            history.next = Some(at + (lead + buffer.len() / 2) as u64);
            // The drive's own history may still sound.
            true
        } else {
            shaped_sound(span, buffer)
        }
    }

    fn compress(&self, at: u64, buffer: &mut [f32], history: &mut crate::compressor::State) {
        if let Some(compressor) = &self.compressor {
            match &self.compression {
                Some(envelope) => {
                    // The compressor only scales each frame, so the mix of
                    // the dry and the compressed frame is in phase.
                    let mut dry = [0.0_f32; Self::CHUNK * 2];
                    let dry = &mut dry[..buffer.len()];
                    dry.copy_from_slice(buffer);
                    compressor.process(buffer, history);
                    for (index, (wet, dry)) in buffer
                        .as_chunks_mut::<2>()
                        .0
                        .iter_mut()
                        .zip(dry.as_chunks::<2>().0)
                        .enumerate()
                    {
                        let mix =
                            envelope.at(at + index as u64) / crate::automation::COMPRESSION_FULL;
                        // At 100% the frame stays exactly as compressed.
                        if mix >= 1.0 {
                            continue;
                        }
                        for channel in 0..2 {
                            wet[channel] = dry[channel] + (wet[channel] - dry[channel]) * mix;
                        }
                    }
                }
                None => compressor.process(buffer, history),
            }
        }
    }

    fn apply_still_gain(
        &self,
        buffer: &mut [f32],
        level: [f32; 2],
        duck: Option<(&[f32], &mut crate::ducker::State)>,
    ) {
        if let (Some((run, _)), Some((keys, history))) = (&self.ducker, duck) {
            run.process_stereo_gain(keys, buffer, level, history);
        } else if level != [1.0, 1.0] {
            let [l0, l1] = level;
            for frame in buffer.as_chunks_mut::<2>().0 {
                frame[0] *= l0;
                frame[1] *= l1;
            }
        }
    }

    fn apply_automation(
        &self,
        at: u64,
        buffer: &mut [f32],
        filter: &mut crate::automation::Filter,
        level: &Ramp,
        mut duck: Option<(&[f32], &mut crate::ducker::State)>,
    ) {
        if let Some(envelope) = &self.filter {
            filter.process_lane(
                buffer,
                at,
                envelope,
                Mix::SAMPLE_RATE as f32,
                self.filter_resonance,
                self.filter_slope,
            );
        }
        if self.volume.is_none() && self.pan.is_none() && level.is_still(at) {
            self.apply_still_gain(buffer, level.to, duck);
            return;
        }
        for (index, frame) in buffer.as_chunks_mut::<2>().0.iter_mut().enumerate() {
            let pos = at + index as u64;
            let mut gain = self.volume.as_ref().map_or(1.0, |envelope| {
                crate::automation::volume_gain(envelope.at(pos))
            });
            if let (Some((run, _)), Some((keys, history))) = (&self.ducker, duck.as_mut()) {
                gain *= run.gain(keys[index], history);
            }
            // The lane moves at every frame, so a fast sweep has no steps.
            let sides = self.pan.as_ref().map_or([1.0; 2], |envelope| {
                crate::automation::pan_gains(envelope.at(pos))
            });
            frame[0] = frame[0] * gain * level.at(pos, 0) * sides[0];
            frame[1] = frame[1] * gain * level.at(pos, 1) * sides[1];
        }
    }

    /// Add `count` frames of the track, from `span.start`, to `out` and `sends` at
    /// frame `offset` of the block, returning peak absolute sample amplitude added.
    /// Runs on the audio thread: the buffer is on the stack.
    #[expect(
        clippy::too_many_arguments,
        reason = "internal audio-thread track mix pass"
    )]
    pub(super) fn add(
        &self,
        span: Range<u64>,
        offset: usize,
        count: usize,
        out: &mut [f32],
        sends: Option<&mut [f32]>,
        state: &mut ChainState,
        drive: Option<&mut crate::drive::State>,
        level: &Ramp,
        duck: Option<(&[f32], &mut crate::ducker::State)>,
    ) -> f32 {
        let at = span.start;
        let mut buffer = [0.0_f32; Self::CHUNK * 2];
        let buffer = &mut buffer[..count * 2];
        if !self.shape(span, buffer, level, duck, state, drive) {
            return 0.0;
        }
        let end = offset + count;
        self.pour(
            at,
            buffer,
            &mut out[offset * 2..end * 2],
            sends.map(|sends| &mut sends[offset * 2 * BUSES..end * 2 * BUSES]),
        )
    }

    /// Add the shaped `sound`, stereo frames from `at`, to `out` and `sends`,
    /// returning the peak absolute sample amplitude added.
    pub(super) fn pour(
        &self,
        at: u64,
        sound: &[f32],
        out: &mut [f32],
        sends: Option<&mut [f32]>,
    ) -> f32 {
        let mut peak = 0.0_f32;
        let mut active = false;
        for (sum, value) in out.iter_mut().zip(sound) {
            active |= *value != 0.0;
            peak = peak.max(value.abs());
            *sum += value;
        }
        let Some(sends) = sends.filter(|_| active) else {
            return peak;
        };
        // A bus that the track never sends to gets nothing: its sum stays.
        for (bus, send) in self
            .sends
            .iter()
            .enumerate()
            .filter(|(_, send)| send.sends())
        {
            for (index, frame) in sound.as_chunks::<2>().0.iter().enumerate() {
                let level = send.at(at + index as u64);
                for (channel, value) in frame.iter().enumerate() {
                    sends[index * 2 * BUSES + bus * 2 + channel] += value * level;
                }
            }
        }
        peak
    }
}

/// Scale the side of interleaved stereo frames by `width` (1 for no change,
/// 0 folds to mono) and optionally high-pass only the side signal with an LR4
/// filter (`2x` cascaded 2nd-order Butterworth HPF) while preserving Mid.
fn widen(
    frames: &mut [f32],
    width: f32,
    hpf: Option<[Coefficients; 2]>,
    filters: &mut [Biquad; 2],
) {
    if let Some([c0, c1]) = hpf {
        filters[0].set(c0);
        filters[1].set(c1);
    }
    let width = f64::from(width);
    for frame in frames.as_chunks_mut::<2>().0 {
        let l = f64::from(frame[0]);
        let r = f64::from(frame[1]);
        let mid = 0.5 * (l + r);
        let mut side = 0.5 * (l - r);
        if hpf.is_some() {
            let s1 = filters[0].process_unflushed(0, side);
            side = filters[1].process_unflushed(0, s1);
        }
        side *= width;
        frame[0] = (mid + side) as f32;
        frame[1] = (mid - side) as f32;
    }
    if hpf.is_some() {
        filters[0].flush_state();
        filters[1].flush_state();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    fn sine_stereo(hz_l: f64, hz_r: f64, frames: usize) -> Vec<f32> {
        (0..frames)
            .flat_map(|i| {
                let t = i as f64 / Mix::SAMPLE_RATE as f64;
                [(TAU * hz_l * t).sin() as f32, (TAU * hz_r * t).sin() as f32]
            })
            .collect()
    }

    #[test]
    fn width_lr4_mono_below_correlates_sub_bass_and_preserves_mid() {
        let fc = 120.0;
        let coeffs = [Coefficients::high_pass(fc, std::f64::consts::FRAC_1_SQRT_2); 2];
        // Sub-bass well below 0.6 * fc with decorrelated L/R phases.
        let mut low = (0..Mix::SAMPLE_RATE as usize)
            .flat_map(|i| {
                let t = i as f64 / Mix::SAMPLE_RATE as f64;
                [(TAU * 50.0 * t).sin() as f32, (TAU * 50.0 * t).cos() as f32]
            })
            .collect::<Vec<_>>();
        let expected_mid: Vec<f64> = low
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&[l, r]| 0.5 * (f64::from(l) + f64::from(r)))
            .collect();
        let mut filters = [Biquad::FLAT; 2];
        widen(&mut low, 1.0, Some(coeffs), &mut filters);

        let settle = Mix::SAMPLE_RATE as usize / 2;
        let mut dot = 0.0_f64;
        let mut ll = 0.0_f64;
        let mut rr = 0.0_f64;
        let mut mid_err = 0.0_f64;
        let mut mid_sig = 0.0_f64;
        for (pair, m0) in low.as_chunks::<2>().0[settle..]
            .iter()
            .zip(&expected_mid[settle..])
        {
            let l = f64::from(pair[0]);
            let r = f64::from(pair[1]);
            dot += l * r;
            ll += l * l;
            rr += r * r;
            let m1 = 0.5 * (l + r);
            mid_err += (m1 - m0) * (m1 - m0);
            mid_sig += m0 * m0;
        }
        let corr = dot / (ll * rr).sqrt();
        let mid_null_db = 10.0 * ((mid_err + 1e-30) / (mid_sig + 1e-30)).log10();
        assert!(corr >= 0.97, "expected corr >= 0.97 at 50 Hz, got {corr}");
        assert!(
            mid_null_db < -100.0,
            "Mid must stay bit-accurate, null = {mid_null_db:.1} dB"
        );

        // Stereo separation above crossover stays intact (LR4 allpass phase shift
        // moves waveforms slightly while preserving L and R magnitudes).
        let mut high = sine_stereo(1000.0, 2200.0, Mix::SAMPLE_RATE as usize);
        let ref_high = high.clone();
        filters = [Biquad::FLAT; 2];
        widen(&mut high, 1.0, Some(coeffs), &mut filters);
        let rms_ch = |buf: &[f32], ch: usize| {
            let mut sum = 0.0_f64;
            let mut count = 0usize;
            for pair in buf.as_chunks::<2>().0[settle..].iter() {
                let v = f64::from(pair[ch]);
                sum += v * v;
                count += 1;
            }
            (sum / count as f64).sqrt()
        };
        for ch in 0..2 {
            let diff = (rms_ch(&high, ch) - rms_ch(&ref_high, ch)).abs() / rms_ch(&ref_high, ch);
            assert!(
                diff < 0.02,
                "ch {ch} high stereo magnitude changed by {diff}"
            );
        }
    }
}
