use super::*;

const MAX_RECENT_LANDSCAPES: usize = 6;

impl PartySequencer {
    fn clear_transition(&mut self) {
        self.outgoing = None;
        self.outgoing_snapshot_id = None;
        self.transition = None;
        self.blend = 1.0;
        self.outgoing_push = OutgoingPush::Hold;
        if matches!(self.incoming_pull, IncomingPull::FromBlend) {
            self.incoming_pull = IncomingPull::None;
            self.shot.push = 0.0;
            self.light = GateLight::default();
        }
    }

    fn sync_trip_cursors(&mut self, preset: usize) {
        let idx = preset % PRESET_COUNT;
        match kind_of(idx) {
            PresetKind::Landscape => {
                self.last_landscape = Some(idx);
                if self.recent_landscapes.last().copied() != Some(idx) {
                    self.recent_landscapes.push(idx);
                    if self.recent_landscapes.len() > MAX_RECENT_LANDSCAPES {
                        self.recent_landscapes.remove(0);
                    }
                }
            }
            PresetKind::Gate => {
                self.last_gate = Some(idx);
                if all_landscapes_excluded(self.excluded_mask) {
                    self.record_abstract_scene(idx);
                }
            }
        }
    }

    fn next_landscape(&self) -> usize {
        let mask = self.excluded_mask | self.landscape_history.blocked;
        if all_landscapes_excluded(mask) {
            return self.last_landscape.unwrap_or(LANDSCAPE_CYCLE[0]);
        }
        if let Some(planned) = self.semantic_plan.as_ref().map(|plan| plan.preset)
            && !is_excluded(mask, planned)
            && Some(planned) != self.last_landscape
        {
            return planned;
        }
        next_in_cycle(&LANDSCAPE_CYCLE, self.last_landscape, mask)
    }

    fn next_trip_preset(&self) -> usize {
        if all_landscapes_excluded(self.excluded_mask) {
            if let Some(plan) = &self.semantic_plan
                && plan.mask == self.excluded_mask
            {
                return plan.preset;
            }
            return next_in_cycle(&ABSTRACT_3D_CYCLE, self.last_gate, self.excluded_mask);
        }
        if all_landscapes_excluded(self.excluded_mask | self.landscape_history.blocked) {
            return self.current;
        }
        if self.direct_landscape_next {
            return self.next_landscape();
        }
        match kind_of(self.current) {
            PresetKind::Landscape => self.direction.gate(self.last_gate, self.excluded_mask),
            PresetKind::Gate => self.next_landscape(),
        }
    }

    /// The preset that is likely to show next, to load ahead of its swap.
    pub(in super::super) fn upcoming(&self) -> Option<usize> {
        self.pending
            .map(|(preset, _)| preset)
            .or_else(|| self.auto_playing.then(|| self.next_trip_preset()))
            .filter(|&preset| preset != self.current)
    }

    pub(in super::super) fn passage(&self) -> Passage {
        let Some(outgoing) = self.outgoing else {
            return Passage::Morph;
        };
        if self.outgoing_snapshot_id.is_some() {
            return Passage::Morph;
        }
        match (gate_of(outgoing).is_some(), gate_of(self.current).is_some()) {
            (true, false) if GATE_CYCLE.contains(&self.current) => Passage::IntoGate,
            (false, true) if GATE_CYCLE.contains(&outgoing) => Passage::OutOfTunnel,
            _ => Passage::Morph,
        }
    }

    /// The color that grades the tunnels: it goes from the realm that the
    /// camera left to the realm that comes next. `color` gives a realm's tint.
    pub(in super::super) fn tunnel_tint(&self, color: impl Fn(usize) -> [f32; 3]) -> [f32; 3] {
        if kind_of(self.current) == PresetKind::Landscape
            || all_landscapes_excluded(self.excluded_mask)
        {
            return color(self.current);
        }
        let next = self.next_landscape();
        let from = color(self.last_landscape.unwrap_or(next));
        let to = color(next);
        let hold = self.active_hold_bars.max(1.0);
        let k = (self.held_bars / hold).clamp(0.0, 1.0);
        std::array::from_fn(|i| from[i] + (to[i] - from[i]) * k)
    }

    pub(in super::super) fn reset_semantic_trip(&mut self) {
        self.abstract_seen = 0;
        self.semantic_opening = SemanticOpening::Pending;
        self.semantic_last_bar = None;
        self.clear_direction();
        self.semantic_timing = None;
        self.recent_landscapes.clear();
    }

