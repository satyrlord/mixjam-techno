//! Original GLSL fragment shaders for Visualizer Party mode.
//!
//! Each preset has two passes, which are one source with two entry points.
//! `scene()` draws into the preset's feedback: it moves and fades the last
//! frame and draws the new marks over it. `comp()` puts that feedback on the
//! screen: bloom, color, and lens effects that never go back into it.

use super::{expansion_shaders, gate_shaders, realm_shaders, winter_shaders};
use mixjam_techno::application::options::PartyVoyage;
use std::sync::LazyLock;

pub(super) const PRESET_COUNT: usize = mixjam_techno::application::options::VISUALIZER_PRESETS;
const _: () = assert!(PRESET_COUNT <= u64::BITS as usize);

/// Whether a preset renders a still landscape or an animated wormhole/abstract gate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PresetKind {
    Gate,
    Landscape,
}

/// Runtime PNG color backdrop, RGBA semantic mask, and optional RGBA8 surface map
/// (`R` = occlusion depth, `G`/`B` = tangent-space normal X/Y, `A` = cavity AO).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct BackdropFiles {
    pub(super) color: &'static str,
    pub(super) mask: &'static str,
    pub(super) depth: Option<&'static str>,
}

/// The opening that a landscape's camera goes through, measured on
/// its backdrop.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct RealmGate {
    /// Gate center in OpenGL backdrop UV (`x` left->right `0..1`, `y` bottom->top `0..1`).
    pub(super) uv: [f32; 2],
    /// Half width and half height of the opening, in backdrop heights.
    pub(super) half: [f32; 2],
    /// Corner rounding of the top and of the bottom edge, as a share of the
    /// half width: 1 is a round arch, 0 a square corner.
    pub(super) round: [f32; 2],
    /// Counter-clockwise aperture rotation in radians (`0.0` for upright gates).
    pub(super) tilt: f32,
    /// Faction event-horizon glow tint (linear RGB).
    pub(super) color: [f32; 3],
    /// Radians per second that the tint turns around the grey axis.
    pub(super) hue_drift: f32,
}

pub(super) struct PartyPreset {
    pub(super) name: &'static str,
    pub(super) kind: PresetKind,
    pub(super) helpers: &'static str,
    pub(super) body: &'static str,
    pub(super) backdrop: Option<BackdropFiles>,
    pub(super) gate: Option<RealmGate>,
}

/// Gate-travel sequence of the presets that move forward like a tunnel. The
/// other abstract presets are still picked by hand.
pub(super) const GATE_CYCLE: [usize; 6] = [10, 0, 11, 3, 12, 13];

/// Narrative 4-act landscape journey touring all 44 scenes without mood whiplash:
/// daylight nature & ancient realms -> storm, sunset & nocturnal ruins ->
/// frozen north & aurora -> neon future metropolis. Every thematic voyage is an
/// order-preserving 11-scene subsequence.
pub(super) const LANDSCAPE_CYCLE: [usize; 44] = [
    15, 50, 42, 38, 46, 28, 34, 9, 47, 19, 39, 43, 26, 14, 20, 29, 24, 25, 35, 51, 30, 18, 16, 48,
    21, 7, 22, 40, 44, 17, 36, 52, 6, 8, 23, 37, 27, 31, 41, 32, 33, 45, 49, 53,
];

pub(super) const WILD_EARTH_CYCLE: [usize; 11] = [15, 50, 42, 38, 46, 28, 34, 20, 29, 24, 18];

pub(super) const ANCIENT_REALMS_CYCLE: [usize; 11] = [9, 47, 19, 39, 43, 26, 14, 25, 35, 51, 30];

pub(super) const ARCTIC_CYCLE: [usize; 11] = [16, 48, 21, 7, 22, 40, 44, 17, 36, 52, 6];

pub(super) const NEON_FUTURE_CYCLE: [usize; 11] = [8, 23, 37, 27, 31, 41, 32, 33, 45, 49, 53];

/// The manual scene menu includes every gate. Auto-advance uses GATE_CYCLE.
pub(super) fn preset_groups() -> impl Iterator<Item = (&'static str, &'static [usize])> {
    static GATES: LazyLock<Vec<usize>> = LazyLock::new(|| {
        PRESETS
            .iter()
            .enumerate()
            .filter_map(|(idx, preset)| (preset.kind == PresetKind::Gate).then_some(idx))
            .collect()
    });
    std::iter::once(("Tunnels & Abstract", GATES.as_slice())).chain(landscape_groups())
}

