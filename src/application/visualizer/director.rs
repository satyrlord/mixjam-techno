//! The Visualizer's trained audio encoder and decision weights.
//! See tools/visualizer/train_director.py for the tensor order and trainer.

use super::{SceneBrightnessTier, SceneEnergyTier};
use crate::analysis::SoundEvidence;

pub const TAGS: [&str; 18] = [
    "ancient",
    "calm",
    "cosmos",
    "desert",
    "drive",
    "epic",
    "fire",
    "ice",
    "industrial",
    "melancholy",
    "mist",
    "nature",
    "neon",
    "night",
    "ocean",
    "storm",
    "urban",
    "water",
];

const HIDDEN: usize = 48;
const BIAS: usize = 64 * HIDDEN;
const EVENTS: usize = BIAS + HIDDEN;
const EVENT_BIAS: usize = EVENTS + 4 * HIDDEN;
const ROLES: usize = EVENT_BIAS + 4;
const ROLE_BIAS: usize = ROLES + 5 * 64;
pub(super) const CALL_FEATURES: usize = 104;
const CALL_MEAN: usize = ROLE_BIAS + 5;
const CALL_SCALE: usize = CALL_MEAN + CALL_FEATURES;
const CALL_WEIGHT: usize = CALL_SCALE + CALL_FEATURES;
const CALL_BIAS: usize = CALL_WEIGHT + CALL_FEATURES;
pub(super) const AMBIENCE_FEATURES: usize = 12;
const AMBIENCE_CENTER: usize = CALL_BIAS + 1;
const AMBIENCE_SCALE: usize = AMBIENCE_CENTER + AMBIENCE_FEATURES;
const LANDSCAPE: usize = AMBIENCE_SCALE + AMBIENCE_FEATURES;
const SCENE_INPUTS: usize = 37;
const TRAVEL: usize = LANDSCAPE + 23 * SCENE_INPUTS;
const COUNT: usize = TRAVEL + 21 * 25;
// Check the model size at build time. No path lookup or runtime model setup.
static WEIGHTS: [f32; COUNT] = {
    let bytes = include_bytes!("../../../assets/visualizer/director.bin");
    assert!(bytes.len() == 4 * COUNT);
    let mut result = [0.0; COUNT];
    let mut i = 0;
    while i < COUNT {
        let j = 4 * i;
        result[i] = f32::from_le_bytes([bytes[j], bytes[j + 1], bytes[j + 2], bytes[j + 3]]);
        assert!(result[i].is_finite());
        i += 1;
    }
    i = CALL_SCALE;
    while i < CALL_WEIGHT {
        assert!(result[i] > 0.0);
        i += 1;
    }
    i = AMBIENCE_SCALE;
    while i < LANDSCAPE {
        assert!(result[i] > 0.0);
        i += 1;
    }
    result
};

fn project<const N: usize, const M: usize>(offset: usize, x: &[f32; N]) -> [f32; M] {
    std::array::from_fn(|i| {
        let first = offset + i * N;
        WEIGHTS[first..first + N]
            .iter()
            .zip(x)
            .map(|(w, v)| w * v)
            .sum()
    })
}

pub(super) fn sound(x: &[f32; 64]) -> SoundEvidence {
    let mut hidden: [f32; HIDDEN] = project(0, x);
    for (value, bias) in hidden.iter_mut().zip(&WEIGHTS[BIAS..]) {
        *value = (*value + bias).tanh();
    }
    let classes = probabilities::<4>(project(EVENTS, &hidden), EVENT_BIAS);
    SoundEvidence {
        events: [classes[0], classes[1], classes[2]],
        music: probabilities(project(ROLES, x), ROLE_BIAS),
    }
}

// A mixed recording can contain a call even when music dominates the spectrum.
// Discount outlying features and require a clear margin over instrument controls.
pub(super) fn include_calls(sound: &mut SoundEvidence, features: &[f32; CALL_FEATURES]) {
    let mut score = WEIGHTS[CALL_BIAS];
    for (i, value) in features.iter().enumerate() {
        let z = (value - WEIGHTS[CALL_MEAN + i]) / WEIGHTS[CALL_SCALE + i];
        score += z.clamp(-4.0, 4.0) * WEIGHTS[CALL_WEIGHT + i] - 0.1 * (z.abs() - 4.0).max(0.0);
    }
    let support = 1.0 / (1.0 + (4.0 * (2.4 - score)).exp());
    // A very confident instrument should not become a call on motion alone.
    let limit = 3.0 * sound.events.iter().sum::<f32>();
    if support > sound.events[0] {
        strengthen_nature(sound, support.min(limit));
    }
}

