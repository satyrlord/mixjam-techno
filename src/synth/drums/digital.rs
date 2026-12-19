//! Finite one-shots for the digital and hybrid kits. Internal tables use
//! linear interpolation and DC removal. User samples keep their PCM levels
//! and use MixJam's stereo sinc reader for fractional playback.

use super::DrumBus;
use super::kits::{Body, Profile};
use super::primitives::{Crusher, Generator, OnePole, unit};
use crate::audio::{Pcm, resample};
use std::f64::consts::TAU;

fn metallic(source: &mut Generator, hz: f64, t: f64, hybrid: bool) -> f64 {
    let (partials, gain, damping, noise) = if hybrid {
        ([1.0, 1.41, 1.87, 2.34, 3.11], 0.55, 1.2, 0.5)
    } else {
        ([1.0, 1.38, 1.81, 2.29, 2.97], 0.5, 1.25, 0.55)
    };
    let sum: f64 = partials.into_iter().map(|k| (TAU * hz * k * t).sin()).sum();
    sum / 5.0 * gain + source.high(hz, damping) * noise
}

fn generate(profile: Profile, rate: f64, hybrid: bool) -> Vec<f32> {
    let mut source = Generator::new(rate, profile.seed);
    let hz = profile.hz;
    let length = (profile.seconds * rate).round().max(1.0) as usize;
    (0..length)
        .map(|index| {
            let t = index as f64 / rate;
            let decay = |seconds: f64| (-t / seconds).exp();
            let raw = match (profile.body, hybrid) {
                (Body::Tonal, true) => {
                    let sweep = decay(0.03);
                    source.sine(hz * (1.0 + sweep * 3.2)) * 0.9 + source.noise() * sweep * 0.12
                }
                (Body::Tonal, false) => source.sine(hz * (1.0 + 3.0 * decay(0.025))) * 0.92,
                (Body::Noise, true) => {
                    source.band(1500.0 + hz * 2.0, 1.1) * 0.9 + source.sine(hz) * 0.25 * decay(0.04)
                }
                (Body::Noise, false) => {
                    source.band(1400.0 + hz * 2.4, 1.05) * 0.88
                        + source.sine(hz) * 0.28 * decay(0.035)
                }
                (Body::Metallic, _) => metallic(&mut source, hz, t, hybrid),
            };
            (raw * decay(profile.decay * 0.7)) as f32
        })
        .collect()
}

enum Audio {
    Table {
        samples: Vec<f32>,
        dc: f64,
    },
    Wave {
        pcm: Pcm,
        sinc_scale: Option<f32>,
        skip: usize,
    },
}

impl Audio {
    fn read(&self, position: f64) -> [f64; 2] {
        match self {
            Self::Table { samples, dc } => {
                let i = position as usize;
                let a = f64::from(samples[i]) - dc;
                let b = f64::from(samples[(i + 1).min(samples.len() - 1)]) - dc;
                [a + (b - a) * position.fract(); 2]
            }
            Self::Wave {
                pcm,
                sinc_scale,
                skip,
            } => {
                let channels = usize::from(pcm.channels);
                let slice = &pcm.samples[skip * channels..];
                let at = position - *skip as f64;
                let frame = if let Some(scale) = sinc_scale {
                    resample::read(slice, channels, at, *scale)
                } else {
                    let i = at as usize * channels;
                    [slice[i], slice[i + channels - 1]]
                };
                [f64::from(frame[0]), f64::from(frame[channels - 1])]
            }
        }
    }
}

pub(super) struct OneShot {
    audio: Audio,
    frames: f64,
    step: f64,
    start: f64,
    position: f64,
    fade_in: f64,
    fade_out: f64,
    played: f64,
    remaining: f64,
}

