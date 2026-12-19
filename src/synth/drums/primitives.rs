//! Per-hit oscillator, noise and filters. Bus processors retain state across hits.

use crate::synth::random::Stream;
use std::f64::consts::{FRAC_PI_4, PI, TAU};

pub(super) fn unit(value: f32) -> f64 {
    f64::from(value.clamp(0.0, 1.0))
}

pub(super) fn pitch(tune: i8) -> f64 {
    (f64::from(tune.clamp(-24, 24)) / 12.0).exp2()
}

pub(super) fn pan(value: f32) -> [f64; 2] {
    let angle = (f64::from(value.clamp(-1.0, 1.0)) + 1.0) * FRAC_PI_4;
    [angle.cos(), angle.sin()]
}

/// Interpolate a grid change in 8 ms. Compute each position from the start
/// to avoid accumulating error at a loop seam.
pub(crate) struct LinearGlide {
    from: f32,
    target: f32,
    length: u32,
    frame: u32,
}

impl LinearGlide {
    pub(crate) fn new(from: f32, target: f32, rate: f64) -> Self {
        Self {
            from,
            target,
            length: (0.008 * rate).round().max(1.0) as u32,
            frame: 0,
        }
    }

    pub(crate) fn advance(&mut self) -> f32 {
        if self.frame < self.length {
            self.frame += 1;
        }
        if self.frame == self.length {
            self.target
        } else {
            self.from + (self.target - self.from) * (self.frame as f32 / self.length as f32)
        }
    }
}

fn finite(x: f64) -> f64 {
    if x.is_finite() { x } else { 0.0 }
}

pub(super) fn distort(input: f64, amount: f64) -> f64 {
    let x = finite(input);
    if amount == 0.0 {
        return x;
    }
    x * (1.0 - amount) + (x * (1.0 + 11.0 * amount)).tanh() * amount
}

#[derive(Default)]
struct StateVariableFilter {
    low: f64,
    band: f64,
}

impl StateVariableFilter {
    fn tick(&mut self, input: f64, hz: f64, damping: f64, rate: f64) -> [f64; 2] {
        let cutoff = hz.clamp(0.0, rate / 6.0);
        let coefficient = (2.0 * (PI * cutoff / rate).sin()).min((2.0 - damping).max(0.0) * 0.98);
        self.low += coefficient * self.band;
        let high = input - self.low - damping * self.band;
        self.band += coefficient * high;
        if !(self.low + self.band + high).is_finite() {
            *self = Self::default();
            return [0.0; 2];
        }
        [self.band, high]
    }
}

/// A generated table and its live voice each own an independent generator.
pub(super) struct Generator {
    rate: f64,
    phase: f64,
    noise: Stream,
    filter: StateVariableFilter,
}

impl Generator {
    pub(super) fn new(rate: f64, seed: u64) -> Self {
        Self {
            rate,
            phase: 0.0,
            noise: Stream(seed.max(1)),
            filter: StateVariableFilter::default(),
        }
    }

    pub(super) fn sine(&mut self, hz: f64) -> f64 {
        self.phase += hz / self.rate;
        self.phase -= self.phase.floor();
        self.partial(1.0)
    }

    pub(super) fn partial(&self, multiple: f64) -> f64 {
        (TAU * self.phase * multiple).sin()
    }

    pub(super) fn noise(&mut self) -> f64 {
        (self.noise.unit() * 2.0 - 1.0) * 0.999
    }

    fn filtered(&mut self, hz: f64, damping: f64) -> [f64; 2] {
        let input = self.noise();
        self.filter.tick(input, hz, damping, self.rate)
    }

    pub(super) fn band(&mut self, hz: f64, damping: f64) -> f64 {
        self.filtered(hz, damping)[0]
    }

    pub(super) fn high(&mut self, hz: f64, damping: f64) -> f64 {
        self.filtered(hz, damping)[1]
    }
}

pub(super) struct OnePole {
    coefficient: f64,
    low: f64,
}

impl OnePole {
    pub(super) fn new(hz: f64, rate: f64) -> Self {
        Self {
            coefficient: -(-TAU * hz.clamp(0.0, 0.49 * rate) / rate).exp_m1(),
            low: 0.0,
        }
    }

    pub(super) fn lowpass(&mut self, input: f64) -> f64 {
        self.low = finite(self.low + self.coefficient * (input - self.low));
        self.low
    }

    pub(super) fn highpass(&mut self, input: f64) -> f64 {
        input - self.lowpass(input)
    }

    pub(super) fn reset(&mut self) {
        self.low = 0.0;
    }
}

pub(super) struct Compressor {
    amount: f64,
    attack: f64,
    release: f64,
    envelope: f64,
}

impl Compressor {
    pub(super) fn new(amount: f64, rate: f64) -> Self {
        Self {
            amount,
            attack: (-1.0 / (0.003 * rate)).exp(),
            release: (-1.0 / (0.12 * rate)).exp(),
            envelope: 0.0,
        }
    }

