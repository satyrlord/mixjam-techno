//! Tin Soldier and Soft Thunder. Oscillator and noise transients share the
//! hit clock. The common amplitude envelope follows these body equations.

use super::primitives::{Generator, unit};
use super::{DrumKitKind, DrumVoiceState, VoiceId};

pub(super) struct Analog {
    id: VoiceId,
    hz: f64,
    decay: f64,
    tin: bool,
    impact: f64,
}

impl Analog {
    pub(super) fn new(
        kit: DrumKitKind,
        id: VoiceId,
        hz: f64,
        decay: f64,
        settings: &DrumVoiceState,
    ) -> Self {
        let tin = kit == DrumKitKind::TinSoldier;
        let impact = unit(if tin { settings.snap } else { settings.punch });
        Self {
            id,
            hz,
            decay,
            tin,
            impact,
        }
    }

    pub(super) fn tick(&self, source: &mut Generator, t: f64) -> f64 {
        let p = self.impact;
        match self.id {
            VoiceId::Kick => self.kick(source, t),
            VoiceId::SubKick => {
                let bend = (-t / (0.05 + (1.0 - p) * 0.06)).exp() * 1.6;
                source.sine(self.hz * (1.0 + bend)) * (0.95 + p * 0.05)
            }
            VoiceId::Snare => self.snare(source, t),
            VoiceId::Rim => self.rim(source, t),
            VoiceId::Clap => source.band(self.hz, 0.9) * self.clap_burst(t) * 1.15,
            VoiceId::LowTom | VoiceId::HighTom => {
                let bend = (-t / (0.03 + (1.0 - p) * 0.05)).exp() * 0.85;
                let body = source.sine(self.hz * (1.0 + bend)) * (-t / (self.decay * 0.9)).exp();
                body * 0.95 + source.band(self.hz * 6.0, 1.3) * (-t / 0.006).exp() * p * 0.45
            }
            VoiceId::ClosedHat | VoiceId::OpenHat => self.hat(source),
            _ => unreachable!("Analog kits contain only analog voices"),
        }
    }

    fn hat(&self, source: &mut Generator) -> f64 {
        let (damping, gain) = if self.tin { (1.4, 0.5) } else { (1.35, 0.52) };
        source.high(self.hz, damping - self.impact * 0.7) * (gain + self.impact * 0.4)
    }

    fn kick(&self, source: &mut Generator, t: f64) -> f64 {
        let p = self.impact;
        let (sweep, depth, gain, click, level) = if self.tin {
            (0.018 + (1.0 - p) * 0.03, 5.5, 0.92, 0.0016, 0.55)
        } else {
            (0.022 + (1.0 - p) * 0.04, 4.0 + p * 4.0, 0.94, 0.0018, 0.6)
        };
        let body = source.sine(self.hz * (1.0 + (-t / sweep).exp() * depth));
        body * gain + source.noise() * (-t / click).exp() * p * level
    }

    fn snare(&self, source: &mut Generator, t: f64) -> f64 {
        let p = self.impact;
        let fundamental = source.sine(self.hz);
        if self.tin {
            let drum = (fundamental * 0.6 + source.partial(1.78) * 0.4) * (-t / 0.045).exp();
            drum * (1.0 - p * 0.35) + source.band(1900.0 + p * 2600.0, 1.1) * (0.55 + p * 0.5)
        } else {
            let drum = (fundamental * 0.58 + source.partial(1.72) * 0.42) * (-t / 0.05).exp();
            drum * (1.0 - p * 0.32) + source.band(1750.0 + p * 2900.0, 1.05) * (0.58 + p * 0.52)
        }
    }

    fn rim(&self, source: &mut Generator, t: f64) -> f64 {
        let (damping, gain, ratio, decay, level) = if self.tin {
            (0.35, 0.85, 1.42, 0.008, 0.5)
        } else {
            (0.32, 0.82, 1.38, 0.0075, 0.55)
        };
        let noise = source.band(self.hz, damping + (1.0 - self.impact) * 0.5);
        noise * gain + source.sine(self.hz * ratio) * (-t / decay).exp() * level
    }

    fn clap_burst(&self, t: f64) -> f64 {
        let spacing = 0.0092 + (1.0 - self.impact) * 0.006;
        let index = (t / spacing).floor();
        if index < 3.0 {
            (-(t - index * spacing) / 0.0028).exp()
        } else {
            (-(t - 3.0 * spacing) / (self.decay * 0.55)).exp()
        }
    }
}
