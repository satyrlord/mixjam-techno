//! A fixed voice slot restarts on each hit. Only the stereo kit bus keeps
//! its filter and compressor history when a voice restarts or stops.

use super::analog::Analog;
use super::digital::Digital;
use super::hybrid::Hybrid;
use super::primitives::{Compressor, Generator, OnePole, distort, pitch, unit};
use super::{DrumBus, DrumKitKind, DrumVoiceState};
use crate::audio::Pcm;

struct Envelope {
    amplitude: f64,
    decay: f64,
    release_frames: u32,
    remaining: u32,
    release_start: f64,
}

impl Envelope {
    fn new(decay: f64, rate: f64, release_ms: u32) -> Self {
        Self {
            amplitude: 0.0,
            decay: (-1.0 / (decay * rate)).exp(),
            release_frames: (f64::from(release_ms) * rate / 1000.0).round().max(1.0) as u32,
            remaining: 0,
            release_start: 0.0,
        }
    }

    fn trigger(&mut self) {
        self.amplitude = 1.0;
        self.remaining = 0;
    }

    fn choke(&mut self) {
        // Even a quiet tail gets the full release. Further hits in the
        // same group must not postpone the end of a release in progress.
        if self.remaining == 0 && self.amplitude > 0.0 {
            self.release_start = self.amplitude;
            self.remaining = self.release_frames;
        }
    }

    fn advance(&mut self) -> f64 {
        if self.remaining > 0 {
            self.remaining -= 1;
            self.amplitude =
                self.release_start * f64::from(self.remaining) / f64::from(self.release_frames);
        } else {
            self.amplitude *= self.decay;
            if self.amplitude < 1e-6 {
                self.amplitude = 0.0;
            }
        }
        self.amplitude
    }
}

enum Engine {
    Analog(Analog),
    Hybrid(Hybrid),
    Digital(Digital),
}

pub(super) struct Voice {
    engine: Engine,
    source: Generator,
    seed: u64,
    rate: f64,
    time: f64,
    envelope: Envelope,
    gain: f64,
    distortion: f64,
    level: f64,
}

impl Voice {
    pub(super) fn new(
        kit: DrumKitKind,
        index: usize,
        settings: &DrumVoiceState,
        sample: Option<Pcm>,
        rate: u32,
    ) -> Self {
        let rate = f64::from(rate);
        let profile = kit.profiles()[index];
        let ratio = pitch(settings.tune);
        let decay = f64::from(settings.decay).clamp(0.01, f64::from(kit.max_decay()));
        let engine = match kit {
            DrumKitKind::TinSoldier | DrumKitKind::SoftThunder => Engine::Analog(Analog::new(
                kit,
                profile.id,
                profile.hz * ratio,
                decay,
                settings,
            )),
            DrumKitKind::TwinEngine => {
                Engine::Hybrid(Hybrid::new(profile, ratio, settings, sample, rate))
            }
            DrumKitKind::GrayGhost | DrumKitKind::DustyMosaic => {
                let noise = if kit == DrumKitKind::DustyMosaic {
                    unit(settings.noise)
                } else {
                    0.0
                };
                Engine::Digital(Digital::new(profile, ratio, noise, rate))
            }
        };
        Self {
            engine,
            source: Generator::new(rate, profile.seed),
            seed: profile.seed,
            rate,
            time: 0.0,
            envelope: Envelope::new(decay, rate, kit.choke_ms()),
            gain: 0.0,
            distortion: unit(settings.distortion),
            level: unit(settings.level),
        }
    }

    pub(super) fn trigger(&mut self, velocity: f64, accent: bool) {
        let active = self.envelope.amplitude > 0.0;
        self.envelope.trigger();
        self.source = Generator::new(self.rate, self.seed);
        self.time = 0.0;
        self.gain = velocity.clamp(0.0, 1.0) * if accent { 1.45 } else { 1.0 };
        match &mut self.engine {
            Engine::Analog(_) => {}
            Engine::Hybrid(voice) => voice.trigger(active),
            Engine::Digital(voice) => voice.trigger(active),
        }
    }

