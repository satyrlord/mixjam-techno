// Shared world-space 3D primitives and noise sampling adapted from
// octopus7/rustlab (`sfxlab/src/common.wgsl`, `light.wgsl`, `screen.wgsl`, MIT License).

const vec3 TD_CENTER = vec3(0.0, 0.30, 0.0);

float td_hash21(vec2 p) {
    vec3 v = fract(p.xyx * 0.1031);
    v += vec3(dot(v, v.yzx + vec3(33.33)));
    return fract((v.x + v.y) * v.z);
}

float td_noise3(vec3 p) {
    vec3 f = fract(p);
    vec3 uv = floor(p) + f * f * (vec3(3.0) - 2.0 * f) + vec3(0.5);
    return textureLod(u_volume_noise, uv / 64.0, 0.0).r;
}

float td_fbm3(vec3 p) {
    return 0.57 * td_noise3(p)
        + 0.29 * td_noise3(p.yzx * 2.03 + vec3(17.7, 9.2, 7.2))
        + 0.14 * td_noise3(p.zxy * 4.11 + vec3(29.6, 5.3, 7.6));
}

vec2 td_box_range(vec3 ro, vec3 rd, vec3 lo, vec3 hi) {
    vec3 safe_rd = vec3(
        abs(rd.x) > 1e-8 ? rd.x : 1e-8,
        abs(rd.y) > 1e-8 ? rd.y : 1e-8,
        abs(rd.z) > 1e-8 ? rd.z : 1e-8
    );
    vec3 inv = mix(vec3(1e8), 1.0 / safe_rd, greaterThan(abs(rd), vec3(1e-8)));
    vec3 a = (lo - ro) * inv;
    vec3 b = (hi - ro) * inv;
    vec3 n = min(a, b);
    vec3 f = max(a, b);
    return vec2(max(max(n.x, n.y), max(n.z, 0.0)), min(min(f.x, f.y), f.z));
}

vec2 td_polar(float a) {
    return vec2(cos(a), sin(a));
}

vec3 td_fold(vec2 q, float n) {
    float k = round(polar_angle(q) * n / TAU);
    return vec3(rot(-k * TAU / n) * q, k - floor(k / n) * n);
}

float td_box(vec3 p, vec3 radius) {
    vec3 d = abs(p) - radius;
    return length(max(d, vec3(0.0))) + min(max(d.x, max(d.y, d.z)), 0.0);
}

float td_rod(vec3 p, vec3 a, vec3 b) {
    vec3 v = b - a;
    return length(p - a - v * clamp(dot(p - a, v) / max(dot(v, v), 1e-9), 0.0, 1.0));
}

float td_plane(vec3 ro, vec3 rd, vec3 normal, float h) {
    float d = dot(normal, rd);
    if (abs(d) < 1e-5) {
        return -1.0;
    }
    return (h - dot(normal, ro)) / d;
}

vec2 td_ball(vec3 ro, vec3 rd, float radius) {
    float d = dot(ro, rd);
    float det = d * d - dot(ro, ro) + radius * radius;
    if (det < 0.0) {
        return vec2(1.0, -1.0);
    }
    return -d + vec2(-1.0, 1.0) * sqrt(det);
}

vec3 td_trail(vec3 ro, vec3 rd, vec3 a, vec3 b) {
    vec3 delta = a - ro;
    vec3 v = b - a;
    vec3 side = delta - rd * dot(delta, rd);
    vec3 span = v - rd * dot(v, rd);
    float h = clamp(-dot(side, span) / max(1e-12, dot(span, span)), 0.0, 1.0);
    return vec3(length(side + h * span), h, dot(delta + v * h, rd));
}

float td_ray(vec3 delta, vec3 rd) {
    return length(delta - rd * dot(delta, rd));
}

float td_glow(float dist, float width) {
    float d = abs(dist) / max(width, 1e-5);
    return exp(-d * d) + 0.36 * exp(-d * 0.42) + 0.055 * exp(-d * 0.12);
}

