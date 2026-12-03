//! The edit of Party mode: which preset shows, when it changes, and where
//! the camera stands on a landscape.
//!
//! Auto-advance tours landscapes and tunnels in turn. Each swap has its
//! midpoint on a downbeat of the half-cadence grid. Before a swap, a landscape
//! lights its Realm Gate and the camera pushes into it in one curve; the
//! tunnel then shows inside the opening, which grows past the frame. Leaving a
//! tunnel reverses the motion: the tunnel contracts into the next landscape's
//! glowing Realm Gate as the camera pulls back to the full painting.

use super::shaders::{GATE_CYCLE, LANDSCAPE_CYCLE, PRESET_COUNT, PRESETS, PresetKind, RealmGate};
use mixjam_techno::application::analysis::BeatClock;
use std::time::Instant;

/// Bars at the end of a landscape's hold over which the camera pushes into
/// its Realm Gate.
const GATE_PUSH_BARS: f32 = 2.0;
/// Seconds over which a switch by hand morphs between scenes while stopped.
const MANUAL_TRANSITION_SEC: f32 = 6.0;
/// Bars of a switch by hand while the song plays: eight beats.
const MANUAL_TRANSITION_BARS: f32 = 2.0;
/// Seconds of the dissolve that follows a switch which interrupts another one.
const CATCH_UP_SEC: f32 = 1.0;
/// A swap may come this many bars early to reach the grid, so a first frame
/// that is a little late does not cost a whole grid step.
const GRID_SLACK_BARS: f32 = 0.25;
/// The share of the screen's height that a gate's opening fills at the swap.
const GATE_FILL: f32 = 0.8;
/// The least and the most zoom that the push aims at.
const FILL_ZOOM: (f32, f32) = (2.0, 12.0);
/// The most zoom, which the push can reach after the swap.
const MAX_ZOOM: f32 = 16.0;
/// How far the camera drifts forward after it arrives, and over how many bars.
const ARRIVAL_DRIFT: f32 = 0.08;
const ARRIVAL_DRIFT_BARS: f32 = 1.5;
/// What the camera and the gate light lose per second when nothing drives them.
const RELAX_PER_SEC: f32 = 0.85;

#[derive(Clone, Copy, Debug)]
pub(super) struct AutoAdvanceConfig {
    pub(super) enabled: bool,
    pub(super) bars: u32,
}

/// How the outgoing and the incoming picture meet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Passage {
    #[default]
    Morph,
    /// The incoming picture shows inside the outgoing landscape's gate.
    IntoGate,
    /// The outgoing tunnel contracts into the incoming landscape's glowing
    /// Realm Gate as the camera pulls back out of it.
    OutOfTunnel,
}

/// The camera's state on one preset.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Shot {
    /// The push into the gate: 0 holds the whole painting, 1 is at the swap,
    /// and it keeps going while the swap's second half plays.
    pub(super) push: f32,
    /// How fast `push` grows, per second, for the motion blur.
    pub(super) push_rate: f32,
    /// Bars of forward drift since the camera arrived.
    pub(super) drift_bars: f32,
}

/// The light of one preset's gate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct GateLight {
    /// How open the portal is, 0 to 1.
    pub(super) lit: f32,
    /// Beats since the gate ignited; below zero when it has not.
    pub(super) burst_age: f32,
    /// The faint shimmer on downbeats before the ignition.
    pub(super) shimmer: f32,
}

impl Default for GateLight {
    fn default() -> Self {
        Self {
            lit: 0.0,
            burst_age: -1.0,
            shimmer: 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum TransitionKind {
    /// A morph over `bars` bars of the song from the bar position `start`.
    Bars { start: f32, bars: f32 },
    /// A morph over `duration` seconds.
    Timed { elapsed: f32, duration: f32 },
}

/// What moves the outgoing preset's camera during a transition.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum OutgoingPush {
    #[default]
    Hold,
    /// The push of an auto swap, whose midpoint is the bar `swap`.
    Phrase { swap: f32 },
    /// A push by hand, from where it stood, that arrives at the swap's middle.
    FromBlend { from: f32 },
}

/// What moves the incoming preset's camera as it emerges from a tunnel.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum IncomingPull {
    #[default]
    None,
    /// The pull-out of an auto swap, whose midpoint is the bar `swap`.
    Phrase { swap: f32 },
    /// A pull-out by hand, moving from zoomed into the gate to rest over the blend.
    FromBlend,
}

/// The song's place for one frame.
#[derive(Clone, Copy)]
struct Moment {
    bar: f32,
    beat_phase: f32,
    bar_phase: f32,
    playing: bool,
}

impl Moment {
    fn of(beat: &BeatClock, playing: bool) -> Self {
        let bar_phase = beat.bar_phase.clamp(0.0, 1.0);
        Self {
            bar: beat.bar_index as f32 + bar_phase,
            beat_phase: beat.beat_phase.clamp(0.0, 1.0),
            bar_phase,
            playing,
        }
    }