impl OneShot {
    fn new(audio: Audio, frames: usize, start: f64, step: f64, rate: f64) -> Self {
        Self {
            audio,
            frames: frames as f64,
            step,
            start: start * frames.saturating_sub(1) as f64,
            position: 0.0,
            fade_in: (0.002 * rate).round().max(1.0),
            fade_out: (0.004 * rate).round().max(1.0),
            played: 0.0,
            remaining: 0.0,
        }
    }

    fn table(samples: Vec<f32>, start: f64, step: f64, rate: f64) -> Self {
        let frames = samples.len();
        let weight = 1.0 / frames.max(1) as f64;
        let dc = samples.iter().map(|&x| f64::from(x) * weight).sum();
        Self::new(Audio::Table { samples, dc }, frames, start, step, rate)
    }

    pub(super) fn hybrid(
        profile: Profile,
        sample: Option<Pcm>,
        start: f64,
        pitch: f64,
        rate: f64,
    ) -> Self {
        let Some(pcm) = sample else {
            return Self::table(generate(profile, rate, true), start, pitch, rate);
        };
        let frames = pcm.frames() as usize;
        let step = pitch * f64::from(pcm.sample_rate) / rate;
        let first = start * frames.saturating_sub(1) as f64;
        let audio = Audio::Wave {
            pcm,
            sinc_scale: (step != 1.0 || first.fract() != 0.0).then(|| resample::scale(step)),
            skip: first as usize,
        };
        Self::new(audio, frames, start, step, rate)
    }

    pub(super) fn trigger(&mut self, active: bool) {
        self.position = self.start;
        // A live synth can ring beyond its WAV. Restart that silent layer
        // with a fresh fade even when the synth envelope is still active.
        let restart = active && (self.remaining > 0.0 || matches!(self.audio, Audio::Table { .. }));
        self.played = if restart { self.fade_in } else { 0.0 };
        // Pitch is fixed for this render, so the end ramp can count down
        // in output frames even when playback starts within that ramp.
        self.remaining = ((self.frames - self.start) / self.step).ceil();
    }

    pub(super) fn tick(&mut self) -> [f64; 2] {
        if self.remaining <= 0.0 {
            return [0.0; 2];
        }
        let gain = (self.played / self.fade_in)
            .min(self.remaining / self.fade_out)
            .min(1.0);
        let frame = self.audio.read(self.position.min(self.frames - 1.0));
        self.position += self.step;
        self.played += 1.0;
        self.remaining -= 1.0;
        frame.map(|x| x * gain)
    }
}

pub(super) struct Digital {
    reader: OneShot,
    noise: f64,
    crusher: Crusher,
    highpass: OnePole,
}

impl Digital {
    pub(super) fn new(profile: Profile, pitch: f64, noise: f64, rate: f64) -> Self {
        let samples = generate(profile, rate, false);
        Self {
            reader: OneShot::table(samples, 0.0, pitch, rate),
            noise,
            crusher: Crusher::default(),
            highpass: OnePole::new(28.0, rate),
        }
    }

    pub(super) fn trigger(&mut self, active: bool) {
        self.reader.trigger(active);
        self.crusher = Crusher::default();
        self.highpass.reset();
    }