    pub(in super::super) fn reset_for_song(&mut self) {
        self.landscape_history = Default::default();
        self.abstract_seen = 0;
        self.last_bar = None;
        self.last_gate = None;
        self.last_landscape = None;
        self.jump_to(self.current);
        self.reset_semantic_trip();
        self.sync_trip_cursors(self.current);
    }

    pub(in super::super) fn keep_start_preset(&mut self) {
        self.semantic_opening = SemanticOpening::Explicit;
    }

    fn sync_semantic_opening(
        &mut self,
        beat: &BeatClock,
        auto: AutoAdvanceConfig,
        ctx: Option<SemanticContext<'_>>,
        can_refresh: bool,
        preset: &mut usize,
        opts_changed: &mut bool,
    ) {
        let Some(ctx) = ctx else {
            self.reset_semantic_trip();
            return;
        };
        if !auto.semantic {
            return;
        }
        let revision = ctx.audio_revision();
        if !self.needs_opening_match(beat.bar_index, ctx.sample_map, revision, can_refresh) {
            return;
        }
        let end = if auto.follows_sections(beat) {
            beat.next_section_bar.or(beat.song_end_bar)
        } else {
            None
        };
        let end = end.unwrap_or(self.cadence as f32);
        let hold = if auto.cadence == PartyCadence::Semantic {
            ctx.direction(0.0, end).map(|d| d.hold_bars)
        } else {
            None
        };
        let end = hold.map_or(end, |bars| bars as f32);
        let opening = if all_landscapes_excluded(auto.excluded_mask) {
            self.abstract_seen = 0;
            abstract_tour::choose(ctx.direction(0.0, end), auto.excluded_mask, 0, None)
        } else {
            // A cold-start refresh may keep the current scene, but a Voyage
            // change must not recall a landscape we already left.
            let blocked = self.landscape_history.mask_at(beat.bar_phase, beat.bpm)
                & !(1_u128 << self.current);
            let mask = auto.excluded_mask | blocked;
            if all_landscapes_excluded(mask) {
                return;
            }
            let narrative = next_in_cycle(&LANDSCAPE_CYCLE, None, mask);
            ctx.pick_opening_landscape(end, mask, narrative)
        };
        self.last_gate = None;
        self.recent_landscapes.clear();
        self.jump_to(opening);
        self.direction.hold = hold;
        *opts_changed |= *preset != opening;
        *preset = opening;
        self.semantic_opening = SemanticOpening::Matched(ctx.sample_map.cloned(), revision);
    }

    fn needs_opening_match(
        &mut self,
        bar: u32,
        sample_map: Option<&Arc<SampleTrackMap>>,
        revision: usize,
        can_refresh: bool,
    ) -> bool {
        let previous = self.semantic_last_bar.replace(bar);
        if matches!(self.semantic_opening, SemanticOpening::Explicit) || bar != 0 {
            self.semantic_opening = SemanticOpening::Synced;
            return false;
        }
        if matches!(previous, Some(1..)) {
            self.reset_semantic_trip();
        }
        self.semantic_opening
            .needs_match(sample_map, revision, can_refresh)
    }

    pub(super) fn arrival_bar(
        &self,
        frame: &AutoAdvanceFrame<'_>,
        swap: f32,
        via_gate: bool,
    ) -> f32 {
        if !via_gate {
            swap
        } else if frame.auto.follows_sections(frame.beat) {
            frame.beat.next_section_bar.unwrap_or(swap)
        } else {
            self.direction
                .cue
                .arrival()
                .unwrap_or(swap + (self.cadence / 2).max(1) as f32)
        }
    }

    pub(super) fn arrival_window(
        &self,
        frame: &AutoAdvanceFrame<'_>,
        ctx: SemanticContext<'_>,
        swap: f32,
        via_gate: bool,
    ) -> [f32; 2] {
        let start = self.arrival_bar(frame, swap, via_gate);
        let end = if frame.auto.follows_sections(frame.beat) {
            ctx.next_bookmark_after(start)
                .or(frame.beat.song_end_bar)
                .filter(|end| *end > start)
                .unwrap_or(start + self.cadence as f32)
        } else {
            start + self.direction.arrival_hold.unwrap_or(self.cadence) as f32
        };
        [start, end]
    }

