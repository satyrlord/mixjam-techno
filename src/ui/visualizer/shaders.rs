//! Original GLSL fragment shaders for Visualizer Party mode.

pub(super) const PRESET_COUNT: usize = mixjam_techno::application::options::VISUALIZER_PRESETS;

pub(super) struct PartyPreset {
    pub(super) name: &'static str,
    pub(super) body: &'static str,
}

pub(super) fn preset_fragment_source(index: usize) -> String {
    let body = PRESETS[index % PRESET_COUNT].body;
    [SCENE_PREAMBLE, body].concat()
}

pub(super) const FULLSCREEN_VERT: &str = r#"#version 330 core
out vec2 v_uv;
void main() {
    vec2 pos = vec2((gl_VertexID & 1) * 4 - 1, (gl_VertexID & 2) * 2 - 1);
    v_uv = pos * 0.5 + 0.5;
    gl_Position = vec4(pos, 0.0, 1.0);
}
"#;

pub(super) const BLIT_FRAG: &str = r#"#version 330 core
in vec2 v_uv;
out vec4 frag_color;
uniform sampler2D u_tex_a;
uniform sampler2D u_tex_b;
uniform float u_blend;
uniform float u_flash_cap;

void main() {
    vec3 a = texture(u_tex_a, v_uv).rgb;
    vec3 b = texture(u_tex_b, v_uv).rgb;
    vec3 col = mix(a, b, clamp(u_blend, 0.0, 1.0));
    col += vec3(0.18, 0.21, 0.24) * pow(clamp(u_flash_cap, 0.0, 1.0), 1.4);
    frag_color = vec4(clamp(col, 0.0, 1.0), 1.0);
}
"#;

const SCENE_PREAMBLE: &str = r#"#version 330 core
in vec2 v_uv;
out vec4 frag_color;
uniform float u_time;
uniform vec2 u_resolution;
uniform float u_beat_phase;
uniform float u_bar_phase;
uniform vec4 u_fast;
uniform vec4 u_slow;
uniform vec4 u_punch;
uniform float u_level;
uniform float u_flux;
uniform float u_flash;
uniform sampler2D u_prev;
uniform sampler2D u_spectrum;

vec2 scene_pos() {
    float aspect = u_resolution.x / max(u_resolution.y, 1.0);
    return (v_uv - 0.5) * vec2(aspect, 1.0);
}

float sample_spec(float u) {
    return texture(u_spectrum, vec2(clamp(u, 0.0, 1.0), 0.5)).r;
}

float dyn_gain() {
    return clamp(0.10 + 0.95 * u_level + 0.35 * u_punch.x, 0.10, 1.35);
}

vec3 zoom_prev(float scale, float decay) {
    float scaled = mix(scale, scale - 0.032 * u_punch.x, 0.85);
    vec2 uv = clamp(0.5 + (v_uv - 0.5) * scaled, 0.002, 0.998);
    float adaptive_decay = decay * (0.38 + 0.62 * clamp(u_level + u_punch.x * 0.4, 0.0, 1.0));
    return texture(u_prev, uv).rgb * adaptive_decay;
}
"#;

pub(super) const PRESETS: [PartyPreset; PRESET_COUNT] = [
    PartyPreset {
        name: "Orbital Warp",
        body: ORBITAL_WARP_BODY,
    },
    PartyPreset {
        name: "Starfield Tunnel",
        body: STARFIELD_TUNNEL_BODY,
    },
    PartyPreset {
        name: "Harmonic Ring",
        body: HARMONIC_RING_BODY,
    },
    PartyPreset {
        name: "Particle Drift",
        body: PARTICLE_DRIFT_BODY,
    },
    PartyPreset {
        name: "Prism Kaleidoscope",
        body: PRISM_KALEIDOSCOPE_BODY,
    },
    PartyPreset {
        name: "Solar Plasma",
        body: SOLAR_PLASMA_BODY,
    },
    PartyPreset {
        name: "Deep Nebula",
        body: DEEP_NEBULA_BODY,
    },
    PartyPreset {
        name: "Faceted Crystal",
        body: FACETED_CRYSTAL_BODY,
    },
];