    pub(super) fn choke(&mut self) {
        self.envelope.choke();
    }

    pub(super) fn tick(&mut self, bus: &DrumBus) -> [f64; 2] {
        let amplitude = self.envelope.advance();
        if amplitude == 0.0 {
            return [0.0; 2];
        }
        let frame = match &mut self.engine {
            Engine::Analog(voice) => [voice.tick(&mut self.source, self.time); 2],
            Engine::Hybrid(voice) => voice.tick(&mut self.source, self.time),
            Engine::Digital(voice) => [voice.tick(&mut self.source, bus); 2],
        };
        self.time += 1.0 / self.rate;
        frame.map(|x| distort(x * amplitude * self.gain, self.distortion) * self.level)
    }
}

struct Channel {
    compressor: Compressor,
    filter: OnePole,
}

pub(super) struct Bus {
    gain: f64,
    level: f64,
    channels: [Channel; 2],
}

impl Bus {
    pub(super) fn new(kit: DrumKitKind, bus: &DrumBus, rate: u32) -> Self {
        let rate = f64::from(rate);
        let cutoff = |base: f64, value| base * (16_000.0 / base).powf(unit(value));
        let (gain, compression, hz) = match kit {
            DrumKitKind::TinSoldier => (1.0 + unit(bus.drive) * 7.0, 0.0, cutoff(480.0, bus.tone)),
            DrumKitKind::SoftThunder => (1.0, unit(bus.compression), cutoff(460.0, bus.tone)),
            DrumKitKind::TwinEngine => (1.0, 0.0, cutoff(420.0, bus.filter)),
            DrumKitKind::GrayGhost => (1.0, unit(bus.compression), 15_000.0),
            DrumKitKind::DustyMosaic => (1.0, 0.0, cutoff(440.0, bus.filter)),
        };
        Self {
            gain,
            level: unit(bus.level),
            channels: std::array::from_fn(|_| Channel {
                compressor: Compressor::new(compression, rate),
                filter: OnePole::new(hz, rate),
            }),
        }
    }