    fn plan_semantic_landscape(&mut self, frame: &AutoAdvanceFrame<'_>, hold: HoldPlan) {
        let Some(ctx) = frame.semantic else { return };
        let Some(swap) = hold.swap else {
            self.clear_direction();
            return;
        };
        let landscape = kind_of(self.current) == PresetKind::Landscape;
        let via_gate = landscape && !hold.direct_landscape;
        let mut window = self.arrival_window(frame, ctx, swap, via_gate);
        let mask = frame.auto.excluded_mask | self.landscape_history.blocked;
        let revision = ctx.audio_revision();
        let listening = landscape && frame.at.bar < swap - hold.push_bars - 1.0;
        let cached = (!listening || revision == self.direction.revision)
            && self
                .semantic_plan
                .as_ref()
                .is_some_and(|plan| plan.matches(window, mask, ctx.sample_map, listening));
        if via_gate {
            let passage = frame.outgoing_passage(swap, hold.hold_bars);
            self.direction
                .plan_travel(ctx, frame.beat, passage, !cached, listening);
        }
        if cached {
            return;
        }
        self.direction.revision = revision;
        if frame.auto.cadence == PartyCadence::Semantic {
            self.direction.plan_arrival(ctx, &mut window);
        }
        let narrative = next_in_cycle(&LANDSCAPE_CYCLE, self.last_landscape, mask);
        let preset = ctx.pick_landscape(
            window[0],
            window[1],
            mask,
            self.last_landscape,
            &self.recent_landscapes,
            narrative,
        );
        self.semantic_plan = Some(SemanticPlan {
            preset,
            window,
            mask,
            sample_map: ctx.sample_map.cloned(),
        });
    }

    pub(in super::super) fn jump_to(&mut self, preset: usize) {
        self.current = preset % PRESET_COUNT;
        self.clear_transition();
        self.incoming_pull = IncomingPull::None;
        self.shot = Shot::default();
        self.light = GateLight::default();
        self.held_bars = 0.0;
        self.swap_bar = None;
        self.pending = None;
        self.direct_landscape_next = false;
        self.clear_direction();
        self.sync_trip_cursors(self.current);
    }

    fn start_transition(&mut self, next: usize, transition: TransitionKind) {
        let next = next % PRESET_COUNT;
        self.outgoing_snapshot_id = if self.outgoing.is_some() {
            self.snapshot_serial = self.snapshot_serial.wrapping_add(1);
            Some(self.snapshot_serial)
        } else {
            None
        };
        let through_gate = self.outgoing_snapshot_id.is_none()
            && gate_of(self.current).is_some()
            && GATE_CYCLE.contains(&next);
        let out_of_tunnel = self.outgoing_snapshot_id.is_none()
            && GATE_CYCLE.contains(&self.current)
            && gate_of(next).is_some();
        self.outgoing_push = if through_gate {
            OutgoingPush::FromBlend {
                from: self.shot.push.min(1.0),
            }
        } else {
            OutgoingPush::Hold
        };
        self.outgoing_shot = self.shot;
        self.outgoing_light = self.light;
        self.outgoing_hold_bars = self.active_hold_bars;
        self.outgoing_push_bars = self.active_push_bars;
        if out_of_tunnel {
            self.incoming_pull = IncomingPull::FromBlend;
            self.shot = Shot {
                push: 2.0,
                drift_bars: 0.0,
                ambient: f32::from(self.last_bar.is_some()),
                drift_phase: self.ambient_phase,
                bass_breath: self.smoothed_bass,
            };
            self.light = GateLight {
                lit: 1.0,
                burst_age: -1.0,
                shimmer: 0.0,
            };
        } else {
            self.incoming_pull = IncomingPull::None;
            self.shot = Shot::default();
            self.light = GateLight::default();
        }
        self.outgoing = Some(self.current);
        self.current = next;
        self.transition = Some(transition);
        self.blend = 0.0;
        self.held_bars = 0.0;
        self.swap_bar = None;
        self.direct_landscape_next = false;
        self.pending = None;
        if self.is_tour_scene() {
            self.semantic_plan = None;
            self.direction.arrive();
        }
        self.sync_trip_cursors(next);
    }