pub(super) fn landscape_groups() -> impl Iterator<Item = (&'static str, &'static [usize])> {
    PartyVoyage::ALL
        .into_iter()
        .filter(|voyage| !matches!(voyage, PartyVoyage::All | PartyVoyage::Semantic))
        .map(|voyage| (voyage.label(), voyage_landscapes(voyage)))
}

pub(super) fn voyage_landscapes(voyage: PartyVoyage) -> &'static [usize] {
    match voyage {
        PartyVoyage::All | PartyVoyage::Semantic => &LANDSCAPE_CYCLE,
        PartyVoyage::WildEarth => &WILD_EARTH_CYCLE,
        PartyVoyage::AncientRealms => &ANCIENT_REALMS_CYCLE,
        PartyVoyage::Arctic => &ARCTIC_CYCLE,
        PartyVoyage::NeonFuture => &NEON_FUTURE_CYCLE,
    }
}

const fn scene_mask(scenes: &[usize]) -> u64 {
    let mut mask = 0;
    let mut i = 0;
    while i < scenes.len() {
        mask |= 1_u64 << scenes[i];
        i += 1;
    }
    mask
}

pub(super) const LANDSCAPE_MASK: u64 = scene_mask(&LANDSCAPE_CYCLE);

pub(super) fn voyage_excluded_mask(voyage: PartyVoyage) -> u64 {
    if matches!(voyage, PartyVoyage::All | PartyVoyage::Semantic) {
        return 0;
    }
    LANDSCAPE_MASK & !scene_mask(voyage_landscapes(voyage))
}

/// Which of a preset's two passes a program runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pass {
    Scene,
    Comp,
}

pub(super) fn preset_fragment_source(index: usize, pass: Pass) -> String {
    let preset = &PRESETS[index % PRESET_COUNT];
    let main = match pass {
        Pass::Scene => SCENE_MAIN,
        Pass::Comp => COMP_MAIN,
    };
    let realm = if preset.helpers == expansion_shaders::HELPERS {
        realm_shaders::REALM_HELPERS
    } else {
        ""
    };
    [
        SCENE_HEADER,
        HASH_U,
        SCENE_HELPERS,
        realm,
        preset.helpers,
        preset.body,
        main,
    ]
    .concat()
}

pub(super) fn present_fragment_source() -> String {
    [PRESENT_HEADER, HASH_U, PRESENT_BODY].concat()
}

pub(super) const FULLSCREEN_VERT: &str = r#"#version 330 core
out vec2 v_uv;
void main() {
    vec2 pos = vec2((gl_VertexID & 1) * 4 - 1, (gl_VertexID & 2) * 2 - 1);
    v_uv = pos * 0.5 + 0.5;
    gl_Position = vec4(pos, 0.0, 1.0);
}
"#;

/// The passage from one preset to the next, the light of the Realm Gates,
/// and frame blending: the last composed frame stays with `u_history_weight`.
pub(super) const COMPOSE_FRAG: &str = r#"#version 330 core
in vec2 v_uv;
out vec4 frag_color;
uniform sampler2D u_tex_a;
uniform sampler2D u_tex_b;
uniform sampler2D u_history;
uniform float u_blend;
uniform float u_history_weight;
uniform float u_time;
uniform float u_aspect;
// How the two pictures meet: 0 morph, 1 into the gate of A, 2 out of the
// tunnel into B.
uniform int u_passage;
// Each side's Realm Gate on the screen: centre in UV, half size in screen
// heights (zero without a gate), corner rounding of top/bottom + tilt radians.
uniform vec2 u_gate_a_center;
uniform vec2 u_gate_a_half;
uniform vec3 u_gate_a_round;
uniform vec3 u_gate_a_col;
// x: how lit the portal is, y: beats since it ignited (below zero: never),
// z: faint shimmer, w: radial motion blur toward the gate.
uniform vec4 u_gate_a;
uniform vec2 u_gate_b_center;
uniform vec2 u_gate_b_half;
uniform vec3 u_gate_b_round;
uniform vec3 u_gate_b_col;
uniform vec4 u_gate_b;

struct Gate {
    vec2 center;
    vec2 span;
    vec3 corners;
    vec3 tint;
    vec4 state;
};

