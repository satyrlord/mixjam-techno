// Kilonova — Coalescing binary stars, warped accretion plane, and radial ejecta adapted from octopus7/rustlab
// (`sfxlab/effects/kilonova`, MIT License, Copyright (c) 2026 octopus7).

vec3 kn_spiral_origin(float age, float arm) {
    float t = clamp(age, 0.0, 1.0);
    float collapse = max(0.0, 1.0 - t * t * t);
    float phi = arm + 2.0 * t + 6.9 * (1.0 - sqrt(collapse));
    vec2 drift = td_polar(phi) * 0.274 * pow(collapse, 0.61);
    return vec3(drift.x, 0.035 * sin(phi * 2.0) * collapse, drift.y);
}

vec3 scene() {
    vec2 uv_p = scene_pos();
    vec4 b = u_band_energy;
    vec4 bp = u_band_phase;
    float kk = kick();
    float t_clk = u_time * 0.85 + 0.35 * bp.y;

    vec3 trail_bg = prev_at(warp_from(uv_p, 1.004 + 0.005 * kk, 0.0), 0.58);

    vec3 ro;
    vec3 rd;
    td_camera(uv_p, 0.20 * sin(u_time * 0.24), 0.21, 1.48 - 0.12 * u_travel_speed, 1.72, ro, rd);

    vec3 eye = ro - TD_CENTER;
    float lean = 0.41 * sin(0.49 * t_clk);
    vec2 a = rot(-lean) * eye.xy;
    vec2 bv = rot(-lean) * rd.xy;
    vec3 o = vec3(a.x, rot(0.49) * vec2(a.y, eye.z));
    vec3 d = vec3(bv.x, rot(0.49) * vec2(bv.y, rd.z));

    float phase = fract((t_clk + 0.65) / 4.8) * 4.8;
    float age = phase / 3.34;
    float cycle = TAU * phase / 4.8;
    float impact = phase - 3.34;

    vec3 amber = vec3(1.00, 0.365, 0.095);
    vec3 blue = vec3(0.161, 0.55, 1.00);
    vec3 rose = vec3(1.00, 0.12, 0.54);

    float rho = td_ray(o, d);
    float event = exp(-8.6 * abs(impact));
    vec3 c = td_studio(rd)
        + mix(vec3(0.069, 0.031, 0.092), rose, event) * exp(-22.0 * rho * rho)
        * (0.85 + 0.45 * b.x);

    float line = td_plane(o, d, vec3(0.0, 1.0, 0.0), 0.0);
    if (line > 0.0) {
        vec2 px = (o + d * line).xz;
        float r = length(px);
        float twist = polar_angle(px) - cycle;
        vec2 bend = td_polar(twist + 10.0 * r) * r * 15.0;
        float nebula = td_fbm(bend + vec2(t_clk * 0.26, 0.0));
        float field = 0.038 + 0.70 * pow(nebula, 3.8);
        float bands = 0.60 + 0.40 * sin(64.0 * r - t_clk * 6.0 + nebula * 5.5 + 2.0 * twist);
        float mask = (1.0 - smoothstep(0.25, 0.42, r)) * smoothstep(0.0, 0.20, abs(d.y));
        c += mix(rose, blue, 0.5 + 0.5 * cos(twist + 17.0 * r))
            * field * bands * mask * (0.82 + 0.55 * b.y);
        if (impact > 0.0) {
            float spread = 0.414 * (1.0 - exp(-3.1 * impact));
            float wave = td_glow(r - spread, 0.008) + 0.37 * td_glow(r - 0.83 * spread, 0.004);
            c += mix(amber, rose, clamp(r * 2.2, 0.0, 1.0)) * wave * 1.45 * exp(-1.4 * impact)
                * mask * (1.0 - smoothstep(1.19, 1.46, impact)) * (0.85 + 0.50 * kk);
        }
    }

    float onset = smoothstep(0.0, 0.42, phase);
    if (impact < 0.45) {
        for (int k = 0; k < 2; k++) {
            float arm = float(k) * TAU * 0.5;
            vec3 tint = (k > 0) ? amber : blue;
            vec3 head = kn_spiral_origin(age, arm);
            float dr = td_ray(head - o, d);
            float glare = exp(-max(0.0, impact) * 13.0) * onset * (0.85 + 0.45 * b.z);
            c += tint * glare * td_glow(dr, 0.042) * 1.44 + vec3(1.0) * glare * td_star(head - o, d, 0.013);
            if (dr < 0.041) {
                c += glare * (tint + 0.74) * smoothstep(0.0, 0.008, 0.041 - dr);
            }
            vec3 last = head;
            float streak = 0.0;
            for (int j = 1; j <= 44; j++) {
                float u = float(j) / 44.0;
                float ts = age - u * 0.365;
                vec3 pos = kn_spiral_origin(ts, arm);
                vec3 path = td_trail(o, d, last, pos);
                float tail = 1.0 - u + (1.0 - path.y) / 44.0;
                float w = 0.0015 + 0.021 * tail * tail;
                streak = max(streak, tail * td_glow(path.x, w) * smoothstep(0.0, 0.087, ts));
                last = pos;
            }
            c += tint * streak * (1.0 - smoothstep(0.0, 0.45, impact)) * (0.85 + 0.45 * b.y);
        }
    }

    float decay = 1.0 - smoothstep(0.79, 1.46, impact);
    if (impact >= 0.0) {
        float burst = 0.29 * (1.0 - exp(-3.2 * impact));
        c += rose * decay * td_glow(rho - burst, 0.007) * 0.34;
        c += mix(vec3(1.00, 0.84, 0.32), rose, clamp(impact, 0.0, 1.0))
            * decay * td_glow(rho, 0.058 - 0.026 * impact);
        c += vec3(0.97, 0.78, 0.51) * decay * smoothstep(0.0, 0.075, impact) * td_star(o, d, 0.018);
    }

    c += vec3(1.00, 0.85, 0.73) * (event + 0.25 * kk)
        * (td_star(o, d, 0.024) * 1.2 + td_glow(rho, 0.062) * 0.56);

    float dust_drive = 0.78 + 0.55 * b.w + 0.35 * u_punch.w;
    for (int j = 0; j < 110; j++) {
        float id = float(j);
        float seed = td_hash21(vec2(0.23, id));
        float azimuth = 2.39996 * id + 0.16 * t_clk;
        vec2 tangent = td_polar(azimuth);
        float dy = td_hash21(vec2(id, 9.3)) - 0.5;
        float u = max(0.0, impact - 0.127 * seed);
        vec3 v = vec3(tangent.x, dy * 2.58, tangent.y);
        float speed = 0.25 + 0.158 * seed;
        vec3 dust = normalize(v) * (speed + 0.018);
        float twinkle = cos(id + 1.42 * t_clk);
        c += mix(rose, blue, seed) * (0.19 + 0.12 * twinkle) * td_star(dust - o, d, 0.0018) * dust_drive;
        vec3 pos = (impact < 0.0)
            ? vec3(tangent.x, dy * 0.57, tangent.y) * speed * (1.0 - 0.96 * pow(age, 5.35))
            : normalize(v) * speed * (1.0 - exp(-2.62 * u));
        float len_f = 0.11 * exp(-2.7 * u);
        vec3 ray = td_trail(o, d, pos, pos * (1.0 - len_f));
        float amount = (impact > 0.0) ? (1.85 * exp(-1.27 * u) * decay) : (0.4 * onset);
        c += mix(blue, amber, seed) * td_glow(ray.x, 0.0017 + seed * 0.0016)
            * amount * (0.55 + 0.45 * cos(t_clk * 3.0 + id)) * dust_drive;
    }
    return mix(c, max(c, trail_bg * 0.36), keep(0.24));
}

vec3 comp() {
    return td_comp_srgb(v_uv, 0.38, 0.90 + 0.22 * energy());
}
