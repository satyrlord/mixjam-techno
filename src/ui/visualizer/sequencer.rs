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

/// Fallback bar cadence when `Sections` mode runs on a song without sections.
const DEFAULT_SECTION_FALLBACK_BARS: u32 = 16;
/// Minimum section length (in bars) that fits a full Realm Gate + wormhole cycle.
const MIN_WORMHOLE_SECTION_BARS: f32 = 6.0;
/// Shortest clock speed during deep fade-in or fade-out near silence.
const FADE_MIN_SPEED: f64 = 0.04;
/// Idle ambient clock speed when visible and silent or stopped.
const IDLE_SPEED: f64 = 0.20;

#[derive(Clone, Copy, Debug)]
pub(super) struct AutoAdvanceConfig {
    pub(super) enabled: bool,
    pub(super) sections: bool,
    pub(super) bars: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FadeKind {
    In,
    Out,
}

/// Timing parameters for the current hold (landscape or tunnel).
#[derive(Clone, Copy, Debug)]
struct HoldPlan {
    swap: Option<f32>,
    hold_bars: f32,
    dissolve: f32,
    push_bars: f32,
    direct_landscape: bool,
}

struct MotionFrame<'a> {
    dt: f64,
    elapsed: f64,
    drive: f32,
    smoothness: f32,
    level: f32,
    beat: &'a BeatClock,
    playing_mix: bool,
}

struct AutoAdvanceFrame<'a> {
    preset: &'a mut usize,
    opts_changed: &'a mut bool,
    beat: &'a BeatClock,
    auto: AutoAdvanceConfig,
    at: Moment,
    delta: f32,
    jumped: bool,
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
    swap_dissolve: f32,
    active_hold_bars: f32,
    active_push_bars: f32,
    outgoing_hold_bars: f32,
    outgoing_push_bars: f32,
    direct_landscape_next: bool,
    smoothed_speed: f64,
    smoothed_level: f32,
    opening_settled: bool,
    was_playing: bool,
    pub(super) fade_visibility: f32,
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
            swap_dissolve: 1.0,
            active_hold_bars: 16.0,
            active_push_bars: GATE_PUSH_BARS,
            outgoing_hold_bars: 16.0,
            outgoing_push_bars: GATE_PUSH_BARS,
            direct_landscape_next: false,
            smoothed_speed: IDLE_SPEED,
            smoothed_level: 0.0,
            opening_settled: false,
            was_playing: false,
            fade_visibility: 1.0,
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

fn push_bars_for_hold(hold_bars: f32) -> f32 {
    GATE_PUSH_BARS.min((hold_bars - 1.0).max(1.0)).max(1.0)
}

fn section_wormhole_bars(section_len: f32) -> f32 {
    if section_len >= 24.0 {
        8.0
    } else if section_len >= 12.0 {
        4.0
    } else {
        2.0
    }
}

fn section_fade_kind(
    name: Option<&str>,
    section_index: Option<usize>,
    is_last: bool,
) -> Option<FadeKind> {
    let compact: String = name?
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect();
    if compact.contains("fadein") {
        Some(FadeKind::In)
    } else if compact.contains("fadeout") {
        Some(FadeKind::Out)
    } else if compact.contains("fade") {
        let closing = is_last && section_index.is_some_and(|idx| idx > 0);
        Some(if closing { FadeKind::Out } else { FadeKind::In })
    } else {
        None
    }
}

fn explicit_section_fade(kind: FadeKind, beat: &BeatClock, bar: f32, level: f32) -> f32 {
    let start = beat.section_start_bar.unwrap_or(0.0);
    let end = beat
        .next_section_bar
        .or(beat.song_end_bar)
        .unwrap_or(start + 8.0);
    let len = (end - start).max(1.0);
    let t = smoothstep(0.0, 1.0, ((bar - start) / len).clamp(0.0, 1.0));
    let audio = smoothstep(0.004, 0.22, level);
    match kind {
        FadeKind::In => (t * 0.72 + audio * 0.28).clamp(0.0, 1.0),
        FadeKind::Out => {
            let timeline = 1.0 - t;
            timeline.min((timeline * 0.65 + audio * 0.35).max(timeline * 0.45))
        }
    }
}

