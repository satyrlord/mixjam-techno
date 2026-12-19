//! Value lanes share one editing path for notes and kit voices. Filter
//! automation stays on the grid, even under a rest or a repeated drum hit.
use super::{STEPS, Step, StepSynthState, is_note};
use crate::synth::{
    FILTER_MOD_RANGE, FLAM_RANGE, MICRO_TIMING_RANGE, PROBABILITY_RANGE, ROLL_RANGE, VELOCITY_RANGE,
};
use std::ops::RangeInclusive;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lane {
    Accent,
    Slide,
    #[default]
    Velocity,
    Probability,
    MicroTiming,
    Flam,
    Roll,
    FilterMod,
}

impl Lane {
    pub const NUMERIC: [Self; 6] = [
        Self::Velocity,
        Self::Probability,
        Self::MicroTiming,
        Self::Flam,
        Self::Roll,
        Self::FilterMod,
    ];

    pub const ALL: [Self; 8] = [
        Self::Accent,
        Self::Slide,
        Self::Velocity,
        Self::Probability,
        Self::MicroTiming,
        Self::Flam,
        Self::Roll,
        Self::FilterMod,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Accent => "Accent",
            Self::Slide => "Slide",
            Self::Velocity => "Velocity",
            Self::Probability => "Probability",
            Self::MicroTiming => "Micro-timing",
            Self::Flam => "Flam",
            Self::Roll => "Roll",
            Self::FilterMod => "Filter mod",
        }
    }

    pub fn is_flag(self) -> bool {
        matches!(self, Self::Accent | Self::Slide)
    }

    /// Roll is the number of extra hits, so a value of 1 plays two hits.
    pub fn value(self, step: &Step) -> i32 {
        match self {
            Self::Accent => i32::from(step.accent),
            Self::Slide => i32::from(step.slide),
            Self::Velocity => i32::from(step.velocity),
            Self::Probability => i32::from(step.probability),
            Self::MicroTiming => i32::from(step.micro_timing),
            Self::Flam => i32::from(step.flam),
            Self::Roll => i32::from(step.roll),
            Self::FilterMod => i32::from(step.filter_mod),
        }
    }

    pub fn range(self) -> RangeInclusive<i32> {
        fn limits<T: Into<i32>>(bounds: RangeInclusive<T>) -> RangeInclusive<i32> {
            let (low, high) = bounds.into_inner();
            low.into()..=high.into()
        }
        match self {
            Self::Accent | Self::Slide => 0..=1,
            Self::Velocity => limits(VELOCITY_RANGE),
            Self::Probability => limits(PROBABILITY_RANGE),
            Self::MicroTiming => limits(MICRO_TIMING_RANGE),
            Self::Flam => limits(FLAM_RANGE),
            Self::Roll => limits(ROLL_RANGE),
            Self::FilterMod => limits(FILTER_MOD_RANGE),
        }
    }

    fn write(self, step: &mut Step, value: i32) {
        match self {
            Self::Accent => step.accent = value != 0,
            Self::Slide => step.slide = value != 0,
            Self::Velocity => step.velocity = value as u8,
            Self::Probability => step.probability = value as u8,
            Self::MicroTiming => step.micro_timing = value as i8,
            Self::Flam => step.flam = value as u8,
            Self::Roll => step.roll = value as u8,
            Self::FilterMod => step.filter_mod = value as i8,
        }
    }

    fn adjusted(self, before: i32, from: Option<i32>, to: i32) -> i32 {
        let delta = if self.is_flag() {
            0
        } else {
            i64::from(before) - i64::from(from.unwrap_or(before))
        };
        let (low, high) = self.range().into_inner();
        (i64::from(to) + delta).clamp(i64::from(low), i64::from(high)) as i32
    }
}

#[derive(Clone, Copy)]
pub struct LaneTarget {
    pub lane: Lane,
    pub voice: usize,
    pub selection: Option<(usize, usize)>,
}

impl LaneTarget {
    fn index(self, state: &StepSynthState, step: usize) -> usize {
        if self.lane == Lane::FilterMod {
            return step;
        }
        state
            .active_drums()
            .and_then(|d| d.voices.get(self.voice))
            .map_or(step, |v| v.step_index(step))
    }

    pub fn length(self, state: &StepSynthState) -> usize {
        if self.lane == Lane::FilterMod {
            return usize::from(state.length);
        }
        usize::from(
            state
                .active_drums()
                .and_then(|d| d.voices.get(self.voice))
                .and_then(|v| v.cycle_length)
                .unwrap_or(state.length),
        )
    }