const ORBITAL_WARP_BODY: &str = r#"
vec3 palette(float t) {
    vec3 a = vec3(0.42, 0.56, 0.78);
    vec3 b = vec3(0.48, 0.40, 0.36);
    vec3 d = vec3(0.06, 0.30, 0.66);
    return a + b * cos(6.28318 * (t + d));
}

void main() {
    vec2 p = scene_pos();
    float r = length(p);
    float ang = atan(p.y, p.x);

    float bass = u_fast.x;
    float mid = u_fast.y + u_fast.z;
    float gain = dyn_gain();
    float zoom = 0.974 - 0.042 * bass - 0.030 * u_punch.x;
    float twist = 0.055 * (u_level + u_punch.y) * sin(u_time + r * 3.0) + 0.02 * u_flux;
    float cs = cos(twist);
    float sn = sin(twist);
    vec2 prev_uv = 0.5 + mat2(cs, -sn, sn, cs) * ((v_uv - 0.5) * zoom);
    vec3 prev = texture(u_prev, clamp(prev_uv, 0.002, 0.998)).rgb * (0.35 + 0.52 * u_level);

    float spec = sample_spec(fract(ang / 6.28318 + 0.5));
    float amp_r = 0.16 + 0.24 * spec * (0.25 + 0.95 * gain) + 0.07 * u_punch.x;
    float wave = exp(-26.0 * abs(r - (amp_r + 0.05 * sin(ang * 5.0 + u_time * 1.6))));
    float core = exp(-6.5 * r) * (0.12 + 0.95 * bass + 0.55 * u_punch.x);

    vec3 tint = palette(u_bar_phase + r * 0.7 + u_time * 0.06);
    vec3 ink = tint * (wave * (0.16 + 0.95 * gain + 0.35 * mid) + core * 0.75);
    ink += vec3(0.42, 0.92, 0.45) * wave * u_flash * 0.35;
    vec3 mixed = clamp(prev * 0.62 + ink * 0.92, 0.0, 1.0);
    frag_color = vec4(max(prev * 0.85, mixed), 1.0);
}
"#;

const STARFIELD_TUNNEL_BODY: &str = r#"
float hash21(vec2 p) {
    p = fract(p * vec2(123.34, 456.21));
    p += dot(p, p + 45.32);
    return fract(p.x * p.y);
}

vec3 star_layer(vec2 uv, float scale, float depth_bias, float boost) {
    vec2 gv = fract(uv * scale) - 0.5;
    vec2 id = floor(uv * scale);
    float rnd = hash21(id + depth_bias);
    vec2 off = vec2(rnd - 0.5, fract(rnd * 17.3) - 0.5) * 0.65;
    float d = length(gv - off);
    float size = (0.025 + 0.045 * fract(rnd * 31.7)) * (0.7 + 0.9 * boost);
    float glow = smoothstep(size, 0.0, d);
    vec3 hue = mix(vec3(0.35, 0.72, 1.0), vec3(0.78, 0.96, 0.52), fract(rnd * 7.1));
    return hue * glow * (0.25 + 1.25 * boost * step(0.40, rnd));
}

void main() {
    vec2 p = scene_pos();
    float r = max(length(p), 0.032);
    float ang = atan(p.y, p.x);

    float gain = dyn_gain();
    float travel = u_time * 1.2 + u_bar_phase * 2.0;
    vec2 tunnel = vec2(ang / 6.28318 + 0.5, 0.55 / r + travel);
    float spec = sample_spec(fract(tunnel.x * 2.0));

    vec3 col = vec3(0.012, 0.018, 0.040);
    for (int i = 0; i < 4; i++) {
        float fi = float(i);
        vec2 drift = tunnel + vec2(fi * 0.13 + u_time * 0.02, fi * 0.71 + travel * 0.45);
        col += star_layer(drift, 8.0 + fi * 4.5, fi * 19.0, gain) * (1.0 - fi * 0.18);
    }

    float rings = pow(0.5 + 0.5 * cos((0.75 / r - travel * 3.0) * 6.28318), 8.0);
    float shock_r = 0.14 + 0.36 * u_beat_phase + 0.06 * u_punch.x;
    float beat_ring = exp(-20.0 * abs(r - shock_r));
    col += vec3(0.24, 0.62, 0.98) * rings * (0.06 + 1.15 * spec * gain);
    col += vec3(0.78, 0.96, 0.42) * beat_ring * (0.08 + 1.15 * u_fast.x + 0.65 * u_punch.x);
    frag_color = vec4(clamp(max(col, zoom_prev(0.976, 0.75)), 0.0, 1.0), 1.0);
}
"#;