    /// Beats since the song's start.
    fn beat(self) -> u32 {
        (self.bar * 4.0).floor() as u32
    }
}

pub(super) struct PartySequencer {
    time_sec: f64,
    pub(super) last_frame: Option<Instant>,
    /// The length of the last frame, in seconds.
    pub(super) last_dt: f64,
    /// Unclamped elapsed time for wall-clock transitions.
    pub(super) last_elapsed_dt: f64,
    /// The rate of the shader clock in the last frame.
    pub(super) last_speed: f64,
    /// Frames drawn, which seed the grain.
    pub(super) frames: u32,
    pub(super) current: usize,
    pub(super) outgoing: Option<usize>,
    pub(super) outgoing_snapshot_id: Option<u64>,
    snapshot_serial: u64,
    transition: Option<TransitionKind>,
    pub(super) blend: f32,
    cadence: u32,
    last_bar: Option<f32>,
    /// Bars since the swap that brought in the current preset; below zero
    /// until that swap's midpoint.
    held_bars: f32,
    /// Where the next auto swap has its midpoint.
    swap_bar: Option<f32>,
    pub(super) shot: Shot,
    pub(super) light: GateLight,
    pub(super) outgoing_shot: Shot,
    pub(super) outgoing_light: GateLight,
    outgoing_push: OutgoingPush,
    incoming_pull: IncomingPull,
    /// A preset picked by hand that waits for the next beat, and the beat on
    /// which it was picked.
    pending: Option<(usize, u32)>,
    auto_playing: bool,
    last_landscape: Option<usize>,
    last_gate: Option<usize>,
}

impl Default for PartySequencer {
    fn default() -> Self {
        Self {
            time_sec: 0.0,
            last_frame: None,
            last_dt: 0.016,
            last_elapsed_dt: 0.016,
            last_speed: 0.0,
            frames: 0,
            current: 0,
            outgoing: None,
            outgoing_snapshot_id: None,
            snapshot_serial: 0,
            transition: None,
            blend: 1.0,
            cadence: 16,
            last_bar: None,
            held_bars: 0.0,
            swap_bar: None,
            shot: Shot::default(),
            light: GateLight::default(),
            outgoing_shot: Shot::default(),
            outgoing_light: GateLight::default(),
            outgoing_push: OutgoingPush::Hold,
            incoming_pull: IncomingPull::None,
            pending: None,
            auto_playing: false,
            last_landscape: None,
            last_gate: None,
        }
    }
}

fn kind_of(preset: usize) -> PresetKind {
    PRESETS[preset % PRESET_COUNT].kind
}

pub(super) fn gate_of(preset: usize) -> Option<RealmGate> {
    PRESETS[preset % PRESET_COUNT].gate
}

fn hold_bars_for(preset: usize, cadence: u32) -> u32 {
    let base = cadence.max(1);
    match kind_of(preset) {
        PresetKind::Landscape => base,
        PresetKind::Gate => (base / 2).max(1),
    }
}

/// The length of an auto swap's morph: one bar, and half a bar at the
/// shortest cadence.
fn dissolve_bars(cadence: u32) -> f32 {
    if cadence <= 8 { 0.5 } else { 1.0 }
}

fn push_bars(preset: usize, cadence: u32) -> f32 {
    let hold = hold_bars_for(preset, cadence);
    GATE_PUSH_BARS.min(hold.saturating_sub(1) as f32).max(1.0)
}

fn next_in_cycle(cycle: &[usize], last: Option<usize>) -> usize {
    match last.and_then(|prev| cycle.iter().position(|&id| id == prev)) {
        Some(pos) => cycle[(pos + 1) % cycle.len()],
        None => cycle[0],
    }
}

pub(super) fn smoothstep(low: f32, high: f32, x: f32) -> f32 {
    let t = ((x - low) / (high - low).max(1e-5)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A gate's light at the song's place, for a swap with its midpoint at
/// `swap`: a faint shimmer on downbeats from the middle of the hold, then the
/// ignition on the downbeat one bar before the push.
fn phrase_light(preset: usize, cadence: u32, swap: f32, at: Moment) -> GateLight {
    let ignite = swap - push_bars(preset, cadence) - 1.0;
    let middle = swap - hold_bars_for(preset, cadence) as f32 * 0.5;
    if at.bar >= ignite {
        let age = (at.bar - ignite) * 4.0;
        let pulse = 0.82 + 0.18 * (-at.beat_phase * 6.0).exp();
        GateLight {
            lit: (1.0 - (-age * 1.5).exp()) * pulse,
            burst_age: age,
            shimmer: 0.0,
        }
    } else if at.bar >= middle {
        GateLight {
            shimmer: 0.14 * (-at.bar_phase * 4.0).exp(),
            ..GateLight::default()
        }
    } else {
        GateLight::default()
    }
}

/// A gate's light as the camera emerges from a tunnel through it, for a swap
/// with its midpoint at `swap`: lit while pulling back, a shockwave burst on
/// crossing `swap`, then a one-bar cool-down after the pull-out finishes.
fn arrival_light(preset: usize, cadence: u32, swap: f32, at: Moment) -> GateLight {
    let pull_end = swap + push_bars(preset, cadence);
    let cool_end = pull_end + 1.0;
    if at.bar >= cool_end {
        return GateLight::default();
    }
    let pulse = 0.82 + 0.18 * (-at.beat_phase * 6.0).exp();
    let lit = if at.bar <= pull_end {
        pulse
    } else {
        (1.0 - smoothstep(pull_end, cool_end, at.bar)) * pulse
    };
    let burst_age = if at.bar >= swap {
        (at.bar - swap) * 4.0
    } else {
        -1.0
    };
    GateLight {
        lit,
        burst_age,
        shimmer: 0.0,
    }
}

fn relaxed(value: f32, dt: f32) -> f32 {
    (value - dt * RELAX_PER_SEC).max(0.0)
}

fn fading(light: GateLight, dt: f32) -> GateLight {
    GateLight {
        lit: relaxed(light.lit, dt),
        burst_age: -1.0,
        shimmer: relaxed(light.shimmer, dt),
    }
}

/// `shot` with its push moved to `push`, and the rate of that move.
fn pushed(shot: Shot, push: f32, dt: f32) -> Shot {
    Shot {
        push,
        push_rate: ((push - shot.push).abs() / dt.max(0.001)).clamp(0.0, 2.0),
        drift_bars: shot.drift_bars,
    }
}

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
            PresetKind::Landscape => self.last_landscape = Some(idx),
            PresetKind::Gate => self.last_gate = Some(idx),
        }
    }

