//! The player: the transport over the device's output, and the playback
//! that it plays.
use super::{
    Frames,
    device_mixer::{Playback, PlaybackCursor},
    flight, output,
    source::PlaybackSource,
};
use crate::master::MasterControl;
use std::{path::Path, sync::Arc};

/// Atomic playback position handle safe to poll off the main thread.
#[derive(Clone, Default)]
pub(crate) struct PlaybackClock {
    cursor: Option<PlaybackCursor>,
    flight: Option<Arc<flight::Flight>>,
    start_frame: u64,
    total_frames: u64,
    loop_region: Option<[u64; 2]>,
}

fn is_clock_playing(cursor: Option<&PlaybackCursor>, flight: Option<&flight::Flight>) -> bool {
    !flight.is_some_and(|f| f.stream_errors() > 0) && cursor.is_some_and(PlaybackCursor::is_playing)
}

impl PlaybackClock {
    pub(crate) fn is_playing(&self) -> bool {
        is_clock_playing(self.cursor.as_ref(), self.flight.as_deref())
    }

    pub(crate) fn position_frames(&self) -> Option<u64> {
        self.position_frames_at(0)
    }

    /// The song frame `offset` frames from the last one that the mixer gave
    /// the device. Before the start's sound plays, it is the start.
    pub(crate) fn position_frames_at(&self, offset: i64) -> Option<u64> {
        if !self.is_playing() {
            return None;
        }
        Some(song_frame(
            self.cursor.as_ref()?,
            self.start_frame,
            self.total_frames,
            self.loop_region,
            offset,
        ))
    }
}

/// Even after releasing a loop, offsets into earlier device buffers must
/// still follow the wraps rendered before the final pass.
fn song_frame(
    cursor: &PlaybackCursor,
    start_frame: u64,
    total_frames: u64,
    loop_region: Option<[u64; 2]>,
    offset: i64,
) -> u64 {
    let played = cursor.played_frames().saturating_add_signed(offset);
    let pos = start_frame.saturating_add(played);
    if let Some([a, b]) = loop_region {
        let exit = cursor.loop_exit();
        if exit != u64::MAX && pos >= exit {
            return b.saturating_add(pos - exit).min(total_frames);
        }
        if pos >= b && b > a {
            a + (pos - b) % (b - a)
        } else {
            pos
        }
    } else {
        pos.min(total_frames)
    }
}

pub struct Player {
    output: output::Output,
    preview_gain: f32,
    previewing: bool,
    current: Option<Playback>,
    start_frame: u64,
    total_frames: u64,
    loop_region: Option<[u64; 2]>,
}

impl Player {
    pub fn new_with_buffer(target: crate::options::PlaybackBufferTarget) -> Result<Self, String> {
        let output = output::Output::open_with_target(target)
            .map_err(|e| format!("Cannot open the audio output: {e}"))?;
        Ok(Self {
            output,
            preview_gain: 1.0,
            previewing: false,
            current: None,
            start_frame: 0,
            total_frames: 0,
            loop_region: None,
        })
    }
    pub fn output_status(&self) -> String {
        self.output.status()
    }

    pub(crate) fn flight(&self) -> Arc<flight::Flight> {
        self.output.flight()
    }

    /// Save the last half minute that the device played, with `session`
    /// describing the song, to `data_root/diagnostics/<local time>/`.
    pub(crate) fn save_capture(
        &self,
        reason: &str,
        data_root: &Path,
        session: serde_json::Value,
    ) -> Result<flight::Saved, String> {
        self.output.capture(reason, data_root, Some(session))
    }

    pub fn buffer_target_error(
        &self,
        target: crate::options::PlaybackBufferTarget,
    ) -> Option<String> {
        self.output.buffer_target_error(target)
    }

    pub(crate) fn prepare_output(
        &self,
        target: crate::options::PlaybackBufferTarget,
    ) -> Result<output::Output, String> {
        self.output.replacement(target)
    }

    pub(crate) fn adopt_output(&mut self, output: output::Output) {
        self.stop();
        self.output = output;
    }