float smoother(float x) {
    x = clamp(x, 0.0, 1.0);
    return x * x * x * (x * (x * 6.0 - 15.0) + 10.0);
}

float morph_luma(vec3 c) {
    return dot(c, vec3(0.2126, 0.7152, 0.0722));
}

vec2 gate_local(vec2 d, float tilt) {
    if (abs(tilt) <= 1e-5) {
        return d;
    }
    float c = cos(tilt);
    float s = sin(tilt);
    return vec2(c * d.x + s * d.y, -s * d.x + c * d.y);
}

// Signed distance, in screen heights, to an opening with its own rounding
// at the top/bottom and optional counter-clockwise tilt (`corners.z`).
float aperture_sd(vec2 uv, vec2 center, vec2 span, vec3 corners) {
    vec2 d = gate_local((uv - center) * vec2(max(u_aspect, 0.5), 1.0), corners.z);
    float share = d.y > 0.0 ? corners.x : corners.y;
    float radius = min(share * span.x, span.y);
    vec2 q = abs(d) - (span - vec2(radius));
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - radius;
}

// A picture, smeared along the rays from `center` while the camera pushes.
vec3 shot(sampler2D tex, vec2 uv, vec2 center, float blur) {
    if (blur <= 0.0005) {
        return texture(tex, clamp(uv, 0.0, 1.0)).rgb;
    }
    vec3 sum = vec3(0.0);
    for (int i = 0; i < 8; i++) {
        float s = 1.0 - blur * (float(i) / 7.0 - 0.5);
        sum += texture(tex, clamp(center + (uv - center) * s, 0.0, 1.0)).rgb;
    }
    return sum / 8.0;
}

// The light of a gate: the portal inside the opening, its rim, the
// burst of its ignition and the faint shimmer before it.
vec3 gate_portal_glow(vec2 uv, Gate gate, out float vig_mul) {
    vig_mul = 1.0;
    float lit = clamp(gate.state.x, 0.0, 1.0);
    float age = gate.state.y;
    float shimmer = gate.state.z;
    if (gate.span.x <= 0.0001 || (lit <= 0.001 && shimmer <= 0.001 && age < 0.0)) {
        return vec3(0.0);
    }
    float size = max(gate.span.x, 0.004);
    float sd = aperture_sd(uv, gate.center, gate.span, gate.corners);
    vec2 d = gate_local((uv - gate.center) * vec2(max(u_aspect, 0.5), 1.0), gate.corners.z);
    vec2 local = d / max(gate.span, vec2(0.004));
    float rn = length(local);
    float ang = atan(local.y, rn < 1e-5 ? 1e-5 : local.x);
    float inside = 1.0 - smoothstep(-0.10 * size, 0.06 * size, sd);
    float ripple = 0.5 + 0.5 * sin(rn * 14.0 - u_time * 4.5 + sin(ang * 3.0 + u_time * 1.4));
    // Narrow strands spiral into a dark throat. Use whole turns at the angle seam.
    float twist = rn * 13.0 + ang * 3.0 - u_time * 2.4 + ripple * 1.4;
    float strand = 0.5 + 0.5 * cos(twist);
    float filament = strand * strand * strand * strand;
    float funnel = smoothstep(0.06, 0.56, rn) * inside;
    float edge = sd / (0.078 * size);
    float ring = exp(-edge * edge) * (0.92 + 0.45 * ripple);
    float aura = exp(-max(sd, 0.0) / (0.42 * size)) * (1.0 - inside) * 0.26;
    vig_mul = mix(1.0, 0.82, lit * smoothstep(0.26, 0.95, length(d)));
    // Let the photograph show through until ignition. Then hold back light
    // inside the aperture so the swirl stays visible even against snow or sky.
    vig_mul *= 1.0 - 0.97 * inside * smoothstep(0.0, 0.82, lit);
    vec3 core = mix(gate.tint, vec3(0.92, 0.97, 1.0), 0.45);
    vec3 plasma = gate.tint * gate.tint * (0.18 + 0.32 * ripple + 0.48 * filament);
    vec3 fx = (core * ring + gate.tint * aura + plasma * funnel) * lit;
    float wisp = 0.5 + 0.5 * sin(d.x / size * 5.0 + 2.0 * sin(d.y / size * 2.3 - u_time * 2.1));
    fx += gate.tint * shimmer * inside * inside * wisp;
    if (age >= 0.0) {
        float fade = exp(-age * 1.6);
        float wave = (sd - age * size * 1.4) / (0.30 * size);
        fx += (core * inside * 1.1 + gate.tint * exp(-wave * wave) * 0.9) * fade;
    }
    return fx / (1.0 + max(max(fx.r, fx.g), fx.b) * 0.45);
}

