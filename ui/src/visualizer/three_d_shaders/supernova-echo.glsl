// Supernova Light Echo — Retarded light-travel flash illuminating 4 corrugated dust shells adapted from gokayfem/glsl-studies
// (`astronomy/lib/09_supernova_light_echo.glsl`, MIT License, Copyright (c) 2026 Gökay Aydoğan).

vec4 sn_hash4(vec2 i) {
    uvec4 a = uvec4(ivec2(i).x) * 1597334677u + uvec4(ivec2(i).y) * 3812015801u
        + uvec4(0u, 1597334677u, 3812015801u, 1114383182u);
    a = (a ^ (a >> 16u)) * 2246822519u;
    a = (a ^ (a >> 13u)) * 3266489917u;
    return vec4(a ^ (a >> 16u)) * (1.0 / 4294967296.0);
}

float sn_noise(vec2 p) {
    vec2 i = floor(p);
    vec2 f = p - i;
    f = f * f * (3.0 - 2.0 * f);
    vec4 h = sn_hash4(i);
    return mix(mix(h.x, h.y, f.x), mix(h.z, h.w, f.x), f.y) - 0.5;
}

float sn_fbm(vec2 p, int count) {
    float v = 0.0;
    float w = 1.0;
    mat2 m = mat2(1.68, 1.21, -1.21, 1.68);
    for (int i = 0; i < 6; i++) {
        if (i >= count) {
            break;
        }
        v += w * sn_noise(p);
        p = m * p + 7.42;
        w *= 0.59;
    }
    return v;
}

vec3 sn_stars(vec2 p, float s, float gain, float px) {
    vec2 q = p * s;
    vec4 h = sn_hash4(2.0 * floor(q));
    vec2 d = (fract(q) - 0.2 - 0.6 * h.xy) / s;
    vec2 margin = abs(fract(q) - 0.5);
    float win = 1.0 - smoothstep(0.4, 0.5, max(margin.x, margin.y));
    float r = dot(d, d);
    float br = h.z * h.z;
    br *= br;
    br *= br;
    float wt = 0.00038 + 0.00058 * gain * br;
    float w = wt * wt + 0.3 * px * px;
    return mix(vec3(0.47, 0.72, 1.00), vec3(1.00, 0.65, 0.39), h.w * h.w)
        * win * gain * br * (exp(-r / w) * 0.0000016 / w + 0.075 * exp(-r / (12.0 * w)));
}