    fn can_refresh_opening(&self, beat: &BeatClock, playing_mix: bool, preset: usize) -> bool {
        // A cold start can get audio evidence during the opening fade. Once
        // the scene is visible, retain it until the scheduled transition.
        let fading_in = beat.bar_index == 0 && beat.beat_in_bar == 0 && self.fade_visibility < 0.1;
        (!playing_mix || self.last_bar.is_none() || fading_in)
            && preset == self.current
            && self.pending.is_none()
            && self.outgoing.is_none()
    }

    fn sync_timing(&mut self, timing: Option<direction::Timing>, jumped: bool, can_refresh: bool) {
        if timing != self.semantic_timing
            && can_refresh
            && matches!(self.semantic_opening, SemanticOpening::Matched(..))
        {
            self.semantic_opening = SemanticOpening::Pending;
        }
        if jumped || timing != self.semantic_timing {
            self.swap_bar = None;
            self.clear_direction();
        }
    }

    pub(in super::super) fn update_beat(
        &mut self,
        preset: &mut usize,
        auto_advance: AutoAdvanceConfig,
        opts_changed: &mut bool,
        beat: &BeatClock,
        playing_mix: bool,
        semantic: Option<SemanticContext<'_>>,
    ) {
        let at = Moment::of(beat, playing_mix);
        let can_refresh = self.can_refresh_opening(beat, playing_mix, *preset);
        let (delta, jumped) = self.bars_passed(at);
        self.landscape_history.seek(at.bar);
        self.cadence = match auto_advance.cadence {
            PartyCadence::Fixed(bars) => bars.max(1),
            _ => DEFAULT_SECTION_FALLBACK_BARS,
        };
        self.sync_voyage(auto_advance, at, semantic, preset, opts_changed);
        let timing = semantic.map(|_| direction::Timing::from(auto_advance));
        self.sync_timing(timing, jumped, can_refresh);
        self.sync_semantic_opening(
            beat,
            auto_advance,
            semantic,
            can_refresh,
            preset,
            opts_changed,
        );
        self.semantic_timing = timing;
        let before_choice = self.current;
        self.take_choice(*preset % PRESET_COUNT, at);
        self.start_pending(at);
        self.finish_elapsed_bar_transition(at);
        if at.playing {
            self.landscape_history.observe(self.current, at.bar);
        }
        if self.auto_playing && self.pending.is_none() {
            self.step_auto_advance(AutoAdvanceFrame {
                preset,
                opts_changed,
                beat,
                auto: auto_advance,
                at,
                delta,
                jumped,
                semantic,
            });
        }
        self.advance_transition(at, self.current == before_choice);
        self.update_cameras(at, delta);
    }

    fn update_filter(&mut self, auto: AutoAdvanceConfig, playing: bool) -> bool {
        let mask = if auto.enabled { auto.excluded_mask } else { 0 };
        let entering = !self.auto_playing || self.excluded_mask != mask;
        if self.excluded_mask != mask {
            self.abstract_seen = 1_u128 << self.current;
            self.clear_direction();
            if matches!(self.semantic_opening, SemanticOpening::Matched(..)) {
                self.semantic_opening = SemanticOpening::Pending;
            }
        }
        self.auto_playing = playing && auto.enabled;
        self.excluded_mask = mask;
        entering && self.auto_playing
    }

    fn sync_voyage(
        &mut self,
        auto: AutoAdvanceConfig,
        at: Moment,
        semantic: Option<SemanticContext<'_>>,
        preset: &mut usize,
        opts_changed: &mut bool,
    ) {
        // A saved landscape could otherwise last the entire final section.
        // Once the tour starts, manual choices still use the normal beat queue.
        if self.update_filter(auto, at.playing)
            && all_landscapes_excluded(self.excluded_mask)
            && is_excluded(self.excluded_mask, *preset)
        {
            let prediction = semantic
                .filter(|_| auto.semantic)
                .and_then(|ctx| ctx.direction(at.bar, at.bar + self.cadence as f32));
            *preset = abstract_tour::choose(prediction, self.excluded_mask, 0, None);
            self.jump_to(*preset);
            *opts_changed = true;
        }
    }

    fn finish_elapsed_bar_transition(&mut self, at: Moment) {
        if let Some(TransitionKind::Bars { start, bars }) = self.transition
            && at.playing
            && (at.bar < start - 0.01 || at.bar >= start + bars)
        {
            self.clear_transition();
        }
    }

