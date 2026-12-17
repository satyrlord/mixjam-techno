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

pub(super) const DITHER: &str = r#"
// One LSB of interleaved gradient noise before quantization. Preserve black.
// Adapted from octopus7/rustlab, spellstage/src/finish.wgsl, MIT License.
float screen_dither(float luminance) {
    float noise = fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(0.06711056, 0.00583715)))) - 0.5;
    return noise / 255.0 * smoothstep(0.0, 0.02, luminance);
}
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
    if (u_grain > 0.0001) {
        uvec2 cell = uvec2(gl_FragCoord.xy / max(u_grain_px, 1.0));
        col += vec3(gaussian(cell) * u_grain * weight);
    } else if (u_fade < 1.0) {
        col += vec3(screen_dither(luma));
    }
    frag_color = vec4(clamp(col, 0.0, 1.0), 1.0);
}
"#;

pub(super) const SCENE_HEADER: &str = r#"#version 330 core
in vec2 v_uv;
out vec4 frag_color;
uniform float u_time;
uniform float u_travel;
uniform float u_travel_speed;
uniform vec4 u_band_energy;
uniform vec4 u_band_phase;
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
uniform sampler3D u_volume_noise;
// The camera on the backdrop: its centre in backdrop UV and its zoom.
uniform vec3 u_cam;
// The gate in backdrop UV.
uniform vec2 u_cam_gate;
// The color grade of a tunnel: rgb the tint, a its strength.
uniform vec4 u_tint;
// Signed particle-plane parallax (xy, read by depth_plane_pos), ambient sway
// weight (z), and bass breath (w). The backdrop itself stays rigid.
uniform vec4 u_parallax;
// Live Realm Gate glow color (rgb) and normalized bounce intensity (a).
uniform vec4 u_gate_light;
// 1.0 when an RGBA8 surface map is bound on u_depth_map, else 0.0.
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

// 1-tap RGBA8 surface map (R = occlusion depth, GB = normal.xy, A = cavity AO).
vec4 surface_map(vec2 buv) {
    return (u_has_depth > 0.5)
        ? textureLod(u_depth_map, clamp(buv, 0.0, 1.0), 0.0)
        : vec4(0.5, 0.5, 0.5, 1.0);
}

float scene_depth(vec2 buv) {
    return surface_map(buv).r;
}

vec3 surface_normal(vec4 surf) {
    vec2 nxy = surf.gb * 2.0 - 1.0;
    return normalize(vec3(nxy, sqrt(max(0.06, 1.0 - dot(nxy, nxy)))));
}

