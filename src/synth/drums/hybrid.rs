//! Twin Engine blends a live oscillator or filtered noise with a finite
//! sample layer. Both layers follow the same attack and voice envelope.

use super::DrumVoiceState;
use super::digital::OneShot;
use super::kits::{Body, Profile};
use super::primitives::{Generator, unit};
use crate::audio::Pcm;
use std::f64::consts::FRAC_PI_2;

pub(super) struct Hybrid {
    body: Body,
    hz: f64,
    attack: f64,
    synth_gain: f64,
    sample_gain: f64,
    reader: Option<OneShot>,
}

impl Hybrid {
    pub(super) fn new(
        profile: Profile,
        pitch: f64,
        settings: &DrumVoiceState,
        sample: Option<Pcm>,
        rate: f64,
    ) -> Self {
        let blend = unit(settings.blend);
        let angle = blend * FRAC_PI_2;
        let reader = (blend > 0.0)
            .then(|| OneShot::hybrid(profile, sample, unit(settings.start), pitch, rate));
        Self {
            body: profile.body,
            hz: profile.hz * pitch,
            attack: unit(settings.attack) * 0.08 / 3.0,
            synth_gain: if blend == 1.0 { 0.0 } else { angle.cos() },
            sample_gain: angle.sin(),
            reader,
        }
    }

    pub(super) fn trigger(&mut self, active: bool) {
        if let Some(reader) = &mut self.reader {
            reader.trigger(active);
        }
    }

    fn live(&self, source: &mut Generator, t: f64) -> f64 {
        match self.body {
            Body::Tonal => source.sine(self.hz * (1.0 + (-t / 0.028).exp() * 3.4)) * 0.95,
            Body::Noise => source.band(self.hz * 9.0, 1.1) * 0.9,
            Body::Metallic => source.high(self.hz, 1.3) * 0.8,
        }
    }

    pub(super) fn tick(&mut self, source: &mut Generator, t: f64) -> [f64; 2] {
        let synth = if self.synth_gain == 0.0 {
            0.0
        } else {
            self.live(source, t) * self.synth_gain
        };
        let sample = self.reader.as_mut().map_or([0.0; 2], OneShot::tick);
        let attack = if self.attack == 0.0 {
            1.0
        } else {
            -(-t / self.attack).exp_m1()
        };
        sample.map(|x| (synth + x * self.sample_gain) * attack)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synth::drums::{DrumKitKind, DrumState};
    use std::f64::consts::{FRAC_1_SQRT_2, TAU};

    fn layer(blend: f32, attack: f32, rate: u32) -> Vec<[f64; 2]> {
        let kit = DrumKitKind::TwinEngine;
        let profile = kit.profiles()[0];
        let mut settings = DrumState::new(kit).voices.remove(0);
        settings.blend = blend;
        settings.attack = attack;
        let wave = Pcm {
            sample_rate: rate / 2,
            channels: 2,
            samples: (0..512)
                .flat_map(|i| {
                    let x = (TAU * f64::from(i) / 16.0).cos() as f32;
                    [x, -x]
                })
                .collect(),
        };
        let rate = f64::from(rate);
        let mut synth = Generator::new(rate, profile.seed);
        let mut voice = Hybrid::new(profile, 1.0, &settings, Some(wave), rate);
        voice.trigger(false);
        (0..512)
            .map(|i| voice.tick(&mut synth, f64::from(i) / rate))
            .collect()
    }

    #[test]
    fn live_kick_and_resampled_stereo_wave_mix_with_equal_power_before_attack() {
        for rate in [44_100, 48_000] {
            let live = layer(0.0, 0.0, rate);
            let wave = layer(1.0, 0.0, rate);
            let both = layer(0.5, 0.0, rate);
            let slow = layer(0.5, 1.0, rate);
            let first = (TAU * 220.0 / f64::from(rate)).sin() * 0.95;
            assert!((live[0][0] - first).abs() < 1e-12);
            assert!((wave[128][0] - 1.0).abs() < 1e-4);
            assert_eq!(slow[0], [0.0; 2]);
            for i in 0..512 {
                assert_eq!(live[i][0], live[i][1]);
                assert_eq!(wave[i][0], -wave[i][1]);
                let gain = 1.0 - (-3.0 * i as f64 / (0.08 * f64::from(rate))).exp();
                for ch in 0..2 {
                    let expected = (live[i][ch] + wave[i][ch]) * FRAC_1_SQRT_2;
                    assert!((both[i][ch] - expected).abs() < 1e-12);
                    assert!((slow[i][ch] - expected * gain).abs() < 1e-12);
                }
            }
        }
    }
}