float td_star(vec3 delta, vec3 rd, float w) {
    vec3 perp = normalize(vec3(rd.z, 0.0, -rd.x) + vec3(1e-7, 0.0, 0.0));
    vec2 d = abs(vec2(dot(delta, perp), dot(delta, cross(rd, perp)))) / max(w, 1e-5);
    float r = length(d);
    return 1.7 * exp(-r * r)
        + 0.64 * exp(-r * 0.34)
        + 0.82 * exp(-min(d.x, d.y) * 3.4 - max(d.x, d.y) * 0.126);
}

vec3 td_brass(vec3 n, vec3 rd, vec3 tint) {
    vec3 r = reflect(rd, n);
    float fresnel = pow(1.0 - clamp(-dot(n, rd), 0.0, 1.0), 3.0);
    float edge = pow(max(0.0, dot(r, normalize(vec3(-0.8, 0.45, 0.42)))), 24.0);
    float strip = exp(-37.0 * (r.x - 0.32) * (r.x - 0.32)) * abs(r.z);
    float sky = 0.12 + 0.5 * smoothstep(-0.16, 0.55, r.y) + 0.32 * exp(-26.0 * abs(r.y + 0.16));
    return tint * (sky + 0.46 * fresnel + 0.51 * strip + 0.91 * edge)
        + vec3(0.49, 0.43, 0.32) * (edge + strip * strip);
}

float td_fbm(vec2 p) {
    vec2 v = p;
    float sum = 0.0;
    float weight = 8.0 / 15.0;
    mat2 m = mat2(1.6, 1.2, -1.2, 1.6);
    for (int i = 0; i < 4; i++) {
        sum += weight * vnoise(v);
        v = m * v + vec2(3.4, 7.9);
        weight *= 0.5;
    }
    return sum;
}

float td_smin(float a, float b, float k) {
    float h = max(k - abs(a - b), 0.0) / max(k, 1e-6);
    return min(a, b) - h * h * k * 0.25;
}

vec3 td_studio(vec3 rd) {
    return vec3(0.018, 0.021, 0.033) + vec3(0.022, 0.025, 0.031) * exp(-7.0 * abs(rd.y));
}

vec3 td_floor(vec3 ro, vec3 rd, vec3 light, float radius) {
    if (rd.y >= -0.0001) {
        return td_studio(rd);
    }
    vec2 p = ro.xz - rd.xz * ro.y / rd.y;
    float d = dot(p, p) / max(radius * radius, 1e-6);
    return td_studio(rd) + light * exp(-d) * (0.72 + 0.38 * td_noise3(vec3(p * 47.0, 1.0)));
}

void td_camera(
    vec2 p,
    float yaw,
    float pitch,
    float dist,
    float focal,
    out vec3 ro,
    out vec3 rd
) {
    vec2 sp = p / min(1.0, aspect());
    vec3 horizontal = vec3(sin(yaw), 0.0, cos(yaw));
    vec3 back = horizontal * cos(pitch) + vec3(0.0, sin(pitch), 0.0);
    vec3 right = vec3(horizontal.z, 0.0, -horizontal.x);
    vec3 up = cross(back, right);
    ro = TD_CENTER + dist * back;
    rd = normalize(sp.x * right + sp.y * up - focal * back);
}

vec3 td_comp(vec2 uv, float bloom_gain, float exposure) {
    vec3 c = img(uv) + bloom(uv) * bloom_gain;
    return tonemap(c * exposure) * mix(1.0, vignette(uv), 0.55);
}

vec3 td_comp_srgb(vec2 uv, float bloom_gain, float exposure) {
    vec3 c = img(uv) + bloom(uv) * bloom_gain;
    vec3 mapped = tonemap(max(c, vec3(0.0)) * exposure);
    return pow(mapped, vec3(1.0 / 2.2)) * mix(1.0, vignette(uv), 0.45);
}
