//! Record actual starts in song time across filter changes. Landscapes and
//! passages start at different times within the same planned trip.
use super::*;
use mixjam_techno::application::options::DEFAULT_REPEAT_COOLDOWN_SECONDS;

pub(super) struct SceneHistory {
    starts: Vec<(usize, f32)>,
    previous: Option<usize>,
    last_bar: f32,
    repeat_seconds: f64,
    pub(super) landscapes: u128,
    pub(super) passages: u128,
}

impl Default for SceneHistory {
    fn default() -> Self {
        Self {
            starts: Vec::new(),
            previous: None,
            last_bar: 0.0,
            repeat_seconds: f64::from(DEFAULT_REPEAT_COOLDOWN_SECONDS),
            landscapes: 0,
            passages: 0,
        }
    }
}

impl SceneHistory {
    pub(super) fn set_repeat_seconds(&mut self, seconds: f64) {
        self.repeat_seconds = if seconds.is_finite() {
            seconds.max(0.0)
        } else {
            0.0
        };
    }

    pub(super) fn clear(&mut self) {
        let repeat_seconds = self.repeat_seconds;
        *self = Self {
            repeat_seconds,
            ..Self::default()
        };
    }

    pub(super) fn seek(&mut self, bar: f32) {
        if bar + 0.001 < self.last_bar {
            self.clear();
        }
        self.last_bar = bar;
    }

    pub(super) fn observe(&mut self, current: usize, bar: f32) {
        if self.previous.replace(current) != Some(current)
            && (kind_of(current) == PresetKind::Landscape || voyage::PASSAGES.contains(&current))
        {
            self.starts.retain(|&(id, _)| id != current);
            self.starts.push((current, bar));
        }
    }

    pub(super) fn passage_mask(&self, bar: f32, bpm: f64) -> u128 {
        self.mask_at(bar, bpm) & voyage::PASSAGE_MASK
    }

    pub(super) fn mask_at(&self, bar: f32, bpm: f64) -> u128 {
        if self.repeat_seconds <= 0.0 {
            return 0;
        }
        let mut mask = 0;
        for &(id, start) in &self.starts {
            if f64::from(bar - start) * 240.0 < self.repeat_seconds * bpm {
                mask |= 1_u128 << id;
            }
        }
        mask
    }
}

impl PartySequencer {
    pub(in super::super) fn set_repeat_cooldown_seconds(&mut self, seconds: u32) {
        self.history.set_repeat_seconds(f64::from(seconds));
    }

    // All treatments of a landscape share its cooldown and its exclusion.
    pub(super) fn observed_id(&self) -> usize {
        if self.active_slot() >= PRESET_COUNT {
            voyage::host(self.current)
        } else {
            self.current
        }
    }

    pub(super) fn observe_scene(&mut self, bar: f32) {
        self.history.observe(self.observed_id(), bar);
    }

    /// Rank passages for the first frame of the entry dissolve. With a
    /// restricted pool, leave the destination on its original downbeat
    /// and morph to it directly when every tunnel is still cooling down.
    pub(super) fn plan_passage_filter(
        &mut self,
        frame: &AutoAdvanceFrame<'_>,
        mut plan: HoldPlan,
    ) -> HoldPlan {
        let Some(swap) = plan.swap else { return plan };
        if !frame.auto.semantic || plan.direct_landscape || !self.is_tour_scene() {
            return plan;
        }
        let start = swap - plan.dissolve * 0.5;
        self.history.passages = self.history.passage_mask(start, frame.beat.bpm);
        if !all_landscapes_excluded(self.excluded_mask)
            && self.passage_exclusions() & voyage::PASSAGE_MASK == voyage::PASSAGE_MASK
        {
            let arrival = self.arrival_bar(frame, swap, true);
            plan.hold_bars += arrival - swap;
            plan.swap = Some(arrival);
            plan.direct_landscape = true;
        }
        plan
    }

