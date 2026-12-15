//! Landscape starts in playback time. Keep this independent of director
//! scoring so fixed tours, filter changes and MP4 exports share the rule.
use super::*;

const REPEAT_SECONDS: f64 = 180.0;

#[derive(Default)]
pub(super) struct LandscapeHistory {
    starts: Vec<(usize, f32)>,
    previous: Option<usize>,
    last_bar: f32,
    pub(super) blocked: u128,
}

impl LandscapeHistory {
    pub(super) fn seek(&mut self, bar: f32) {
        if bar + 0.001 < self.last_bar {
            *self = Self::default();
        }
        self.last_bar = bar;
    }

    pub(super) fn observe(&mut self, current: usize, bar: f32) {
        if self.previous.replace(current) != Some(current)
            && kind_of(current) == PresetKind::Landscape
        {
            self.starts.retain(|&(id, _)| id != current);
            self.starts.push((current, bar));
        }
    }

    pub(super) fn mask_at(&self, bar: f32, bpm: f64) -> u128 {
        let mut mask = 0;
        for &(id, start) in &self.starts {
            if f64::from(bar - start) * 240.0 < REPEAT_SECONDS * bpm {
                mask |= 1_u128 << id;
            }
        }
        mask
    }
}

impl PartySequencer {
    /// Test the first frame of the incoming dissolve, including any intervening
    /// tunnel. Do not depart if a narrow filter would force an early repeat.
    pub(super) fn plan_landscape_filter(&mut self, frame: &AutoAdvanceFrame<'_>, plan: HoldPlan) {
        let Some(swap) = plan.swap else { return };
        let via_gate = kind_of(self.current) == PresetKind::Landscape && !plan.direct_landscape;
        let arrival = self.arrival_bar(frame, swap, via_gate);
        let start = arrival - plan.dissolve * 0.5;
        let history = &mut self.landscape_history;
        history.blocked = history.mask_at(start.max(frame.at.bar), frame.beat.bpm);
        if all_landscapes_excluded(self.excluded_mask | history.blocked) {
            self.semantic_plan = None;
            if frame.at.bar >= swap && !frame.auto.follows_sections(frame.beat) {
                self.held_bars = frame.at.bar - swap;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cooldown_tracks_starts_across_pauses_and_expires_at_exactly_three_minutes() {
        let mut history = LandscapeHistory::default();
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
}