    /// Bars since the last frame of a playing song, and whether playback jumped.
    /// A seek counts as one bar, however far it goes.
    fn bars_passed(&mut self, at: Moment) -> (f32, bool) {
        if (!at.playing || self.last_bar.is_none())
            && self.direction.cue.stopped_seek(at, self.last_bar)
        {
            self.last_bar = at.playing.then_some(at.bar);
            self.held_bars = 0.0;
            return (0.0, true);
        }
        if !at.playing {
            self.last_bar = None;
            return (0.0, false);
        }
        let Some(last) = self.last_bar else {
            self.last_bar = Some(at.bar);
            return (0.0, false);
        };
        let delta = at.bar - last;
        self.last_bar = Some(at.bar);
        if !(-0.001..=1.5).contains(&delta) {
            return (1.0, true);
        }
        (delta.max(0.0), false)
    }

    /// React to the preset that the options ask for.
    fn take_choice(&mut self, wanted: usize, at: Moment) {
        let heading = self.pending.map_or(self.current, |(preset, _)| preset);
        if wanted == heading {
            return;
        }
        if matches!(self.semantic_opening, SemanticOpening::Matched(..)) {
            self.semantic_opening = SemanticOpening::Synced;
        }
        self.clear_direction();
        if wanted == self.current {
            self.pending = None;
        } else if self.outgoing.is_some() {
            self.start_transition(
                wanted,
                TransitionKind::Timed {
                    elapsed: 0.0,
                    duration: CATCH_UP_SEC,
                },
            );
        } else if at.playing {
            self.pending = Some((wanted, at.beat()));
        } else {
            self.start_transition(
                wanted,
                TransitionKind::Timed {
                    elapsed: 0.0,
                    duration: MANUAL_TRANSITION_SEC,
                },
            );
        }
    }

    /// Start a switch by hand on the beat after it was asked for.
    fn start_pending(&mut self, at: Moment) {
        let Some((next, asked)) = self.pending else {
            return;
        };
        if !at.playing {
            self.start_transition(
                next,
                TransitionKind::Timed {
                    elapsed: 0.0,
                    duration: MANUAL_TRANSITION_SEC,
                },
            );
        } else if at.beat() != asked {
            self.start_transition(
                next,
                TransitionKind::Bars {
                    start: at.beat() as f32 / 4.0,
                    bars: MANUAL_TRANSITION_BARS,
                },
            );
        }
    }

    pub(super) fn fixed_hold_plan(&self, at: Moment, cadence: u32) -> HoldPlan {
        let hold_bars = if all_landscapes_excluded(self.excluded_mask) {
            cadence.max(1) as f32
        } else {
            hold_bars_for(self.current, cadence) as f32
        };
        // A sound cue can put a directed landscape on any downbeat.
        // Count subsequent holds from that arrival, without extra grid delay.
        let grid = if self.direction.hold.is_some() {
            1.0
        } else {
            (cadence / 2).max(1) as f32
        };
        let remaining = hold_bars - self.held_bars;
        let swap = ((at.bar + remaining - GRID_SLACK_BARS) / grid).ceil() * grid;
        HoldPlan {
            swap: Some(swap),
            hold_bars,
            dissolve: dissolve_bars(cadence),
            push_bars: push_bars_for_hold(hold_bars),
            direct_landscape: false,
        }
    }

    fn section_hold_plan(&self, beat: &BeatClock, at: Moment) -> HoldPlan {
        let start = beat.section_start_bar.unwrap_or(0.0);
        let abstract_only = all_landscapes_excluded(self.excluded_mask);
        let is_landscape = kind_of(self.current) == PresetKind::Landscape;
        let Some(next_bar) = beat.next_section_bar else {
            return self.last_section_plan(is_landscape || abstract_only, at);
        };
        let len = (next_bar - start).max(0.0);
        if abstract_only {
            return HoldPlan {
                swap: Some(next_bar),
                hold_bars: len.max(1.0),
                dissolve: if len >= 12.0 { 1.0 } else { 0.5 },
                push_bars: GATE_PUSH_BARS,
                direct_landscape: false,
            };
        }
        if len < MIN_WORMHOLE_SECTION_BARS {
            return section_short_plan(is_landscape, next_bar, len);
        }
        let wormhole = section_wormhole_bars(len);
        let dissolve = if len >= 12.0 { 1.0 } else { 0.5 };
        let push_bars = if len >= 12.0 { GATE_PUSH_BARS } else { 1.5 };
        let swap_in = next_bar - wormhole;
        if is_landscape {
            HoldPlan {
                swap: Some(swap_in),
                hold_bars: (len - wormhole).max(1.0),
                dissolve,
                push_bars,
                direct_landscape: false,
            }
        } else {
            section_gate_plan(at.bar, start, next_bar, wormhole, dissolve, push_bars)
        }
    }

