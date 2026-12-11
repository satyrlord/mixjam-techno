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
            self.shot.push_rate = 0.0;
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
            PresetKind::Gate => self.last_gate = Some(idx),
        }
    }

    fn next_landscape(&self) -> usize {
        if let Some(planned) = self.semantic_plan.as_ref().map(|plan| plan.preset)
            && !is_excluded(self.excluded_mask, planned)
            && Some(planned) != self.last_landscape
        {
            return planned;
        }
        next_in_cycle(&LANDSCAPE_CYCLE, self.last_landscape, self.excluded_mask)
    }

    fn next_trip_preset(&self) -> usize {
        if self.direct_landscape_next {
            return self.next_landscape();
        }
        match kind_of(self.current) {
            PresetKind::Landscape => next_in_cycle(&GATE_CYCLE, self.last_gate, self.excluded_mask),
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
        if kind_of(self.current) == PresetKind::Landscape {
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
        self.semantic_opening = SemanticOpening::Pending;
        self.semantic_last_bar = None;
        self.semantic_plan = None;
        self.recent_landscapes.clear();
    }

    pub(in super::super) fn keep_start_preset(&mut self) {
        self.semantic_opening = SemanticOpening::Explicit;
    }

    fn sync_semantic_opening(
        &mut self,
        beat: &BeatClock,
        auto: AutoAdvanceConfig,
        ctx: Option<SemanticContext<'_>>,
        preset: &mut usize,
        opts_changed: &mut bool,
    ) {
        let Some(ctx) = ctx else {
            self.reset_semantic_trip();
            return;
        };
        if !self.needs_opening_match(beat.bar_index, ctx.sample_map) {
            return;
        }
        let end = if auto.sections && beat.has_sections {
            beat.next_section_bar.or(beat.song_end_bar)
        } else {
            None
        };
        let end = end.unwrap_or(self.cadence as f32);
        let narrative = next_in_cycle(&LANDSCAPE_CYCLE, None, auto.excluded_mask);
        let opening = ctx.pick_opening_landscape(end, auto.excluded_mask, narrative);
        self.last_gate = None;
        self.recent_landscapes.clear();
        self.jump_to(opening);
        *opts_changed |= *preset != opening;
        *preset = opening;
        self.semantic_opening = SemanticOpening::Matched(ctx.sample_map.cloned());
    }

    fn needs_opening_match(&mut self, bar: u32, sample_map: Option<&Arc<SampleTrackMap>>) -> bool {
        let previous = self.semantic_last_bar.replace(bar);
        if matches!(self.semantic_opening, SemanticOpening::Explicit) || bar != 0 {
            self.semantic_opening = SemanticOpening::Synced;
            return false;
        }
        if previous.is_some_and(|bar| bar > 0) {
            self.reset_semantic_trip();
        }
        match &self.semantic_opening {
            SemanticOpening::Pending => true,
            SemanticOpening::Matched(previous) => !same_sample_map(previous.as_ref(), sample_map),
            _ => false,
        }
    }

    fn plan_semantic_landscape(&mut self, frame: &AutoAdvanceFrame<'_>, hold: HoldPlan) {
        let Some(ctx) = frame.semantic else { return };
        let Some(swap) = hold.swap else {
            self.semantic_plan = None;
            return;
        };
        let landscape = kind_of(self.current) == PresetKind::Landscape;
        let cadence = self.cadence as f32;
        let window = if frame.auto.sections && frame.beat.has_sections {
            let start = if landscape && !hold.direct_landscape {
                frame.beat.next_section_bar.unwrap_or(swap)
            } else {
                swap
            };
            let end = ctx.next_bookmark_after(start).or(frame.beat.song_end_bar);
            [
                start,
                end.filter(|end| *end > start).unwrap_or(start + cadence),
            ]
        } else {
            let start = if landscape {
                swap + (self.cadence / 2).max(1) as f32
            } else {
                swap
            };
            [start, start + cadence]
        };
        let mask = frame.auto.excluded_mask;
        if self
            .semantic_plan
            .as_ref()
            .is_some_and(|plan| plan.matches(window, mask, ctx.sample_map, landscape))
        {
            return;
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
        self.semantic_plan = None;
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
                push_rate: 0.0,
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
        if kind_of(next) == PresetKind::Landscape {
            self.semantic_plan = None;
        }
        self.sync_trip_cursors(next);
    }

    #[cfg(test)]
    pub(in super::super) fn advance_time(&mut self, now: Instant, energy: f32) -> f64 {
        let elapsed = self.elapsed_since(now);
        self.step_time(elapsed.clamp(0.001, 0.1), elapsed, energy)
    }

    /// Advance the shader clock by an exact offline frame step `dt`, in seconds.
    #[cfg(test)]
    pub(super) fn advance_time_dt(&mut self, dt: f64, energy: f32) -> f64 {
        self.step_time(dt.max(0.001), dt, energy)
    }

    /// Advance live fade visibility and smoothness-matched shader time.
    pub(in super::super) fn advance_live_motion(
        &mut self,
        now: Instant,
        drive: f32,
        smoothness: f32,
        level: f32,
        beat: &BeatClock,
        playing_mix: bool,
    ) -> f64 {
        let elapsed = self.elapsed_since(now);
        self.step_motion(MotionFrame {
            dt: elapsed.clamp(0.001, 0.1),
            elapsed,
            drive,
            smoothness,
            level,
            beat,
            playing_mix,
        })
    }

    /// Advance offline fade visibility and smoothness-matched shader time.
    pub(in super::super) fn advance_offline_motion(
        &mut self,
        dt: f64,
        drive: f32,
        smoothness: f32,
        level: f32,
        beat: &BeatClock,
        playing_mix: bool,
    ) -> f64 {
        self.step_motion(MotionFrame {
            dt: dt.max(0.001),
            elapsed: dt,
            drive,
            smoothness,
            level,
            beat,
            playing_mix,
        })
    }

    /// Smooth the low-frequency envelope for subtle 2.5D breathing and bokeh.
    pub(in super::super) fn update_bass_breath(&mut self, bass: f32) {
        let dt = self.last_dt as f32;
        let target = bass.clamp(0.0, 1.0);
        let tau = if target > self.smoothed_bass {
            0.85
        } else {
            1.45
        };
        let alpha = 1.0 - (-dt / tau).exp();
        self.smoothed_bass += (target - self.smoothed_bass) * alpha;
    }

    fn elapsed_since(&mut self, now: Instant) -> f64 {
        let elapsed = self
            .last_frame
            .map_or(0.016, |prev| now.duration_since(prev).as_secs_f64())
            .max(0.0);
        self.last_frame = Some(now);
        elapsed
    }

    #[cfg(test)]
    fn step_time(&mut self, dt: f64, elapsed: f64, energy: f32) -> f64 {
        let speed = IDLE_SPEED + 2.40 * f64::from(energy.clamp(0.0, 1.5));
        self.time_sec += dt * speed;
        self.last_dt = dt;
        self.last_elapsed_dt = elapsed;
        self.last_speed = speed;
        self.smoothed_speed = speed;
        self.frames = self.frames.wrapping_add(1);
        self.time_sec
    }

    fn step_motion(&mut self, frame: MotionFrame<'_>) -> f64 {
        self.update_fade(frame.beat, frame.playing_mix, frame.level, frame.dt as f32);
        let fade = f64::from(self.fade_visibility.clamp(0.0, 1.0));
        let drive = f64::from(frame.drive.clamp(0.0, 1.5));
        let target_speed =
            (FADE_MIN_SPEED + (IDLE_SPEED - FADE_MIN_SPEED) * fade + 2.20 * drive * fade.max(0.20))
                .clamp(FADE_MIN_SPEED, 3.2);
        let smooth = f64::from(frame.smoothness.clamp(0.0, 1.0));
        let base_tau = 0.16 + 0.74 * smooth;
        let tau = if self.fade_visibility < 0.95 {
            base_tau.max(0.55)
        } else {
            base_tau
        };
        let alpha = 1.0 - (-frame.dt / tau).exp();
        self.smoothed_speed += (target_speed - self.smoothed_speed) * alpha;
        self.time_sec += frame.dt * self.smoothed_speed;
        self.last_dt = frame.dt;
        self.last_elapsed_dt = frame.elapsed;
        self.last_speed = self.smoothed_speed;
        self.frames = self.frames.wrapping_add(1);
        self.time_sec
    }

    /// Integrate the energy-scaled tunnel travel clock (ambient cruise up to
    /// `MAX_TRAVEL_RATE`) and independent per-band ornamental phases monotonically.
    pub(in super::super) fn update_tunnel_motion(
        &mut self,
        band_energy: [f32; 4],
        balanced_activity: f32,
        smoothness: f32,
        playing_mix: bool,
    ) {
        let dt = self.last_dt;
        let fade = f64::from(self.fade_visibility.clamp(0.0, 1.0));
        let b = band_energy.map(|v| f64::from(v.clamp(0.0, 1.0)));
        let mean_band = 0.22 * b[0] + 0.26 * b[1] + 0.28 * b[2] + 0.24 * b[3];
        let peak_band = b[0].max(b[1]).max(b[2]).max(b[3]);
        let spectral = (mean_band * 0.72 + peak_band * 0.28).clamp(0.0, 1.0);
        let act = f64::from(balanced_activity.clamp(0.0, 1.0));
        let raw_drive = (spectral * (0.16 + 0.84 * act) + act * 0.28).clamp(0.0, 1.0);
        let fade_mul = (0.25 + 0.75 * fade).clamp(0.25, 1.0);
        let target_norm = if !playing_mix {
            TRAVEL_IDLE_NORM
        } else {
            ((TRAVEL_IDLE_NORM + (1.0 - TRAVEL_IDLE_NORM) * raw_drive.powf(1.12)) * fade_mul)
                .clamp(TRAVEL_IDLE_NORM, 1.0)
        };
        let smooth = f64::from(smoothness.clamp(0.0, 1.0));
        let tau = if target_norm > self.smoothed_travel_norm {
            0.22 + 0.48 * smooth
        } else {
            0.50 + 0.65 * smooth
        };
        let alpha = 1.0 - (-dt / tau).exp();
        self.smoothed_travel_norm = (self.smoothed_travel_norm
            + (target_norm - self.smoothed_travel_norm) * alpha)
            .clamp(TRAVEL_IDLE_NORM, 1.0);
        self.travel_rate = MAX_TRAVEL_RATE * self.smoothed_travel_norm;
        self.travel_sec += dt * self.travel_rate;

        let motion_scale = 0.35 + 0.65 * act;
        let band_alpha = 1.0 - (-dt / 0.08).exp();
        for (i, &energy) in b.iter().enumerate() {
            let target_rate = if !playing_mix {
                BAND_PHASE_BASE[i] * 0.6
            } else {
                (BAND_PHASE_BASE[i] * 0.70 + BAND_PHASE_GAIN[i] * energy * motion_scale) * fade_mul
            };
            self.band_phase_rate[i] += (target_rate - self.band_phase_rate[i]) * band_alpha;
            self.band_phase[i] += dt * self.band_phase_rate[i];
        }
    }

    fn update_fade(&mut self, beat: &BeatClock, playing_mix: bool, level: f32, dt: f32) {
        let bar = beat.bar_index as f32 + beat.bar_phase.clamp(0.0, 1.0);
        if !playing_mix {
            self.fade_stopped(dt);
            return;
        }
        let started = !self.was_playing;
        let restarted_at_opening = bar < 0.25 && self.last_bar.is_some_and(|last| last >= 0.25);
        self.was_playing = true;
        if started || restarted_at_opening {
            self.sync_fade_start(beat, bar, level);
        }
        self.smooth_fade_level(level, dt);
        self.follow_fade_target(beat, bar, dt);
        if bar >= 0.5 && self.fade_visibility >= 0.96 && beat.opening_fade_bars <= bar {
            self.opening_settled = true;
        }
    }

    fn fade_stopped(&mut self, dt: f32) {
        self.was_playing = false;
        self.opening_settled = false;
        let alpha = 1.0 - (-dt / 0.25).exp();
        self.fade_visibility += (1.0 - self.fade_visibility) * alpha;
        self.smoothed_level = 0.0;
    }

    fn smooth_fade_level(&mut self, level: f32, dt: f32) {
        let tau = if level > self.smoothed_level {
            0.18
        } else {
            0.45
        };
        self.smoothed_level += (level - self.smoothed_level) * (1.0 - (-dt / tau).exp());
    }

    fn follow_fade_target(&mut self, beat: &BeatClock, bar: f32, dt: f32) {
        let target = self.fade_target(beat, bar);
        let fade_tau = if target < self.fade_visibility {
            0.38
        } else {
            0.30
        };
        self.fade_visibility = (self.fade_visibility
            + (target - self.fade_visibility) * (1.0 - (-dt / fade_tau).exp()))
        .clamp(0.0, 1.0);
    }

    fn sync_fade_start(&mut self, beat: &BeatClock, bar: f32, level: f32) {
        let explicit = section_fade_kind(
            beat.section_name.as_deref(),
            beat.section_index,
            beat.next_section_bar.is_none(),
        );
        if bar < 0.5 {
            self.opening_settled = false;
            if beat.opening_fade_bars > 0.0 || explicit == Some(FadeKind::In) || level < 0.08 {
                self.fade_visibility = 0.0;
                self.smoothed_level = level;
                self.smoothed_speed = FADE_MIN_SPEED;
            }
        } else {
            self.opening_settled = true;
            if explicit.is_none() {
                self.fade_visibility = 1.0;
            }
        }
    }

    pub(super) fn fade_target(&mut self, beat: &BeatClock, bar: f32) -> f32 {
        let explicit = section_fade_kind(
            beat.section_name.as_deref(),
            beat.section_index,
            beat.next_section_bar.is_none(),
        );
        if let Some(kind) = explicit {
            return explicit_section_fade(kind, beat, bar, self.smoothed_level);
        }
        let opening = if self.opening_settled {
            1.0
        } else {
            self.opening_fade_target(beat, bar).unwrap_or(1.0)
        };
        opening.min(closing_fade_target(beat, bar, self.smoothed_level).unwrap_or(1.0))
    }

    fn opening_fade_target(&mut self, beat: &BeatClock, bar: f32) -> Option<f32> {
        let audio = smoothstep(0.004, 0.22, self.smoothed_level);
        if beat.opening_fade_bars > 0.0 {
            if bar >= beat.opening_fade_bars {
                self.opening_settled = true;
                return None;
            }
            let ramp = smoothstep(0.0, beat.opening_fade_bars, bar);
            return Some((ramp * 0.72 + audio * 0.28).clamp(0.0, 1.0));
        }
        let window = beat.next_section_bar.map_or(8.0, |n| n.clamp(2.0, 16.0));
        let window = beat.song_end_bar.map_or(window, |end| {
            window.min((end - beat.closing_fade_bars).min(end * 0.5).max(0.0))
        });
        if bar >= window || audio >= 0.98 {
            self.opening_settled = true;
            return None;
        }
        let min_open = smoothstep(0.0, window, bar);
        Some(audio.max(min_open))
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
        let (delta, jumped) = self.bars_passed(at);
        self.cadence = if auto_advance.sections {
            DEFAULT_SECTION_FALLBACK_BARS
        } else {
            auto_advance.bars.max(1)
        };
        self.auto_playing = playing_mix && auto_advance.enabled;
        self.excluded_mask = if auto_advance.enabled {
            auto_advance.excluded_mask
        } else {
            0
        };
        if jumped {
            self.swap_bar = None;
            self.semantic_plan = None;
        }
        self.sync_semantic_opening(beat, auto_advance, semantic, preset, opts_changed);
        let before_choice = self.current;
        self.take_choice(*preset % PRESET_COUNT, at);
        self.start_pending(at);
        self.finish_elapsed_bar_transition(at);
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
        if matches!(self.semantic_opening, SemanticOpening::Matched(_)) {
            self.semantic_opening = SemanticOpening::Synced;
        }
        self.semantic_plan = None;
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

    fn fixed_hold_plan(&self, at: Moment, cadence: u32) -> HoldPlan {
        let hold_bars = hold_bars_for(self.current, cadence) as f32;
        let grid = (cadence / 2).max(1) as f32;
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
        let is_landscape = kind_of(self.current) == PresetKind::Landscape;
        let Some(next_bar) = beat.next_section_bar else {
            return self.last_section_plan(is_landscape, at);
        };
        let len = (next_bar - start).max(0.0);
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
        if !auto.sections || !beat.has_sections {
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

    fn step_auto_advance(&mut self, frame: AutoAdvanceFrame<'_>) {
        self.held_bars += frame.delta;
        if self.outgoing.is_some() {
            return;
        }
        let plan = self.resolve_hold_plan(frame.beat, frame.at, frame.auto, frame.jumped);
        self.active_hold_bars = plan.hold_bars;
        self.active_push_bars = plan.push_bars;
        self.swap_dissolve = plan.dissolve;
        self.direct_landscape_next = plan.direct_landscape;
        self.plan_semantic_landscape(&frame, plan);
        let next = self.next_trip_preset();
        self.swap_bar = plan.swap.filter(|_| next != self.current);
        let Some(swap) = self.swap_bar else {
            return;
        };
        if frame.at.bar < swap - plan.dissolve * 0.5 - 0.001 {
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
        if self.passage() == Passage::OutOfTunnel {
            let span = if frame.auto.sections && frame.beat.has_sections {
                plan.push_bars
            } else {
                push_bars_for_hold(hold_bars_for(self.current, self.cadence) as f32)
            };
            self.active_push_bars = span;
            let initial_push = ((middle + span - frame.at.bar) / span).max(0.0);
            self.incoming_pull = IncomingPull::Phrase { swap: middle };
            self.shot = Shot {
                push: initial_push,
                push_rate: 0.0,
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
    fn update_incoming_pull(&mut self, at: Moment, dt: f32) -> bool {
        match self.incoming_pull {
            IncomingPull::None => false,
            IncomingPull::FromBlend => self.update_blend_pull(dt),
            IncomingPull::Phrase { swap } => self.update_phrase_pull(swap, at, dt),
        }
    }

    fn update_blend_pull(&mut self, dt: f32) -> bool {
        if self.outgoing.is_none() {
            self.incoming_pull = IncomingPull::None;
            return false;
        }
        let push = ((1.0 - self.blend) * 2.0).max(0.0);
        self.shot = pushed(self.shot, push, dt);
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

    fn update_phrase_pull(&mut self, swap: f32, at: Moment, dt: f32) -> bool {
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
        self.shot = pushed(self.shot, push, dt);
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
        if self.update_incoming_pull(at, dt) {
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
            self.shot = pushed(self.shot, push, dt);
            self.light = phrase_light(self.active_hold_bars, span, swap, at);
        } else {
            self.shot = pushed(self.shot, relaxed(self.shot.push, dt), dt);
            self.light = fading(self.light, dt);
        }
    }

    /// The same for the preset that is leaving.
    fn update_outgoing_camera(&mut self, outgoing: usize, at: Moment) {
        let dt = self.last_dt as f32;
        match self.outgoing_push {
            OutgoingPush::Hold => self.outgoing_shot.push_rate = 0.0,
            OutgoingPush::Phrase { swap } => {
                let span = self.outgoing_push_bars;
                let push = ((at.bar - (swap - span)) / span).max(0.0);
                self.outgoing_shot = pushed(self.outgoing_shot, push, dt);
                if gate_of(outgoing).is_some() && self.passage() == Passage::IntoGate {
                    self.outgoing_light = phrase_light(self.outgoing_hold_bars, span, swap, at);
                }
            }
            OutgoingPush::FromBlend { from } => {
                let push = from + (1.0 - from) * self.blend * 2.0;
                self.outgoing_shot = pushed(self.outgoing_shot, push, dt);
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
