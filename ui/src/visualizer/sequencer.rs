//! The edit of Party mode: which preset shows, when it changes, and where
//! the camera stands on a landscape.
//!
//! Auto-advance tours landscapes and tunnels in turn. Each swap has its
//! midpoint on a downbeat of the half-cadence grid. Before a swap, a landscape
//! lights its Realm Gate and the camera pushes into it in one curve; the
//! tunnel then shows inside the opening, which grows past the frame. Leaving a
//! tunnel reverses the motion: the tunnel contracts into the next landscape's
//! glowing Realm Gate as the camera pulls back to the full painting.

use super::semantic::{SemanticContext, SemanticPlan, same_sample_map};
use super::shaders::{
    ABSTRACT_3D_CYCLE, GATE_CYCLE, GATE_MASK, LANDSCAPE_CYCLE, LANDSCAPE_MASK, PRESET_COUNT,
    PRESETS, PresetKind, RealmGate, all_landscapes_excluded, mixed_destinations, voyage,
};
use mixjam_techno::application::SampleTrackMap;
use mixjam_techno::application::analysis::BeatClock;
use mixjam_techno::application::options::{PartyCadence, PartyVoyage, VisualizerOptions};
use std::sync::Arc;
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
const FILL_ZOOM: (f32, f32) = (2.0, 18.0);
/// The most zoom, which the push can reach after the swap.
const MAX_ZOOM: f32 = 20.0;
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
/// Normalized tunnel cruise floor during silence/ambient passages.
const TRAVEL_IDLE_NORM: f64 = 0.08;
/// Peak tunnel travel clock rate matching the previous baseline max speed.
const MAX_TRAVEL_RATE: f64 = 2.40;
/// Idle per-band ornament rotation rates `[bass, low_mid, high_mid, treble]`.
const BAND_PHASE_BASE: [f64; 4] = [0.10, 0.12, 0.14, 0.16];
/// Peak audio-reactive phase gains `[bass, low_mid, high_mid, treble]`.
const BAND_PHASE_GAIN: [f64; 4] = [1.15, 1.45, 1.85, 2.40];

#[derive(Clone, Copy, Debug)]
pub(super) struct AutoAdvanceConfig {
    pub(super) enabled: bool,
    pub(super) cadence: PartyCadence,
    /// Bit `1 << preset` skips that preset during auto-advance cycles.
    pub(super) excluded_mask: u128,
    /// Match destinations and passages by tags, mood and motion.
    pub(super) semantic: bool,
}

impl AutoAdvanceConfig {
    pub(super) fn match_scenes(opts: &VisualizerOptions, excluded: u128) -> bool {
        opts.party_auto_advance
            && (opts.party_voyage == PartyVoyage::Semantic
                || (all_landscapes_excluded(excluded)
                    && opts.party_auto_advance_cadence() == PartyCadence::Semantic))
    }

    fn follows_sections(self, beat: &BeatClock) -> bool {
        self.cadence == PartyCadence::Sections && beat.has_sections
    }

    pub(super) fn needs_director(self) -> bool {
        self.enabled && (self.semantic || self.cadence == PartyCadence::Semantic)
    }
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
    semantic: Option<SemanticContext<'a>>,
}

#[derive(Default)]
enum SemanticOpening {
    #[default]
    Pending,
    Explicit,
    Synced,
    Matched(Option<Arc<SampleTrackMap>>, usize),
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
    /// Bars of forward drift since the camera arrived.
    pub(super) drift_bars: f32,
    /// Ambient 2.5D breathing weight: 0 when stopped, 1 during live playback.
    pub(super) ambient: f32,
    /// Continuous Lissajous camera drift phase in `[0, 4*PI)`.
    pub(super) drift_phase: f32,
    /// Slowly smoothed low-frequency audio breath (`0..1`).
    pub(super) bass_breath: f32,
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
    /// Monotonic integrated tunnel travel clock (slow in ambient, capped at peak).
    pub(super) travel_sec: f64,
    pub(super) travel_rate: f64,
    pub(super) smoothed_travel_norm: f64,
    /// Monotonic per-band ornamental rotation/flow phases `[bass, low_mid, high_mid, treble]`.
    pub(super) band_phase: [f64; 4],
    pub(super) band_phase_rate: [f64; 4],
    /// Frames drawn, which seed the grain.
    pub(super) frames: u32,
    pub(super) current: usize,
    pub(super) outgoing: Option<usize>,
    pub(super) outgoing_snapshot_id: Option<u64>,
    snapshot_serial: u64,
    // Preserve each side of a transition when a manual choice interrupts a tour.
    integrated: bool,
    manual_scene: bool,
    original_requested: bool,
    outgoing_slot: Option<usize>,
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
    smoothed_bass: f32,
    ambient_phase: f32,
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
    abstract_seen: u128,
    excluded_mask: u128,
    recent_destinations: Vec<usize>,
    recent_gates: Vec<usize>,
    history: history::SceneHistory,
    direction: direction::DirectedTrip,
    semantic_timing: Option<direction::Timing>,
    semantic_plan: Option<SemanticPlan>,
    semantic_opening: SemanticOpening,
    semantic_last_bar: Option<u32>,
}

