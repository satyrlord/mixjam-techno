//! Drum cell operations and the one-click groove generator.
use super::{DrumState, DrumStep, DrumVoiceState, VoiceId};
use crate::synth::random::Stream;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrumEdit {
    Toggle,
    Paint(bool),
    Accent,
}

impl DrumEdit {
    pub fn apply(self, voice: &mut DrumVoiceState, displayed: usize) {
        let index = voice.step_index(displayed);
        let Some(hit) = voice.steps.get_mut(index) else {
            return;
        };
        let on = match self {
            Self::Toggle => !hit.trigger,
            Self::Paint(value) => value,
            Self::Accent => {
                hit.accent = !hit.accent;
                true
            }
        };
        if on {
            hit.trigger = true;
        } else {
            *hit = DrumStep::default();
        }
    }
}

fn density(id: VoiceId, i: usize) -> f64 {
    use VoiceId::*;
    match id {
        Kick if i.is_multiple_of(4) => 1.0,
        Kick | SubKick => 0.045,
        Snare | Clap if i % 8 == 4 => 0.91,
        _ => top_density(id, i),
    }
}

fn top_density(id: VoiceId, i: usize) -> f64 {
    use VoiceId::*;
    match id {
        Hat | ClosedHat if i.is_multiple_of(2) => 0.80,
        OpenHat if i % 4 == 2 => 0.65,
        Crash | Ride => 0.06,
        Shaker => 0.57,
        _ => 0.15,
    }
}

fn hit_velocity(unit: f64) -> u8 {
    64 + (unit * 37.0) as u8
}

impl DrumState {
    /// Write a kick-led groove into the current cycles without changing the mix.
    pub fn randomise(&mut self, length: u8, seed: u64) -> u64 {
        let mut random = Stream(seed);
        for (profile, voice) in self.kit.profiles().iter().zip(&mut self.voices) {
            let count = usize::from(voice.cycle_length.unwrap_or(length));
            for (i, step) in voice.steps.iter_mut().take(count).enumerate() {
                let chance = density(profile.id, i);
                *step = if random.unit() < chance {
                    DrumStep {
                        trigger: true,
                        velocity: hit_velocity(random.unit()),
                        accent: i.is_multiple_of(4) && random.unit() < 0.45,
                        ..DrumStep::default()
                    }
                } else {
                    DrumStep::default()
                };
            }
        }
        random.unit().to_bits()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn random_drum_velocity_stays_within_the_valid_upper_bound() {
        let max_unit = ((1u64 << 53) - 1) as f64 / (1u64 << 53) as f64;
        assert_eq!(hit_velocity(0.0), 64);
        assert_eq!(hit_velocity(max_unit), 100);
    }
}