vec3 lit_by(vec3 col, vec2 uv, Gate gate) {
    float vig_mul;
    vec3 fx = gate_portal_glow(uv, gate, vig_mul);
    return clamp(col * vig_mul + fx * (1.0 - col * 0.32), 0.0, 1.0);
}

// Smooth organic curl-flow vector field for gradual optical morphing.
vec2 morph_flow(vec2 uv, float phase) {
    vec2 q = uv * vec2(3.4, 2.4);
    float a = sin(q.x + phase) * cos(q.y - phase * 0.7)
        + 0.45 * sin(q.x * 2.1 - q.y * 1.7 + phase * 1.3);
    float b = cos(q.x * 1.3 - phase * 0.8) * sin(q.y * 1.9 + phase * 0.6)
        + 0.45 * cos(q.x * 1.8 + q.y * 2.2 - phase * 1.1);
    return vec2(a, b);
}

vec3 soft_tap(sampler2D tex, vec2 uv, float spread) {
    vec2 o = vec2(spread);
    return 0.25 * (
        texture(tex, clamp(uv + vec2(o.x, o.y), 0.0, 1.0)).rgb
        + texture(tex, clamp(uv + vec2(-o.x, o.y), 0.0, 1.0)).rgb
        + texture(tex, clamp(uv + vec2(o.x, -o.y), 0.0, 1.0)).rgb
        + texture(tex, clamp(uv + vec2(-o.x, -o.y), 0.0, 1.0)).rgb
    );
}

float luma_slope(sampler2D tex, vec2 uv, vec2 step_uv) {
    return morph_luma(texture(tex, clamp(uv + step_uv, 0.0, 1.0)).rgb)
        - morph_luma(texture(tex, clamp(uv - step_uv, 0.0, 1.0)).rgb);
}

// Camera passage into A's gate: B shows only inside the opening, and the
// opening grows past the frame.
vec3 enter_gate(float raw, Gate ga, Gate gb) {
    float asp = max(u_aspect, 0.5);
    float open = smoothstep(0.55, 1.0, raw);
    float sd = aperture_sd(v_uv, ga.center, ga.span, ga.corners) - open * (asp + 1.5);
    float feather = 0.006 + 0.05 * raw;
    float through = (1.0 - smoothstep(-feather, feather, sd)) * smoothstep(0.0, 0.15, raw);
    vec2 beyond = v_uv - (ga.center - 0.5) * (1.0 - open);
    vec3 a = lit_by(shot(u_tex_a, v_uv, ga.center, ga.state.w), v_uv, ga);
    vec3 b = shot(u_tex_b, beyond, vec2(0.5), gb.state.w);
    float rim = sd / (0.02 + 0.04 * raw);
    float env = sin(3.14159265 * clamp(raw, 0.0, 1.0));
    return mix(a, b, through) + ga.tint * exp(-rim * rim) * env * 0.45;
}

// Camera passage out of the tunnel A through B's gate: the reverse of
// `enter_gate`. A shows inside B's opening, which contracts from past the
// frame onto B's gate as the camera pulls back out of it.
vec3 leave_tunnel(float raw, Gate ga, Gate gb) {
    float rev = 1.0 - clamp(raw, 0.0, 1.0);
    float asp = max(u_aspect, 0.5);
    float open = smoothstep(0.55, 1.0, rev);
    float sd = aperture_sd(v_uv, gb.center, gb.span, gb.corners) - open * (asp + 1.5);
    float feather = 0.006 + 0.05 * rev;
    float through = (1.0 - smoothstep(-feather, feather, sd)) * smoothstep(0.0, 0.15, rev);
    vec2 beyond = v_uv - (gb.center - 0.5) * (1.0 - open);
    vec3 a = shot(u_tex_a, beyond, vec2(0.5), ga.state.w);
    vec3 b = lit_by(shot(u_tex_b, v_uv, gb.center, gb.state.w), v_uv, gb);
    float rim = sd / (0.02 + 0.04 * rev);
    float env = sin(3.14159265 * rev);
    return mix(b, a, through) + gb.tint * exp(-rim * rim) * env * 0.45;
}