impl Default for PartySequencer {
    fn default() -> Self {
        Self {
            time_sec: 0.0,
            last_frame: None,
            last_dt: 0.016,
            last_elapsed_dt: 0.016,
            last_speed: 0.0,
            travel_sec: 0.0,
            travel_rate: TRAVEL_IDLE_NORM * MAX_TRAVEL_RATE,
            smoothed_travel_norm: TRAVEL_IDLE_NORM,
            band_phase: [0.0; 4],
            band_phase_rate: BAND_PHASE_BASE,
            frames: 0,
            current: 0,
            outgoing: None,
            outgoing_snapshot_id: None,
            snapshot_serial: 0,
            integrated: false,
            manual_scene: false,
            original_requested: false,
            outgoing_slot: None,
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
            smoothed_bass: 0.0,
            ambient_phase: 0.0,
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
            abstract_seen: 0,
            excluded_mask: 0,
            recent_destinations: Vec::new(),
            recent_gates: Vec::new(),
            history: history::SceneHistory::default(),
            direction: direction::DirectedTrip::default(),
            semantic_timing: None,
            semantic_plan: None,
            semantic_opening: SemanticOpening::Pending,
            semantic_last_bar: None,
        }
    }
}

fn kind_of(preset: usize) -> PresetKind {
    PRESETS[preset % PRESET_COUNT].kind
}

pub(super) fn gate_of(preset: usize) -> Option<RealmGate> {
    voyage::preset(preset).gate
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

pub(super) fn is_excluded(excluded_mask: u128, preset: usize) -> bool {
    preset < u128::BITS as usize && (excluded_mask & (1_u128 << preset)) != 0
}

fn next_in_cycle(cycle: &[usize], last: Option<usize>, excluded_mask: u128) -> usize {
    let start = last
        .and_then(|prev| cycle.iter().position(|&id| id == prev))
        .map_or(0, |pos| (pos + 1) % cycle.len());
    (0..cycle.len())
        .map(|offset| cycle[(start + offset) % cycle.len()])
        .find(|&id| !is_excluded(excluded_mask, id))
        .unwrap_or(cycle[start])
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

/// `shot` with its push moved to `push`.
fn pushed(shot: Shot, push: f32) -> Shot {
    Shot { push, ..shot }
}

#[path = "sequencer/abstract_tour.rs"]
mod abstract_tour;
#[path = "sequencer/clock.rs"]
mod clock;
#[path = "sequencer/cue.rs"]
mod cue;
#[path = "sequencer/direction.rs"]
mod direction;
#[path = "sequencer/history.rs"]
mod history;
#[path = "sequencer/motion.rs"]
mod motion;

/// Where the camera stands on a backdrop.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Camera {
    /// The centre of the view, in backdrop UV.
    pub(super) center: [f32; 2],
    pub(super) zoom: f32,
    /// Signed particle-plane parallax (`xy`), ambient sway weight (`z`), and bass breath (`w`).
    pub(super) parallax: [f32; 4],
}

/// A gate as it shows on the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct ScreenGate {
    /// Screen UV, `y` from the bottom.
    pub(super) center: [f32; 2],
    /// Local half width and half height, in screen heights, for the shader.
    pub(super) half: [f32; 2],
    /// Axis-aligned half width and half height after gate rotation.
    pub(super) bounds_half: [f32; 2],
}