    fn next_trip_preset(&self) -> usize {
        match kind_of(self.current) {
            PresetKind::Landscape => next_in_cycle(&GATE_CYCLE, self.last_gate),
            PresetKind::Gate => next_in_cycle(&LANDSCAPE_CYCLE, self.last_landscape),
        }
    }

    /// The preset that is likely to show next, to load ahead of its swap.
    pub(super) fn upcoming(&self) -> Option<usize> {
        self.pending
            .map(|(preset, _)| preset)
            .or_else(|| self.auto_playing.then(|| self.next_trip_preset()))
    }

    pub(super) fn passage(&self) -> Passage {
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
    pub(super) fn tunnel_tint(&self, color: impl Fn(usize) -> [f32; 3]) -> [f32; 3] {
        if kind_of(self.current) == PresetKind::Landscape {
            return color(self.current);
        }
        let next = next_in_cycle(&LANDSCAPE_CYCLE, self.last_landscape);
        let from = color(self.last_landscape.unwrap_or(next));
        let to = color(next);
        let hold = hold_bars_for(self.current, self.cadence) as f32;
        let k = (self.held_bars / hold).clamp(0.0, 1.0);
        std::array::from_fn(|i| from[i] + (to[i] - from[i]) * k)
    }

    pub(super) fn jump_to(&mut self, preset: usize) {
        self.current = preset % PRESET_COUNT;
        self.clear_transition();
        self.incoming_pull = IncomingPull::None;
        self.shot = Shot::default();
        self.light = GateLight::default();
        self.held_bars = 0.0;
        self.swap_bar = None;
        self.pending = None;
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
        if out_of_tunnel {
            self.incoming_pull = IncomingPull::FromBlend;
            self.shot = Shot {
                push: 2.0,
                push_rate: 0.0,
                drift_bars: 0.0,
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
        self.pending = None;
        self.sync_trip_cursors(next);
    }

    pub(super) fn advance_time(&mut self, now: Instant, energy: f32) -> f64 {
        let elapsed = self
            .last_frame
            .map_or(0.016, |prev| now.duration_since(prev).as_secs_f64())
            .max(0.0);
        self.last_frame = Some(now);
        self.step_time(elapsed.clamp(0.001, 0.1), elapsed, energy)
    }

    /// Advance the shader clock by an exact offline frame step `dt`, in seconds.
    pub(super) fn advance_time_dt(&mut self, dt: f64, energy: f32) -> f64 {
        self.step_time(dt.max(0.001), dt, energy)
    }

    fn step_time(&mut self, dt: f64, elapsed: f64, energy: f32) -> f64 {
        let speed = 0.20 + 2.40 * f64::from(energy.clamp(0.0, 1.5));
        self.time_sec += dt * speed;
        self.last_dt = dt;
        self.last_elapsed_dt = elapsed;
        self.last_speed = speed;
        self.frames = self.frames.wrapping_add(1);
        self.time_sec
    }

    pub(super) fn update_beat(
        &mut self,
        preset: &mut usize,
        auto_advance: AutoAdvanceConfig,
        opts_changed: &mut bool,
        beat: &BeatClock,
        playing_mix: bool,
    ) {
        let at = Moment::of(beat, playing_mix);
        let delta = self.bars_passed(at);
        self.cadence = auto_advance.bars.max(1);
        self.auto_playing = playing_mix && auto_advance.enabled;
        let before_choice = self.current;
        self.take_choice(*preset % PRESET_COUNT, at);
        self.start_pending(at);
        if let Some(TransitionKind::Bars { start, bars }) = self.transition
            && at.playing
            && (at.bar < start - 0.01 || at.bar >= start + bars)
        {
            self.clear_transition();
        }
        if self.auto_playing && self.pending.is_none() {
            self.step_auto_advance(preset, opts_changed, at, delta);
        }
        self.advance_transition(at, self.current == before_choice);
        self.update_cameras(at, delta);
    }

    /// Bars since the last frame of a playing song. A seek counts as one bar,
    /// however far it goes.
    fn bars_passed(&mut self, at: Moment) -> f32 {
        if !at.playing {
            self.last_bar = None;
            return 0.0;
        }
        let delta = self.last_bar.map_or(0.0, |last| at.bar - last);
        self.last_bar = Some(at.bar);
        if !(-0.001..=1.5).contains(&delta) {
            return 1.0;
        }
        delta.max(0.0)
    }

    /// React to the preset that the options ask for.
    fn take_choice(&mut self, wanted: usize, at: Moment) {
        let heading = self.pending.map_or(self.current, |(preset, _)| preset);
        if wanted == heading {
            return;
        }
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

    fn step_auto_advance(
        &mut self,
        preset: &mut usize,
        opts_changed: &mut bool,
        at: Moment,
        delta: f32,
    ) {
        self.held_bars += delta;
        let hold = hold_bars_for(self.current, self.cadence) as f32;
        let grid = (self.cadence / 2).max(1) as f32;
        let remaining = hold - self.held_bars;
        let swap = ((at.bar + remaining - GRID_SLACK_BARS) / grid).ceil() * grid;
        self.swap_bar = Some(swap);
        let dissolve = dissolve_bars(self.cadence);
        if self.outgoing.is_some() || at.bar < swap - dissolve * 0.5 - 0.001 {
            return;
        }
        // A swap that is already past, after a seek, starts here.
        let start = if at.bar < swap + dissolve * 0.5 {
            swap - dissolve * 0.5
        } else {
            at.bar
        };
        let middle = start + dissolve * 0.5;
        self.start_transition(
            self.next_trip_preset(),
            TransitionKind::Bars {
                start,
                bars: dissolve,
            },
        );
        self.outgoing_push = OutgoingPush::Phrase { swap: middle };
        if self.passage() == Passage::OutOfTunnel {
            let span = push_bars(self.current, self.cadence);
            let initial_push = ((middle + span - at.bar) / span).max(0.0);
            self.incoming_pull = IncomingPull::Phrase { swap: middle };
            self.shot = Shot {
                push: initial_push,
                push_rate: 0.0,
                drift_bars: 0.0,
            };
            self.light = arrival_light(self.current, self.cadence, middle, at);
        }
        self.held_bars = at.bar - middle;
        *preset = self.current;
        *opts_changed = true;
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
        let span = push_bars(self.current, self.cadence);
        let in_window = (swap - 1.5..swap + span + 1.0).contains(&at.bar);
        if !at.playing || self.pending.is_some() || !in_window {
            self.incoming_pull = IncomingPull::None;
            return false;
        }
        let push = ((swap + span - at.bar) / span).max(0.0);
        let departure_push = self.swap_bar.map_or(0.0, |next_swap| {
            ((at.bar - (next_swap - span)) / span).max(0.0)
        });
        if self.auto_playing
            && self.outgoing.is_none()
            && departure_push > 0.0
            && departure_push >= push
        {
            self.incoming_pull = IncomingPull::None;
            return false;
        }
        self.shot = pushed(self.shot, push, dt);
        self.light = arrival_light(self.current, self.cadence, swap, at);
        true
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
                && gate_of(self.current).is_some()
        });
        if let Some(swap) = swap {
            let span = push_bars(self.current, self.cadence);
            let push = ((at.bar - (swap - span)) / span).max(0.0);
            self.shot = pushed(self.shot, push, dt);
            self.light = phrase_light(self.current, self.cadence, swap, at);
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
                let span = push_bars(outgoing, self.cadence);
                let push = ((at.bar - (swap - span)) / span).max(0.0);
                self.outgoing_shot = pushed(self.outgoing_shot, push, dt);
                if gate_of(outgoing).is_some() {
                    self.outgoing_light = phrase_light(outgoing, self.cadence, swap, at);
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

/// Where the camera stands on a backdrop.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Camera {
    /// The centre of the view, in backdrop UV.
    pub(super) center: [f32; 2],
    pub(super) zoom: f32,
    /// How much the zoom's logarithm grows per second.
    pub(super) zoom_rate: f32,
}

/// A gate as it shows on the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct ScreenGate {
    /// Screen UV, `y` from the bottom.
    pub(super) center: [f32; 2],
    /// Half width and half height, in screen heights.
    pub(super) half: [f32; 2],
}

/// The share of the backdrop that covers a view at zoom 1, as the shaders'
/// `backdrop_cover` gives it.
fn cover(view: [f32; 2], backdrop: [f32; 2]) -> [f32; 2] {
    let view_aspect = view[0].max(1.0) / view[1].max(1.0);
    let image_aspect = backdrop[0].max(1.0) / backdrop[1].max(1.0);
    if view_aspect > image_aspect {
        [1.0, image_aspect / view_aspect.max(1e-4)]
    } else {
        [view_aspect / image_aspect.max(1e-4), 1.0]
    }
}

/// The camera for a shot: the whole painting at rest, a drift forward after
/// an arrival, and the push whose zoom grows evenly in its logarithm until
/// the opening fills the frame. The view's centre moves to the gate, and it
/// keeps the gate on the screen when the window is narrow.
pub(super) fn camera(
    gate: Option<RealmGate>,
    view: [f32; 2],
    backdrop: [f32; 2],
    shot: Shot,
) -> Camera {
    let Some(gate) = gate else {
        return Camera {
            center: [0.5, 0.5],
            zoom: 1.0,
            zoom_rate: 0.0,
        };
    };
    let span = cover(view, backdrop);
    let fill = (GATE_FILL * span[1] / (2.0 * gate.half[1])).clamp(FILL_ZOOM.0, FILL_ZOOM.1);
    let drift = 1.0 + ARRIVAL_DRIFT * (1.0 - (-shot.drift_bars / ARRIVAL_DRIFT_BARS).exp());
    let reach = (fill.ln() - drift.ln()).max(0.0);
    let push = shot.push.max(0.0);
    let log_zoom = drift.ln() + reach * push * push;
    let zoom = log_zoom.min(MAX_ZOOM.ln()).exp();
    let zoom_rate = if log_zoom < MAX_ZOOM.ln() {
        reach * 2.0 * push * shot.push_rate
    } else {
        0.0
    };
    let pan = smoothstep(1.0, 2.3, zoom);
    let center = std::array::from_fn(|i| {
        let visible = span[i] / zoom;
        let low = visible * 0.5;
        let high = (1.0 - low).max(low);
        let reach = visible * 0.42;
        let rest = 0.5_f32
            .clamp(gate.uv[i] - reach, gate.uv[i] + reach)
            .clamp(low, high);
        (rest + (gate.uv[i] - rest) * pan).clamp(low, high)
    });
    Camera {
        center,
        zoom,
        zoom_rate,
    }
}

/// Where `gate` shows for `camera`.
pub(super) fn screen_gate(
    gate: RealmGate,
    camera: Camera,
    view: [f32; 2],
    backdrop: [f32; 2],
) -> ScreenGate {
    let span = cover(view, backdrop);
    ScreenGate {
        center: std::array::from_fn(|i| {
            (gate.uv[i] - camera.center[i]) * camera.zoom / span[i] + 0.5
        }),
        half: gate.half.map(|half| half * camera.zoom / span[1]),
    }
}

#[cfg(test)]
#[path = "sequencer_tests.rs"]
mod tests;
