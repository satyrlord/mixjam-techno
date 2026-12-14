// Chronoshatter — Exploding refractive sapphire icosahedron facets adapted from octopus7/rustlab
// (`sfxlab/effects/chronoshatter`, MIT License, Copyright (c) 2026 octopus7).

vec3 hr_meridian(float index, float side) {
    float angle = (index + side * 0.5) * TAU / 5.0;
    return vec3(cos(angle) * 0.89442719, (1.0 - side * 2.0) * 0.44721360, sin(angle) * 0.89442719);
}

vec3 hr_tumble(vec3 p, float h, float index) {
    vec2 v = rot(h * 3.2 * sin(index * 3.8)) * p.xy;
    return vec3(v.x, rot(h * 4.1 * cos(index * 1.275)) * vec2(v.y, p.z));
}

vec3 scene() {
    vec2 uv_p = scene_pos();
    vec4 b = u_band_energy;
    vec4 bp = u_band_phase;
    float kk = kick();
    float t_clk = u_time + 0.14 * bp.y;

    vec3 trail_bg = prev_at(warp_from(uv_p, 1.003 + 0.005 * kk, 0.0), 0.54);

    vec3 ro;
    vec3 rd;
    td_camera(uv_p, 0.18 * sin(u_time * 0.26), 0.21, 1.48 - 0.10 * b.x, 1.72, ro, rd);

    float k = clamp(0.5 - 0.5 * cos(TAU * t_clk / 4.9) + 0.14 * kk, 0.0, 1.0);
    mat2 yaw = rot(-t_clk * 0.49 - bp.y * 0.18);
    mat2 tilt = rot(0.39 * sin(t_clk * 0.7));
    vec3 eye = ro - TD_CENTER - vec3(0.0, 0.03 * sin(1.4 * t_clk), 0.0);
    vec2 a = yaw * eye.xz;
    vec2 bv = yaw * rd.xz;
    vec3 o = vec3(tilt * vec2(a.x, eye.y), a.y);
    vec3 d = vec3(tilt * vec2(bv.x, rd.y), bv.y);

    vec3 azure = vec3(0.07, 0.52, 1.00);
    vec3 gold = vec3(1.00, 0.49, 0.10);
    vec3 col = td_floor(ro, rd, vec3(0.036, 0.18, 0.34) * (0.85 + 0.45 * b.x), 0.34);

    float limit = 5.0;
    vec2 nucleus = td_ball(o, d, 0.079 + 0.015 * k + 0.008 * kk);
    if (nucleus.x < nucleus.y) {
        vec3 n = normalize(o + d * nucleus.x);
        col = vec3(1.00, 0.45, 0.041) * (0.54 + 0.82 * td_fbm3(3.3 * n + t_clk))
            * (0.85 + 0.45 * b.x + 0.30 * kk);
        col += vec3(0.43, 0.97, 1.00) * pow(abs(dot(n, d)), 3.0);
        limit = nucleus.x;
    }

    vec3 glitter = vec3(0.0);
    float facet_drive = 0.78 + 0.55 * b.y + 0.42 * b.z;
    for (int i = 0; i < 20; i++) {
        float j = float(i % 5);
        int row = i / 5;
        float f = float(i);
        float seed = td_hash21(vec2(f, 4.1));
        float h = smoothstep(0.055 + 0.22 * seed, 0.82 + 0.13 * seed, k);
        float axis = (row >= 2) ? 1.0 : 0.0;
        vec3 x = hr_meridian(j, axis);
        vec3 y = hr_meridian(j + 1.0, axis);
        vec3 bottom = hr_meridian(j + axis, 1.0 - axis);
        vec3 z = (row == 0 || row == 3) ? vec3(0.0, 1.0 - 2.0 * axis, 0.0) : bottom;
        vec3 center = (x + y + z) / 3.0;
        float radius = 0.207 + 0.161 * h + 0.086 * h * seed;
        vec3 pos = center * radius;
        float radius0 = 0.207 - 0.081 * h;
        vec3 p = pos + hr_tumble((x - center) * radius0, h, f);
        vec3 q = pos + hr_tumble((y - center) * radius0, h, f);
        vec3 r = pos + hr_tumble((z - center) * radius0, h, f);
        vec3 u = q - p;
        vec3 v = r - p;
        vec3 n = normalize(cross(u, v));
        float th = td_plane(o, d, n, dot(n, p));
        if (th > 0.0 && th < limit) {
            vec3 w = o + th * d - p;
            float area = max(length(cross(u, v)), 1e-6);
            float xw = dot(cross(w, v), n) / area;
            float yw = dot(cross(u, w), n) / area;
            float border = min(min(xw, yw), 1.0 - xw - yw);
            if (border >= 0.0) {
                limit = th;
                vec3 mat = td_brass(faceforward(n, d, n), d, vec3(0.044, 0.34, 0.81));
                float refraction = td_fbm3(vec3(xw, yw, th) * 5.0 + vec3(t_clk * 0.41));
                float etch = abs(border - 0.085);
                col = (mat * 0.81 + vec3(0.062, 0.16, 0.54) * refraction) * facet_drive;
                col += azure * td_glow(border, 0.014) * (0.85 + 0.45 * b.z);
                col += gold * (0.47 + 0.41 * k) * td_glow(etch, 0.007);
                col += vec3(0.86, 0.94, 1.00) * td_glow(length(vec2(xw, yw) - 0.333), 0.028);
            }
        }
        vec3 offset = pos - o;
        vec3 trail = td_trail(o, d, normalize(pos) * 0.072, pos);
        if (trail.z < limit) {
            float spark = pow(0.5 + 0.5 * sin(28.0 * trail.y - t_clk * 8.3 + f), 4.0);
            glitter += gold * h * spark * td_glow(trail.x, 0.0018) * (0.65 + 0.40 * b.z);
        }
        if (dot(offset, d) < limit + 0.022) {
            glitter += azure * h * td_star(offset, d, 0.003) * (0.85 + 0.55 * b.w);
        }
    }

    float s = td_ray(o, d);
    float aura = td_glow(s - 0.087, 0.01) * (0.20 + 0.57 * k + 0.28 * kk);
    vec3 prev_pt = vec3(0.0);
    for (int j = 0; j <= 40; j++) {
        vec2 u = td_polar(float(j) * TAU / 40.0 + 0.72 * t_clk - 3.7 * k);
        vec3 e = normalize(vec3(u.x, -u.x * 0.20 - 0.31 * u.y, u.y));
        vec3 tip = e * 0.388;
        bool major = (j % 4) == 0;
        vec3 tick = td_trail(o, d, e * (major ? 0.331 : 0.362), tip);
        if (j > 0) {
            vec3 rail = td_trail(o, d, prev_pt, tip);
            if (rail.z < limit) {
                glitter += gold * td_glow(rail.x, 0.0016) * 0.34;
            }
            if (tick.z < limit) {
                glitter += gold * td_glow(tick.x, 0.0022) * (major ? 0.88 : 0.50);
                if (major) {
                    glitter += gold * (0.65 + 0.45 * b.w) * td_star(tip - o, d, 0.0038);
                }
            }
        }
        prev_pt = tip;
    }

    float depth = dot(-o, d);
    vec3 res = col + glitter + gold * aura * smoothstep(depth - 0.146, depth - 0.07, limit);
    return mix(res, max(res, trail_bg * 0.30), keep(0.20));
}

vec3 comp() {
    return td_comp_srgb(v_uv, 0.38, 0.90 + 0.24 * energy());
}