const HARMONIC_RING_BODY: &str = r#"
void main() {
    vec2 p = scene_pos();
    float r = length(p);
    float ang = atan(p.y, p.x);
    float u_sym = abs(mod(ang / 3.14159265 + 1.0, 2.0) - 1.0);
    float spec = sample_spec(u_sym * 0.92 + 0.04);

    float gain = dyn_gain();
    float bass = u_fast.x + 0.6 * u_punch.x;
    float base_r = 0.15 + 0.09 * bass;
    float outer_r = base_r + 0.26 * spec * (0.20 + 0.95 * gain);
    outer_r += 0.025 * u_fast.w * sin(ang * 8.0 + u_time * 3.0);

    float ribbon = exp(-30.0 * abs(r - outer_r));
    float inner_ring = exp(-44.0 * abs(r - (base_r * 0.70)));
    float halo = smoothstep(outer_r + 0.12, outer_r - 0.01, r) * (0.04 + 0.20 * gain);

    vec3 neon_a = vec3(0.76, 0.96, 0.38);
    vec3 neon_b = vec3(0.24, 0.80, 0.98);
    vec3 neon_c = vec3(0.98, 0.40, 0.64);
    vec3 ring_col = mix(neon_b, neon_a, clamp(spec * 1.4, 0.0, 1.0));
    ring_col = mix(ring_col, neon_c, clamp(u_fast.w * 0.9 + u_punch.z * 0.4, 0.0, 1.0));

    vec3 col = vec3(0.015, 0.018, 0.028);
    col += ring_col * (ribbon * (0.18 + 1.35 * gain + 0.55 * u_flux) + halo);
    col += neon_a * inner_ring * (0.12 + 1.05 * bass + 0.40 * u_flash);
    frag_color = vec4(clamp(max(zoom_prev(0.980, 0.82), col), 0.0, 1.0), 1.0);
}
"#;

const PARTICLE_DRIFT_BODY: &str = r#"
vec2 hash22(vec2 p) {
    vec3 p3 = fract(vec3(p.xyx) * vec3(0.1031, 0.1030, 0.0973));
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.xx + p3.yz) * p3.zy);
}

void main() {
    vec2 p = scene_pos();
    float gain = dyn_gain();
    vec3 acc = vec3(0.012, 0.015, 0.026);

    for (int layer = 0; layer < 3; layer++) {
        float fl = float(layer);
        float scale = 5.0 + fl * 3.5;
        vec2 flow = p * scale + vec2(u_time * (0.38 + 0.28 * fl), fl * 4.2);
        vec2 gv = fract(flow) - 0.5;
        vec2 id = floor(flow);
        vec2 rnd = hash22(id + fl * 17.0);
        float spin = u_time * (0.9 + 0.6 * rnd.x) + u_bar_phase * 6.28318;
        vec2 pos = 0.32 * sin(rnd * 6.28318 + spin);
        float d = length(gv - pos);
        float band = sample_spec(rnd.y);
        float radius = 0.035 + 0.14 * band * (0.25 + 0.9 * gain) + 0.05 * u_punch.x;
        float spark = exp(-d * d / max(radius * radius * 0.32, 0.001));
        vec3 hue = mix(vec3(0.32, 0.78, 0.98), vec3(0.98, 0.62, 0.28), rnd.x);
        hue = mix(hue, vec3(0.76, 0.96, 0.38), u_punch.z * 0.45);
        acc += hue * spark * (0.14 + 1.25 * band * gain) / (1.0 + fl * 0.35);
    }

    vec3 prev = texture(u_prev, clamp(v_uv - vec2(0.003, 0.001), 0.002, 0.998)).rgb;
    prev *= 0.28 + 0.52 * clamp(u_level, 0.0, 1.0);
    vec3 col = clamp(max(prev, acc) + vec3(0.20, 0.24, 0.14) * u_flash * 0.45, 0.0, 1.0);
    frag_color = vec4(col, 1.0);
}
"#;