    fn last_section_plan(&self, is_landscape: bool, at: Moment) -> HoldPlan {
        if is_landscape {
            return HoldPlan {
                swap: None,
                hold_bars: 16.0,
                dissolve: 1.0,
                push_bars: GATE_PUSH_BARS,
                direct_landscape: false,
            };
        }
        let remaining = 4.0 - self.held_bars;
        let swap = ((at.bar + remaining - GRID_SLACK_BARS) / 4.0).ceil() * 4.0;
        HoldPlan {
            swap: Some(swap),
            hold_bars: 4.0,
            dissolve: 1.0,
            push_bars: GATE_PUSH_BARS,
            direct_landscape: false,
        }
    }

    fn resolve_hold_plan(
        &self,
        beat: &BeatClock,
        at: Moment,
        auto: AutoAdvanceConfig,
        jumped: bool,
    ) -> HoldPlan {
        if !auto.follows_sections(beat) {
            return self.fixed_hold_plan(at, self.cadence);
        }
        if !jumped
            && let Some(prev) = self.swap_bar
            && at.bar >= prev - self.swap_dissolve * 0.5 - 0.001
            && at.bar < prev + 1.5
        {
            return HoldPlan {
                swap: Some(prev),
                hold_bars: self.active_hold_bars,
                dissolve: self.swap_dissolve,
                push_bars: self.active_push_bars,
                direct_landscape: self.direct_landscape_next,
            };
        }
        self.section_hold_plan(beat, at)
    }

    fn plan_destination(&mut self, frame: &AutoAdvanceFrame<'_>, plan: HoldPlan) {
        if all_landscapes_excluded(self.excluded_mask) {
            if frame.auto.semantic {
                self.plan_abstract(frame, plan);
            }
        } else {
            self.plan_landscape_filter(frame, plan);
            let mask = self.excluded_mask | self.landscape_history.blocked;
            if frame.auto.semantic && !all_landscapes_excluded(mask) {
                self.plan_semantic_landscape(frame, plan);
            }
        }
    }

    fn step_auto_advance(&mut self, frame: AutoAdvanceFrame<'_>) {
        self.held_bars += frame.delta;
        if self.outgoing.is_some() {
            return;
        }
        self.prepare_hold(&frame);
        let plan = self.resolve_hold_plan(frame.beat, frame.at, frame.auto, frame.jumped);
        let plan = self.anticipate_cue(&frame, plan);
        self.active_hold_bars = plan.hold_bars;
        self.active_push_bars = plan.push_bars;
        self.swap_dissolve = plan.dissolve;
        self.direct_landscape_next = plan.direct_landscape;
        self.plan_destination(&frame, plan);
        let next = self.next_trip_preset();
        self.swap_bar = plan.swap.filter(|_| next != self.current);
        let Some(swap) = self.swap_bar else {
            return;
        };
        if frame.at.bar < swap - plan.dissolve * 0.5 - 0.001 {
            return;
        }
        // The grid tolerance may admit a frame just before the cooldown ends.
        if kind_of(next) == PresetKind::Landscape
            && is_excluded(
                self.landscape_history.mask_at(frame.at.bar, frame.beat.bpm),
                next,
            )
        {
            return;
        }
        // A swap that is already past, after a seek or frame stall, starts here.
        let start = if frame.at.bar < swap + plan.dissolve * 0.5 {
            swap - plan.dissolve * 0.5
        } else {
            frame.at.bar
        };
        let middle = start + plan.dissolve * 0.5;
        self.start_transition(
            next,
            TransitionKind::Bars {
                start,
                bars: plan.dissolve,
            },
        );
        self.outgoing_push = OutgoingPush::Phrase { swap: middle };
        self.landscape_history.observe(next, frame.at.bar);
        if self.passage() == Passage::OutOfTunnel {
            let span = if frame.auto.follows_sections(frame.beat) {
                plan.push_bars
            } else {
                push_bars_for_hold(hold_bars_for(self.current, self.cadence) as f32)
            };
            self.active_push_bars = span;
            let initial_push = ((middle + span - frame.at.bar) / span).max(0.0);
            self.incoming_pull = IncomingPull::Phrase { swap: middle };
            self.shot = Shot {
                push: initial_push,
                drift_bars: 0.0,
                ambient: 1.0,
                drift_phase: self.ambient_phase,
                bass_breath: self.smoothed_bass,
            };
            self.light = arrival_light(span, middle, frame.at);
        }
        self.held_bars = frame.at.bar - middle;
        *frame.preset = self.current;
        *frame.opts_changed = true;
    }