// Rigid aspect-preserving cover UV mapping for 4K backdrops and masks:
// keeps every architectural corner and hairline strictly undistorted.
vec2 backdrop_uv(vec2 uv) {
    float zoom = max(u_cam.z, 1.0);
    return clamp(
        u_cam.xy + (uv - 0.5) * backdrop_cover() / zoom,
        vec2(0.001),
        vec2(0.999)
    );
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

float noise_cell(vec2 x, vec2 y, vec2 f) {
    vec2 u = f * f * (3.0 - 2.0 * f);
    float a = hash21(vec2(x.x, y.x));
    float b = hash21(vec2(x.y, y.x));
    float c = hash21(vec2(x.x, y.y));
    float d = hash21(vec2(x.y, y.y));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

float vnoise(vec2 p) {
    vec2 i = floor(p);
    vec2 corners = vec2(0.0, 1.0);
    return noise_cell(i.x + corners, i.y + corners, fract(p));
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

float atmo_fbm(vec2 p) {
    float sum = 0.0;
    float amp = 0.5;
    for (int i = 0; i < 3; i++) {
        sum += amp * vnoise(p);
        p = rot(0.53) * p * 2.04 + vec2(11.3, 6.7);
        amp *= 0.5;
    }
    return sum;
}

// Dynamic 2D normal-mapped portal & sky relighting + soft drifting cloud shadows.
vec3 relight_2d(
    vec2 buv,
    vec3 bg_lin,
    vec4 surf,
    float sky_m,
    float t,
    float e,
    float k,
    vec3 sky_col,
    float sky_amp,
    float cloud_shadow
) {
    float land = 1.0 - clamp(sky_m * 0.92, 0.0, 1.0);
    vec3 nrm = surface_normal(surf);
    float ao = surf.a;
    float d = surf.r;
    float img_a = backdrop_aspect();

    vec3 col = bg_lin;
    if (cloud_shadow > 0.001) {
        vec2 cp = vec2(buv.x * img_a, buv.y) * 2.2 + vec2(-t * 0.22, t * 0.075);
        float c1 = vnoise(cp);
        float c2 = vnoise(cp * 2.1 + vec2(4.3 - t * 0.09, -2.7 + t * 0.06));
        float c_sh = smoothstep(0.28, 0.74, c1 * 0.62 + c2 * 0.38);
        col *= mix(1.0, 1.0 - cloud_shadow * 0.62, c_sh * land);
        vec3 sun_dir = normalize(vec3(0.55 * sin(t * 0.52 + 0.6), 0.54, 0.64));
        float sun_diff = max(dot(nrm, sun_dir), 0.0);
        col += bg_lin * sky_col * ((1.0 - c_sh) * sun_diff * (sky_amp * 2.15) * ao * land);
    } else if (sky_amp > 0.001) {
        vec3 sky_dir = normalize(vec3(0.48 * sin(t * 0.56), 0.58, 0.66));
        float sky_diff = clamp(dot(nrm, sky_dir) * 0.65 + 0.35, 0.0, 1.0);
        col += (bg_lin * 0.84 + vec3(0.02)) * sky_col * (sky_diff * (sky_amp * 1.35) * ao * land);
    }

    if (u_gate_light.a > 0.002) {
        vec3 frag_pos = vec3(buv * vec2(img_a, 1.0), d * 0.65);
        vec3 gate_pos = vec3(u_cam_gate * vec2(img_a, 1.0), 0.50 * 0.65 + 0.14);
        vec3 lv = gate_pos - frag_pos;
        float dist = length(lv);
        vec3 ldir = lv / max(dist, 1e-4);
        float att = (1.0 / (1.0 + dist * dist * 6.5)) * fade_out(0.68, 1.15, dist);
        float diff = clamp(dot(nrm, ldir) * 0.72 + 0.28, 0.0, 1.0);
        vec3 hdir = normalize(ldir + vec3(0.0, 0.0, 1.0));
        float spec = pow(max(dot(nrm, hdir), 0.0), 18.0) * 0.24;
        float flicker = 0.62 + 0.38 * sin(t * 3.6 + d * 8.0) * cos(t * 2.2 - buv.x * 5.0);
        float pulse = (0.36 + 0.64 * e + 0.44 * u_slow.z + 0.72 * k) * flicker * u_gate_light.a;
        col += u_gate_light.rgb * ((bg_lin * 0.90 + vec3(0.08)) * diff + vec3(spec * 1.45))
            * (att * ao * land * pulse * 0.92);
    }
    return max(col, vec3(0.0));
}

// Single-pass radial-blur crepuscular rays occluded by the surface-map depth,
// with a sweeping light source and cloud breaks. Without a surface map the
// rays stay unoccluded, like the particle tiers in `depth_tier_gates`.
float volumetric_god_rays(vec2 buv, vec2 light_uv, float t, float e, float density) {
    vec2 sweep_uv = vec2(
        clamp(light_uv.x + 0.14 * sin(t * 0.32), 0.06, 0.94),
        clamp(light_uv.y + 0.025 * cos(t * 0.24), 0.78, 0.98)
    );
    float jitter = fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(0.06711056, 0.00583715))));
    vec2 ray_step = (buv - sweep_uv) * (density / 10.0);
    vec2 ray_uv = buv - ray_step * jitter;
    float acc = 0.0;
    float weight_sum = 0.0;
    float decay = 1.0;
    for (int i = 0; i < 10; i++) {
        float open_sky = (u_has_depth > 0.5) ? fade_out(0.24, 0.44, scene_depth(ray_uv)) : 1.0;
        acc += open_sky * decay;
        weight_sum += decay;
        decay *= 0.84;
        ray_uv -= ray_step;
    }
    float shafts = acc / max(weight_sum, 1e-4);
    vec2 dv = (buv - sweep_uv) * vec2(backdrop_aspect(), 1.0);
    float ang = polar_angle(dv);
    float n_ang1 = vnoise(vec2(ang * 3.0 + t * 0.56, 1.7 + t * 0.16));
    float n_ang2 = vnoise(vec2(ang * 6.8 - t * 0.44, 5.3 - t * 0.14));
    float streaks = smoothstep(0.32, 0.84, n_ang1 * 0.60 + n_ang2 * 0.40);
    float stream = 0.78 + 0.22 * sin(length(dv) * 14.0 - t * 1.45 + ang * 4.0);
    float dist_fade = smoothstep(0.05, 0.22, length(dv)) * fade_out(0.24, 1.38, length(dv));
    float fg_fade = fade_out(0.74, 0.94, scene_depth(buv));
    float drive = 0.42 + 0.58 * e + 0.36 * u_slow.z + 0.24 * kick();
    return shafts * streaks * stream * dist_fade * fg_fade * drive;
}