vec3 scene() {
    vec2 uv = scene_pos();
    float tr = u_travel;
    vec4 b = u_band_energy;
    vec4 bp = u_band_phase;
    float kk = kick();
    float e = energy();

    vec3 trail = prev_at(
        gate_warp_pos(uv, 0.005, 0.015, 0.012, 0.003 * sin(bp.y * 0.26)),
        0.60
    );

    float px = 1.0 / max(u_resolution.y, 1.0);
    vec2 p = uv + vec2(-0.058, 0.014);
    float r = length(p);
    float phase = fract((u_time + 0.45 + 0.25 * tr) / 3.0);
    float open_v = clamp(0.15 + 0.75 * e + 0.25 * kk, 0.0, 1.0);

    vec2 a = p / max(r, 0.001);
    vec2 bend = vec2(sn_fbm(p * 4.0 + 9.0, 5), sn_fbm(p * 4.0 - 13.0, 5));
    vec2 q = p + 0.069 * bend;
    float f = sn_fbm(q * 8.0, 6);
    float dust = sn_fbm(q * 3.3 + 5.0, 5);
    float big_r = length(q + vec2(0.07, -0.03));
    float veil = smoothstep(0.19, 0.62, big_r + 0.13 * dust);
    float sight = exp(-veil * exp(2.4 * dust) * 1.4);

    float star_boost = 0.85 + 0.55 * b.w;
    vec3 sky = vec3(0.004, 0.006, 0.014) + vec3(0.009, 0.016, 0.029) * exp(2.0 * f);
    sky += (sn_stars(p, 71.0, 0.33, px) + sn_stars(p + 1.0, 32.0, 1.0, px) + sn_stars(p + 2.0, 10.0, 3.0, px))
        * star_boost;
    vec3 col = sky * (0.27 + 0.73 * sight);

    float rays = sn_fbm(a * 12.0 + 0.32 * bend, 5);
    float lane = sn_fbm(vec2(q.x * 3.0, (q.y - 0.55 * q.x) * 7.0) + 0.22 * f, 6);
    float screen_dust = smoothstep(-0.13, 0.56, lane + 0.18 * f) * smoothstep(0.075, 0.30, r);
    float light = exp(0.69 * rays);
    float mist = sn_fbm(p * 107.0 + bend * 1.7 + f * 1.18, 4);
    float knots = mist + 0.52 * sn_noise(p * 411.0 + dust * 3.0);
    float base_density = 1.8 * dust + 1.1 * f + 0.94 * knots;

    float trans = 1.0;
    float falloff = 0.18 / (0.08 + r * r) * mix(0.30, 1.0, sight);
    float echo_drive = 0.82 + 0.55 * b.y + 0.42 * b.z;
    for (int i = 0; i < 4; i++) {
        float k = float(i);
        vec2 v = q + 0.055 * (k - 1.2) * vec2(0.54, -1.0) + 0.045 * bend.yx;
        float billow = sn_fbm(v * 6.2 + 31.0 * k, 5);
        float z = 0.135 - 0.095 * k + 0.082 * bend.x + 0.038 * billow + 0.072 * p.x;
        float delay = length(vec2(r, z)) - z;
        float t = fract(phase - (1.0 + 0.26 * open_v) * delay * 1.14);
        float gate = smoothstep(0.0, 0.021, t) * (1.0 - smoothstep(0.78, 1.0, t));
        float flash = exp(-8.0 * t) * gate;
        float shell = length(v + vec2(0.084, -0.01)) + 0.019 * f + 0.034 * billow;
        vec2 st = vec2(shell * 88.0 + k * 52.0, v.x * 15.0 + v.y * 22.0);
        float silk = sn_fbm(st, 3);
        float rho = exp(2.9 * silk + base_density + 4.05 * billow);
        float edge = 0.105 + 0.091 * k;
        float mass = smoothstep(edge - 0.061, edge + 0.038, shell) * exp(-8.0 * abs(shell - edge - 0.061));
        float optical = rho * mass * 0.55;
        float opacity = 1.0 - exp(-optical);
        vec3 hue = mix(
            vec3(0.083, 0.49, 0.87),
            vec3(1.00, 0.31, 0.095),
            smoothstep(0.16, 0.39, shell + 0.14 * dust + 0.046 * k - 0.095 * billow)
        );
        hue *= mix(vec3(1.08, 0.91, 0.76), vec3(0.87, 1.12, 1.45), exp(-12.0 * t) * gate);
        float beam = light * flash * 2.95 * (1.0 + z) * echo_drive;
        col += hue * trans * opacity * (0.067 + beam) * falloff * (0.86 + 0.33 * silk + 0.27 * mist);
        trans *= 1.0 - 0.73 * opacity;
    }

    col += sn_stars(p + 4.1, 46.0, 0.88, px) * (0.28 + 0.72 * trans) * star_boost;
    col *= exp(-screen_dust * vec3(1.38, 1.92, 2.38));
    col += vec3(0.047, 0.014, 0.008) * screen_dust * max(0.1, 0.67 + f + 0.31 * mist);

    float flare = exp(-11.0 * phase) * smoothstep(0.0, 0.018, phase) * (1.0 - smoothstep(0.7, 1.0, phase))
        + 0.35 * kk;
    vec2 d = abs(mat2(0.93, 0.368, -0.368, 0.93) * p);
    float spike = exp(-min(d.x, d.y) / 0.00071 - r * 14.0);
    col += vec3(0.56, 0.79, 1.00)
        * (0.00021 / (r * r + 0.000009) + 1.2 * spike * (0.85 + 0.15 * cos(240.0 * r)) + 1.8 * exp(-r * 90.0))
        * (1.0 + 12.0 * flare);
    col += vec3(0.45, 0.75, 1.00) * gate_star_streaks(uv, tr, 2.5, b.w, 0.90) * (0.04 + 0.28 * b.w);

    return mix(max(col, vec3(0.004)), max(col, trail * 0.44), keep(0.24));
}

vec3 comp() {
    float drive = gate_comp_drive();
    return td_comp_srgb(v_uv, 0.30 + 0.14 * drive, 1.04 + 0.20 * energy());
}