    /// Attenuate only previews, without changing their source PCM.
    pub fn set_preview_gain(&mut self, gain: f32) {
        self.preview_gain = if gain.is_finite() {
            gain.clamp(0.0, 1.0)
        } else {
            1.0
        };
        if self.previewing
            && let Some(current) = &self.current
        {
            current.set_volume(self.preview_gain);
        }
    }
    /// Play validated audio. Callers check decoded PCM before they pass it.
    /// A mix plays through `master`, whose settings can change as it plays.
    pub fn play(
        &mut self,
        audio: Arc<dyn Frames>,
        start_frame: u64,
        loop_region: Option<[u64; 2]>,
        master: Option<Arc<MasterControl>>,
    ) -> Result<(), String> {
        self.play_with_quality(
            audio,
            start_frame,
            loop_region,
            master,
            crate::playback_quality::PlaybackQuality::FULL,
        )
    }

    pub fn play_with_quality(
        &mut self,
        audio: Arc<dyn Frames>,
        start_frame: u64,
        loop_region: Option<[u64; 2]>,
        master: Option<Arc<MasterControl>>,
        quality: crate::playback_quality::PlaybackQuality,
    ) -> Result<(), String> {
        let total = audio.frames();
        validate_audio(audio.as_ref(), total)?;
        let start = validated_start(total, start_frame, loop_region)?;
        let previewing = master.is_none();
        let source = PlaybackSource::with_quality_block(
            audio,
            start,
            loop_region,
            master,
            PlaybackSource::BLOCK_FRAMES,
            quality,
        );
        // The old playback is stopped before the new one is handed over: it
        // plays out the rest of its block, at most 5.8 ms, and renders no
        // other.
        self.stop();
        // A lost or changed device ends its stream. Play opens the current
        // default device again, so playback continues without a restart.
        if self.output.failed() {
            self.output = self
                .output
                .reopen()
                .map_err(|e| format!("The audio output was lost: {e}"))?;
        }
        let volume = if previewing { self.preview_gain } else { 1.0 };
        self.current = Some(self.output.start(source, volume)?);
        self.previewing = previewing;
        self.start_frame = start;
        self.total_frames = total;
        self.loop_region = loop_region;
        Ok(())
    }
    pub fn pause(&self) {
        if let Some(current) = &self.current {
            current.pause();
        }
    }
    /// Leave the Editor loop without replacing the voice or its processors.
    pub(crate) fn release_loop(&mut self) {
        if self.loop_region.is_some()
            && let Some(current) = &self.current
        {
            current.release_loop();
        }
    }
    pub fn stop(&mut self) {
        if let Some(current) = self.current.take() {
            current.end();
        }
        self.start_frame = 0;
        self.total_frames = 0;
        self.previewing = false;
        self.loop_region = None;
    }
    /// False after the device's stream failed, since nothing plays then.
    pub fn is_playing(&self) -> bool {
        let cursor = self.current.as_ref().map(Playback::cursor);
        let flight = self.output.flight();
        is_clock_playing(cursor.as_ref(), Some(&flight))
    }
    pub fn position_frames(&self) -> u64 {
        self.current.as_ref().map_or(self.start_frame, |current| {
            song_frame(
                &current.cursor(),
                self.start_frame,
                self.total_frames,
                self.loop_region,
                0,
            )
        })
    }

    pub(crate) fn clock(&self) -> PlaybackClock {
        let cursor = (!self.previewing)
            .then(|| self.current.as_ref().map(Playback::cursor))
            .flatten();
        PlaybackClock {
            cursor,
            flight: Some(self.output.flight()),
            start_frame: self.start_frame,
            total_frames: self.total_frames,
            loop_region: self.loop_region,
        }
    }
}

fn validate_audio(audio: &dyn Frames, total: u64) -> Result<(), String> {
    if !(1..=2).contains(&audio.channels()) || !(1..=384_000).contains(&audio.sample_rate()) {
        return Err("The audio must be mono or stereo with a supported sample rate.".into());
    }
    if total == 0 {
        return Err("There is no audio to play.".into());
    }
    Ok(())
}