fn closing_fade_target(beat: &BeatClock, bar: f32, level: f32) -> Option<f32> {
    let end = beat.song_end_bar?;
    let audio = smoothstep(0.004, 0.20, level);
    if beat.closing_fade_bars > 0.0 {
        let start = (end - beat.closing_fade_bars).max(0.0);
        if bar < start {
            return None;
        }
        let ramp = 1.0 - smoothstep(start, end, bar);
        // Keep both ends of the envelope continuous as the sound level varies.
        return Some(ramp * (1.0 - 0.25 * (1.0 - audio) * (1.0 - ramp)));
    }
    let outro = 4.0_f32.min((end * 0.20).max(2.0));
    if bar < end - outro {
        return None;
    }
    let tail = (outro * 0.5).clamp(1.0, 2.0);
    let tail_ramp = 1.0 - smoothstep(end - tail, end, bar);
    let quiet_fade = 0.15 + 0.85 * audio;
    Some((tail_ramp * quiet_fade).clamp(0.0, 1.0))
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
fn phrase_light(hold_bars: f32, push_span: f32, swap: f32, at: Moment) -> GateLight {
    let ignite = swap - push_span - 1.0;
    let middle = swap - hold_bars * 0.5;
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
/// crossing `swap`, then a cool-down after the pull-out finishes.
fn arrival_light(push_span: f32, swap: f32, at: Moment) -> GateLight {
    let pull_end = swap + push_span;
    let cool = if push_span < GATE_PUSH_BARS { 0.5 } else { 1.0 };
    let cool_end = pull_end + cool;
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
        if self.direct_landscape_next {
            return next_in_cycle(&LANDSCAPE_CYCLE, self.last_landscape);
        }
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
        let hold = self.active_hold_bars.max(1.0);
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
        self.outgoing_hold_bars = self.active_hold_bars;
        self.outgoing_push_bars = self.active_push_bars;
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
        self.direct_landscape_next = false;
        self.pending = None;
        self.sync_trip_cursors(next);
    }

    #[cfg(test)]
    pub(super) fn advance_time(&mut self, now: Instant, energy: f32) -> f64 {
        let elapsed = self.elapsed_since(now);
        self.step_time(elapsed.clamp(0.001, 0.1), elapsed, energy)
    }

    /// Advance the shader clock by an exact offline frame step `dt`, in seconds.
    #[cfg(test)]
    pub(super) fn advance_time_dt(&mut self, dt: f64, energy: f32) -> f64 {
        self.step_time(dt.max(0.001), dt, energy)
    }

    /// Advance live fade visibility and smoothness-matched shader time.
    pub(super) fn advance_live_motion(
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
    pub(super) fn advance_offline_motion(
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

    fn fade_target(&mut self, beat: &BeatClock, bar: f32) -> f32 {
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

    pub(super) fn update_beat(
        &mut self,
        preset: &mut usize,
        auto_advance: AutoAdvanceConfig,
        opts_changed: &mut bool,
        beat: &BeatClock,
        playing_mix: bool,
    ) {
        let at = Moment::of(beat, playing_mix);
        let (delta, jumped) = self.bars_passed(at);
        self.cadence = if auto_advance.sections {
            DEFAULT_SECTION_FALLBACK_BARS
        } else {
            auto_advance.bars.max(1)
        };
        self.auto_playing = playing_mix && auto_advance.enabled;
        if jumped {
            self.swap_bar = None;
        }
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
        self.swap_bar = plan.swap;
        self.swap_dissolve = plan.dissolve;
        self.direct_landscape_next = plan.direct_landscape;
        let Some(swap) = plan.swap else {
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
            self.next_trip_preset(),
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