    fn advance_transition(&mut self, at: Moment, was_running: bool) {
        let Some(kind) = self.transition else {
            return;
        };
        match kind {
            TransitionKind::Bars { start, bars } => {
                if at.playing {
                    self.blend = ((at.bar - start) / bars).clamp(0.0, 1.0);
                } else {
                    // The song stopped: finish by the clock from here.
                    self.transition = Some(TransitionKind::Timed {
                        elapsed: self.blend * MANUAL_TRANSITION_SEC,
                        duration: MANUAL_TRANSITION_SEC,
                    });
                    self.outgoing_push = OutgoingPush::Hold;
                }
            }
            TransitionKind::Timed { elapsed, duration } => {
                if !was_running {
                    return;
                }
                let next = elapsed + self.last_elapsed_dt as f32;
                if next >= duration {
                    self.clear_transition();
                } else {
                    self.transition = Some(TransitionKind::Timed {
                        elapsed: next,
                        duration,
                    });
                    self.blend = (next / duration).clamp(0.0, 1.0);
                }
            }
        }
    }

    fn update_cameras(&mut self, at: Moment, delta: f32) {
        let was_pulling = self.incoming_pull != IncomingPull::None && self.shot.push > 0.0;
        self.outgoing_shot.drift_bars += delta;
        self.update_camera(at);
        if was_pulling || (self.incoming_pull != IncomingPull::None && self.shot.push > 0.0) {
            self.shot.drift_bars = 0.0;
        } else {
            self.shot.drift_bars += delta;
        }
        if let Some(outgoing) = self.outgoing {
            self.update_outgoing_camera(outgoing, at);
        }
        self.update_ambient_motion(at);
    }

    /// Advance the continuous figure-8 camera phase and blend ambient drift in or out.
    fn update_ambient_motion(&mut self, at: Moment) {
        let dt = self.last_dt as f32;
        let phase_rate = (0.34 + 0.26 * self.last_speed as f32).clamp(0.28, 0.85);
        if at.playing {
            let period = 2.0 * std::f32::consts::TAU;
            self.ambient_phase = (self.ambient_phase + dt * phase_rate).rem_euclid(period);
            let alpha = 1.0 - (-dt / 0.90).exp();
            self.shot.ambient += (1.0 - self.shot.ambient) * alpha;
        } else {
            self.shot.ambient = relaxed(self.shot.ambient, dt * 0.75);
            self.outgoing_shot.ambient = relaxed(self.outgoing_shot.ambient, dt * 0.75);
        }
        self.shot.drift_phase = self.ambient_phase;
        self.shot.bass_breath = self.smoothed_bass;
        if self.outgoing.is_some() {
            self.outgoing_shot.drift_phase = self.ambient_phase;
            self.outgoing_shot.bass_breath = self.smoothed_bass;
        }
    }

    /// Drive the camera while pulling back out of a Realm Gate after a tunnel.
    /// Returns `true` when the arrival pull-out owns `shot` and `light`.
    fn update_incoming_pull(&mut self, at: Moment) -> bool {
        match self.incoming_pull {
            IncomingPull::None => false,
            IncomingPull::FromBlend => self.update_blend_pull(),
            IncomingPull::Phrase { swap } => self.update_phrase_pull(swap, at),
        }
    }

    fn update_blend_pull(&mut self) -> bool {
        if self.outgoing.is_none() {
            self.incoming_pull = IncomingPull::None;
            return false;
        }
        let push = ((1.0 - self.blend) * 2.0).max(0.0);
        self.shot = pushed(self.shot, push);
        let burst_age = if self.blend >= 0.5 {
            (self.blend - 0.5) * 8.0
        } else {
            -1.0
        };
        self.light = GateLight {
            lit: 1.0 - smoothstep(0.7, 1.0, self.blend),
            burst_age,
            shimmer: 0.0,
        };
        true
    }