// 3-slice depth-occluded rolling mist: far valley behind spires/towers, mid gap,
// and low ground/shoreline fog gently catching the Realm Gate glow.
vec3 depth_sliced_mist(
    vec2 p,
    vec2 buv,
    float scene_d,
    float atmo_m,
    float t,
    float e,
    vec3 far_col,
    vec3 near_col,
    float far_gain,
    float mid_gain,
    float ground_gain
) {
    vec2 p_far = depth_plane_pos(p, -0.52);
    vec2 p_mid = depth_plane_pos(p, -0.14);
    vec2 p_gnd = depth_plane_pos(p, 0.26);

    float terrain = smoothstep(0.04, 0.16, scene_d);
    float w_far = terrain * fade_out(0.26, 0.50, scene_d);
    float w_mid = smoothstep(0.18, 0.40, scene_d) * fade_out(0.56, 0.80, scene_d);
    float w_gnd = smoothstep(0.42, 0.72, scene_d) * fade_out(0.02, 0.46, buv.y);

    float n_far = smoothstep(0.32, 0.76, atmo_fbm(vec2(p_far.x * 2.3 - t * 0.16, p_far.y * 4.0 + 1.1 + 0.12 * sin(t * 0.35 + p_far.x * 2.0))));
    float n_mid = smoothstep(0.32, 0.76, atmo_fbm(vec2(p_mid.x * 3.2 + t * 0.23, p_mid.y * 5.0 + 4.3 + 0.14 * cos(t * 0.42 - p_mid.x * 2.5))));
    float n_gnd = smoothstep(0.30, 0.74, atmo_fbm(vec2(p_gnd.x * 2.9 - t * 0.31, p_gnd.y * 5.4 + 8.7 - t * 0.06)));

    float drive = clamp(atmo_m * 0.85 + 0.15 * terrain, 0.0, 1.0) * (0.52 + 0.56 * e);
    float g_dist = length((buv - u_cam_gate) * vec2(backdrop_aspect(), 1.0));
    float gate_scatter = fade_out(0.05, 0.54, g_dist) * u_gate_light.a * 0.78;
    vec3 gnd_col = mix(near_col, max(near_col, u_gate_light.rgb), gate_scatter);

    return (far_col * (n_far * w_far * far_gain + n_mid * w_mid * mid_gain)
        + gnd_col * (n_gnd * w_gnd * ground_gain)) * drive;
}

// Rain Mirror. Adapted from Gökay Aydoğan's glsl-studies, liquids/14, MIT.
// Drops stay attached to the photograph while the camera approaches the gate.
// Only the 28 most recent drops can still contribute to the 1.32-second tail.
vec2 rain_slope(vec2 buv) {
    vec2 p = buv * vec2(5.2, 8.6);
    float clock = mod(u_time * 10.0, 60.0);
    vec2 slope = vec2(0.0);
    for (int i = 0; i < 28; i++) {
        float k = mod(floor(clock) - float(i), 60.0);
        float age = (fract(clock) + float(i) - 0.62 * hash21(vec2(k, 9.0))) * 0.05;
        if (age <= 0.0 || age >= 1.32) {
            continue;
        }
        vec2 delta = p - hash22(vec2(k, 14.0)) * vec2(5.2, 3.2);
        float r = length(delta);
        float x = r - 0.91 * age;
        float width = 0.056 + 0.144 * age;
        if (abs(x) > 3.0 * width) {
            continue;
        }
        float wave = exp(-x * x / (width * width)) * cos(49.0 * x + 22.0 * x * x + 2.8 * age);
        float lip = (r - 0.034) / 0.024;
        float splash = exp(-lip * lip - age * 16.0);
        float fade = smoothstep(0.0, 0.048, age) * fade_out(0.55, 1.32, age);
        float amp = 0.62 + 0.66 * hash21(vec2(k, 5.0));
        slope += delta / max(r, 0.01) * amp * fade * (0.123 * wave / (1.0 + 3.7 * age) + 0.43 * splash);
    }
    return slope;
}