fn validated_start(
    total: u64,
    start_frame: u64,
    loop_region: Option<[u64; 2]>,
) -> Result<u64, String> {
    match loop_region {
        Some([a, b]) if a >= b || b > total => Err("The audio loop is outside the song.".into()),
        Some([a, b]) if start_frame >= b => Ok(a),
        Some(_) => Ok(start_frame),
        None => Ok(start_frame.min(total)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::{Mix, Pcm, device_mixer::device_mixer};

    #[test]
    fn released_loop_matches_the_device_and_clock_through_master_read_ahead() {
        // A loop shorter than the master delay can wrap many times before
        // the device sees even one frame. Each sample identifies its frame.
        let samples: Vec<_> = (0..95)
            .flat_map(|frame| {
                let value = frame as f32 / 128.0;
                [value, -value]
            })
            .collect();
        let pcm = Arc::new(Pcm {
            sample_rate: Mix::SAMPLE_RATE,
            channels: 2,
            samples,
        });
        for master in [None, Some(MasterControl::new(&Default::default()))] {
            let region = Some([11, 23]);
            let source = PlaybackSource::new(pcm.clone(), 4, region, master);
            let before = 67;
            let wraps = (4 + before + source.lead - 1 - 11) / 12;
            let mut frames: Vec<usize> = (4..23).collect();
            frames.extend((11..23).cycle().take(12 * wraps));
            let exit = frames.len();
            frames.extend(23..95);
            let (mut mixer, mut input) = device_mixer(2, Mix::SAMPLE_RATE, Arc::default());
            let playback = input.start(source, 1.0).unwrap();
            let clock = || PlaybackClock {
                cursor: Some(playback.cursor()),
                start_frame: 4,
                total_frames: pcm.frames(),
                loop_region: region,
                ..Default::default()
            };
            let old = clock();
            let mut output = vec![0.0_f32; 2 * frames.len()];
            mixer.fill(&mut output[..2 * before], &mut ());
            playback.release_loop();
            let after = exit + 5;
            mixer.fill(&mut output[2 * before..2 * after], &mut ());
            for handle in [old, clock()] {
                assert_eq!(handle.position_frames(), Some(28));
                for (i, &frame) in frames.iter().enumerate() {
                    let offset = i as i64 - after as i64;
                    assert_eq!(handle.position_frames_at(offset), Some(frame as u64));
                }
                assert_eq!(handle.position_frames_at(i64::MAX), Some(pcm.frames()));
            }
            playback.release_loop();
            mixer.fill(&mut output[2 * after..], &mut ());
            for (pair, frame) in output.as_chunks::<2>().0.iter().zip(frames) {
                assert_eq!(pair, &pcm.samples[2 * frame..2 * frame + 2]);
            }
            mixer.fill(&mut [0.0_f32; 2], &mut ());
            assert!(!playback.is_playing());
        }
    }

    #[test]
    fn loop_release_is_local_to_one_playback_and_safe_before_the_first_callback() {
        let (mut mixer, mut input) = device_mixer(1, Mix::SAMPLE_RATE, Arc::default());
        let pcm = Arc::new(Pcm {
            sample_rate: Mix::SAMPLE_RATE,
            channels: 1,
            samples: vec![0.1, 0.2, 0.3, 0.4],
        });
        let region = Some([1, 3]);
        for looping in [None, region] {
            let source = PlaybackSource::new(pcm.clone(), 0, looping, None);
            let playback = input.start(source, 1.0).unwrap();
            playback.release_loop();
            let mut output = [0.0_f32; 5];
            mixer.fill(&mut output, &mut ());
            assert_eq!(output, [0.1, 0.2, 0.3, 0.4, 0.0]);
            assert!(!playback.is_playing());
        }
        let source = PlaybackSource::new(pcm, 0, region, None);
        let playback = input.start(source, 1.0).unwrap();
        let mut output = [0.0_f32; 5];
        mixer.fill(&mut output, &mut ());
        assert_eq!(output, [0.1, 0.2, 0.3, 0.2, 0.3]);
        assert!(playback.is_playing());
    }

    #[test]
    fn playback_clock_stops_reporting_playing_after_stream_error() {
        let flight = flight::Flight::new(2, 48_000);
        let cursor = PlaybackCursor::for_test(true, 100);
        let clock = PlaybackClock {
            cursor: Some(cursor),
            flight: Some(Arc::clone(&flight)),
            start_frame: 0,
            total_frames: 48_000,
            loop_region: None,
        };
        assert!(clock.is_playing());
        assert_eq!(clock.position_frames_at(0), Some(100));
        flight.record_stream_error();
        assert!(!clock.is_playing());
        assert_eq!(clock.position_frames_at(0), None);
    }
}
