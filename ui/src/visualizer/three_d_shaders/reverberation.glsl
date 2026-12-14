// Reverberation — Nine resonant hoop rings pulsing along a helical depth tunnel adapted from octopus7/rustlab
// (`sfxlab/effects/reverberation`, MIT License, Copyright (c) 2026 octopus7).

vec3 scene() {
    vec2 uv_p = scene_pos();
    float tr = u_travel;
    float spd = u_travel_speed;
    vec4 b = u_band_energy;
    vec4 bp = u_band_phase;
    float kk = kick();
    float t = u_time * 0.85 + 0.40 * bp.y;

    vec3 trail = prev_at(
        gate_warp_pos(uv_p, 0.006, 0.018, 0.016, 0.004 * sin(bp.z * 0.32)),
        0.72
    );

    vec3 ro;
    vec3 rd;
    td_camera(uv_p, 0.22 * sin(u_time * 0.24), 0.19 + 0.05 * cos(u_time * 0.21), 1.44 - 0.16 * spd, 1.72, ro, rd);

    mat2 spin = rot(-0.63 + 0.36 * sin(1.62 * t));
    mat2 tilt = rot(-0.193 - 0.13 * cos(2.08 * t));
    vec3 q = ro - TD_CENTER;
    vec3 a = vec3(spin * q.xz, q.y).xzy;
    vec3 bv = vec3(spin * rd.xz, rd.y).xzy;
    vec3 o = vec3(tilt * a.xy, a.z);
    vec3 d = vec3(tilt * bv.xy, bv.z);

    vec3 blue = vec3(0.071, 0.366, 1.00);
    vec3 mint = vec3(0.017, 1.00, 0.716);
    vec3 gold = vec3(1.00, 0.674, 0.231);

    float charge = fract(0.623 * t + 0.21);
    float pos = 1.0 - abs(charge * 2.0 - 1.0);
    vec3 orb = vec3((pos - 0.5) * 0.662, 0.0, 0.0);
    vec3 rgb = td_floor(ro, rd, blue * (0.22 + 0.18 * b.x), 0.417);
    rgb += mix(blue, mint, 0.4) * gate_star_streaks(uv_p, tr, 2.4, b.w, 0.88) * (0.06 + 0.40 * b.w);

    float hoop_drive = 0.82 + 0.48 * b.y + 0.35 * kk;
    for (int i = 0; i < 9; i++) {
        float k = float(i);
        float u = k / 8.0;
        float x = (u - 0.5) * 0.662;
        float power = exp(-8.0 * abs(u - pos));
        float r = 0.132 + 0.052 * cos(u * TAU + 0.4 * tr) + (0.068 + 0.024 * b.x) * power;
        vec3 tint = mix(blue, mint, u);
        vec3 prior = vec3(x, r, 0.0);
        float best = 8.0;
        for (int j = 1; j <= 32; j++) {
            float theta = TAU * float(j) / 32.0;
            vec3 p = vec3(x, td_polar(theta) * r);
            vec3 h = td_trail(o, d, prior, p);
            best = min(best, h.x);
            prior = p;
        }
        rgb += tint * (0.27 + 0.88 * power) * td_glow(best, 0.0064) * hoop_drive;
        float tp = td_plane(o, d, vec3(1.0, 0.0, 0.0), x);
        if (tp > 0.0) {
            vec2 v = (o + tp * d).yz;
            float radius = length(v);
            vec3 f = td_fold(rot(k + t) * v, 16.0);
            rgb += gold * 0.33 * td_glow(radius - r - 0.014, 0.0029) * (0.85 + 0.45 * b.z);
            rgb += gold * 0.76 * td_glow(abs(f.y) + abs(f.x - r - 0.032) * 0.47, 0.0042);
            if (radius < r) {
                rgb += tint * power * (0.106 + 0.091 * sin(164.0 * radius - 14.2 * t));
            }
        }
    }

    for (int i = 0; i < 5; i++) {
        float k = float(i);
        vec3 prior = vec3(-0.331, 0.0, 0.0);
        float near_d = 10.0;
        for (int j = 1; j <= 36; j++) {
            float u = float(j) / 36.0;
            float radius = (0.029 + 0.052 * cos(5.3 * t + 9.7 * u)) * sin(PI * u);
            vec2 dir = td_polar(k * 1.2566 + u * 8.36 - t * 4.8);
            vec3 p = vec3(0.662 * u - 0.331, radius * dir);
            vec3 h = td_trail(o, d, prior, p);
            near_d = min(near_d, h.x);
            prior = p;
        }
        rgb += mint * (0.38 + 0.32 * b.z) * td_glow(near_d, 0.0033);
    }

    vec3 v = orb - o;
    rgb += gold * td_star(v, d, 0.017) * (0.85 + 0.65 * kk + 0.40 * b.w)
        + mint * 0.59 * td_glow(td_ray(v, d), 0.057);
    return mix(rgb, max(rgb, trail * 0.48), keep(0.28));
}

vec3 comp() {
    float drive = gate_comp_drive();
    return td_comp_srgb(v_uv, 0.34 + 0.14 * drive, 0.90 + 0.22 * energy());
}