// Keep the existing water sample if a drop would refract a dry bank into it.
// The channel is local to the landscape: R for Zen, A for New Town, G elsewhere.
vec3 rain_mirror(vec2 buv, float water, int channel, inout vec2 sample_uv) {
    float wet = smoothstep(0.15, 0.83, water) * fade_out(0.32, 0.40, buv.y);
    if (wet <= 0.0) {
        return vec3(0.0);
    }
    vec2 slope = rain_slope(buv);
    vec2 offset = slope * vec2(0.033, 0.065) * wet * (0.83 + 0.44 * u_slow.x);
    vec2 displaced = clamp(sample_uv + offset, vec2(0.002), vec2(0.998));
    if (textureLod(u_scene_mask, displaced, 0.0)[channel] > 0.58) {
        sample_uv = displaced;
    }
    float shine = max(0.0, dot(slope, vec2(0.31, 0.92)));
    return vec3(0.14, 0.26, 0.38) * wet * shine * (0.74 + u_slow.w);
}

// Shimmering wave-broken reflection column and subtle caustic shimmer on water below the portal.
vec3 portal_water_reflection(vec2 buv, float water_m, vec2 wave_n, float t, float e) {
    if (water_m < 0.01 || u_gate_light.a < 0.01 || buv.y > u_cam_gate.y + 0.05) {
        return vec3(0.0);
    }
    float dy = max(u_cam_gate.y + 0.02 - buv.y, 0.0);
    float spread = 0.048 + dy * 0.26;
    float dx = (buv.x - u_cam_gate.x) * backdrop_aspect() + wave_n.x * 0.34;
    float col_env = exp(-(dx * dx) / (2.0 * spread * spread)) * exp(-dy * 4.0);
    float scan = 0.50 + 0.50 * sin(buv.y * 190.0 - t * 4.8 + wave_n.x * 30.0);
    vec2 c_uv = vec2(buv.x * backdrop_aspect() * 14.0, buv.y * 18.0) + wave_n * 3.6;
    float caustic = pow(abs(sin(c_uv.x + t * 1.9) * cos(c_uv.y - t * 1.5)), 4.0);
    float amp = (col_env * scan * 0.78 + caustic * col_env * 0.36)
        * water_m * u_gate_light.a * (0.48 + 0.60 * e);
    return u_gate_light.rgb * amp;
}

// Smooth continuous hearth/window flicker (zero grid seams even at 12x portal zoom).
float window_hearth_glow(vec2 buv, float mask_w, vec2 grid, float t, float e, float k) {
    if (mask_w < 0.01) {
        return 0.0;
    }
    vec2 gp = buv * (grid * 0.48);
    float w1 = vnoise(gp + vec2(t * 1.35, -t * 0.92));
    float w2 = vnoise(gp * 1.85 + vec2(-t * 2.15, t * 1.65) + vec2(11.3, 7.1));
    float wave = 0.18 + 0.82 * smoothstep(0.24, 0.80, w1 * 0.55 + w2 * 0.45);
    float beat_wink = mix(0.88, 1.12 + 0.65 * k, smoothstep(0.42, 0.82, w2));
    return mask_w * wave * beat_wink * (0.42 + 0.58 * e + 0.36 * u_slow.z + 0.28 * u_slow.w);
}