const PRISM_KALEIDOSCOPE_BODY: &str = r#"
vec3 prism_hue(float t) {
    return 0.52 + 0.48 * cos(6.28318 * (t + vec3(0.0, 0.33, 0.67)));
}

void main() {
    vec2 p = scene_pos();
    float r = length(p);
    float gain = dyn_gain();
    float ang = atan(p.y, p.x) + u_time * 0.25 + u_bar_phase * 1.0472 + 0.25 * u_punch.y;

    float seg = 6.28318 / 6.0;
    ang = abs(mod(ang, seg) - 0.5 * seg);
    vec2 kp = vec2(cos(ang), sin(ang)) * r;

    float spec = sample_spec(r * 1.1);
    float pattern = sin(kp.x * 16.0 - u_time * 2.4) * cos(kp.y * 16.0 + u_fast.x * 5.5);
    float edge = smoothstep(0.42, 0.02, abs(pattern)) * exp(-1.5 * r);
    float ring_r = 0.16 + 0.26 * u_fast.y + 0.14 * u_punch.x;
    float diamond = exp(-24.0 * abs(r - ring_r));

    vec3 col = prism_hue(r * 0.7 + u_time * 0.14 + spec * 0.45) * (edge + diamond * 1.1);
    col *= 0.14 + 1.25 * gain + 0.55 * u_punch.x + 0.35 * u_flash;
    frag_color = vec4(clamp(max(col, zoom_prev(0.974, 0.76)), 0.0, 1.0), 1.0);
}
"#;

const SOLAR_PLASMA_BODY: &str = r#"
void main() {
    float gain = dyn_gain();
    vec2 p = scene_pos() * (2.6 + 1.2 * u_level + 0.6 * u_punch.x);
    float t = u_time * 1.2;

    float w1 = sin(p.x * 1.7 + t + u_fast.x * 3.0);
    float w2 = sin(p.y * 2.1 - t * 1.2 + u_fast.y * 3.2);
    float w3 = sin((p.x + p.y) * 1.4 + t * 0.8 + u_bar_phase * 6.28318);
    float w4 = sin(length(p) * 3.2 - t * 2.0 - u_beat_phase * 3.14159);
    float field = 0.25 * (w1 + w2 + w3 + w4);

    float spec = sample_spec(0.5 + field * 0.45);
    vec3 dark = vec3(0.03, 0.035, 0.07);
    vec3 cool = vec3(0.18, 0.56, 0.96);
    vec3 warm = vec3(0.98, 0.52, 0.18);
    vec3 lime = vec3(0.76, 0.96, 0.38);

    vec3 waves = mix(cool, warm, smoothstep(-0.55, 0.55, field));
    waves = mix(waves, lime, clamp(spec * 1.05 + u_punch.z * 0.5 + u_flash * 0.3, 0.0, 1.0) * 0.65);
    vec3 col = mix(dark, waves, clamp(0.16 + 0.95 * gain, 0.0, 1.0));
    col += lime * pow(max(field, 0.0), 3.0) * u_punch.x * 0.55;

    frag_color = vec4(clamp(mix(col, zoom_prev(0.992, 0.65), 0.28), 0.0, 1.0), 1.0);
}
"#;

const DEEP_NEBULA_BODY: &str = r#"
float vnoise(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    vec4 h = fract(sin(vec4(
        dot(i, vec2(127.1, 311.7)),
        dot(i + vec2(1.0, 0.0), vec2(127.1, 311.7)),
        dot(i + vec2(0.0, 1.0), vec2(127.1, 311.7)),
        dot(i + vec2(1.0, 1.0), vec2(127.1, 311.7))
    )) * 43758.5453);
    return mix(mix(h.x, h.y, f.x), mix(h.z, h.w, f.x), f.y);
}

float fbm(vec2 p) {
    float v = 0.0;
    float a = 0.5;
    for (int i = 0; i < 4; i++) {
        v += a * vnoise(p);
        p = p * 2.03 + vec2(1.7, 9.2);
        a *= 0.5;
    }
    return v;
}