    fn update_phrase_pull(&mut self, swap: f32, at: Moment) -> bool {
        let span = self.active_push_bars;
        let cool = if span < GATE_PUSH_BARS { 0.5 } else { 1.0 };
        let in_window = (swap - 1.5..swap + span + cool).contains(&at.bar);
        if !at.playing || self.pending.is_some() || !in_window {
            self.incoming_pull = IncomingPull::None;
            return false;
        }
        let push = ((swap + span - at.bar) / span).max(0.0);
        if self.departure_overtakes_pull(at, span, push) {
            self.incoming_pull = IncomingPull::None;
            return false;
        }
        self.shot = pushed(self.shot, push);
        self.light = arrival_light(span, swap, at);
        true
    }

    fn departure_overtakes_pull(&self, at: Moment, span: f32, pull_push: f32) -> bool {
        if !self.auto_playing || self.outgoing.is_some() {
            return false;
        }
        let departure_push = self.swap_bar.map_or(0.0, |next_swap| {
            ((at.bar - (next_swap - span)) / span).max(0.0)
        });
        departure_push > 0.0 && departure_push >= pull_push
    }

    /// The push and the gate light of the preset on show.
    fn update_camera(&mut self, at: Moment) {
        let dt = self.last_dt as f32;
        if self.update_incoming_pull(at) {
            return;
        }
        let swap = self.swap_bar.filter(|_| {
            self.auto_playing
                && self.outgoing.is_none()
                && self.pending.is_none()
                && !self.direct_landscape_next
                && gate_of(self.current).is_some()
        });
        if let Some(swap) = swap {
            let span = self.active_push_bars;
            let push = ((at.bar - (swap - span)) / span).max(0.0);
            self.shot = pushed(self.shot, push);
            self.light = phrase_light(self.active_hold_bars, span, swap, at);
        } else {
            self.shot = pushed(self.shot, relaxed(self.shot.push, dt));
            self.light = fading(self.light, dt);
        }
    }

    /// The same for the preset that is leaving.
    fn update_outgoing_camera(&mut self, outgoing: usize, at: Moment) {
        match self.outgoing_push {
            OutgoingPush::Hold => {}
            OutgoingPush::Phrase { swap } => {
                let span = self.outgoing_push_bars;
                let push = ((at.bar - (swap - span)) / span).max(0.0);
                self.outgoing_shot = pushed(self.outgoing_shot, push);
                if gate_of(outgoing).is_some() && self.passage() == Passage::IntoGate {
                    self.outgoing_light = phrase_light(self.outgoing_hold_bars, span, swap, at);
                }
            }
            OutgoingPush::FromBlend { from } => {
                let push = from + (1.0 - from) * self.blend * 2.0;
                self.outgoing_shot = pushed(self.outgoing_shot, push);
                self.outgoing_light = GateLight {
                    lit: smoothstep(0.0, 0.3, self.blend),
                    burst_age: self.blend * 8.0,
                    shimmer: 0.0,
                };
            }
        }
    }
}

fn section_short_plan(is_landscape: bool, next_bar: f32, len: f32) -> HoldPlan {
    HoldPlan {
        swap: Some(next_bar),
        hold_bars: len.max(1.0),
        dissolve: (len * 0.25).clamp(0.25, 0.5),
        push_bars: (len * 0.4).clamp(1.0, 1.5),
        direct_landscape: is_landscape,
    }
}

fn section_gate_plan(
    at_bar: f32,
    start: f32,
    next_bar: f32,
    wormhole: f32,
    dissolve: f32,
    push_bars: f32,
) -> HoldPlan {
    let swap_in = next_bar - wormhole;
    if at_bar >= swap_in - dissolve * 0.5 - 0.05 {
        return HoldPlan {
            swap: Some(next_bar),
            hold_bars: wormhole,
            dissolve,
            push_bars,
            direct_landscape: false,
        };
    }
    let early_hold = wormhole.min(((swap_in - start) * 0.5).floor().max(1.0));
    let early_swap = (start + early_hold).min(swap_in - push_bars - 1.0);
    if early_swap > at_bar - 0.5 && early_swap >= start + 1.0 {
        HoldPlan {
            swap: Some(early_swap),
            hold_bars: early_hold,
            dissolve,
            push_bars,
            direct_landscape: false,
        }
    } else {
        HoldPlan {
            swap: Some(next_bar),
            hold_bars: (next_bar - at_bar).max(wormhole),
            dissolve,
            push_bars,
            direct_landscape: false,
        }
    }
}