    pub(super) fn repeat_blocked(&self, frame: &AutoAdvanceFrame<'_>, next: usize) -> bool {
        (frame.auto.semantic || kind_of(next) == PresetKind::Landscape)
            && is_excluded(
                self.history.mask_at(frame.at.bar, frame.beat.bpm),
                if self.integrated {
                    voyage::host(next)
                } else {
                    next
                },
            )
    }

    /// When no change is possible, retry at the next cadence. Evaluating
    /// the same past bar forever would never let a passage become eligible.
    pub(super) fn retry_held_scene(&mut self, frame: &AutoAdvanceFrame<'_>, plan: HoldPlan) {
        if let Some(swap) = plan.swap
            && frame.at.bar >= swap
            && !frame.auto.follows_sections(frame.beat)
        {
            self.held_bars = frame.at.bar - swap;
            self.direction.cue = Default::default();
        }
    }

    /// Test the first frame of the incoming dissolve, including any intervening
    /// tunnel. Do not depart if a narrow filter would force an early repeat.
    pub(super) fn plan_landscape_filter(&mut self, frame: &AutoAdvanceFrame<'_>, plan: HoldPlan) {
        let Some(swap) = plan.swap else { return };
        let via_gate = self.is_tour_scene() && !plan.direct_landscape;
        let arrival = self.arrival_bar(frame, swap, via_gate);
        let start = arrival - plan.dissolve * 0.5;
        let history = &mut self.history;
        history.landscapes =
            history.mask_at(start.max(frame.at.bar), frame.beat.bpm) & LANDSCAPE_MASK;
        if all_landscapes_excluded(self.excluded_mask | history.landscapes) {
            self.semantic_plan = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passage_starts_use_individual_ids_and_elapsed_song_time() {
        let mut history = SceneHistory::default();
        for id in voyage::PASSAGES {
            history.observe(id, 4.0);
            history.observe(id, 7.0);
        }
        // 96 bars at 128 BPM. A standalone scene has no passage cooldown.
        history.observe(94, 8.0);
        assert_eq!(history.mask_at(99.999, 128.0), voyage::PASSAGE_MASK);
        assert_eq!(history.mask_at(100.0, 128.0), 0);
        history.observe(102, 100.0);
        assert_eq!(history.passage_mask(101.0, 128.0), 1_u128 << 102);
    }

    #[test]
    fn cooldown_tracks_starts_across_pauses_and_expires_at_exactly_three_minutes() {
        let mut history = SceneHistory::default();
        history.observe(91, 3.75);
        history.observe(91, 11.0);
        history.observe(10, 11.75);
        assert!(is_excluded(history.mask_at(99.7495, 128.0), 91));
        assert!(!is_excluded(history.mask_at(99.75, 128.0), 91));
        history.observe(91, 99.75);
        assert!(is_excluded(history.mask_at(100.0, 128.0), 91));
        history.seek(100.0);
        history.seek(0.0);
        assert_eq!(history.mask_at(0.0, 128.0), 0);
    }

    #[test]
    fn custom_cooldown_updates_mask_and_survives_backward_seek() {
        let mut history = SceneHistory::default();
        history.set_repeat_seconds(600.0);
        // At 120 BPM, 1 bar = 2 s, so 600 s = 300 bars.
        history.observe(91, 10.0);
        assert!(is_excluded(history.mask_at(309.99, 120.0), 91));
        assert!(!is_excluded(history.mask_at(310.0, 120.0), 91));

        // Backward seek clears recorded starts without resetting the duration.
        history.seek(50.0);
        history.seek(0.0);
        assert_eq!(history.mask_at(0.0, 120.0), 0);
        history.observe(91, 0.0);
        assert!(is_excluded(history.mask_at(299.0, 120.0), 91));

        // Turning the cooldown off clears exclusions immediately.
        history.set_repeat_seconds(0.0);
        assert_eq!(history.mask_at(10.0, 120.0), 0);
    }
}
