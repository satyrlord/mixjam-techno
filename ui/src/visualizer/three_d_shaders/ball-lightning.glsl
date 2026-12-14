// Ball Lightning — 3D plasma sphere & branching discharges adapted from octopus7/rustlab
// (`sfxlab/effects/ball-lightning`, MIT License, Copyright (c) 2026 octopus7).

vec3 bl_discharge(vec3 eye, vec3 ray, vec3 tip, float t, float curl_p, float k) {
    vec3 radial = normalize(tip);
    vec3 axis = normalize(cross(radial, vec3(0.0, 1.0, 0.0)));
    vec3 side = cross(axis, radial);
    vec3 seed = vec3(k * 7.37, t * 1.3, -t * 3.45);
    float swell = 0.44 + 0.56 * smoothstep(0.24, 0.78, td_noise3(seed));
    float curl = curl_p * 2.2 + k * 4.2;
    vec3 start_pt = vec3(0.0);
    float wire = 1.0;
    float fork = 1.0;
    vec3 branch = vec3(0.0);
    for (int n = 1; n <= 18; n++) {
        float h = float(n) / 18.0;
        vec3 carrier = seed + vec3(h * 13.0, 0.0, 0.0);
        vec2 jitter = vec2(td_noise3(carrier), td_noise3(carrier.zxy + vec3(17.2))) - 0.5;
        vec2 wave = td_polar(curl - h * 7.7) * 0.023 + jitter * 0.059;
        vec3 pos = tip * h + (wave.x * axis + wave.y * side) * sin(h * PI);
        vec3 stroke = td_trail(eye, ray, start_pt, pos);
        wire = min(wire, stroke.x);
        if (n == 9) {
            branch = pos;
        }
        if (n > 9 && n < 17) {
            float u = h - 0.5;
            vec3 twig = pos + (axis * sin(k * 19.5) + side * cos(k * 19.5)) * (u * 0.24);
            fork = min(fork, td_trail(eye, ray, branch, twig).x + u * 0.004);
            branch = twig;
        }
        start_pt = pos;
    }
    float reach = td_ray(tip - eye, ray);
    float core = 1.25 * exp(-wire * wire / 0.0000033);
    vec3 jet = vec3(0.23, 0.23, 1.00) * td_glow(wire, 0.004);
    vec3 split = vec3(0.69, 0.10, 0.97) * td_glow(fork, 0.0014);
    vec3 corona = vec3(1.00, 0.10, 0.47)
        * (1.32 * exp(-reach * reach / 0.00021) + 0.49 * exp(-reach * reach / 0.0015));
    return swell * (core * vec3(0.86, 0.84, 1.00) + jet + split + corona);
}

vec3 scene() {
    vec2 p = scene_pos();
    float tr = u_travel;
    float spd = u_travel_speed;
    vec4 b = u_band_energy;
    vec4 bp = u_band_phase;
    float kk = kick();

    vec3 trail = prev_at(
        gate_warp_pos(p, 0.005, 0.017, 0.015, 0.004 * sin(bp.y * 0.45)),
        0.72
    );

    vec3 ro;
    vec3 rd;
    td_camera(p, 0.18 * sin(bp.y * 0.22), 0.21, 1.48 - 0.14 * spd, 1.75, ro, rd);

    vec3 center = TD_CENTER + vec3(
        0.01 * cos(u_time),
        0.021 * sin(u_time * 2.15),
        0.017 * sin(u_time)
    );
    vec3 eye = ro - center;
    vec3 hue = vec3(0.31, 0.13, 1.00);
    float r = 0.236 + 0.022 * b.x + 0.014 * kk + 0.004 * cos(u_time * 3.0);

    float screen_radius = td_ray(eye, rd);
    vec3 color = vec3(0.004, 0.003, 0.012)
        + hue * (0.14 + 0.18 * b.x) * td_glow(screen_radius - r, 0.014);
    float power = 0.032 + 0.010 * b.x + 0.006 * sin(u_time * 6.0);
    color += mix(vec3(0.35, 0.53, 1.00), vec3(1.00, 0.74, 0.86), exp(-screen_radius * 23.0))
        * td_glow(screen_radius, power) * (0.45 + 0.65 * b.x + 0.30 * kk);
    color += vec3(0.45, 0.86, 1.00) * (0.35 + 0.65 * b.w + 0.30 * u_punch.w)
        * td_star(-eye, rd, 0.013);

    if (screen_radius > r + 0.20) {
        color += vec3(0.68, 0.80, 1.00) * gate_star_streaks(p, tr, 2.9, b.w, 0.84) * (0.10 + 0.65 * b.w);
        return mix(color, max(color, trail), keep(0.34));
    }

    vec2 entry = td_ball(eye, rd, r);
    if (entry.x < entry.y) {
        vec3 surf = eye + rd * entry.x;
        vec3 n = surf / r;
        float rim = pow(1.0 - clamp(-dot(n, rd), 0.0, 1.0), 1.9);
        float glint = pow(max(0.0, dot(reflect(rd, n), normalize(vec3(-0.62, 0.77, 0.42)))), 46.0);
        float fog = td_fbm3(surf * 13.0 + vec3(0.0, -u_time * 1.4, 0.0));
        color += hue * (0.08 + 0.10 * b.y)
            + vec3(0.55, 0.61, 1.00) * (rim * (0.55 + fog * 0.45) + glint * 0.69) * (0.65 + 0.55 * b.y);
        color += vec3(0.50, 0.06, 0.74) * (0.19 * exp(-abs(fog - 0.5) * 22.0)) * (0.6 + 0.6 * b.z);
    }

    float arc_drive = 0.42 + 0.82 * b.z + 0.38 * b.y;
    float spark_drive = 0.35 + 0.90 * b.w + 0.40 * u_punch.w;
    for (int j = 0; j < 12; j++) {
        float k = float(j);
        float y = (k + 0.55) / 6.0 - 1.0 + 0.049 * sin(u_time * 0.82 + k * 7.5);
        float phi = k * 2.39996 + bp.y * 0.52 + 0.29 * sin(u_time * 0.99 + k);
        vec2 circle = td_polar(phi) * sqrt(max(0.001, 1.0 - y * y));
        vec3 tip = r * vec3(circle.x, y, circle.y);

        for (int n = 0; n < 3; n++) {
            float m = float(n);
            float life = fract(u_time * (0.71 + 0.31 * td_hash21(vec2(k, m))) + 0.33 * m + 0.79 * k);
            vec3 dir_s = normalize(tip + 0.058 * vec3(cos(3.2 * k + 9.0 * m), 0.0, sin(k + 4.0 * m)));
            vec3 spark = tip + dir_s * (0.125 * life) - vec3(0.0, 0.077 * life * life, 0.0);
            float d_s = td_trail(eye, rd, spark, spark - dir_s * 0.009).x;
            color += vec3(0.96, 0.42, 0.85) * (1.0 - life) * td_glow(d_s, 0.0019) * spark_drive;
        }
        if (td_trail(eye, rd, vec3(0.0), tip).x < 0.185) {
            color += bl_discharge(eye, rd, tip, u_time, bp.z, k) * arc_drive;
        }
    }

    color += vec3(0.68, 0.80, 1.00) * gate_star_streaks(p, tr, 2.9, b.w, 0.84)
        * smoothstep(r * 0.85, r + 0.16, screen_radius) * (0.10 + 0.65 * b.w);
    return mix(color, max(color, trail), keep(0.35));
}

vec3 comp() {
    return gate_radial_comp(v_uv, gate_comp_drive(), 0.0060, 0.45);
}