/// Axis-aligned bounds of a rectangle rotated around its centre.
fn rotated_half(half: [f32; 2], tilt: f32) -> [f32; 2] {
    let (sin, cos) = tilt.sin_cos();
    let (sin, cos) = (sin.abs(), cos.abs());
    [cos * half[0] + sin * half[1], sin * half[0] + cos * half[1]]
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

fn soft_limit(value: f32, limit: f32) -> f32 {
    if limit <= 1e-6 {
        0.0
    } else {
        limit * (value / limit).tanh()
    }
}

/// Compute smooth figure-8 camera pan (`[dx, dy]`) and shader `u_parallax`
/// (`[depth_x, depth_y, sway_weight, bass_breath]`) bounded inside overscan slack.
fn ambient_parallax(shot: Shot, span: [f32; 2], zoom: f32) -> ([f32; 2], [f32; 4]) {
    let push = shot.push.max(0.0);
    let bass = shot.bass_breath.clamp(0.0, 1.0);
    let sway_weight = shot.ambient.clamp(0.0, 1.0) * (1.0 - smoothstep(0.0, 0.55, push));
    if sway_weight <= 1e-5 {
        return ([0.0, 0.0], [0.0, 0.0, 0.0, bass]);
    }
    let p = shot.drift_phase;
    let amp = sway_weight * (1.0 + 0.28 * bass);
    let raw_x = (0.0195 * p.sin() + 0.0048 * (p * 0.5 + 1.1).cos()) * amp;
    let raw_y = (0.0088 * (p + 0.6).cos() + 0.0042 * (p * 2.0 + 0.3).sin()) * amp;

    let slack = [
        ((1.0 - span[0] / zoom) * 0.5).max(0.0),
        ((1.0 - span[1] / zoom) * 0.5).max(0.0),
    ];
    let pan = [
        soft_limit(raw_x, (slack[0] * 0.46).min(0.020)),
        soft_limit(raw_y, (slack[1] * 0.46).min(0.010)),
    ];
    let depth = [
        soft_limit(raw_x * 0.95, (slack[0] * 0.36).min(0.015)),
        soft_limit(raw_y * 0.95, (slack[1] * 0.36).min(0.0075)),
    ];
    (pan, [depth[0], depth[1], sway_weight, bass])
}

/// The camera for a shot: the whole painting at rest, a smooth C1 arrival drift
/// into continuous breathing sway, and the push whose zoom grows evenly in its
/// logarithm until the opening fills the frame.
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
            parallax: [0.0; 4],
        };
    };
    let span = cover(view, backdrop);
    let rotated_half = rotated_half(gate.half, gate.tilt);
    let fill = (GATE_FILL * span[1] / (2.0 * rotated_half[1])).clamp(FILL_ZOOM.0, FILL_ZOOM.1);
    let arrival_t = shot.drift_bars.max(0.0) / ARRIVAL_DRIFT_BARS;
    let arrival_drift = ARRIVAL_DRIFT * (1.0 - (1.0 + arrival_t) * (-arrival_t).exp());
    let z_blend = smoothstep(0.0, 2.5, shot.drift_bars);
    let breath_wave = 0.5 - 0.5 * (shot.drift_phase * 0.5).cos();
    let ambient = shot.ambient.clamp(0.0, 1.0);
    let bass = shot.bass_breath.clamp(0.0, 1.0);
    let breath_zoom = 0.016 * ambient + (0.014 * breath_wave + 0.014 * bass) * ambient * z_blend;
    let drift = 1.0 + arrival_drift + breath_zoom;
    let reach = (fill.ln() - drift.ln()).max(0.0);
    let push = shot.push.max(0.0);
    let log_zoom = drift.ln() + reach * push * push;
    let zoom = log_zoom.min(MAX_ZOOM.ln()).exp();
    let (sway, parallax) = ambient_parallax(shot, span, zoom);
    let pan = smoothstep(1.0, 2.3, zoom);
    let center = std::array::from_fn(|i| {
        let visible = span[i] / zoom;
        let low = visible * 0.5;
        let high = (1.0 - low).max(low);
        let reach = visible * 0.42;
        let rest = 0.5_f32
            .clamp(gate.uv[i] - reach, gate.uv[i] + reach)
            .clamp(low, high);
        let base = rest + (gate.uv[i] - rest) * pan;
        (base + sway[i]).clamp(low, high)
    });
    Camera {
        center,
        zoom,
        parallax,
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
    let half = gate.half.map(|half| half * camera.zoom / span[1]);
    ScreenGate {
        center: std::array::from_fn(|i| {
            (gate.uv[i] - camera.center[i]) * camera.zoom / span[i] + 0.5
        }),
        half,
        bounds_half: rotated_half(half, gate.tilt),
    }
}

#[cfg(test)]
#[path = "sequencer/clock_tests.rs"]
mod clock_tests;
#[cfg(test)]
#[path = "sequencer/direction_tests.rs"]
mod direction_tests;
#[cfg(test)]
#[path = "sequencer_tests.rs"]
mod tests;
