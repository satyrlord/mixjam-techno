//! Persistent drum settings. A voice cycle changes which steps play, while
//! the lane retains all four bars for editing, kit changes, and undo.
use super::kits::{DrumKitKind, Profile};
use crate::synth::{
    FILTER_MOD_RANGE, LENGTH_RANGE, STEPS, Step, Trig, VELOCITY_RANGE, is_certain,
    is_full_velocity, is_zero_f32, is_zero_i8, is_zero_u8,
};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DrumStep {
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub trigger: bool,
    #[serde(skip_serializing_if = "is_full_velocity")]
    pub velocity: u8,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub accent: bool,
    #[serde(skip_serializing_if = "is_certain")]
    pub probability: u8,
    #[serde(skip_serializing_if = "is_zero_i8")]
    pub micro_timing: i8,
    #[serde(skip_serializing_if = "is_zero_u8")]
    pub flam: u8,
    #[serde(skip_serializing_if = "is_zero_u8")]
    pub roll: u8,
}

impl Default for DrumStep {
    fn default() -> Self {
        Step::default().into()
    }
}

impl From<Step> for DrumStep {
    fn from(step: Step) -> Self {
        Self {
            trigger: matches!(step.trig, Trig::Note(_)),
            velocity: step.velocity,
            accent: step.accent,
            probability: step.probability,
            micro_timing: step.micro_timing,
            flam: step.flam,
            roll: step.roll,
        }
    }
}

