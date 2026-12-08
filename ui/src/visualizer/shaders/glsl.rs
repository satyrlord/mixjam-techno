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
uniform sampler2D u_depth_map;
// The camera on the backdrop: its centre in backdrop UV and its zoom.
uniform vec3 u_cam;
// The gate in backdrop UV, and the scene-mask channels behind it.
uniform vec2 u_cam_gate;
uniform vec4 u_far_mask;
// The color grade of a tunnel: rgb the tint, a its strength.
uniform vec4 u_tint;
// Signed 2.5D depth parallax (xy), ambient sway weight (z), bass breath (w).
uniform vec4 u_parallax;
// 1.0 when a monocular depth map is bound on u_depth_map, else 0.0.
uniform float u_has_depth;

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

float scene_depth_raw(vec2 buv) {
    return textureLod(u_depth_map, clamp(buv, 0.0, 1.0), 0.0).r;
}

float scene_depth(vec2 buv) {
    return (u_has_depth > 0.5) ? scene_depth_raw(buv) : 0.5;
}

// 8-step Parallax Occlusion Mapping anchored on the stone portal (depth = 0.5).
// Foreground (depth > 0.5) sweeps cleanly over midground/background; sky lags behind.
vec2 parallax_uv_pom(vec2 base_buv, vec2 p_off, float radial_k, float push_far) {
    vec2 span_vec = p_off - (base_buv - u_cam_gate) * radial_k;
    float prev_r = 1.0;
    float prev_diff = scene_depth_raw(base_buv + span_vec) - 1.0;
    float hit_r = -1.0;
    if (prev_diff >= 0.0) {
        hit_r = 1.0;
    } else {
        for (int i = 1; i <= 8; i++) {
            float r = 1.0 - float(i) * 0.25;
            float ray_d = 0.5 + 0.5 * r;
            float d = scene_depth_raw(base_buv + span_vec * r);
            float diff = d - ray_d;
            if (diff >= 0.0) {
                float denom = max(diff - prev_diff, 1e-4);
                float frac = clamp(-prev_diff / denom, 0.0, 1.0);
                hit_r = mix(prev_r, r, frac);
                break;
            }
            prev_r = r;
            prev_diff = diff;
        }
    }
    vec2 out_uv = base_buv + span_vec * hit_r;
    if (push_far > 0.0) {
        float far_w = clamp(-hit_r, 0.0, 1.0);
        out_uv = u_cam_gate + (out_uv - u_cam_gate) * (1.0 + push_far * far_w);
    }
    return clamp(out_uv, vec2(0.001), vec2(0.999));
}