    pub fn step(self, state: &StepSynthState, step: usize) -> Step {
        let Some(drums) = state.active_drums() else {
            return state.steps.get(step).copied().unwrap_or_default();
        };
        let mut drum = drums
            .voices
            .get(self.voice)
            .and_then(|voice| voice.steps.get(voice.step_index(step)))
            .copied()
            .map(Step::from)
            .unwrap_or_default();
        drum.filter_mod = drums.filter_mod.get(step).copied().unwrap_or_default();
        drum
    }

    pub fn enabled(self, state: &StepSynthState, step: usize) -> bool {
        if step >= STEPS {
            return false;
        }
        match (self.lane, state.active_drums()) {
            (Lane::FilterMod, Some(kit)) => step < kit.filter_mod.len(),
            (Lane::FilterMod, None) => step < state.steps.len(),
            (Lane::Slide, Some(_)) => false,
            _ => is_note(&self.step(state, step)),
        }
    }

    pub fn value(self, state: &StepSynthState, step: usize) -> i32 {
        self.lane.value(&self.step(state, step))
    }

    /// Capture just the displayed levels at the start of a drag.
    pub fn levels(self, state: &StepSynthState) -> [i32; STEPS] {
        std::array::from_fn(|step| self.value(state, step))
    }

    /// Include stored steps outside the loop or hidden by a shorter cycle.
    pub fn has_data(self, state: &StepSynthState) -> bool {
        let default = self.lane.value(&Step::default());
        let Some(kit) = state.active_drums() else {
            return state.steps.iter().any(|s| self.lane.value(s) != default);
        };
        if self.lane == Lane::FilterMod {
            return kit.filter_mod.iter().any(|&v| v != 0);
        }
        kit.voices.get(self.voice).is_some_and(|voice| {
            voice
                .steps
                .iter()
                .any(|&hit| self.lane.value(&hit.into()) != default)
        })
    }

    pub fn mixed(self, state: &StepSynthState) -> bool {
        let Some((a, b)) = self.selection else {
            return false;
        };
        let mut values = (a..=b.min(STEPS - 1))
            .filter(|&s| self.enabled(state, s))
            .map(|s| self.value(state, s));
        values
            .next()
            .is_some_and(|first| values.any(|v| v != first))
    }

    /// A selection over multiple repeats changes each source step once.
    pub(in crate::synth) fn targets(self, state: &StepSynthState, step: usize) -> Vec<usize> {
        let (first, last) = self
            .selection
            .filter(|&(a, b)| (a..=b).contains(&step))
            .unwrap_or((step, step));
        let mut seen = [false; STEPS];
        (first..=last.min(STEPS - 1))
            .filter_map(|s| {
                let at = self.index(state, s);
                let take = self.enabled(state, s) && !seen[at];
                seen[at] = true;
                take.then_some(at)
            })
            .collect()
    }

    /// With a start value, preserve differences across the selection.
    /// Without it, paint the same absolute value on every target.
    pub fn set(self, state: &mut StepSynthState, at: usize, from: Option<i32>, to: i32) -> bool {
        self.paint(state, at, |_, value| self.lane.adjusted(value, from, to))
    }

    /// Compute the whole gesture from its initial levels. Moving back from
    /// a limit recovers the differences that clamping temporarily hid.
    pub fn set_from(
        self,
        state: &mut StepSynthState,
        baseline: &[i32; STEPS],
        step: usize,
        level: i32,
    ) -> bool {
        self.paint(state, step, |i, _| {
            self.lane.adjusted(baseline[i], Some(baseline[step]), level)
        })
    }

    fn paint(
        self,
        state: &mut StepSynthState,
        at: usize,
        adjust: impl Fn(usize, i32) -> i32,
    ) -> bool {
        if !self.enabled(state, at) {
            return false;
        }
        let mut changed = false;
        for index in self.targets(state, at) {
            let mut step = self.step(state, index);
            let before = self.lane.value(&step);
            let value = adjust(index, before);
            if value != before {
                self.lane.write(&mut step, value);
                self.store(state, index, step);
                changed = true;
            }
        }
        changed
    }

    fn store(self, state: &mut StepSynthState, index: usize, step: Step) {
        match state.active_drums_mut() {
            Some(kit) if self.lane == Lane::FilterMod => kit.filter_mod[index] = step.filter_mod,
            Some(kit) => kit.voices[self.voice].steps[index] = step.into(),
            None => state.steps[index] = step,
        }
    }
}