impl From<DrumStep> for Step {
    fn from(hit: DrumStep) -> Self {
        Self {
            trig: if hit.trigger {
                Trig::Note(0)
            } else {
                Trig::Rest
            },
            velocity: hit.velocity,
            accent: hit.accent,
            probability: hit.probability,
            micro_timing: hit.micro_timing,
            flam: hit.flam,
            roll: hit.roll,
            ..Self::default()
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DrumBus {
    pub level: f32,
    #[serde(default, skip_serializing_if = "is_zero_f32")]
    pub drive: f32,
    #[serde(default, skip_serializing_if = "is_zero_f32")]
    pub tone: f32,
    #[serde(default, skip_serializing_if = "is_zero_f32")]
    pub compression: f32,
    #[serde(default, skip_serializing_if = "is_zero_f32")]
    pub filter: f32,
    #[serde(default, skip_serializing_if = "is_zero_f32")]
    pub bits: f32,
    #[serde(default, skip_serializing_if = "is_zero_f32")]
    pub rate: f32,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub lofi_enabled: bool,
}

impl DrumBus {
    fn new(kit: DrumKitKind) -> Self {
        match kit {
            DrumKitKind::TinSoldier => Self {
                level: 0.72,
                drive: 0.18,
                tone: 0.78,
                ..Self::default()
            },
            DrumKitKind::SoftThunder => Self {
                level: 0.7,
                tone: 0.74,
                compression: 0.34,
                ..Self::default()
            },
            DrumKitKind::TwinEngine => Self {
                level: 0.72,
                filter: 0.8,
                ..Self::default()
            },
            DrumKitKind::GrayGhost => Self {
                level: 0.72,
                compression: 0.3,
                bits: 0.28,
                rate: 0.22,
                lofi_enabled: true,
                ..Self::default()
            },
            DrumKitKind::DustyMosaic => Self {
                level: 0.7,
                filter: 0.82,
                bits: 0.32,
                rate: 0.26,
                lofi_enabled: true,
                ..Self::default()
            },
        }
    }

    fn validate(&self) -> Result<(), String> {
        check_ratios(&[
            ("kit level", self.level),
            ("drive", self.drive),
            ("tone", self.tone),
            ("compression", self.compression),
            ("filter", self.filter),
            ("bits", self.bits),
            ("rate", self.rate),
        ])
    }
}

fn check_ratios(fields: &[(&str, f32)]) -> Result<(), String> {
    for (name, value) in fields {
        if !(0.0..=1.0).contains(value) {
            return Err(format!("Set {name} from 0 to 1."));
        }
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DrumVoiceState {
    #[serde(default, skip_serializing_if = "is_zero_i8")]
    pub tune: i8,
    pub decay: f32,
    #[serde(default, skip_serializing_if = "is_zero_f32")]
    pub snap: f32,
    #[serde(default, skip_serializing_if = "is_zero_f32")]
    pub punch: f32,
    #[serde(default, skip_serializing_if = "is_zero_f32")]
    pub blend: f32,
    #[serde(default, skip_serializing_if = "is_zero_f32")]
    pub start: f32,
    #[serde(default, skip_serializing_if = "is_zero_f32")]
    pub attack: f32,
    #[serde(default, skip_serializing_if = "is_zero_f32")]
    pub noise: f32,
    #[serde(default, skip_serializing_if = "is_zero_f32")]
    pub distortion: f32,
    pub level: f32,
    #[serde(default, skip_serializing_if = "is_zero_f32")]
    pub pan: f32,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub mute: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub solo: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sample: Option<PathBuf>,
    /// None follows the global pattern length.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cycle_length: Option<u8>,
    pub steps: Vec<DrumStep>,
}

impl DrumVoiceState {
    /// A fixed cycle can appear several times. Every repeat edits the
    /// original step. Rows that follow Length keep their hidden steps.
    pub fn step_index(&self, displayed: usize) -> usize {
        self.cycle_length
            .map_or(displayed, |n| displayed % usize::from(n.max(1)))
    }

    fn new(kit: DrumKitKind, profile: &Profile) -> Self {
        Self {
            tune: 0,
            decay: profile.decay as f32,
            snap: profile.snap,
            punch: profile.punch,
            blend: if kit == DrumKitKind::TwinEngine {
                0.5
            } else {
                0.0
            },
            start: 0.0,
            attack: 0.0,
            noise: profile.noise,
            distortion: 0.0,
            level: profile.level,
            pan: profile.pan,
            mute: false,
            solo: false,
            sample: None,
            cycle_length: None,
            steps: vec![DrumStep::default(); STEPS],
        }
    }

    fn validate(&self, kit: DrumKitKind) -> Result<(), String> {
        if !(-24..=24).contains(&self.tune) {
            return Err("Set Tune from -24 to +24 semitones.".into());
        }
        let max = kit.max_decay();
        if !(0.01..=max).contains(&self.decay) {
            return Err(format!("Set Decay from 0.01 to {max} seconds."));
        }
        if !(-1.0..=1.0).contains(&self.pan) {
            return Err("Set Pan from -1 to +1.".into());
        }
        if let Some(path) = &self.sample {
            if kit != DrumKitKind::TwinEngine {
                return Err("Select Twin Engine to use a voice sample.".into());
            }
            if path.as_os_str().is_empty() {
                return Err("Select a sample file or clear the voice sample.".into());
            }
        }
        check_ratios(&[
            ("snap", self.snap),
            ("punch", self.punch),
            ("blend", self.blend),
            ("start", self.start),
            ("attack", self.attack),
            ("noise", self.noise),
            ("distortion", self.distortion),
            ("voice level", self.level),
        ])?;
        self.validate_lane()
    }

    fn validate_lane(&self) -> Result<(), String> {
        if self
            .cycle_length
            .is_some_and(|len| !LENGTH_RANGE.contains(&len))
        {
            return Err(format!("Set the voice cycle from 1 to {STEPS} steps."));
        }
        if self.steps.len() != STEPS {
            return Err(format!("Each drum voice must have {STEPS} steps."));
        }
        for &hit in &self.steps {
            if !VELOCITY_RANGE.contains(&hit.velocity) {
                return Err("Set step velocity from 1 to 100.".into());
            }
            Step::from(hit).validate_expression()?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DrumState {
    pub kit: DrumKitKind,
    pub bus: DrumBus,
    pub voices: Vec<DrumVoiceState>,
    /// The cutoff lane follows the global pattern length, independent of voice cycles.
    #[serde(default = "flat_filter", skip_serializing_if = "is_flat_filter")]
    pub filter_mod: Vec<i8>,
}

fn flat_filter() -> Vec<i8> {
    vec![0; STEPS]
}

fn is_flat_filter(values: &[i8]) -> bool {
    values == [0; STEPS]
}

impl Default for DrumState {
    fn default() -> Self {
        Self::new(DrumKitKind::default())
    }
}

impl DrumState {
    pub fn new(kit: DrumKitKind) -> Self {
        Self {
            kit,
            bus: DrumBus::new(kit),
            voices: kit
                .profiles()
                .iter()
                .map(|p| DrumVoiceState::new(kit, p))
                .collect(),
            filter_mod: flat_filter(),
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        let count = self.kit.voice_count();
        if self.voices.len() != count {
            return Err(format!("{} must have {count} voices.", self.kit.name()));
        }
        if self.filter_mod.len() != STEPS {
            return Err(format!("The drum filter lane must have {STEPS} steps."));
        }
        if self
            .filter_mod
            .iter()
            .any(|value| !FILTER_MOD_RANGE.contains(value))
        {
            return Err("Set drum filter modulation from -100 to +100 percent.".into());
        }
        self.bus.validate()?;
        for (index, voice) in self.voices.iter().enumerate() {
            voice
                .validate(self.kit)
                .map_err(|error| format!("{}: {error}", self.kit.voice_name(index)))?;
        }
        Ok(())
    }

    /// Keep matching lanes, their cycles, and the global cutoff lane. The
    /// destination kit supplies its own sound settings. Count every trigger
    /// without a destination, including those outside the active cycles.
    pub fn switch_kit(&mut self, kit: DrumKitKind) -> usize {
        if kit == self.kit {
            return 0;
        }
        let old = std::mem::replace(self, Self::new(kit));
        self.filter_mod = old.filter_mod;
        let mut lost = 0;
        for (source, voice) in old.voices.into_iter().enumerate() {
            if let Some(index) = old.kit.map_voice(source, kit) {
                let target = &mut self.voices[index];
                target.steps = voice.steps;
                target.cycle_length = voice.cycle_length;
            } else {
                lost += voice.steps.iter().filter(|hit| hit.trigger).count();
            }
        }
        lost
    }
}

#[cfg(test)]
mod tests {
    use super::{DrumKitKind::*, DrumState, DrumStep, Step};
    use serde_json::{json, to_value};

    #[test]
    fn kit_defaults_keep_exact_hat_decays_and_voice_controls() {
        let tin = DrumState::default();
        assert_eq!(tin.kit, TinSoldier);
        assert_eq!(tin.voices[4].decay, 0.055);
        assert_eq!(tin.voices[4].snap, 0.6);
        let soft = DrumState::new(SoftThunder);
        assert_eq!(soft.voices[1].level, 0.7);
        assert_eq!(soft.voices[1].punch, 0.2);
        let twin = DrumState::new(TwinEngine);
        assert!(twin.voices.iter().all(|voice| voice.blend == 0.5));
        let gray = DrumState::new(GrayGhost);
        assert_eq!(gray.voices[4].decay, 0.045);
        assert!(gray.bus.lofi_enabled);
        let dusty = DrumState::new(DustyMosaic);
        assert_eq!(dusty.voices[1].noise, 0.2);
        assert_eq!(dusty.voices[6].noise, 0.35);
        assert!(dusty.bus.lofi_enabled);
    }

    #[test]
    fn sparse_steps_keep_expression_and_exclude_pitch_and_ties() {
        assert_eq!(to_value(DrumStep::default()).unwrap(), json!({}));
        assert_eq!(DrumStep::from(Step::tie()), DrumStep::default());
        let hit = DrumStep::from(Step::note(12));
        assert_eq!(to_value(hit).unwrap(), json!({"trigger":true}));
        assert_eq!(Step::from(hit), Step::note(0));
        let hit = DrumStep {
            velocity: 62,
            accent: true,
            probability: 0,
            micro_timing: -21,
            flam: 2,
            roll: 4,
            ..hit
        };
        assert_eq!(DrumStep::from(Step::from(hit)), hit);
        assert_eq!(to_value(hit).unwrap()["probability"], 0);
    }
}