void main() {
    vec2 p = scene_pos();
    float gain = dyn_gain();
    float t = u_time * 0.32;

    vec2 warp = vec2(fbm(p * 2.1 + t), fbm(p * 2.1 - t + 4.3));
    float cloud = fbm(p * 2.6 + warp * (1.0 + 1.4 * u_level + u_punch.x) + u_bar_phase * 0.5);
    float ridge = smoothstep(0.30, 0.85, cloud);
    float spec = sample_spec(cloud);

    vec3 deep = vec3(0.015, 0.02, 0.05);
    vec3 mist = vec3(0.22, 0.48, 0.88);
    vec3 ember = vec3(0.92, 0.46, 0.24);
    vec3 lime = vec3(0.76, 0.96, 0.40);

    vec3 col = mix(deep, mist, ridge * (0.22 + 0.95 * gain));
    col = mix(col, ember, smoothstep(0.50, 0.92, warp.x) * (0.15 + 0.95 * u_fast.y));
    col += lime * pow(ridge, 2.5) * (0.08 + 0.95 * spec * gain + 0.50 * u_punch.x);
    col *= 0.30 + 0.95 * clamp(u_level + 0.55 * u_fast.x, 0.0, 1.2);
    frag_color = vec4(clamp(mix(col, zoom_prev(0.988, 0.72), 0.30), 0.0, 1.0), 1.0);
}
"#;

const FACETED_CRYSTAL_BODY: &str = r#"
float hash12(vec2 p) {
    return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453123);
}

vec2 hash22(vec2 p) {
    vec2 k = vec2(dot(p, vec2(127.1, 311.7)), dot(p, vec2(269.5, 183.3)));
    return fract(sin(k) * 43758.5453123);
}