// Aspect-preserving cover UV mapping for static scene backdrops and masks,
// as the camera sees them. With a depth map bound, 2.5D POM shifts foreground
// and distant layers around the portal focal plane (depth = 0.5).
vec2 backdrop_uv(vec2 uv) {
    float zoom = max(u_cam.z, 1.0);
    vec2 buv = clamp(u_cam.xy + (uv - 0.5) * backdrop_cover() / zoom, 0.0, 1.0);
    if (u_has_depth > 0.5) {
        float radial_k = log(zoom) * 0.032 * u_parallax.z;
        float push_far = log(zoom) * 0.036 * (1.0 - u_parallax.z);
        return parallax_uv_pom(buv, u_parallax.xy, radial_k, push_far);
    }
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

// Visibility gates for 3-tier Z-depth particles: vec3(far_occ, mid_occ, near_fade).
vec3 depth_tier_gates(float scene_d) {
    float far_occ = (u_has_depth > 0.5) ? fade_out(0.28, 0.46, scene_d) : 1.0;
    float mid_occ = (u_has_depth > 0.5) ? fade_out(0.64, 0.82, scene_d) : 1.0;
    float near_fade = fade_out(1.6, 3.6, max(u_cam.z, 1.0));
    return vec3(far_occ, mid_occ, near_fade);
}

// Aspect-correct 3D plane coordinates at depth `rel` (-1 = sky, 0 = portal, +1 = near fg),
// algebraically locked to `backdrop_uv` throughout resting sway and smooth across pushes.
vec2 depth_plane_pos(vec2 p, float rel) {
    float zoom = max(u_cam.z, 1.0);
    float z_eff = mix(zoom, 1.0 + log(zoom) * 0.65, smoothstep(1.3, 3.0, zoom));
    vec2 cov = max(backdrop_cover(), vec2(1e-4));
    vec2 cam_off = (u_cam.xy - 0.5) * (z_eff / zoom) + u_parallax.xy * rel;
    return p / z_eff + cam_off * vec2(aspect(), 1.0) / cov;
}

// 3-tier Z-depth rising embers/sparks returning vec3(far_occluded, mid_portal, near_bokeh).
vec3 depth_rising_embers(
    vec2 p,
    float scene_d,
    float t,
    float e,
    float bass_b,
    float speed,
    vec2 salt
) {
    vec3 gates = depth_tier_gates(scene_d);
    float env = 0.48 + 0.52 * e + 0.28 * u_slow.z;

    vec2 p_far = depth_plane_pos(p, -0.56);
    float sw_f = sin(t * 0.42 + p_far.y * 3.2) * (0.28 + 0.25 * u_slow.z);
    vec2 gpf = p_far * 40.0 - vec2(sw_f, t * (speed * 0.62));
    vec2 rnd_f = hash22(floor(gpf) + salt);
    vec2 pf = (rnd_f - 0.5) * 0.66 + 0.08 * vec2(cos(t * 1.4 + rnd_f.y * TAU), sin(t * 1.1 + rnd_f.x * TAU));
    float far_acc = fade_out(0.0, 0.042, length(fract(gpf) - 0.5 - pf))
        * step(0.84 - 0.10 * e, rnd_f.x) * env * 0.45 * gates.x;

    vec2 p_mid = depth_plane_pos(p, 0.06);
    float sw_m = sin(t * 0.52 + p_mid.y * 3.8 + 1.9) * (0.36 + 0.30 * u_slow.z);
    vec2 gpm = p_mid * 22.0 - vec2(sw_m, t * speed);
    vec2 rnd_m = hash22(floor(gpm) + salt * 1.7);
    vec2 pm = (rnd_m - 0.5) * 0.66 + 0.10 * vec2(cos(t * 1.7 + rnd_m.y * TAU), sin(t * 1.4 + rnd_m.x * TAU));
    float dm = length(fract(gpm) - 0.5 - pm);
    float mid_acc = (fade_out(0.0, 0.052, dm) + exp(-dm * 26.0) * 0.28)
        * step(0.85 - 0.10 * e, rnd_m.x) * env * 0.85 * gates.y;

    vec2 p_near = depth_plane_pos(p, 1.38);
    float sw_n = sin(t * 0.46 + p_near.y * 2.6 + 3.7) * 0.42;
    vec2 gpn = p_near * 8.0 - vec2(sw_n, t * (speed * 1.35));
    vec2 rnd_n = hash22(floor(gpn) + salt * 2.9);
    vec2 pn = (rnd_n - 0.5) * 0.52 + 0.08 * vec2(cos(t * 1.1 + rnd_n.y * TAU), sin(t * 0.9 + rnd_n.x * TAU));
    float nrad = (0.095 + 0.060 * rnd_n.y) * (1.0 + 0.18 * bass_b);
    float dn = length(fract(gpn) - 0.5 - pn) / max(nrad, 0.01);
    float near_acc = exp(-dn * dn * 1.15) * (0.70 + 0.30 * smoothstep(0.38, 0.92, dn) * fade_out(0.92, 1.45, dn))
        * step(0.905 - 0.04 * e, rnd_n.x) * env * 0.50 * gates.z;

    return vec3(clamp(far_acc, 0.0, 0.9), clamp(mid_acc, 0.0, 1.2), clamp(near_acc, 0.0, 0.85));
}

// 3-tier Z-depth snowfall returning vec3(far_occluded, mid_portal, near_bokeh).
vec3 depth_snow_layers(
    vec2 p,
    float scene_d,
    float t,
    float e,
    float bass_b,
    float speed,
    float sway_s,
    vec2 salt
) {
    vec3 gates = depth_tier_gates(scene_d);

    // Tier 0 (Far): 2 fine, dim, slow sub-layers drifting behind the portal and trees.
    float far_acc = 0.0;
    vec2 p_far = depth_plane_pos(p, -0.58);
    for (int i = 0; i < 2; i++) {
        float fi = float(i);
        float scale = mix(56.0, 42.0, fi);
        float sway = sin(t * 0.24 + fi * 2.1 + p_far.y * 2.0) * (sway_s * 0.55);
        vec2 gp = p_far * scale + vec2(-sway - t * 0.03, t * (speed * (0.52 + 0.14 * fi)));
        vec2 id = floor(gp);
        vec2 f = fract(gp) - 0.5;
        vec2 rnd = hash22(id + (fi + 1.0) * salt);
        vec2 pos = (rnd - 0.5) * 0.72
            + 0.06 * vec2(sin(t * 0.65 + rnd.y * TAU), cos(t * 0.55 + rnd.x * TAU));
        float occupied = step(0.76 - 0.10 * e, rnd.x);
        float rad = mix(0.028, 0.036, fi) * (0.75 + 0.45 * rnd.y);
        float d = length(f - pos) / max(rad, 0.005);
        far_acc += exp(-d * d * 2.6) * occupied * (0.30 + 0.22 * e);
    }

    // Tier 1 (Mid): 2 crisp sub-layers drifting at the stone portal plane.
    float mid_acc = 0.0;
    vec2 p_mid = depth_plane_pos(p, 0.06);
    for (int i = 0; i < 2; i++) {
        float fi = float(i);
        float scale = mix(29.0, 21.0, fi);
        float sway = sin(t * 0.30 + fi * 1.7 + p_mid.y * 2.4) * (sway_s * 0.90 + 0.10 * u_slow.y);
        vec2 gp = p_mid * scale + vec2(-sway - t * 0.06, t * (speed * (0.95 + 0.18 * fi)));
        vec2 id = floor(gp);
        vec2 f = fract(gp) - 0.5;
        vec2 rnd = hash22(id + (fi + 4.0) * salt);
        vec2 pos = (rnd - 0.5) * 0.70
            + 0.08 * vec2(sin(t * 0.80 + rnd.y * TAU), cos(t * 0.68 + rnd.x * TAU));
        float occupied = step(0.78 - 0.12 * e, rnd.x);
        float rad = mix(0.040, 0.052, fi) * (0.72 + 0.48 * rnd.y);
        float d = length(f - pos) / max(rad, 0.005);
        mid_acc += exp(-d * d * 2.0) * occupied * (0.58 + 0.38 * e);
    }

    // Tier 2 (Near Bokeh): sparse, larger, faster, softly defocused discs close to camera.
    float near_acc = 0.0;
    vec2 p_near = depth_plane_pos(p, 1.38);
    float n_sway = sin(t * 0.28 + p_near.y * 1.8) * (sway_s * 1.25);
    vec2 ngp = p_near * 8.5 + vec2(-n_sway - t * 0.11, t * (speed * 1.48));
    vec2 nid = floor(ngp);
    vec2 nf = fract(ngp) - 0.5;
    vec2 nrnd = hash22(nid + 9.3 * salt);
    vec2 npos = (nrnd - 0.5) * 0.52
        + 0.07 * vec2(sin(t * 0.52 + nrnd.y * TAU), cos(t * 0.44 + nrnd.x * TAU));
    float n_occ = step(0.885 - 0.045 * e, nrnd.x);
    float dof = 1.0 + 0.18 * bass_b;
    float nrad = (0.095 + 0.065 * nrnd.y) * dof;
    float nd = length(nf - npos) / max(nrad, 0.01);
    float bokeh = exp(-nd * nd * 1.15)
        * (0.72 + 0.28 * smoothstep(0.35, 0.92, nd) * fade_out(0.92, 1.45, nd));
    near_acc = bokeh * n_occ * (0.42 + 0.28 * e) * gates.z;

    return vec3(
        clamp(far_acc * gates.x, 0.0, 0.9),
        clamp(mid_acc * gates.y, 0.0, 1.2),
        clamp(near_acc, 0.0, 0.85)
    );
}

// Far (occluded behind portal) + Mid (portal plane) glowing ambient motes / fireflies.
vec3 depth_motes_far_mid(
    vec2 p,
    float scene_d,
    float t,
    float e,
    vec3 col_a,
    vec3 col_b,
    float seed
) {
    vec3 gates = depth_tier_gates(scene_d);
    float far_occ = gates.x;
    float mid_occ = gates.y;
    float shimmer_env = 0.55 + 0.55 * e + 0.35 * u_slow.z + 0.25 * u_slow.w;
    vec3 acc = vec3(0.0);

    // Tier 0 (Far): 10 smaller, dimmer, slower distant motes behind the portal.
    vec2 p_far = depth_plane_pos(p, -0.58);
    for (int i = 0; i < 10; i++) {
        float fi = float(i);
        float s1 = hash11(fi * 19.1 + seed);
        float s2 = hash11(fi * 41.7 + seed * 1.7);
        vec2 pos = vec2(
            (s1 - 0.5) * 1.56 + 0.08 * sin(t * (0.20 + 0.14 * s2) + fi * 1.9),
            (s2 - 0.5) * 0.72 + 0.06 * cos(t * (0.24 + 0.12 * s1) + fi * 2.5)
        );
        float blink = 0.42 + 0.58 * sin(t * (0.85 + 1.15 * s1) + fi * 3.3);
        float d = length(p_far - pos);
        float dot_f = exp(-d * d / (0.0048 * 0.0048)) * 0.75 + exp(-d * 145.0) * 0.25;
        acc += mix(col_a, col_b, s2) * dot_f * blink * shimmer_env * 0.40 * far_occ;
    }

    // Tier 1 (Mid): 12 crisp motes gliding around the stone portal's depth plane.
    vec2 p_mid = depth_plane_pos(p, 0.06);
    for (int i = 0; i < 12; i++) {
        float fi = float(i);
        float s1 = hash11(fi * 17.3 + seed + 31.0);
        float s2 = hash11(fi * 43.1 + seed * 2.3 + 11.0);
        vec2 pos = vec2(
            (s1 - 0.5) * 1.62 + 0.13 * sin(t * (0.30 + 0.20 * s2) + fi * 1.7),
            (s2 - 0.5) * 0.74 + 0.09 * cos(t * (0.34 + 0.18 * s1) + fi * 2.3)
        );
        float blink = 0.48 + 0.52 * sin(t * (1.25 + 1.45 * s1) + fi * 3.1);
        float d = length(p_mid - pos);
        float core = exp(-d * d / (0.0056 * 0.0056));
        float halo = exp(-d * 98.0) * 0.36;
        acc += mix(col_a, col_b, s2) * (core + halo) * blink * shimmer_env * 0.85 * mid_occ;
    }
    return acc;
}

// Tier 2 (Near Bokeh): sparse, larger, faster, softly blurred foreground bokeh motes.
vec3 depth_motes_near_bokeh(
    vec2 p,
    float t,
    float e,
    float bass_b,
    vec3 col_a,
    vec3 col_b,
    float seed
) {
    float near_fade = fade_out(1.6, 3.6, max(u_cam.z, 1.0));
    if (near_fade < 0.005) {
        return vec3(0.0);
    }
    vec2 p_near = depth_plane_pos(p, 1.42);
    float dof = 1.0 + 0.20 * bass_b;
    float env = (0.42 + 0.42 * e + 0.28 * u_slow.z + 0.22 * u_slow.w) * near_fade;
    vec3 acc = vec3(0.0);
    for (int i = 0; i < 7; i++) {
        float fi = float(i);
        float s1 = hash11(fi * 23.7 + seed);
        float s2 = hash11(fi * 53.3 + seed * 1.9);
        float vx = (hash11(fi * 7.9 + seed) - 0.5) * 0.028;
        float px = fract(s1 + t * (0.014 + vx) + 0.06 * sin(t * 0.24 + fi * 2.1)) * 2.10 - 1.05;
        float py = (s2 - 0.5) * 0.84 + 0.11 * cos(t * (0.28 + 0.16 * s1) + fi * 1.8);
        float blink = 0.45 + 0.55 * sin(t * (0.72 + 0.90 * s2) + fi * 2.7);
        float rad = (0.022 + 0.018 * s1) * dof;
        float d = length(p_near - vec2(px, py)) / max(rad, 0.005);
        float disc = exp(-d * d * 1.15)
            * (0.68 + 0.32 * smoothstep(0.40, 0.92, d) * fade_out(0.92, 1.45, d));
        float edge_x = fade_out(0.84, 1.02, abs(px));
        acc += mix(col_a, col_b, s2) * disc * blink * edge_x * env * 0.48;
    }
    return acc;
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