vec3 morph(float raw, Gate ga, Gate gb) {
    float asp = max(u_aspect, 0.5);
    float t = smoother(raw);
    float env = sin(3.14159265 * t);
    float phase = u_time * 0.22 + t * 1.8;
    bool has_a = ga.span.x > 0.0001;
    bool has_b = gb.span.x > 0.0001;
    vec2 portal_ctr = mix(has_a ? ga.center : vec2(0.5), has_b ? gb.center : vec2(0.5), t);

    // Luminance gradient between the two frames guides the morph.
    vec2 eps_x = vec2(0.012, 0.0);
    vec2 eps_y = vec2(0.0, 0.012);
    vec2 slope = vec2(
        luma_slope(u_tex_b, v_uv, eps_x) - luma_slope(u_tex_a, v_uv, eps_x),
        luma_slope(u_tex_b, v_uv, eps_y) - luma_slope(u_tex_a, v_uv, eps_y)
    );

    vec2 d = (v_uv - portal_ctr) * vec2(asp, 1.0);
    float r = length(d);
    vec2 radial = d / vec2(asp * max(r, 1e-4), max(r, 1e-4));
    vec2 swirl = vec2(-d.y, d.x) / vec2(asp * max(r, 1e-4), max(r, 1e-4));
    float ripple = sin(r * 22.0 - u_time * 3.2 - t * 6.2831853) * smoothstep(0.05, 0.58, r);
    vec2 portal = (swirl * 0.016 + radial * (0.011 * ripple)) * env;

    vec2 flow = morph_flow(v_uv, phase) * 0.020 + slope * 0.026 + portal;
    vec2 uv_a = clamp(v_uv + flow * (t * env), 0.0, 1.0);
    vec2 uv_b = clamp(v_uv - flow * ((1.0 - t) * env), 0.0, 1.0);

    float spread = (0.0024 + 0.0014 * smoothstep(0.15, 0.72, r)) * env * env;
    vec3 a = mix(texture(u_tex_a, uv_a).rgb, soft_tap(u_tex_a, uv_a, spread), env * 0.58);
    vec3 b = mix(texture(u_tex_b, uv_b).rgb, soft_tap(u_tex_b, uv_b, spread), env * 0.58);
    a = lit_by(a, v_uv, ga);
    b = lit_by(b, v_uv, gb);

    // Bright features guide the transition.
    float luma_bias = clamp((morph_luma(b) - morph_luma(a)) * 0.28, -0.22, 0.22);
    float w = smoother(clamp(t + luma_bias * env, 0.0, 1.0));
    vec3 rim_col = (has_a && has_b)
        ? mix(ga.tint, gb.tint, t)
        : (has_a ? ga.tint : (has_b ? gb.tint : vec3(0.08, 0.22, 0.32)));
    float offset = (r - (0.10 + 0.42 * t)) * 6.0;
    float horizon = exp(-offset * offset) * env * env;
    return mix(a, b, w) + rim_col * (horizon * 0.34);
}

void main() {
    float raw = clamp(u_blend, 0.0, 1.0);
    Gate ga = Gate(u_gate_a_center, u_gate_a_half, u_gate_a_round, u_gate_a_col, u_gate_a);
    Gate gb = Gate(u_gate_b_center, u_gate_b_half, u_gate_b_round, u_gate_b_col, u_gate_b);
    vec3 col;
    if (raw >= 0.9999) {
        col = lit_by(shot(u_tex_b, v_uv, gb.center, gb.state.w), v_uv, gb);
    } else if (u_passage == 1) {
        col = enter_gate(raw, ga, gb);
    } else if (u_passage == 2) {
        col = leave_tunnel(raw, ga, gb);
    } else if (raw <= 0.0001) {
        col = lit_by(shot(u_tex_a, v_uv, ga.center, ga.state.w), v_uv, ga);
    } else {
        col = morph(raw, ga, gb);
    }
    vec3 history = texture(u_history, v_uv).rgb;
    col = mix(col, history, clamp(u_history_weight, 0.0, 0.95));
    frag_color = vec4(clamp(col, 0.0, 1.0), 1.0);
}
"#;

#[path = "shaders/glsl.rs"]
mod glsl;
use glsl::*;
#[path = "shaders/presets.rs"]
mod presets;
#[path = "shaders/trails.rs"]
mod trails;
pub(super) use presets::PRESETS;

#[cfg(test)]
#[path = "shaders/tests.rs"]
mod tests;