// 3x3 neighbor-checked near-plane bokeh layer with uncorrelated position/size hashes
// so large defocused discs never clip along grid cell boundaries.
float depth_near_bokeh_grid(
    vec2 gp,
    float t,
    float thresh,
    float rad_base,
    float rad_span,
    float dof,
    vec2 salt
) {
    vec2 base_id = floor(gp);
    vec2 base_f = fract(gp) - 0.5;
    float acc = 0.0;
    for (int oy = -1; oy <= 1; oy++) {
        for (int ox = -1; ox <= 1; ox++) {
            vec2 off = vec2(float(ox), float(oy));
            vec2 cid = base_id + off;
            vec2 prnd = hash22(cid + salt);
            vec2 arnd = hash22(cid + salt * 2.31 + vec2(37.2, 91.7));
            if (arnd.x >= thresh) {
                vec2 cpos = (prnd - 0.5) * 0.58
                    + 0.07 * vec2(sin(t * 0.95 + prnd.y * TAU), cos(t * 0.80 + prnd.x * TAU));
                float rad = (rad_base + rad_span * arnd.y) * dof;
                float d = length(base_f - (off + cpos)) / max(rad, 0.01);
                acc += exp(-d * d * 1.15)
                    * (0.72 + 0.28 * smoothstep(0.35, 0.92, d) * fade_out(0.92, 1.45, d));
            }
        }
    }
    return acc;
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
    vec2 id_f = floor(gpf);
    vec2 prnd_f = hash22(id_f + salt);
    float occ_f = step(0.84 - 0.10 * e, hash21(id_f + salt * 1.9 + vec2(13.7, 29.1)));
    vec2 pf = (prnd_f - 0.5) * 0.56 + 0.07 * vec2(cos(t * 1.4 + prnd_f.y * TAU), sin(t * 1.1 + prnd_f.x * TAU));
    float far_acc = fade_out(0.0, 0.042, length(fract(gpf) - 0.5 - pf)) * occ_f * env * 0.45 * gates.x;

    vec2 p_mid = depth_plane_pos(p, 0.06);
    float sw_m = sin(t * 0.52 + p_mid.y * 3.8 + 1.9) * (0.36 + 0.30 * u_slow.z);
    vec2 gpm = p_mid * 22.0 - vec2(sw_m, t * speed);
    vec2 id_m = floor(gpm);
    vec2 prnd_m = hash22(id_m + salt * 1.7);
    float occ_m = step(0.85 - 0.10 * e, hash21(id_m + salt * 2.3 + vec2(41.3, 17.9)));
    vec2 pm = (prnd_m - 0.5) * 0.48 + 0.06 * vec2(cos(t * 1.7 + prnd_m.y * TAU), sin(t * 1.4 + prnd_m.x * TAU));
    float dm = length(fract(gpm) - 0.5 - pm);
    float mid_acc = (fade_out(0.0, 0.052, dm) + exp(-dm * 26.0) * 0.28 * fade_out(0.14, 0.195, dm))
        * occ_m * env * 0.85 * gates.y;

    vec2 p_near = depth_plane_pos(p, 1.38);
    float sw_n = sin(t * 0.46 + p_near.y * 2.6 + 3.7) * 0.42;
    vec2 gpn = p_near * 8.0 - vec2(sw_n, t * (speed * 1.35));
    float near_acc = depth_near_bokeh_grid(
        gpn,
        t,
        0.905 - 0.04 * e,
        0.095,
        0.060,
        1.0 + 0.18 * bass_b,
        salt * 2.9
    ) * env * 0.50 * gates.z;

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
        float sway = sin(t * 0.55 + fi * 2.1 + p_far.y * 2.0) * (sway_s * 0.65);
        vec2 gp = p_far * scale + vec2(-sway - t * 0.08, t * (speed * (0.72 + 0.18 * fi)));
        vec2 id = floor(gp);
        vec2 f = fract(gp) - 0.5;
        vec2 prnd = hash22(id + (fi + 1.0) * salt);
        vec2 arnd = hash22(id + (fi + 1.0) * salt * 2.13 + vec2(19.4, 53.1));
        vec2 pos = (prnd - 0.5) * 0.54
            + 0.06 * vec2(sin(t * 1.1 + prnd.y * TAU), cos(t * 0.9 + prnd.x * TAU));
        float occupied = step(0.76 - 0.10 * e, arnd.x);
        float rad = mix(0.028, 0.036, fi) * (0.75 + 0.45 * arnd.y);
        float d = length(f - pos) / max(rad, 0.005);
        far_acc += exp(-d * d * 2.6) * occupied * (0.30 + 0.22 * e);
    }

    // Tier 1 (Mid): 2 crisp sub-layers drifting at the stone portal plane.
    float mid_acc = 0.0;
    vec2 p_mid = depth_plane_pos(p, 0.06);
    for (int i = 0; i < 2; i++) {
        float fi = float(i);
        float scale = mix(29.0, 21.0, fi);
        float sway = sin(t * 0.68 + fi * 1.7 + p_mid.y * 2.4) * (sway_s * 1.05 + 0.14 * u_slow.y);
        vec2 gp = p_mid * scale + vec2(-sway - t * 0.16, t * (speed * (1.28 + 0.24 * fi)));
        vec2 id = floor(gp);
        vec2 f = fract(gp) - 0.5;
        vec2 prnd = hash22(id + (fi + 4.0) * salt);
        vec2 arnd = hash22(id + (fi + 4.0) * salt * 2.17 + vec2(27.8, 61.3));
        vec2 pos = (prnd - 0.5) * 0.48
            + 0.06 * vec2(sin(t * 1.35 + prnd.y * TAU), cos(t * 1.15 + prnd.x * TAU));
        float occupied = step(0.78 - 0.12 * e, arnd.x);
        float rad = mix(0.040, 0.052, fi) * (0.72 + 0.48 * arnd.y);
        float d = length(f - pos) / max(rad, 0.005);
        mid_acc += exp(-d * d * 2.0) * occupied * (0.58 + 0.38 * e);
    }

    // Tier 2 (Near Bokeh): 3x3 neighbor-checked large defocused discs close to camera.
    vec2 p_near = depth_plane_pos(p, 1.38);
    float n_sway = sin(t * 0.62 + p_near.y * 1.8) * (sway_s * 1.45);
    vec2 ngp = p_near * 8.5 + vec2(-n_sway - t * 0.28, t * (speed * 1.95));
    float near_acc = depth_near_bokeh_grid(
        ngp,
        t,
        0.885 - 0.045 * e,
        0.095,
        0.065,
        1.0 + 0.18 * bass_b,
        9.3 * salt
    ) * (0.42 + 0.28 * e) * gates.z;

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
            (s1 - 0.5) * 1.56 + 0.10 * sin(t * (0.38 + 0.24 * s2) + fi * 1.9),
            (s2 - 0.5) * 0.72 + 0.07 * cos(t * (0.44 + 0.22 * s1) + fi * 2.5)
        );
        float blink = 0.42 + 0.58 * sin(t * (1.45 + 1.85 * s1) + fi * 3.3);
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
            (s1 - 0.5) * 1.62 + 0.15 * sin(t * (0.56 + 0.34 * s2) + fi * 1.7),
            (s2 - 0.5) * 0.74 + 0.11 * cos(t * (0.62 + 0.32 * s1) + fi * 2.3)
        );
        float blink = 0.48 + 0.52 * sin(t * (2.10 + 2.20 * s1) + fi * 3.1);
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
        float px = fract(s1 + t * (0.045 + vx * 2.2) + 0.07 * sin(t * 0.55 + fi * 2.1)) * 2.10 - 1.05;
        float py = (s2 - 0.5) * 0.84 + 0.12 * cos(t * (0.52 + 0.28 * s1) + fi * 1.8);
        float blink = 0.45 + 0.55 * sin(t * (1.30 + 1.50 * s2) + fi * 2.7);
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

pub(super) const DETAIL_MAIN: &str = r#"
void main() {
    vec4 layer = detail(backdrop_uv(v_uv));
    bool bad = any(isnan(layer)) || any(isinf(layer));
    frag_color = bad ? vec4(0.0) : clamp(layer, 0.0, 1.0);
}
"#;

pub(super) const COMP_MAIN: &str = r#"
uniform bool u_dither;
void main() {
    vec3 c = comp();
#ifdef INHABITED
    c = inhabit(v_uv, backdrop_uv(v_uv), c);
#endif
    bool bad = any(isnan(c)) || any(isinf(c));
    c = bad ? vec3(0.0) : clamp(c, 0.0, 1.0);
    vec3 graded = luma(c) * u_tint.rgb / max(luma(u_tint.rgb), 0.05);
    c = mix(c, clamp(mix(c, graded, 0.12), 0.0, 1.0), u_tint.a);
    if (u_dither) {
        c += vec3(screen_dither(luma(c)));
    }
    frag_color = vec4(c, 1.0);
}
"#;