    pub(super) fn tick(&mut self, source: &mut Generator, bus: &DrumBus) -> f64 {
        let mut sample = self.reader.tick()[0];
        if self.noise > 0.0 {
            sample = sample * (1.0 - self.noise) + source.noise() * self.noise;
        }
        let (bits, rate) = if bus.lofi_enabled {
            (unit(bus.bits), unit(bus.rate))
        } else {
            (0.0, 0.0)
        };
        self.highpass
            .highpass(self.crusher.tick(sample, bits, rate))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synth::drums::{DrumKitKind, DrumState};

    #[test]
    fn finite_reader_removes_dc_interpolates_and_fades_in_output_frames() {
        let mut reader = OneShot::table(vec![0.0, 0.5, 1.0, 0.5], 0.0, 0.5, 1000.0);
        reader.trigger(false);
        let readings = std::array::from_fn::<_, 9, _>(|_| reader.tick()[0]);
        assert_eq!(
            readings,
            [0.0, -0.125, 0.0, 0.25, 0.5, 0.1875, 0.0, 0.0, 0.0]
        );
        reader.trigger(true);
        assert_eq!(reader.tick(), [-0.5; 2]);
    }

    #[test]
    fn trimmed_wave_prefixes_cannot_shift_a_silent_suffix() {
        let profile = DrumKitKind::TwinEngine.profiles()[0];
        for rate in [44_100.0, 48_000.0] {
            for prefix in [0.75, -0.5] {
                let mut samples = [prefix, -prefix].repeat(256);
                samples.resize(513 * 2, 0.0);
                let pcm = Pcm {
                    sample_rate: 44_100,
                    channels: 2,
                    samples,
                };
                let mut reader = OneShot::hybrid(profile, Some(pcm), 0.5, 1.0, rate);
                reader.trigger(false);
                for _ in 0..300 {
                    assert_eq!(reader.tick(), [0.0; 2]);
                }
            }
        }
    }

    #[test]
    fn aligned_mono_wave_keeps_its_original_sample_values() {
        let mut pcm = Pcm {
            sample_rate: 48_000,
            channels: 1,
            samples: vec![0.25; 512],
        };
        pcm.samples[1] = -0.125;
        let profile = DrumKitKind::TwinEngine.profiles()[0];
        let mut reader = OneShot::hybrid(profile, Some(pcm), 0.0, 1.0, 48_000.0);
        reader.trigger(false);
        reader.tick();
        reader.trigger(true);
        assert_eq!(reader.tick(), [0.25; 2]);
        assert_eq!(reader.tick(), [-0.125; 2]);
    }

    #[test]
    fn exhausted_wave_fades_in_for_two_ms_while_the_synth_is_active() {
        let profile = DrumKitKind::TwinEngine.profiles()[0];
        for (rate, frames) in [(44_100, 88), (48_000, 96)] {
            let pcm = Pcm {
                sample_rate: rate,
                channels: 1,
                samples: vec![0.5; 512],
            };
            let mut reader = OneShot::hybrid(profile, Some(pcm), 0.0, 1.0, f64::from(rate));
            reader.trigger(false);
            for _ in 0..512 {
                reader.tick();
            }
            reader.trigger(true);
            for frame in 0..=frames {
                let expected = 0.5 * f64::from(frame) / f64::from(frames);
                assert_eq!(reader.tick(), [expected; 2]);
            }
        }
    }

    #[test]
    fn last_position_repeats_the_last_neighbor_then_goes_silent() {
        let mut last = OneShot::table(vec![-1.0, 1.0], 1.0, 0.5, 1000.0);
        last.trigger(true);
        assert_eq!(last.tick(), [0.5; 2]);
        assert_eq!(last.tick(), [0.25; 2]);
        assert_eq!(last.tick(), [0.0; 2]);
    }

    #[test]
    fn digital_hit_skips_fade_in_on_an_active_restart_and_clears_the_filter() {
        let kit = DrumKitKind::GrayGhost;
        let mut bus = DrumState::new(kit).bus;
        bus.lofi_enabled = false;
        let mut source = Generator::new(48_000.0, 1);
        let mut voice = Digital::new(kit.profiles()[0], 1.0, 0.0, 48_000.0);
        let samples = (0..1024)
            .map(|i| (TAU * f64::from(i) / 16.0).cos() as f32)
            .collect();
        voice.reader = OneShot::table(samples, 0.0, 1.0, 48_000.0);
        voice.trigger(false);
        assert_eq!(voice.tick(&mut source, &bus), 0.0);
        for _ in 1..97 {
            voice.tick(&mut source, &bus);
        }
        assert!(voice.tick(&mut source, &bus) > 0.5);
        voice.trigger(true);
        let initial = voice.tick(&mut source, &bus);
        assert!(initial > 0.99);
        voice.trigger(true);
        assert_eq!(voice.tick(&mut source, &bus), initial);
    }
}