pub(super) fn strengthen_nature(sound: &mut SoundEvidence, support: f32) {
    let [nature, water, urban] = sound.events;
    if support > nature {
        // Preserve the relative shares of water, urban and the implicit music class.
        let remaining = (1.0 - support) / (1.0 - nature);
        sound.events = [support, water * remaining, urban * remaining];
    }
}

// Mean squared distance in units of the training median absolute deviation.
pub(super) fn ambience_distance(features: [f64; AMBIENCE_FEATURES]) -> f64 {
    let mut total = 0.0;
    for (i, value) in features.into_iter().enumerate() {
        let center = f64::from(WEIGHTS[AMBIENCE_CENTER + i]);
        let scale = f64::from(WEIGHTS[AMBIENCE_SCALE + i]);
        total += ((value - center) / scale).powi(2);
    }
    total / AMBIENCE_FEATURES as f64
}

fn probabilities<const N: usize>(mut logits: [f32; N], bias: usize) -> [f32; N] {
    for (value, bias) in logits.iter_mut().zip(&WEIGHTS[bias..]) {
        *value += bias;
    }
    let peak = logits.into_iter().fold(f32::NEG_INFINITY, f32::max);
    let exp = logits.map(|v| (v - peak).exp());
    let sum = exp.iter().sum::<f32>();
    std::array::from_fn(|i| exp[i] / sum)
}

fn grid<const N: usize>(energy: f32, other: f32, size: usize) -> [f32; N] {
    let weight = |value: f32, i: usize| {
        (1.0 - (value.clamp(0.0, 1.0) * (size - 1) as f32 - i as f32).abs()).max(0.0)
    };
    std::array::from_fn(|i| weight(energy, i / size) * weight(other, i % size))
}

pub struct Landscape([f32; 23]);

impl Landscape {
    pub fn predict(
        energy: f32,
        brightness: f32,
        tags: [f32; 18],
        sound: SoundEvidence,
        section: [f32; 2],
    ) -> Self {
        let mut x = [0.0; SCENE_INPUTS];
        x[..9].copy_from_slice(&grid::<9>(energy, brightness, 3));
        x[9..27].copy_from_slice(&tags);
        x[27..30].copy_from_slice(&sound.events);
        x[30..35].copy_from_slice(&sound.music);
        // A quiet build and a loud outro are weaker examples of the two extremes.
        x[35] = section[0] * (energy * 2.0).clamp(0.0, 1.0);
        x[36] = section[1] * ((1.0 - energy) * 2.0).clamp(0.0, 1.0);
        Self(project(LANDSCAPE, &x))
    }

    pub fn tag(&self, index: usize) -> f32 {
        self.0[index]
    }

    pub fn appearance(&self, energy: SceneEnergyTier, light: SceneBrightnessTier) -> f32 {
        let e = match energy {
            SceneEnergyTier::Calm => 18,
            SceneEnergyTier::Mid => 19,
            SceneEnergyTier::Peak => 20,
        };
        let b = match light {
            SceneBrightnessTier::Dark => 21,
            SceneBrightnessTier::Bright => 22,
        };
        self.0[e] + self.0[b]
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Direction {
    pub gate_scores: [f32; 17],
    pub speed: f32,
    pub hold_bars: u32,
}

impl Direction {
    pub fn predict(energy: f32, bpm: f64) -> Self {
        let tempo = ((bpm - 60.0) / 120.0) as f32;
        let y: [f32; 21] = project(TRAVEL, &grid::<25>(energy, tempo, 5));
        let hold = (17..20)
            .max_by(|&a, &b| y[a].total_cmp(&y[b]))
            .unwrap_or(17);
        Self {
            gate_scores: std::array::from_fn(|i| y[i]),
            speed: y[20].clamp(0.65, 1.35),
            hold_bars: [16, 32, 64][hold - 17],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_tempo_and_energy_control_travel() {
        let gate =
            |d: Direction| (0..17).max_by(|&a, &b| d.gate_scores[a].total_cmp(&d.gate_scores[b]));
        let calm = Direction::predict(0.1, 90.0);
        let strong = Direction::predict(0.75, 90.0);
        let fast = Direction::predict(0.75, 180.0);
        assert!(calm.speed < strong.speed && strong.speed < fast.speed);
        assert_eq!(
            [calm.hold_bars, strong.hold_bars, fast.hold_bars],
            [64, 32, 16]
        );
        assert_ne!(gate(calm), gate(strong));
        assert_ne!(gate(strong), gate(fast));
    }
}
