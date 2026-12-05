pub(super) const HASH_U: &str = r#"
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
pub(super) const PRESENT_HEADER: &str = r#"#version 330 core
in vec2 v_uv;
out vec4 frag_color;
uniform sampler2D u_image;
uniform float u_grain;
uniform float u_grain_px;
uniform float u_fade;
uniform uint u_seed;
uniform int u_flip_y;
"#;

pub(super) const PRESENT_BODY: &str = r#"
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
    vec2 uv = u_flip_y != 0 ? vec2(v_uv.x, 1.0 - v_uv.y) : v_uv;
    vec3 col = clamp(texture(u_image, uv).rgb, 0.0, 1.0) * clamp(u_fade, 0.0, 1.0);
    // Grain is strongest in the midtones, as on film. Black stays black.
    float luma = dot(col, vec3(0.2126, 0.7152, 0.0722));
    float weight = smoothstep(0.0, 0.12, luma) * (0.35 + 2.6 * luma * (1.0 - luma));
    uvec2 cell = uvec2(gl_FragCoord.xy / max(u_grain_px, 1.0));
    col += vec3(gaussian(cell) * u_grain * weight);
    frag_color = vec4(clamp(col, 0.0, 1.0), 1.0);
}
"#;

pub(super) const SCENE_HEADER: &str = r#"#version 330 core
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
// The camera on the backdrop: its centre in backdrop UV and its zoom.
uniform vec3 u_cam;
// The gate in backdrop UV, and the scene-mask channels behind it.
uniform vec2 u_cam_gate;
uniform vec4 u_far_mask;
// The color grade of a tunnel: rgb the tint, a its strength.
uniform vec4 u_tint;

const float PI = 3.14159265;
const float TAU = 6.28318531;

float aspect() {
    return u_resolution.x / max(u_resolution.y, 1.0);
}

float backdrop_aspect() {
    return u_backdrop_size.x / max(u_backdrop_size.y, 1.0);
}

// The share of the backdrop that covers the screen at zoom 1.
vec2 backdrop_cover() {
    float view_a = aspect();
    float img_a = backdrop_aspect();
    return (view_a > img_a)
        ? vec2(1.0, img_a / max(view_a, 1e-4))
        : vec2(view_a / max(img_a, 1e-4), 1.0);
}

float behind_gate(vec2 buv) {
    return clamp(dot(textureLod(u_scene_mask, buv, 0.0), u_far_mask), 0.0, 1.0);
}

// Aspect-preserving cover UV mapping for static scene backdrops and masks,
// as the camera sees them. What lies behind the gate comes closer more
// slowly than the gate does.
vec2 backdrop_uv(vec2 uv) {
    float zoom = max(u_cam.z, 1.0);
    vec2 buv = clamp(u_cam.xy + (uv - 0.5) * backdrop_cover() / zoom, 0.0, 1.0);
    float depth = log(zoom) * 0.04;
    if (depth > 0.0) {
        vec2 o = vec2(0.006);
        float far = 0.25 * (behind_gate(buv + o) + behind_gate(buv - o)
            + behind_gate(buv + vec2(o.x, -o.y)) + behind_gate(buv + vec2(-o.x, o.y)));
        buv = clamp(u_cam_gate + (buv - u_cam_gate) * (1.0 + depth * far), 0.0, 1.0);
    }
    return buv;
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

pub(super) const SCENE_HELPERS: &str = r#"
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
pub(super) const SCENE_MAIN: &str = r#"
void main() {
    vec3 c = scene();
    bool bad = any(isnan(c)) || any(isinf(c));
    frag_color = vec4(bad ? vec3(0.0) : clamp(c, 0.0, 8.0), 1.0);
}
"#;

pub(super) const COMP_MAIN: &str = r#"
void main() {
    vec3 c = comp();
    bool bad = any(isnan(c)) || any(isinf(c));
    c = bad ? vec3(0.0) : clamp(c, 0.0, 1.0);
    vec3 graded = luma(c) * u_tint.rgb / max(luma(u_tint.rgb), 0.05);
    c = mix(c, clamp(mix(c, graded, 0.5), 0.0, 1.0), u_tint.a);
    frag_color = vec4(c, 1.0);
}
"#;
