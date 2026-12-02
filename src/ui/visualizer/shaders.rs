//! Original GLSL fragment shaders for Visualizer Party mode.
//!
//! Each preset has two passes, which are one source with two entry points.
//! `scene()` draws into the preset's feedback: it moves and fades the last
//! frame and draws the new marks over it. `comp()` puts that feedback on the
//! screen: bloom, color, and lens effects that never go back into it.

use super::winter_shaders;

pub(super) const PRESET_COUNT: usize = mixjam_techno::application::options::VISUALIZER_PRESETS;

/// Runtime PNG color backdrop and RGBA semantic mask paired with a preset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct BackdropFiles {
    pub(super) color: &'static str,
    pub(super) mask: &'static str,
}

pub(super) struct PartyPreset {
    pub(super) name: &'static str,
    pub(super) body: &'static str,
    pub(super) backdrop: Option<BackdropFiles>,
}

/// Which of a preset's two passes a program runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pass {
    Scene,
    Comp,
}

pub(super) fn preset_fragment_source(index: usize, pass: Pass) -> String {
    let body = PRESETS[index % PRESET_COUNT].body;
    let main = match pass {
        Pass::Scene => SCENE_MAIN,
        Pass::Comp => COMP_MAIN,
    };
    [SCENE_HEADER, HASH_U, SCENE_HELPERS, body, main].concat()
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

/// The gradual morphing transition between two presets, and frame blending:
/// the last composed frame stays with `u_history_weight`.
pub(super) const COMPOSE_FRAG: &str = r#"#version 330 core
in vec2 v_uv;
out vec4 frag_color;
uniform sampler2D u_tex_a;
uniform sampler2D u_tex_b;
uniform sampler2D u_history;
uniform float u_blend;
uniform float u_history_weight;
uniform float u_time;

float smoother(float x) {
    x = clamp(x, 0.0, 1.0);
    return x * x * x * (x * (x * 6.0 - 15.0) + 10.0);
}

float morph_luma(vec3 c) {
    return dot(c, vec3(0.2126, 0.7152, 0.0722));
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

void main() {
    float raw = clamp(u_blend, 0.0, 1.0);
    vec3 col;
    if (raw >= 0.9999) {
        col = texture(u_tex_b, v_uv).rgb;
    } else if (raw <= 0.0001) {
        col = texture(u_tex_a, v_uv).rgb;
    } else {
        float t = smoother(raw);
        float env = sin(3.14159265 * t);
        float phase = u_time * 0.22 + t * 1.8;

        // Luminance gradient between outgoing and incoming frames guides the morph.
        vec2 eps = vec2(0.012, 0.012);
        float la_x = morph_luma(texture(u_tex_a, clamp(v_uv + vec2(eps.x, 0.0), 0.0, 1.0)).rgb)
            - morph_luma(texture(u_tex_a, clamp(v_uv - vec2(eps.x, 0.0), 0.0, 1.0)).rgb);
        float la_y = morph_luma(texture(u_tex_a, clamp(v_uv + vec2(0.0, eps.y), 0.0, 1.0)).rgb)
            - morph_luma(texture(u_tex_a, clamp(v_uv - vec2(0.0, eps.y), 0.0, 1.0)).rgb);
        float lb_x = morph_luma(texture(u_tex_b, clamp(v_uv + vec2(eps.x, 0.0), 0.0, 1.0)).rgb)
            - morph_luma(texture(u_tex_b, clamp(v_uv - vec2(eps.x, 0.0), 0.0, 1.0)).rgb);
        float lb_y = morph_luma(texture(u_tex_b, clamp(v_uv + vec2(0.0, eps.y), 0.0, 1.0)).rgb)
            - morph_luma(texture(u_tex_b, clamp(v_uv - vec2(0.0, eps.y), 0.0, 1.0)).rgb);

        vec2 flow = morph_flow(v_uv, phase) * 0.022 + vec2(lb_x - la_x, lb_y - la_y) * 0.028;
        vec2 uv_a = clamp(v_uv + flow * (t * env), 0.0, 1.0);
        vec2 uv_b = clamp(v_uv - flow * ((1.0 - t) * env), 0.0, 1.0);

        float spread = 0.0022 * env * env;
        vec3 a = mix(texture(u_tex_a, uv_a).rgb, soft_tap(u_tex_a, uv_a, spread), env * 0.55);
        vec3 b = mix(texture(u_tex_b, uv_b).rgb, soft_tap(u_tex_b, uv_b, spread), env * 0.55);

        // Bright features lead into the incoming scene before dark silhouettes settle.
        float luma_bias = clamp((morph_luma(b) - morph_luma(a)) * 0.28, -0.22, 0.22);
        float w = smoother(clamp(t + luma_bias * env, 0.0, 1.0));
        col = mix(a, b, w);
    }
    vec3 history = texture(u_history, v_uv).rgb;
    col = mix(col, history, clamp(u_history_weight, 0.0, 0.95));
    frag_color = vec4(col, 1.0);
}
"#;

const HASH_U: &str = r#"
uint hash_u(uint x) {
    x ^= x >> 16u;
    x *= 0x7feb352du;
    x ^= x >> 15u;
    x *= 0x846ca68bu;
    x ^= x >> 16u;
    return x;
}
"#;

/// The picture on the screen, with monochrome Gaussian film grain that is
/// new in each frame. The grain never goes back into the feedback.
const PRESENT_HEADER: &str = r#"#version 330 core
in vec2 v_uv;
out vec4 frag_color;
uniform sampler2D u_image;
uniform float u_grain;
uniform float u_grain_px;
uniform uint u_seed;
"#;

const PRESENT_BODY: &str = r#"
float uniform01(uvec2 cell, uint salt) {
    uint h = hash_u(cell.x ^ hash_u(cell.y ^ hash_u(u_seed ^ salt)));
    return (float(h >> 8u) + 0.5) / 16777216.0;
}

// Box-Muller: a normal value from two uniform ones.
float gaussian(uvec2 cell) {
    float u1 = uniform01(cell, 0x68e31da4u);
    float u2 = uniform01(cell, 0xb5297a4du);
    return sqrt(-2.0 * log(u1)) * cos(6.2831853 * u2);
}

void main() {
    vec3 col = clamp(texture(u_image, v_uv).rgb, 0.0, 1.0);
    // Grain is strongest in the midtones, as on film. Black stays black.
    float luma = dot(col, vec3(0.2126, 0.7152, 0.0722));
    float weight = smoothstep(0.0, 0.12, luma) * (0.35 + 2.6 * luma * (1.0 - luma));
    uvec2 cell = uvec2(gl_FragCoord.xy / max(u_grain_px, 1.0));
    col += vec3(gaussian(cell) * u_grain * weight);
    frag_color = vec4(clamp(col, 0.0, 1.0), 1.0);
}
"#;

const SCENE_HEADER: &str = r#"#version 330 core
in vec2 v_uv;
out vec4 frag_color;
uniform float u_time;
uniform vec2 u_resolution;
uniform vec2 u_backdrop_size;
uniform float u_beat_phase;
uniform float u_bar_phase;
// Beats since the song's start: whole at each beat.
uniform float u_beat_index;
uniform vec4 u_fast;
uniform vec4 u_slow;
uniform vec4 u_punch;
uniform float u_level;
uniform float u_flux;
// Frames of 60 FPS since the last frame: the feedback steps with time, so
// trails keep their length at any frame rate.
uniform float u_frame_scale;
// The scene pass reads the last frame here; the comp pass reads the frame
// that the scene pass just drew. Both have mipmaps, for blur.
uniform sampler2D u_prev;
uniform sampler2D u_spectrum;
uniform sampler2D u_mask;
uniform sampler2D u_backdrop;
uniform sampler2D u_scene_mask;

const float PI = 3.14159265;
const float TAU = 6.28318531;

float aspect() {
    return u_resolution.x / max(u_resolution.y, 1.0);
}

float backdrop_aspect() {
    return u_backdrop_size.x / max(u_backdrop_size.y, 1.0);
}

// Aspect-preserving cover UV mapping for static scene backdrops and masks.
vec2 backdrop_uv(vec2 uv) {
    float view_a = aspect();
    float img_a = backdrop_aspect();
    vec2 scale = (view_a > img_a)
        ? vec2(1.0, img_a / max(view_a, 1e-4))
        : vec2(view_a / max(img_a, 1e-4), 1.0);
    return clamp((uv - 0.5) * scale + 0.5, 0.0, 1.0);
}

// The pixel in scene units: the height is 1 and the center is 0.
vec2 scene_pos() {
    return (v_uv - 0.5) * vec2(aspect(), 1.0);
}

vec2 to_uv(vec2 p) {
    return p / vec2(aspect(), 1.0) + 0.5;
}

float sample_spec(float u) {
    return texture(u_spectrum, vec2(clamp(u, 0.0, 1.0), 0.5)).r;
}

// What stays of the last frame for this frame's length: `per_frame` is
// what stays after a 60 FPS frame.
float keep(float per_frame) {
    return pow(max(per_frame, 0.0), u_frame_scale);
}

// The point that moves to `p` in this frame, for a zoom and a turn per
// 60 FPS frame. A zoom above 1 moves the picture out from the center.
vec2 warp_from(vec2 p, float zoom, float turn) {
    float z = pow(max(zoom, 0.01), u_frame_scale);
    float a = turn * u_frame_scale;
    float c = cos(a);
    float s = sin(a);
    return mat2(c, s, -s, c) * p / z;
}

// The last frame at `p`, faded by `decay` per 60 FPS frame.
vec3 prev_at(vec2 p, float decay) {
    return textureLod(u_prev, to_uv(p), 0.0).rgb * keep(decay);
}

// The last frame at `p`, blurred over 2^lod pixels.
vec3 prev_blur_at(vec2 p, float lod, float decay) {
    return textureLod(u_prev, to_uv(p), lod).rgb * keep(decay);
}

// The kick: sharp on each beat and gone before the next, as loud as the
// bass is now. It moves things; it never lights the whole screen.
float kick() {
    float bass = clamp(u_slow.x * 1.3 + u_punch.x * 0.5, 0.0, 1.0);
    return exp(-u_beat_phase * 7.0) * bass;
}

// The music's energy, slow enough that it never flickers.
float energy() {
    return clamp(dot(u_slow, vec4(0.40, 0.25, 0.20, 0.15)) * 1.4, 0.0, 1.0);
}

vec3 cosine_palette(float t, vec3 a, vec3 b, vec3 c, vec3 d) {
    return a + b * cos(TAU * (c * t + d));
}

// A turn of the hue around the grey axis.
vec3 hue_rotate(vec3 c, float angle) {
    const vec3 k = vec3(0.57735027);
    float cs = cos(angle);
    return c * cs + cross(k, c) * sin(angle) + k * dot(k, c) * (1.0 - cs);
}

mat2 rot(float a) {
    float c = cos(a);
    float s = sin(a);
    return mat2(c, s, -s, c);
}

// GLSL leaves `atan(0.0, 0.0)` undefined, which occurs on the center pixel of
// odd-sized viewports.
float polar_angle(vec2 p) {
    return (p.x == 0.0 && p.y == 0.0) ? 0.0 : atan(p.y, p.x);
}
"#;

const SCENE_HELPERS: &str = r#"
float fade_out(float low, float high, float value) {
    return 1.0 - smoothstep(low, high, value);
}

float hash11(float n) {
    return float(hash_u(uint(int(floor(n)))) >> 8u) / 16777216.0;
}

float hash21(vec2 p) {
    uvec2 q = uvec2(ivec2(floor(p)));
    return float(hash_u(q.x * 1597334677u ^ hash_u(q.y + 0x9e3779b9u)) >> 8u) / 16777216.0;
}

vec2 hash22(vec2 p) {
    return vec2(hash21(p), hash21(p + vec2(57.0, 113.0)));
}

float vnoise(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    vec2 u = f * f * (3.0 - 2.0 * f);
    float a = hash21(i);
    float b = hash21(i + vec2(1.0, 0.0));
    float c = hash21(i + vec2(0.0, 1.0));
    float d = hash21(i + vec2(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

float sd_segment(vec2 p, vec2 a, vec2 b) {
    vec2 pa = p - a;
    vec2 ba = b - a;
    float h = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-8), 0.0, 1.0);
    return length(pa - ba * h);
}

float luma(vec3 c) {
    return dot(c, vec3(0.2126, 0.7152, 0.0722));
}

// Comp pass: the drawn frame, sharp or blurred over 2^lod pixels. Four
// taps hide the blocks of a small mip level.
vec3 img(vec2 uv) {
    return textureLod(u_prev, uv, 0.0).rgb;
}

vec3 soft(vec2 uv, float lod) {
    vec2 px = exp2(lod) / max(u_resolution, vec2(1.0));
    return 0.25 * (
        textureLod(u_prev, uv + px * vec2(0.5, 0.5), lod).rgb
        + textureLod(u_prev, uv + px * vec2(-0.5, 0.5), lod).rgb
        + textureLod(u_prev, uv + px * vec2(0.5, -0.5), lod).rgb
        + textureLod(u_prev, uv + px * vec2(-0.5, -0.5), lod).rgb
    );
}

// The glow of the bright parts, near and wide.
vec3 bloom(vec2 uv) {
    return soft(uv, 2.0) * 0.45 + soft(uv, 4.0) * 0.35 + soft(uv, 6.0) * 0.25;
}

// A filmic curve: highlights roll off instead of clipping, and black stays
// black.
vec3 tonemap(vec3 c) {
    c = max(c, 0.0);
    return clamp((c * (2.51 * c + 0.03)) / (c * (2.43 * c + 0.59) + 0.14), 0.0, 1.0);
}

// Linear-to-display soft highlight shoulder that keeps painted night scenes
// faithful while rolling bright emissive lights off smoothly.
vec3 soft_hdr(vec3 c) {
    c = max(c, 0.0);
    vec3 rolled = c / (vec3(1.0) + c * 0.45);
    return pow(clamp(rolled, 0.0, 1.0), vec3(1.0 / 2.2));
}

// Delicate 4-layer parallax winter snowfall shared by the winter scenes.
float winter_snowfall(vec2 p, float t, float e, float k, float speed, float sway_scale, vec2 salt) {
    float snow = 0.0;
    for (int i = 0; i < 4; i++) {
        float fi = float(i);
        float depth = mix(0.25, 1.0, fi / 3.0);
        float scale = mix(52.0, 16.0, fi / 3.0);
        float fall = t * (speed + 0.16 * depth);
        float sway = sin(t * 0.34 + fi * 1.9 + p.y * 2.5) * (sway_scale + 0.18 * u_slow.y);
        vec2 gp = p * scale + vec2(-sway * depth - t * 0.05 * depth, fall);
        vec2 id = floor(gp);
        vec2 f = fract(gp) - 0.5;
        vec2 rnd = hash22(id + fi * salt);
        vec2 pos = (rnd - 0.5) * 0.72
            + 0.08 * vec2(sin(t * 0.90 + rnd.y * TAU), cos(t * 0.76 + rnd.x * TAU));
        float density = (i == 3) ? (0.87 - 0.09 * e) : (0.73 - 0.16 * e);
        float occupied = step(density, rnd.x);
        float rad = mix(0.035, 0.066, depth) * (0.70 + 0.50 * rnd.y);
        float d = length(f - pos) / max(rad, 0.005);
        float flake = exp(-d * d * mix(2.2, 1.4, depth)) * occupied;
        snow += flake * mix(0.36, 0.82, depth) * (0.65 + 0.42 * e + 0.16 * k);
    }
    return clamp(snow, 0.0, 1.35);
}

float vignette(vec2 uv) {
    vec2 d = (uv - 0.5) * vec2(1.0, 0.92);
    return fade_out(0.28, 0.80, length(d));
}
"#;

/// The feedback stays finite: a NaN would stay in it for good.
const SCENE_MAIN: &str = r#"
void main() {
    vec3 c = scene();
    bool bad = any(isnan(c)) || any(isinf(c));
    frag_color = vec4(bad ? vec3(0.0) : clamp(c, 0.0, 8.0), 1.0);
}
"#;

const COMP_MAIN: &str = r#"
void main() {
    vec3 c = comp();
    bool bad = any(isnan(c)) || any(isinf(c));
    frag_color = vec4(bad ? vec3(0.0) : clamp(c, 0.0, 1.0), 1.0);
}
"#;

pub(super) const PRESETS: [PartyPreset; PRESET_COUNT] = [
    PartyPreset {
        name: "Event Horizon",
        body: EVENT_HORIZON_BODY,
        backdrop: None,
    },
    PartyPreset {
        name: "Mandala Engine",
        body: MANDALA_ENGINE_BODY,
        backdrop: None,
    },
    PartyPreset {
        name: "Ink Flow",
        body: INK_FLOW_BODY,
        backdrop: None,
    },
    PartyPreset {
        name: "Pulse Corridor",
        body: PULSE_CORRIDOR_BODY,
        backdrop: None,
    },
    PartyPreset {
        name: "Harmonograph",
        body: HARMONOGRAPH_BODY,
        backdrop: None,
    },
    PartyPreset {
        name: "Faceted Crystal",
        body: FACETED_CRYSTAL_BODY,
        backdrop: None,
    },
    PartyPreset {
        name: "Aurora",
        body: winter_shaders::AURORA_BODY,
        backdrop: Some(BackdropFiles {
            color: "aurora.png",
            mask: "aurora-mask.png",
        }),
    },
    PartyPreset {
        name: "Old Town",
        body: winter_shaders::OLD_TOWN_BODY,
        backdrop: Some(BackdropFiles {
            color: "old-town.png",
            mask: "old-town-mask.png",
        }),
    },
    PartyPreset {
        name: "New Town",
        body: winter_shaders::NEW_TOWN_BODY,
        backdrop: Some(BackdropFiles {
            color: "new-town.png",
            mask: "new-town-mask.png",
        }),
    },
    PartyPreset {
        name: "Zen Village",
        body: winter_shaders::ZEN_VILLAGE_BODY,
        backdrop: Some(BackdropFiles {
            color: "zen-village.png",
            mask: "zen-village-mask.png",
        }),
    },
];

/// A vortex that pulls the spectrum's ring out into spiral arms.
const EVENT_HORIZON_BODY: &str = r#"
vec3 scene() {
    vec2 p = scene_pos();
    float r = length(p);
    float a = polar_angle(p);
    float k = kick();
    float e = energy();

    // The picture streams out of the center and turns, fastest at the core.
    // The turn swings slowly from one way to the other.
    float zoom = 1.010 + 0.006 * r + 0.022 * k;
    float turn = (0.010 + 0.010 * u_slow.y) * sin(u_time * 0.07) / (r + 0.30);
    vec2 q = warp_from(p, zoom, turn);
    q += 0.0035 * u_frame_scale * (0.3 + u_slow.z)
        * vec2(sin(q.y * 9.0 + u_time * 0.7), cos(q.x * 9.0 - u_time * 0.6));
    vec3 col = prev_at(q, 0.955);

    // The spectrum as a ring, low in the middle of each side.
    float u = abs(fract(a / TAU + 0.25) * 2.0 - 1.0);
    float s = sample_spec(0.03 + 0.90 * u);
    float ring_r = 0.11 + 0.05 * k + 0.17 * s * (0.4 + e);
    float ring = fade_out(0.0, 0.0035 + 0.004 * s, abs(r - ring_r));
    vec3 hue = cosine_palette(
        u * 0.45 + u_bar_phase * 0.25 + u_time * 0.02,
        vec3(0.5), vec3(0.5), vec3(1.0), vec3(0.0, 0.33, 0.67)
    );
    col += hue * ring * (0.5 + 1.6 * s);

    // The highs throw sparks off the ring.
    float cells = 48.0;
    float ci = floor((a / TAU + 0.5) * cells);
    float h = hash21(vec2(ci, floor(u_time * 20.0)));
    float ca = (ci + 0.5) / cells * TAU - PI;
    vec2 sp = vec2(cos(ca), sin(ca)) * (ring_r + 0.03 + 0.10 * h);
    float spark = step(1.0 - 0.35 * u_fast.w, h) * fade_out(0.0, 0.006, length(p - sp));
    col += vec3(1.0, 0.95, 0.90) * spark * 1.4;

    // A small core that follows the bass, slowly.
    col += vec3(0.55, 0.75, 1.0) * fade_out(0.0, 0.05, r) * 0.25 * u_slow.x;
    return col;
}

vec3 comp() {
    vec2 uv = v_uv;
    vec2 d = uv - 0.5;
    float split = 0.0015 + 0.005 * kick();
    vec3 c = vec3(img(uv + d * split).r, img(uv).g, img(uv - d * split).b);
    c += bloom(uv) * 0.6;
    return tonemap(c * 1.1) * vignette(uv);
}
"#;

/// Polygons that change their sides at each bar, in a kaleidoscope that
/// echoes them outward in turning colors.
const MANDALA_ENGINE_BODY: &str = r#"
vec2 fold(vec2 p, float n) {
    float a = polar_angle(p);
    float seg = TAU / n;
    a = abs(mod(a + seg * 0.5, seg) - seg * 0.5);
    return vec2(cos(a), sin(a)) * length(p);
}

float sd_poly(vec2 p, float radius, float n) {
    float seg = TAU / n;
    float a = polar_angle(p);
    return cos(floor(0.5 + a / seg) * seg - a) * length(p) - radius;
}

vec3 scene() {
    vec2 p = scene_pos();
    float k = kick();
    float bar = floor(u_beat_index / 4.0);
    float sides = 3.0 + mod(bar, 5.0);

    // The echoes grow outward, turn, and shift their hue; the fold keeps
    // them symmetric.
    vec2 q = warp_from(p, 1.012 + 0.020 * k, 0.004 + 0.008 * u_slow.y);
    vec3 col = prev_at(fold(q, 8.0), 0.93);
    col = hue_rotate(col, 0.025 * u_frame_scale);

    vec2 fp = fold(p, 6.0);
    for (int i = 0; i < 3; i++) {
        float fi = float(i);
        float dir = (i == 1) ? -1.0 : 1.0;
        vec2 rp = rot(u_time * (0.20 + 0.08 * fi) * dir) * fp;
        float radius = 0.07 + 0.075 * fi + 0.05 * u_fast.x * (1.0 - 0.3 * fi) + 0.025 * k;
        float d = abs(sd_poly(rp, radius, sides + fi));
        float line = fade_out(0.0, 0.0045, d);
        vec3 c = cosine_palette(
            fi * 0.21 + bar * 0.13 + u_time * 0.03,
            vec3(0.5), vec3(0.5), vec3(1.0), vec3(0.0, 0.33, 0.67)
        );
        col += c * line * (0.35 + 1.4 * sample_spec(0.06 + fi * 0.28));
    }

    // Beads ride out along the fold over each bar, lit by the highs.
    float bead_r = 0.06 + 0.34 * u_bar_phase;
    vec2 bead = vec2(cos(0.26), sin(0.26)) * bead_r;
    float beads = fade_out(0.0, 0.012, length(fp - bead));
    col += vec3(0.95, 0.92, 1.0) * beads * (0.2 + 1.2 * u_fast.w);
    return col;
}

vec3 comp() {
    vec2 uv = v_uv;
    vec3 c = img(uv);
    // A thin bright edge on every shape, like neon tubes.
    vec3 edge = max(c - soft(uv, 2.0), 0.0);
    c += edge * 0.8 + bloom(uv) * 0.5;
    return tonemap(c * 1.05) * vignette(uv);
}
"#;

/// Veins of light in a slowly folding marble, carried by a flow without
/// sinks; the spectrum lights each vein.
const INK_FLOW_BODY: &str = r#"
float flow_noise(vec2 p) {
    return 0.65 * vnoise(p) + 0.35 * vnoise(p * 2.03 + 17.1);
}

// The curl of a noise field: it swirls, and nothing piles up in it.
vec2 curl(vec2 p) {
    const float e = 0.05;
    float n = flow_noise(p);
    float nx = flow_noise(p + vec2(e, 0.0));
    float ny = flow_noise(p + vec2(0.0, e));
    return vec2(ny - n, n - nx) / e;
}

float fbm(vec2 p) {
    float sum = 0.0;
    float amp = 0.5;
    for (int i = 0; i < 5; i++) {
        sum += amp * vnoise(p);
        p = rot(0.6) * p * 2.02 + 11.7;
        amp *= 0.5;
    }
    return sum;
}

vec3 scene() {
    vec2 p = scene_pos();
    float k = kick();
    float e = energy();
    vec2 v = curl(p * 1.3 + vec2(0.0, u_time * 0.06));
    float speed = (0.002 + 0.004 * u_slow.y + 0.006 * k) * u_frame_scale;
    vec3 col = prev_at(p - v * speed, 0.90);

    // A marble folded twice: its veins are where the noise is at its middle.
    float t = u_time * 0.05;
    vec2 w = p * 1.8;
    vec2 o1 = vec2(fbm(w + vec2(0.0, t)), fbm(w + vec2(5.2, 1.3) - t));
    vec2 o2 = vec2(
        fbm(w + 3.0 * o1 + vec2(1.7, 9.2) + t * 0.7),
        fbm(w + 3.0 * o1 + vec2(8.3, 2.8))
    );
    float n = fbm(w + (2.5 + 0.8 * e) * o2);
    float vein = pow(1.0 - abs(n * 2.0 - 1.0), 14.0);
    vec3 hue = cosine_palette(
        o2.x * 1.4 + length(o1) * 0.6 + t * 0.4,
        vec3(0.5), vec3(0.5), vec3(1.0), vec3(0.0, 0.33, 0.67)
    );
    float band = sample_spec(0.05 + 0.8 * fract(o1.x * 1.7));
    col += hue * vein * (0.10 + 0.9 * band + 0.6 * k) * 0.12 * u_frame_scale;
    return col;
}

vec3 comp() {
    vec2 uv = v_uv;
    vec3 c = img(uv);
    // Light the ink as a liquid: its blurred brightness is its height.
    vec2 px = vec2(3.0) / max(u_resolution, vec2(1.0));
    float hl = luma(soft(uv - vec2(px.x, 0.0), 1.0));
    float hr = luma(soft(uv + vec2(px.x, 0.0), 1.0));
    float hd = luma(soft(uv - vec2(0.0, px.y), 1.0));
    float hu = luma(soft(uv + vec2(0.0, px.y), 1.0));
    vec3 n = normalize(vec3(hl - hr, hd - hu, 0.06));
    float shine = pow(max(dot(n, normalize(vec3(-0.45, 0.55, 0.70))), 0.0), 28.0);
    c = c * (0.80 + 0.35 * n.z) + vec3(shine) * 0.30 * smoothstep(0.02, 0.25, luma(c));
    c += bloom(uv) * 0.45;
    return tonemap(c * 1.15) * vignette(uv);
}
"#;

/// A corridor of frames that steps toward you on each beat, each frame lit
/// by its own part of the spectrum.
const PULSE_CORRIDOR_BODY: &str = r#"
vec3 scene() {
    vec2 p = scene_pos();
    float k = kick();
    // One frame passes on each beat, with a fast start and a soft stop.
    float travel = u_beat_index + (1.0 - pow(1.0 - u_beat_phase, 3.0));
    float f = fract(travel);
    float base = floor(travel);

    vec3 col = prev_at(warp_from(p, 1.006 + 0.012 * k, 0.0), 0.70);
    vec2 sway = vec2(sin(u_time * 0.13), cos(u_time * 0.11)) * 0.06;
    const float FRAMES = 12.0;
    for (int i = 0; i < 12; i++) {
        float fi = float(i);
        float z = (fi + 1.0 - f) / FRAMES;
        float id = base + fi;
        vec2 q = rot(0.10 * sin(u_time * 0.07 + id * 0.45)) * (p - sway * (1.0 - z));
        float half_h = 0.055 / z;
        float d = abs(max(abs(q.x) / aspect(), abs(q.y)) - half_h);
        float line = fade_out(0.0, min(0.0022 / z, 0.03), d);
        float band = sample_spec(0.04 + 0.85 * fract(id * 0.137));
        float fade = fade_out(0.55, 1.0, z) * smoothstep(0.03, 0.14, z);
        vec3 hue = cosine_palette(
            id * 0.071 + 0.55,
            vec3(0.5), vec3(0.5), vec3(1.0), vec3(0.0, 0.10, 0.20)
        );
        col += hue * line * fade * (0.12 + 1.4 * band);
    }
    // The far end glows with the music's energy.
    col += vec3(0.35, 0.55, 1.0) * fade_out(0.0, 0.10, length(p - sway)) * 0.12 * energy();
    return col;
}

vec3 comp() {
    vec2 uv = v_uv;
    vec2 d = uv - 0.5;
    float split = 0.001 + 0.004 * kick();
    vec3 c = vec3(img(uv + d * split).r, img(uv).g, img(uv - d * split).b);
    c += bloom(uv) * 0.75;
    return tonemap(c) * vignette(uv);
}
"#;

/// A neon curve of turning harmonics, shaped by the spectrum, whose echoes
/// fall into the center in rainbow colors.
const HARMONOGRAPH_BODY: &str = r#"
vec2 curve(float s, float t, float e) {
    float a = s * TAU;
    vec2 pt = vec2(sin(3.0 * a + t), sin(4.0 * a + t * 0.71 + 0.5));
    pt += 0.25 * vec2(sin(5.0 * a - t * 0.53), cos(2.0 * a + t * 0.37));
    float spec = sample_spec(0.04 + 0.85 * abs(fract(s * 2.0) * 2.0 - 1.0));
    return pt * (0.20 + 0.05 * e) * (1.0 + 0.30 * spec);
}

vec3 scene() {
    vec2 p = scene_pos();
    float k = kick();
    float e = energy();
    vec2 q = warp_from(p, 0.993 - 0.010 * k, 0.004);
    vec3 col = hue_rotate(prev_at(q, 0.95), 0.035 * u_frame_scale);

    float t = u_time * 0.25;
    const int N = 56;
    float best = 1e3;
    float best_s = 0.0;
    vec2 last = curve(0.0, t, e);
    for (int i = 1; i <= N; i++) {
        float s = float(i) / float(N);
        vec2 pt = curve(s, t, e);
        float d = sd_segment(p, last, pt);
        if (d < best) {
            best = d;
            best_s = s;
        }
        last = pt;
    }
    vec3 hue = cosine_palette(
        best_s + u_time * 0.05,
        vec3(0.55), vec3(0.45), vec3(1.0), vec3(0.0, 0.33, 0.67)
    );
    float line = fade_out(0.0, 0.0045, best);
    col += mix(hue, vec3(1.0), 0.35) * line * (0.35 + 0.9 * e + 0.6 * k);
    return col;
}

vec3 comp() {
    vec2 uv = v_uv;
    vec3 c = img(uv) + bloom(uv) * 0.65;
    return tonemap(c * 1.05) * vignette(uv);
}
"#;

const FACETED_CRYSTAL_BODY: &str = r#"
vec3 crystal_vert(vec2 g, float t, float motion) {
    vec2 j = (hash22(g) - 0.5) * 0.42;
    vec2 s = g + j;
    vec2 w = vec2(s.x + 0.5 * s.y, 0.8660254 * s.y);
    float ph = hash21(g + 7.3) * 6.28318;
    float z = (0.34 + 0.14 * motion) * sin(t * 0.48 + ph);
    z += 0.10 * motion * cos(w.x * 1.4 - t * 0.7 + ph * 0.5);
    return vec3(w, z);
}

void tri_hit(
    vec2 wp, vec3 a, vec3 b, vec3 c,
    inout vec3 best_n, inout float best_edge, inout bool found
) {
    vec2 v0 = b.xy - a.xy;
    vec2 v1 = c.xy - a.xy;
    vec2 v2 = wp - a.xy;
    float denom = v0.x * v1.y - v1.x * v0.y;
    if (abs(denom) < 1e-5) {
        return;
    }
    float inv = 1.0 / denom;
    float u = (v2.x * v1.y - v1.x * v2.y) * inv;
    float v = (v0.x * v2.y - v2.x * v0.y) * inv;
    float w = 1.0 - u - v;
    if (u >= -0.002 && v >= -0.002 && w >= -0.002) {
        vec3 n = normalize(cross(b - a, c - a));
        if (n.z < 0.0) {
            n = -n;
        }
        float d0 = abs(v) * length(v0);
        float d1 = abs(u) * length(v1);
        float d2 = abs(w) * length(c.xy - b.xy);
        best_n = n;
        best_edge = min(d0, min(d1, d2));
        found = true;
    }
}

vec3 faceted_mesh_color(vec2 p, float t, float en, float kk) {
    vec2 wp = p * 2.45 + vec2(t * 0.055, sin(t * 0.09) * 0.08);
    vec2 base = floor(vec2(wp.x - 0.57735027 * wp.y, 1.1547005 * wp.y));
    vec3 best_n = vec3(0.0, 0.0, 1.0);
    float best_edge = 1.0;
    bool found = false;
    for (int dy = -1; dy <= 1; dy++) {
        for (int dx = -1; dx <= 1; dx++) {
            vec2 c = base + vec2(float(dx), float(dy));
            vec3 p00 = crystal_vert(c, t, en);
            vec3 p10 = crystal_vert(c + vec2(1.0, 0.0), t, en);
            vec3 p01 = crystal_vert(c + vec2(0.0, 1.0), t, en);
            vec3 p11 = crystal_vert(c + vec2(1.0, 1.0), t, en);
            tri_hit(wp, p00, p10, p11, best_n, best_edge, found);
            if (!found) {
                tri_hit(wp, p00, p11, p01, best_n, best_edge, found);
            }
            if (found) {
                break;
            }
        }
        if (found) {
            break;
        }
    }
    vec3 l1 = normalize(vec3(-0.84, 0.24, 0.50));
    vec3 l2 = normalize(vec3(0.84, -0.20, 0.50));
    float d1 = pow(max(dot(best_n, l1), 0.0), 1.45);
    float d2 = pow(max(dot(best_n, l2), 0.0), 1.45);
    float side_l = fade_out(-0.85, 0.95, p.x);
    float side_r = smoothstep(-0.95, 0.85, p.x);
    vec3 violet = mix(vec3(0.24, 0.06, 0.56), vec3(0.66, 0.26, 0.96), d1);
    vec3 magenta = mix(vec3(0.32, 0.04, 0.30), vec3(0.96, 0.16, 0.62), d2);
    float light_boost = 0.65 + 0.55 * en + 0.30 * kk;
    vec3 col = (violet * d1 * side_l + magenta * d2 * side_r) * 0.06 * light_boost;
    vec3 spec_h = normalize(vec3(0.15, 0.30, 0.94));
    float spec = pow(max(dot(best_n, spec_h), 0.0), 18.0);
    float crease = fade_out(0.0, 0.016, best_edge);
    col += mix(violet, magenta, side_r) * (spec * 0.10 + crease * 0.55) * light_boost;
    return col;
}

// The mask is premultiplied and mipmapped. It is sampled in uniform control
// flow, because a branch around `texture` leaves its mip level undefined.
vec4 sample_tribal_mask(vec2 p, float scale) {
    vec2 uv = vec2(p.x, -p.y) / max(scale, 0.001) + 0.5;
    vec2 inside = step(vec2(0.0), uv) * step(uv, vec2(1.0));
    return texture(u_mask, uv) * (inside.x * inside.y);
}

float tribal_mask_halo(vec2 p, float scale, float radius) {
    float acc = 0.0;
    for (int i = 0; i < 8; i++) {
        float a = float(i) * 0.78539816;
        vec2 off = vec2(cos(a), sin(a)) * radius;
        acc += sample_tribal_mask(p + off, scale).a;
    }
    return acc * 0.125;
}

vec3 crystal_flares_and_dust(vec2 p, float t, float en) {
    vec3 fcol = vec3(0.0);
    vec2 grid = p * 7.5 + vec2(sin(t * 0.18), t * 0.14);
    vec2 id = floor(grid);
    vec2 f = fract(grid) - 0.5 - (hash22(id) - 0.5) * 0.65;
    float lit = step(0.84, hash21(id + 3.1));
    float d = fade_out(0.0, 0.09, length(f)) * lit;
    fcol += vec3(0.95, 0.90, 1.0) * d * (0.28 + 0.35 * en);
    return fcol * (0.72 + 0.35 * en);
}

vec3 composite_tribal_mask(vec3 bg, vec2 p, float t, float en, float kk) {
    float pulse = clamp(kk, 0.0, 1.0);
    float scale = 0.44 * (1.0 + 0.06 * pulse);
    float halo_near = tribal_mask_halo(p, scale, 0.016 + 0.008 * pulse);
    float halo_wide = tribal_mask_halo(p, scale, 0.044 + 0.022 * clamp(en, 0.0, 1.2));
    float spec = sample_spec(fract(abs(polar_angle(p)) / 3.14159265 * 0.85 + t * 0.025));

    vec3 col = bg * (1.0 - 0.58 * halo_near);
    float contour = clamp(halo_near * 0.72 + halo_wide * 0.48, 0.0, 1.0);
    vec3 glow_tint = mix(vec3(0.10, 0.58, 0.72), vec3(0.72, 0.96, 0.84), spec);
    col += glow_tint * contour * (0.26 + 0.45 * en + 0.20 * pulse);

    vec4 mask = sample_tribal_mask(p, scale);
    float mask_luma = dot(mask.rgb / max(mask.a, 0.0001), vec3(0.299, 0.587, 0.114));
    vec3 lift = mask.rgb * (1.0 + smoothstep(0.35, 0.85, mask_luma) * (0.14 * en + 0.10 * pulse));
    return col * (1.0 - mask.a) + min(lift, vec3(mask.a));
}

vec3 scene() {
    float k = kick();
    float e = energy();
    vec2 p = scene_pos() * (1.0 - 0.03 * k);
    float t = u_time;

    vec3 col = faceted_mesh_color(p, t, e, k);
    col += crystal_flares_and_dust(p, t, e);
    float edge_ca = length(p) * 0.025 * k;
    col.r += edge_ca * 0.45;
    col.b += edge_ca * 0.55;
    vec3 trail = prev_at(warp_from(scene_pos(), 1.012 + 0.03 * k, 0.0), 0.40);
    vec3 bg = mix(col, max(col, trail), keep(0.35));
    return composite_tribal_mask(bg, p, t, e, k);
}

vec3 comp() {
    vec2 uv = v_uv;
    return (img(uv) + bloom(uv) * 0.15) * mix(1.0, vignette(uv), 0.6);
}
"#;

#[cfg(test)]
mod tests {
    use super::*;

    fn sources() -> impl Iterator<Item = (&'static str, String)> {
        PRESETS.iter().enumerate().flat_map(|(index, preset)| {
            [Pass::Scene, Pass::Comp].map(|pass| (preset.name, preset_fragment_source(index, pass)))
        })
    }

    #[test]
    fn smoothstep_literal_edges_are_in_ascending_order() {
        for (name, source) in sources() {
            for call in source.split("smoothstep(").skip(1) {
                let mut args = call.split(',');
                let mut number = || args.next()?.trim().parse::<f32>().ok();
                if let (Some(low), Some(high)) = (number(), number()) {
                    assert!(low < high, "{name}: smoothstep({low}, {high}, ...)");
                }
            }
        }
    }

    #[test]
    fn presets_keep_glsl_reserved_identifiers_available() {
        for (name, source) in sources() {
            for line in source.lines() {
                let code = line.split("//").next().unwrap();
                let words = code.split(|c: char| !c.is_ascii_alphanumeric() && c != '_');
                for word in words {
                    assert!(
                        !matches!(word, "active" | "common" | "partition"),
                        "{name}: {word}"
                    );
                }
            }
        }
    }

    /// The clock already runs faster with the sound. A factor that follows the
    /// sound moves all the time that has passed, so the picture jumps.
    #[test]
    fn nothing_that_follows_the_sound_scales_the_clock() {
        for (name, source) in sources() {
            assert!(!source.contains("* u_time"), "{name}");
            assert!(!source.contains("u_time*"), "{name}");
            for after in source.split("u_time * ").skip(1) {
                let factor = match after.strip_prefix('(') {
                    Some(group) => group.split(')').next().unwrap(),
                    None => after.split([' ', ')', ',', ';']).next().unwrap(),
                };
                let sound = factor.contains("u_") || factor.contains("energy");
                assert!(!sound, "{name}: u_time * {factor}");
                let constant = factor.starts_with(|first: char| first.is_ascii_digit());
                assert!(constant, "{name}: u_time * {factor}");
            }
        }
    }

    /// Each preset reads its last frame only through the helpers, which
    /// fade it for the frame's length: at 30 FPS a frame keeps what two
    /// 60 FPS frames keep, so trails do not grow at a lower rate.
    #[test]
    fn every_feedback_steps_with_the_frame_length() {
        assert!(SCENE_HEADER.contains("uniform float u_frame_scale;"));
        assert!(SCENE_HEADER.contains("* keep(decay)"));
        for preset in &PRESETS {
            assert!(preset.body.contains("vec3 scene()"), "{}", preset.name);
            assert!(preset.body.contains("vec3 comp()"), "{}", preset.name);
            assert!(
                preset.body.contains("prev_at("),
                "{}: no feedback",
                preset.name
            );
            assert!(!preset.body.contains("u_prev"), "{}", preset.name);
            assert!(
                !preset.body.contains("atan("),
                "{}: use polar_angle(p) so (0, 0) cannot produce NaN",
                preset.name
            );
        }
    }

    /// No pass lights the whole screen at once: the flash is gone, and the
    /// kick moves things instead.
    #[test]
    fn nothing_flashes_and_grain_is_only_on_the_screen() {
        let present = present_fragment_source();
        assert!(present.contains("u_grain"));
        assert!(present.contains("uint hash_u(uint x)"));
        assert!(!present.contains("flash"));
        assert!(!COMPOSE_FRAG.contains("u_grain"));
        assert!(!SCENE_HEADER.contains("u_grain"));
        assert!(!SCENE_HELPERS.contains("u_grain"));
        for (name, source) in sources() {
            assert!(!source.contains("u_flash"), "{name}");
        }
        // Black stays black under the grain.
        assert!(present.contains("smoothstep(0.0, 0.12, luma)"));
    }

    #[test]
    fn each_preset_has_its_own_name_and_shader() {
        assert_eq!(PRESETS.len(), PRESET_COUNT);
        for (index, preset) in PRESETS.iter().enumerate() {
            let scene = preset_fragment_source(index, Pass::Scene);
            let comp = preset_fragment_source(index, Pass::Comp);
            assert!(scene.contains("vec3 c = scene();"));
            assert!(comp.contains("vec3 c = comp();"));
            assert!(
                PRESETS[..index]
                    .iter()
                    .all(|other| other.name != preset.name && other.body != preset.body)
            );
        }
    }

    fn preset_index(name: &str) -> usize {
        PRESETS
            .iter()
            .position(|preset| preset.name == name)
            .unwrap_or_else(|| panic!("Missing preset {name}"))
    }

    #[test]
    fn faceted_crystal_uses_the_tribal_mask_without_a_hexagon_emblem() {
        let source = preset_fragment_source(preset_index("Faceted Crystal"), Pass::Scene);
        assert!(source.contains("uniform sampler2D u_mask;"));
        assert!(source.contains("sample_tribal_mask"));
        assert!(!source.contains("sd_round_hex"));
        assert!(!source.contains("sd_capsule"));
    }

    /// A branch around a mipmapped `texture` call leaves its level undefined,
    /// and a straight-alpha mask bleeds its black transparent texels.
    #[test]
    fn the_tribal_mask_is_sampled_without_a_branch_and_composited_premultiplied() {
        let source = preset_fragment_source(preset_index("Faceted Crystal"), Pass::Scene);
        let sampler = source
            .split("vec4 sample_tribal_mask(")
            .nth(1)
            .and_then(|rest| rest.split("\n}\n").next())
            .unwrap();
        assert!(sampler.contains("texture(u_mask"));
        assert!(!sampler.contains("if"), "{sampler}");
        assert!(!sampler.contains("return vec4(0.0)"), "{sampler}");
        assert!(source.contains("col * (1.0 - mask.a) + min(lift, vec3(mask.a))"));
        assert!(!source.contains("mix(col, clamp(mask_col"));
    }

    #[test]
    fn winter_scenes_and_morph_transition_are_wired() {
        assert_eq!(PRESET_COUNT, 10);
        for (idx, name) in [
            (6, "Aurora"),
            (7, "Old Town"),
            (8, "New Town"),
            (9, "Zen Village"),
        ] {
            assert_eq!(PRESETS[idx].name, name);
            assert!(PRESETS[idx].backdrop.is_some(), "{name} needs a backdrop");
        }
        assert!(COMPOSE_FRAG.contains("morph_flow"));
        assert!(COMPOSE_FRAG.contains("uniform float u_time;"));
    }
}