    pub(super) fn tick(&mut self, input: f64) -> f64 {
        if self.amount == 0.0 {
            return input;
        }
        let peak = input.abs();
        let coefficient = if peak > self.envelope {
            self.attack
        } else {
            self.release
        };
        self.envelope = finite(peak + coefficient * (self.envelope - peak));
        const THRESHOLD: f64 = 0.32;
        // Bring in the makeup gain across a narrow knee. Switching it
        // in one frame makes a loud click on a decaying sub kick.
        const KNEE: f64 = 0.005;
        if self.envelope <= THRESHOLD - 0.5 * KNEE {
            return input;
        }
        let above = self.envelope - THRESHOLD;
        let target = (THRESHOLD + above / (1.0 + 7.0 * self.amount)).min(self.envelope);
        let t = (0.5 + above / KNEE).min(1.0);
        // Interpolate power so a transient keeps its energy across the knee.
        let weight = t * t * (3.0 - 2.0 * t);
        let full = 1.0 + 0.55 * self.amount;
        let makeup = (1.0 + weight * (full * full - 1.0)).sqrt();
        input * (target / self.envelope) * makeup
    }
}

#[derive(Default)]
pub(super) struct Crusher {
    phase: f64,
    held: f64,
}

impl Crusher {
    pub(super) fn tick(&mut self, input: f64, bits: f64, rate: f64) -> f64 {
        let period = 1.0 + 23.0 * rate;
        self.phase += 1.0;
        if self.phase >= period {
            self.phase -= period;
            self.held = input;
        }
        if bits == 0.0 {
            return self.held;
        }
        // Half steps round toward positive infinity, including negative inputs.
        let scale = (16.0 - 14.0 * bits).exp2();
        (self.held * scale + 0.5).floor() / scale
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(actual: f64, expected: f64) {
        assert!((actual - expected).abs() < 1e-12, "{actual} != {expected}");
    }

    #[test]
    fn glide_reaches_and_holds_both_signed_targets_in_eight_ms() {
        for (rate, frames) in [(44_100.0, 353), (48_000.0, 384)] {
            for (from, target) in [(2.1, -0.5), (-1.0, 0.125)] {
                let mut ramp = LinearGlide::new(from, target, rate);
                for n in 1..frames {
                    let value = ramp.advance();
                    let expected = from + (target - from) * n as f32 / frames as f32;
                    assert!((value - expected).abs() < 5e-7);
                    assert_ne!(value, target);
                }
                assert_eq!(ramp.advance(), target);
                assert_eq!(ramp.advance(), target);
            }
        }
    }

    #[test]
    fn pitch_pan_and_drive_follow_the_control_curves() {
        assert_eq!([-24, 0, 24].map(pitch), [0.25, 1.0, 4.0]);
        for (position, left) in [(-1.0, 1.0), (0.0, 0.5), (1.0, 0.0)] {
            let [l, r] = pan(position);
            near(l * l, left);
            near(r * r, 1.0 - left);
        }
        near(distort(0.25, 0.5), 0.5876731126558705);
        assert_eq!(distort(f64::NAN, 0.0), 0.0);
    }

    #[test]
    fn filters_match_the_impulse_and_recover_after_nonfinite_input() {
        let mut filter = StateVariableFilter::default();
        filter.tick(1.0, 18_000.0, 1.4, 48_000.0);
        let [band, high] = filter.tick(0.0, 18_000.0, 1.4, 48_000.0);
        near(filter.low, 0.345744);
        near(band, -0.099339072);
        near(high, -1.168944);
        for input in [f64::INFINITY, 0.0] {
            assert_eq!(filter.tick(input, 1_000.0, 1.0, 48_000.0), [0.0; 2]);
        }
        let mut pole = OnePole::new(1_200.0, 48_000.0);
        near(pole.lowpass(1.0), 0.1453640008467666);
        near(pole.lowpass(f64::NAN), 0.0);
    }

    #[test]
    fn compressor_makeup_is_continuous_across_the_threshold() {
        for rate in [44_100.0, 48_000.0] {
            let mut compressor = Compressor::new(1.0, rate);
            compressor.envelope = 0.31999;
            let before = compressor.tick(0.31999);
            let after = compressor.tick(0.322);
            assert!(compressor.envelope > 0.32);
            assert!((after - before).abs() < 0.004);
        }
    }

    #[test]
    fn compressor_uses_the_peak_envelope_and_makeup_gain() {
        let mut compressor = Compressor::new(1.0, 48_000.0);
        let mut last = 0.0;
        for _ in 0..480 {
            last = compressor.tick(1.0);
        }
        near(last, 0.643805268660076);
    }

    #[test]
    fn crusher_holds_samples_at_fractional_periods_and_rounds_negative_ties_up() {
        let mut crusher = Crusher::default();
        let hits = [0.2, 0.32, -0.6, -0.34, 0.7, 0.5];
        let rendered = hits.map(|x| crusher.tick(x, 1.0, 1.0 / 23.0));
        assert_eq!(rendered, [0.0, 0.25, 0.25, -0.25, -0.25, 0.5]);
        near(crusher.tick(-0.375, 1.0, 0.0), -0.25);
        let held = [1.0, 2.0, 3.0, 4.0].map(|x| crusher.tick(x, 0.0, 0.5 / 23.0));
        assert_eq!(held, [-0.375, 2.0, 3.0, 3.0]);
    }
}