vec3 crystal_vert(vec2 g, float t, float motion) {
    vec2 j = (hash22(g) - 0.5) * 0.42;
    vec2 s = g + j;
    vec2 w = vec2(s.x + 0.5 * s.y, 0.8660254 * s.y);
    float ph = hash12(g + 7.3) * 6.28318;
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

vec3 faceted_mesh_color(vec2 p, float t, float energy, float kick) {
    vec2 wp = p * 2.45 + vec2(t * 0.055, sin(t * 0.09) * 0.08);
    vec2 base = floor(vec2(wp.x - 0.57735027 * wp.y, 1.1547005 * wp.y));
    vec3 best_n = vec3(0.0, 0.0, 1.0);
    float best_edge = 1.0;
    bool found = false;
    for (int dy = -1; dy <= 1; dy++) {
        for (int dx = -1; dx <= 1; dx++) {
            vec2 c = base + vec2(float(dx), float(dy));
            vec3 p00 = crystal_vert(c, t, energy);
            vec3 p10 = crystal_vert(c + vec2(1.0, 0.0), t, energy);
            vec3 p01 = crystal_vert(c + vec2(0.0, 1.0), t, energy);
            vec3 p11 = crystal_vert(c + vec2(1.0, 1.0), t, energy);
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
    vec3 obsidian = vec3(0.024, 0.012, 0.039);
    vec3 l1 = normalize(vec3(-0.84, 0.24, 0.50));
    vec3 l2 = normalize(vec3(0.84, -0.20, 0.50));
    float d1 = pow(max(dot(best_n, l1), 0.0), 1.45);
    float d2 = pow(max(dot(best_n, l2), 0.0), 1.45);
    float side_l = smoothstep(0.95, -0.85, p.x);
    float side_r = smoothstep(-0.95, 0.85, p.x);
    vec3 violet = mix(vec3(0.24, 0.06, 0.56), vec3(0.66, 0.26, 0.96), d1);
    vec3 magenta = mix(vec3(0.32, 0.04, 0.30), vec3(0.96, 0.16, 0.62), d2);
    float light_boost = 0.65 + 0.55 * energy + 0.30 * kick;
    vec3 col = obsidian + (violet * d1 * side_l + magenta * d2 * side_r) * 0.44 * light_boost;
    vec3 spec_h = normalize(vec3(0.15, 0.30, 0.94));
    float spec = pow(max(dot(best_n, spec_h), 0.0), 18.0);
    float crease = smoothstep(0.032, 0.002, best_edge);
    col += mix(violet, magenta, side_r) * (spec * 0.28 + crease * 0.24) * light_boost;
    return col;
}

float sd_round_hex(vec2 p, float r, float rad) {
    const vec3 k = vec3(-0.8660254, 0.5, 0.57735027);
    p = abs(p);
    p -= 2.0 * min(dot(k.xy, p), 0.0) * k.xy;
    p -= vec2(clamp(p.x, -k.z * (r - rad), k.z * (r - rad)), r - rad);
    return length(p) * sign(p.y) - rad;
}

float sd_capsule(vec2 p, vec2 a, vec2 b, float r) {
    vec2 pa = p - a;
    vec2 ba = b - a;
    float h = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-5), 0.0, 1.0);
    return length(pa - ba * h) - r;
}

vec3 crystal_flares_and_dust(vec2 p, float t, float energy) {
    float aspect = u_resolution.x / max(u_resolution.y, 1.0);
    float edge_x = 0.5 * aspect;
    float lv = exp(-abs(p.y - 0.12) * 44.0) * exp(-max(p.x + edge_x * 0.72, 0.0) * 2.6);
    float rv = exp(-abs(p.y + 0.08) * 44.0) * exp(-max(edge_x * 0.72 - p.x, 0.0) * 2.6);
    float gl = exp(-length(p - vec2(-edge_x * 0.85, 0.12)) * 3.8);
    float gr = exp(-length(p - vec2(edge_x * 0.85, -0.08)) * 3.8);
    vec3 fcol = vec3(0.68, 0.36, 1.0) * (lv * 0.42 + gl * 0.22);
    fcol += vec3(1.0, 0.22, 0.66) * (rv * 0.42 + gr * 0.22);
    vec2 grid = p * 7.5 + vec2(sin(t * 0.18), t * 0.14);
    vec2 id = floor(grid);
    vec2 f = fract(grid) - 0.5 - (hash22(id) - 0.5) * 0.65;
    float keep = step(0.84, hash12(id + 3.1));
    float d = smoothstep(0.09, 0.0, length(f)) * keep;
    fcol += vec3(0.95, 0.90, 1.0) * d * (0.28 + 0.35 * energy);
    return fcol * (0.72 + 0.35 * energy);
}

vec3 aura_and_emblem(vec2 p, float t, float energy, float kick) {
    float hex_r = 0.145 * (1.0 + 0.15 * clamp(kick, 0.0, 1.0));
    float d_hex = sd_round_hex(p, hex_r, 0.018);
    float ang = atan(p.y, p.x);
    float u_a = abs(ang / 3.14159265);
    float vert_boost = 0.52 + 0.58 * pow(abs(sin(ang)), 1.5);
    float activity = clamp(u_level + u_punch.x * 0.50, 0.0, 1.25);
    float vis_gate = smoothstep(0.02, 0.16, activity);
    float teeth_r = 0.22 + 0.78 * pow(0.5 + 0.5 * cos(ang * 30.0 + t * 2.1), 1.8);
    float teeth_g = 0.22 + 0.78 * pow(0.5 + 0.5 * cos(ang * 30.0 - 0.55 + t * 2.1), 1.8);
    float teeth_b = 0.22 + 0.78 * pow(0.5 + 0.5 * cos(ang * 30.0 + 0.55 + t * 2.1), 1.8);
    float s_r = sample_spec(fract(u_a * 0.85 + 0.04 + t * 0.03));
    float s_g = sample_spec(fract(u_a * 0.85 + t * 0.03));
    float s_b = sample_spec(fract(abs(u_a * 0.85 - 0.04) + t * 0.03));
    float amp_scale = 0.185 * activity * vert_boost;
    float sp_r = amp_scale * teeth_r * (0.14 + 1.25 * s_r + 0.30 * kick);
    float sp_g = amp_scale * teeth_g * (0.14 + 1.25 * s_g + 0.25 * kick);
    float sp_b = amp_scale * teeth_b * (0.14 + 1.25 * s_b + 0.22 * kick);
    float out_mask = smoothstep(0.0, 0.008, d_hex);
    vec3 aura = vec3(
        pow(smoothstep(sp_r + 0.010, 0.0, d_hex), 1.4),
        pow(smoothstep(sp_g + 0.009, 0.0, d_hex), 1.4),
        pow(smoothstep(sp_b + 0.010, 0.0, d_hex), 1.4)
    );
    vec3 gold_fringe = vec3(1.0, 0.84, 0.26)
        * smoothstep(sp_r + 0.014, sp_r * 0.45, d_hex)
        * smoothstep(0.006, 0.025, d_hex);
    vec3 aura_col = (aura * vec3(1.0, 0.86, 1.0) * 0.92 + gold_fringe * 0.50 * energy)
        * vis_gate * out_mask;
    aura_col += vec3(0.45, 0.18, 0.88) * exp(-max(d_hex, 0.0) * 26.0) * (0.20 + 0.42 * energy);

    vec3 grad = mix(vec3(0.37, 0.09, 0.78), vec3(0.88, 0.14, 0.56),
        clamp(0.5 + (p.x - p.y) * 2.8, 0.0, 1.0));
    float gloss = smoothstep(0.10, -0.10, p.y) * 0.22;
    vec3 badge = grad + vec3(gloss * 0.85, gloss * 0.55, gloss);
    float g1 = sd_capsule(p / (hex_r * 5.8), vec2(-0.052, -0.036), vec2(-0.052, 0.036), 0.014);
    float g2 = sd_capsule(p / (hex_r * 5.8), vec2(0.0, -0.062), vec2(0.0, 0.062), 0.014);
    float g3 = sd_capsule(p / (hex_r * 5.8), vec2(0.052, -0.036), vec2(0.052, 0.036), 0.014);
    float glyph = smoothstep(0.005, 0.0, min(g1, min(g2, g3)));
    badge = mix(badge, vec3(0.98, 0.98, 1.0), glyph);
    float rim = smoothstep(0.006, 0.0, abs(d_hex)) * 0.92;
    float in_mask = smoothstep(0.004, -0.004, d_hex);
    return aura_col + badge * in_mask + vec3(0.82, 0.68, 1.0) * rim;
}

void main() {
    float kick = clamp(u_punch.x * 1.15 + u_flux * 0.40, 0.0, 1.25);
    float energy = dyn_gain();
    vec2 p = scene_pos() * (1.0 - 0.042 * clamp(kick, 0.0, 1.0));
    float t = u_time;

    vec3 col = faceted_mesh_color(p, t, energy, kick);
    col += crystal_flares_and_dust(p, t, energy);
    col += aura_and_emblem(p, t, energy, kick);

    float edge_ca = length(p) * 0.025 * clamp(kick, 0.0, 1.0);
    col.r += edge_ca * 0.45;
    col.b += edge_ca * 0.55;
    vec3 trail = zoom_prev(0.988, 0.40);
    frag_color = vec4(clamp(mix(col, max(col, trail), 0.35), 0.0, 1.0), 1.0);
}
"#;

#[cfg(test)]
mod tests {
    use super::*;

    /// The clock already runs faster with the sound. A factor that follows the
    /// sound moves all the time that has passed, so the picture jumps.
    #[test]
    fn nothing_that_follows_the_sound_scales_the_clock() {
        for (index, preset) in PRESETS.iter().enumerate() {
            let source = preset_fragment_source(index);
            assert!(!source.contains("* u_time"), "{}", preset.name);
            for after in source.split("u_time * ").skip(1) {
                let factor = match after.strip_prefix('(') {
                    Some(group) => group.split(')').next().unwrap(),
                    None => after.split([' ', ')', ',', ';']).next().unwrap(),
                };
                let sound = factor.contains("u_") || factor.contains("gain");
                assert!(!sound, "{}: u_time * {factor}", preset.name);
                let constant = factor.starts_with(|first: char| first.is_ascii_digit());
                assert!(constant, "{}: u_time * {factor}", preset.name);
            }
        }
    }

    #[test]
    fn each_preset_has_its_own_name_and_shader() {
        assert_eq!(PRESETS.len(), PRESET_COUNT);
        for (index, preset) in PRESETS.iter().enumerate() {
            assert!(preset_fragment_source(index).contains("void main()"));
            assert!(
                PRESETS[..index]
                    .iter()
                    .all(|other| other.name != preset.name && other.body != preset.body)
            );
        }
    }
}
