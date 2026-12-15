//! Align a directed trip to an upcoming sound without moving an active gate.
use super::*;
use mixjam_techno::application::TICKS_PER_BAR;

// An event just after the predicted arrival would play before another safe
// trip could finish. Allow this trip to extend by at most that interval.
const LOOKAHEAD_BARS: f32 = MIN_WORMHOLE_SECTION_BARS;

#[derive(Clone, Copy)]
struct PassageTimes {
    start: f32,
    enter: f32,
    land: f32,
}

impl PassageTimes {
    fn new(start: f32, land: f32) -> Self {
        let travel = ((land - start) / 3.0).round().clamp(2.0, 16.0);
        Self {
            start,
            enter: land - travel,
            land,
        }
    }

    fn hold(self, landscape: bool) -> HoldPlan {
        let short = self.land - self.start <= 12.0;
        let (from, to) = if landscape {
            (self.start, self.enter)
        } else {
            (self.enter, self.land)
        };
        HoldPlan {
            swap: Some(to),
            hold_bars: to - from,
            dissolve: if short { 0.5 } else { 1.0 },
            push_bars: if short { 1.5 } else { GATE_PUSH_BARS },
            direct_landscape: false,
        }
    }
}

#[derive(Default)]
pub(super) struct CuePlan {
    // Cache misses too. Only a new analysis snapshot or a changed model
    // prediction can introduce another cue while this landscape is active.
    checked: Option<CueInput>,
    times: Option<PassageTimes>,
    paused_at: Option<f32>,
}

struct CueInput {
    swap: f32,
    revision: usize,
    map: Option<Arc<SampleTrackMap>>,
}

impl CuePlan {
    // Keep an absolute cue through a pause only while the playhead stays
    // put. The pause and resume frames can straddle a normal audio block.
    pub(super) fn stopped_seek(&mut self, at: Moment, last_playing: Option<f32>) -> bool {
        if self.times.is_none() {
            return false;
        }
        let paused = self.paused_at.take();
        if !at.playing {
            self.paused_at = Some(at.bar);
        }
        if !at.playing
            && let Some(previous) = paused
        {
            return (at.bar - previous).abs() > 0.001;
        }
        paused
            .or(last_playing)
            .is_some_and(|previous| (at.bar - previous).abs() > 0.125)
    }

    pub(super) fn arrival(&self) -> Option<f32> {
        self.times.map(|times| times.land)
    }

    fn changed(&mut self, ctx: SemanticContext<'_>, swap: f32) -> bool {
        let revision = ctx.audio_revision();
        if self.checked.as_ref().is_some_and(|old| {
            old.swap == swap
                && old.revision == revision
                && same_sample_map(old.map.as_ref(), ctx.sample_map)
        }) {
            return false;
        }
        self.checked = Some(CueInput {
            swap,
            revision,
            map: ctx.sample_map.cloned(),
        });
        true
    }
}

impl PartySequencer {
    pub(super) fn anticipate_cue(
        &mut self,
        frame: &AutoAdvanceFrame<'_>,
        plan: HoldPlan,
    ) -> HoldPlan {
        if !frame.auto.semantic
            || frame.auto.cadence != PartyCadence::Semantic
            || all_landscapes_excluded(self.excluded_mask)
        {
            return plan;
        }
        let landscape = kind_of(self.current) == PresetKind::Landscape;
        if landscape && let (Some(ctx), Some(swap)) = (frame.semantic, plan.swap) {
            self.refresh_cue(frame, ctx, swap);
        }
        self.direction
            .cue
            .times
            .map_or(plan, |times| times.hold(landscape))
    }

    fn gate_committed(&self, now: f32, swap: f32) -> bool {
        // Retain a committed trip through ignition, the push and the tunnel.
        // Also check the ordinary swap before reverting a previous extension.
        self.swap_bar
            .is_some_and(|old| old < now + self.active_push_bars + 2.0)
            || swap < now + GATE_PUSH_BARS + 2.0
    }

    fn refresh_cue(&mut self, frame: &AutoAdvanceFrame<'_>, ctx: SemanticContext<'_>, swap: f32) {
        let now = frame.at.bar;
        if self.gate_committed(now, swap) || !self.direction.cue.changed(ctx, swap) {
            return;
        }
        let ticks = TICKS_PER_BAR as f32;
        let start = ((now - self.held_bars) * ticks).round().max(0.0) / ticks;
        // The shortest trip needs two bars in the tunnel, a 1.5-bar
        // camera push, one bar for ignition and one bar before ignition.
        let earliest = (start + MIN_WORMHOLE_SECTION_BARS).max(now + 5.5).ceil();
        let latest = swap + (self.cadence / 2) as f32 + LOOKAHEAD_BARS;
        let end = frame.beat.song_end_bar.unwrap_or(f32::INFINITY);
        self.direction.cue.times = None;
        let mut from = (earliest - 0.5).max(0.0);
        while from <= latest && from < end {
            let Some(cue) = ctx.next_cue(from, latest.min(end)) else {
                break;
            };
            let land = cue.round();
            if land >= end {
                break;
            }
            let times = PassageTimes::new(start, land);
            if self.can_land(times, now, frame.beat.bpm) {
                self.direction.cue.times = Some(times);
                break;
            }
            // All onsets on the same downbeat face the same constraints.
            from = land + 0.5;
        }
    }

    fn can_land(&self, times: PassageTimes, now: f32, bpm: f64) -> bool {
        let plan = times.hold(true);
        let first_frame = times.land - plan.dissolve * 0.5;
        let blocked = self.landscape_history.mask_at(first_frame, bpm);
        times.enter >= now + plan.push_bars + 2.0
            && !all_landscapes_excluded(self.excluded_mask | blocked)
    }
}

#[cfg(test)]
#[path = "cue_tests.rs"]
mod tests;
