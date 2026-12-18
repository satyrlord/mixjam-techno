//! Plan travel with each landscape and refine the hold once from live sound.
//! Keep the preview, shader and motion in sync across gate entry.

use super::super::semantic::Direction;
use super::*;

// Keep the full hold for scheduling and cache identity. Only score bars
// the listener will hear. A preview beyond the end never becomes an arrival.
pub(super) fn scoring_window(beat: &BeatClock, [start, end]: [f32; 2]) -> [f32; 2] {
    let limit = beat
        .song_end_bar
        .filter(|&last| last > start)
        .unwrap_or(end);
    [start, end.min(limit)]
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Timing {
    cadence: PartyCadence,
    match_scenes: bool,
}

impl From<AutoAdvanceConfig> for Timing {
    fn from(auto: AutoAdvanceConfig) -> Self {
        Self {
            cadence: auto.cadence,
            match_scenes: auto.semantic,
        }
    }
}

impl AutoAdvanceFrame<'_> {
    pub(super) fn outgoing_passage(&self, swap: f32, hold_bars: f32) -> [f32; 2] {
        if self.auto.follows_sections(self.beat) {
            [
                self.beat.section_start_bar.unwrap_or(0.0),
                self.beat.next_section_bar.unwrap_or(swap),
            ]
        } else {
            [(swap - hold_bars).max(0.0), swap]
        }
    }
}

impl SemanticOpening {
    pub(super) fn needs_match(
        &self,
        sample_map: Option<&Arc<SampleTrackMap>>,
        revision: usize,
        can_refresh: bool,
    ) -> bool {
        match self {
            Self::Pending => true,
            Self::Matched(previous, old) if can_refresh => {
                *old != revision || !same_sample_map(previous.as_ref(), sample_map)
            }
            _ => false,
        }
    }
}

#[derive(Default)]
pub(super) struct DirectedTrip {
    pub(super) hold: Option<u32>,
    pub(super) arrival_hold: Option<u32>,
    pub(super) travel: Option<Direction>,
    gate_affinity: [f32; voyage::PASSAGES.len()],
    pub(super) revision: usize,
    pub(super) cue: cue::CuePlan,
    live: LiveEnergy,
}

#[derive(Default)]
struct LiveEnergy {
    bar: Option<u32>,
    bars: f32,
    sum: f64,
    frames: u64,
    refined: bool,
}

impl LiveEnergy {
    fn advance(&mut self, delta: f32, jumped: bool) {
        if self.frames > 0 && !jumped {
            self.bars += delta;
        }
    }

    fn add(&mut self, bar: u32, energy: f32) -> bool {
        self.sum += f64::from(energy);
        self.frames += 1;
        self.bar.replace(bar) != Some(bar)
    }

    fn measured(&self, ctx: SemanticContext<'_>) -> Option<Direction> {
        if self.frames == 0 || ctx.audio_bars.is_some() {
            return None;
        }
        ctx.measured_direction((self.sum / self.frames as f64) as f32)
    }

    fn take_refinement(&mut self, ctx: SemanticContext<'_>) -> Option<Direction> {
        if self.refined || self.bars < 1.0 {
            return None;
        }
        let decision = self.measured(ctx)?;
        self.refined = true;
        Some(decision)
    }
}

impl DirectedTrip {
    // Measure the section that leads into the gate. While playing live, use
    // the mean of the frames heard so far and reconsider once per bar.
    pub(super) fn plan_travel(
        &mut self,
        ctx: SemanticContext<'_>,
        beat: &BeatClock,
        passage: [f32; 2],
        replan: bool,
        listening: bool,
    ) -> bool {
        let live = ctx.audio_bars.is_none();
        let refresh = live && listening && self.live.add(beat.bar_index, ctx.live_mood.energy);
        if !refresh && !replan {
            return false;
        }
        self.travel = self
            .live
            .measured(ctx)
            .or_else(|| ctx.direction(passage[0], passage[1]));
        true
    }