    pub(super) fn tick(&mut self, input: [f64; 2]) -> [f32; 2] {
        std::array::from_fn(|i| {
            let channel = &mut self.channels[i];
            let x = channel.compressor.tick(input[i] * self.gain);
            let clipped = x / (1.0 + x.abs());
            channel
                .filter
                .lowpass(clipped * self.level)
                .clamp(-0.98, 0.98) as f32
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synth::drums::DrumState;
    use crate::synth::drums::primitives::pan;

    #[test]
    fn tonal_hits_match_the_reference_timing_peak_and_rms() {
        use DrumKitKind::{DustyMosaic, GrayGhost, SoftThunder};
        // These voices have no noise. The single-precision controls can
        // still move individual samples across a crusher quantization step.
        for (kit, row, rate, first, peak_frame, peak, rms) in [
            (SoftThunder, 1, 44_100, 0, 381, 0.243471980, 0.161532005),
            (SoftThunder, 1, 48_000, 0, 415, 0.243484154, 0.163017940),
            (GrayGhost, 0, 44_100, 6, 399, 0.253937900, 0.150469617),
            (GrayGhost, 0, 48_000, 6, 430, 0.254185498, 0.151822073),
            (DustyMosaic, 0, 44_100, 6, 154, 0.233974352, 0.141333455),
            (DustyMosaic, 0, 48_000, 6, 168, 0.233762726, 0.143771898),
        ] {
            let state = DrumState::new(kit);
            let settings = &state.voices[row];
            let mut voice = Voice::new(kit, row, settings, None, rate);
            let mut bus = Bus::new(kit, &state.bus, rate);
            let gains = pan(settings.pan);
            voice.trigger(1.0, false);
            let mut onset = None;
            let mut loudest = (0, 0.0);
            let mut energy = 0.0;
            for i in 0..4096 {
                let [l, r] = voice.tick(&state.bus);
                let frame = bus.tick([l * gains[0], r * gains[1]]);
                for sample in frame.map(f64::from) {
                    if sample.abs() > loudest.1 {
                        onset.get_or_insert(i);
                        loudest = (i, sample.abs());
                    }
                    energy += sample * sample;
                }
            }
            assert_eq!(onset, Some(first));
            assert_eq!(loudest.0, peak_frame);
            assert!(
                (loudest.1 - peak).abs() < 1e-6,
                "{kit:?} {rate} Hz peak {loudest:?}"
            );
            let measured = (energy / 8192.0).sqrt();
            assert!(
                (measured - rms).abs() < 3e-6,
                "{kit:?} {rate} Hz RMS {measured} vs {rms}"
            );
        }
    }

    #[test]
    fn soft_thunder_sub_kick_decays_without_a_makeup_gain_step() {
        let kit = DrumKitKind::SoftThunder;
        let mut state = DrumState::new(kit);
        state.bus.compression = 1.0;
        for rate in [44_100, 48_000] {
            let settings = &state.voices[1];
            let mut voice = Voice::new(kit, 1, settings, None, rate);
            let mut bus = Bus::new(kit, &state.bus, rate);
            let gains = pan(settings.pan);
            voice.trigger(1.0, false);
            let mut previous = 0.0;
            for frame in 0..rate / 2 {
                let [l, r] = voice.tick(&state.bus);
                let sample = bus.tick([l * gains[0], r * gains[1]])[0];
                if frame > rate / 4 {
                    assert!((sample - previous).abs() < 0.004, "{rate} Hz frame {frame}");
                }
                previous = sample;
            }
        }
    }

    #[test]
    fn each_choke_lasts_the_full_release_from_a_decayed_tail() {
        for (rate, short, long) in [(44_100, 176, 221), (48_000, 192, 240)] {
            for kit in DrumKitKind::ALL {
                let state = DrumState::new(kit);
                let frames = if kit == DrumKitKind::SoftThunder {
                    long
                } else {
                    short
                };
                let mut voice = Voice::new(kit, 0, &state.voices[0], None, rate);
                voice.trigger(1.0, false);
                for _ in 0..rate / 5 {
                    voice.tick(&state.bus);
                }
                let start = voice.envelope.amplitude;
                assert!(start > 0.0 && start < 0.8);
                voice.choke();
                for n in 1..=frames {
                    voice.tick(&state.bus);
                    let expected = start * f64::from(frames - n) / f64::from(frames);
                    assert!((voice.envelope.amplitude - expected).abs() < 1e-12);
                    voice.choke();
                }
                assert_eq!(voice.tick(&state.bus), [0.0; 2]);
            }
        }
    }

    #[test]
    fn retrigger_restores_the_seed_phase_filter_and_gain_during_a_choke() {
        let kit = DrumKitKind::TinSoldier;
        let state = DrumState::new(kit);
        let mut voice = Voice::new(kit, 1, &state.voices[1], None, 48_000);
        voice.trigger(0.6, false);
        let first = std::array::from_fn::<_, 128, _>(|_| voice.tick(&state.bus)[0]);
        voice.choke();
        voice.tick(&state.bus);
        voice.trigger(0.6, true);
        for dry in first {
            let accent = voice.tick(&state.bus)[0];
            assert!((accent - dry * 1.45).abs() < 1e-12);
        }
    }

    #[test]
    fn bus_channels_keep_independent_compression_and_filter_tails() {
        for kit in DrumKitKind::ALL {
            let bus = DrumState::new(kit).bus;
            let mut stereo = Bus::new(kit, &bus, 48_000);
            let mut fresh = Bus::new(kit, &bus, 48_000);
            for _ in 0..480 {
                let [left, right] = stereo.tick([1.0, 0.0]);
                assert!(left > 0.0 && left <= 0.98);
                assert_eq!(right, 0.0);
            }
            let [tail, right] = stereo.tick([0.0, 0.75]);
            assert!(tail > 0.0);
            assert_eq!(right, fresh.tick([0.75, 0.0])[0]);
        }
    }
}