    pub(super) fn plan_arrival(
        &mut self,
        ctx: SemanticContext<'_>,
        beat: &BeatClock,
        window: &mut [f32; 2],
    ) {
        let [start, end] = scoring_window(
            beat,
            [window[0], window[0] + DEFAULT_SECTION_FALLBACK_BARS as f32],
        );
        self.arrival_hold = ctx.direction(start, end).map(|d| d.hold_bars);
        window[1] = window[0] + self.arrival_hold.unwrap_or(DEFAULT_SECTION_FALLBACK_BARS) as f32;
    }

    pub(super) fn arrive(&mut self) {
        *self = Self {
            hold: self.arrival_hold,
            ..Self::default()
        };
    }

    pub(super) fn gate(&self, last: Option<usize>, excluded: u128, recent: &[usize]) -> usize {
        let fallback = next_in_cycle(&voyage::PASSAGES, last, excluded);
        let Some(direction) = self.travel else {
            return fallback;
        };
        let mut best = fallback;
        let mut high = f32::NEG_INFINITY;
        for (gate, affinity) in voyage::PASSAGES.into_iter().zip(self.gate_affinity) {
            let Some((score, _)) = abstract_tour::score(&direction, gate) else {
                continue;
            };
            let score = score + affinity - super::super::semantic::recency_penalty(gate, recent);
            if !is_excluded(excluded, gate) && Some(gate) != last && score > high {
                best = gate;
                high = score;
            }
        }
        best
    }

    pub(super) fn match_passage(&mut self, ctx: SemanticContext<'_>, window: [f32; 2]) {
        self.gate_affinity = ctx.affinities(&voyage::PASSAGES, window);
    }

    pub(super) fn speed(&self) -> f64 {
        self.travel.map_or(1.0, |d| f64::from(d.speed))
    }
}

impl PartySequencer {
    // Only the travel cycle uses a short hold in a directed mixed tour.
    pub(super) fn is_tour_scene(&self) -> bool {
        kind_of(self.current) == PresetKind::Landscape
            || all_landscapes_excluded(self.excluded_mask)
            || (self.semantic_timing.is_some_and(|t| t.match_scenes) && !self.is_passage())
    }

    pub(super) fn clear_direction(&mut self) {
        self.semantic_plan = None;
        self.direction = DirectedTrip::default();
    }

    pub(super) fn prepare_hold(&mut self, frame: &AutoAdvanceFrame<'_>) {
        if frame.auto.cadence != PartyCadence::Semantic {
            return;
        }
        let Some(ctx) = frame.semantic else { return };
        if self.is_tour_scene() {
            self.direction.live.advance(frame.delta, frame.jumped);
            if !frame.auto.semantic && ctx.audio_bars.is_none() {
                self.direction
                    .live
                    .add(frame.beat.bar_index, ctx.live_mood.energy);
            }
            self.refine_live_hold(frame, ctx);
        }
        if self.direction.hold.is_none() {
            let start = (frame.at.bar - self.held_bars).max(0.0);
            let [start, end] = scoring_window(
                frame.beat,
                [start, start + DEFAULT_SECTION_FALLBACK_BARS as f32],
            );
            self.direction.hold = ctx.direction(start, end).map(|d| d.hold_bars);
        }
        if let Some(bars) = self.direction.hold {
            self.cadence = bars;
        }
    }

    // Test both schedules before moving the swap. Leave at least one bar
    // before ignition. Never retime a gate.
    fn refine_live_hold(&mut self, frame: &AutoAdvanceFrame<'_>, ctx: SemanticContext<'_>) {
        let earliest = frame.at.bar + self.active_push_bars + 2.0;
        if self.swap_bar.is_none_or(|swap| swap < earliest) {
            return;
        }
        let Some(decision) = self.direction.live.take_refinement(ctx) else {
            return;
        };
        let previous = self.direction.hold.replace(decision.hold_bars);
        let proposed = self.fixed_hold_plan(frame.at, decision.hold_bars);
        if proposed.swap.is_none_or(|swap| swap < earliest) {
            self.direction.hold = previous;
        }
    }
}
