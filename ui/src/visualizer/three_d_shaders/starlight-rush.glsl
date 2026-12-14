// Starlight Rush — 3D curved star-tunnel adapted from octopus7/rustlab
// (`sfxlab/effects/starlight-rush`, MIT License, Copyright (c) 2026 octopus7).

vec3 sr_rush_point(float h, float a, float r, float sway, float counter) {
    float z = 0.72 * h - 0.36;
    vec2 bend = vec2(0.048 * sin(6.2 * h + sway), 0.046 * sin(h * 4.4 - counter));
    float radius = r * (0.30 + 0.68 * sin(2.39 * h + 0.31));
    vec2 arc = td_polar(a + 0.34 * h + 0.24 * sin(5.3 * h + sway)) * radius;
    return vec3(arc + bend, z);
}

vec3 scene() {
    vec2 p = scene_pos();
    float tr = u_travel;
    float spd = u_travel_speed;
    vec4 b = u_band_energy;
    vec4 bp = u_band_phase;

    vec3 trail = prev_at(
        gate_warp_pos(p, 0.004, 0.022, 0.020, 0.005 * sin(bp.y * 0.45)),
        0.74
    );

    vec3 cam_o;
    vec3 cam_d;
    td_camera(
        p,
        0.16 * sin(bp.y * 0.38),
        0.06 * cos(bp.z * 0.34),
        1.18,
        1.68,
        cam_o,
        cam_d
    );

    vec3 rel = cam_o - TD_CENTER;
    float swing = 0.14 * sin(bp.y * 0.42);
    mat2 sr = rot(swing);
    vec2 u = sr * rel.xz;
    vec2 v = sr * cam_d.xz;
    vec3 o = vec3(u.x, rel.y, u.y);
    vec3 d = normalize(vec3(v.x, cam_d.y, v.y));

    vec3 gold = vec3(1.00, 0.56, 0.14);
    vec3 turquoise = vec3(0.06, 0.89, 1.00);
    vec3 indigo = vec3(0.38, 0.14, 1.00);

    float sway = bp.y * 0.72;
    float counter = bp.z * 0.85;
    float clock = tr * 0.72;
    float thrust = clamp(0.16 + 0.64 * spd + 0.20 * b.x, 0.0, 1.0);
    float vel = 0.26 + 0.74 * spd;

    vec3 gate = sr_rush_point(0.02, 0.0, 0.0, sway, counter);
    float portal = td_ray(gate - o, d);
    vec3 c = vec3(0.006, 0.010, 0.028) + vec3(0.036, 0.056, 0.165) * exp(-14.0 * portal * portal);
    c += turquoise * td_glow(portal, 0.058) * (0.28 + 0.52 * b.x);
    c += gold * td_star(gate - o, d, 0.006 + 0.010 * thrust) * (0.35 + 0.65 * b.x);

    // 11 receding 12-segment portal rings carried by the travel clock and mid bands.
    for (int i = 0; i < 11; i++) {
        float x = float(i);
        float h = fract(x / 11.0 + clock * 0.28);
        vec3 center = sr_rush_point(h, 0.0, 0.0, sway, counter);
        float hit = td_plane(o - center, d, vec3(0.0, 0.0, 1.0), 0.0);
        if (hit > 0.0) {
            vec2 plane = (o + d * hit - center).xy;
            float r = length(plane);
            float edge = length(sr_rush_point(h, 0.0, 0.324, sway, counter) - center);
            vec3 seg = td_fold(rot(0.6 * h - bp.y * 0.45) * plane, 12.0);
            float segment = 1.0 - smoothstep(0.013, 0.042, abs(seg.y));
            vec3 light = mix(turquoise, indigo, h);
            float fade = sin(PI * h) * smoothstep(0.08, 0.52, abs(d.z));
            float ring_drive = 0.24 + 0.72 * mix(b.y, b.z, h);
            c += light * fade * ring_drive
                * (td_glow(r - edge, 0.0038) * (0.14 + 0.42 * segment)
                    + 0.072 * td_glow(r - 0.68 * edge, 0.005));
        }
    }

    // 88 depth-stretched 3D star streaks driven by treble and travel speed.
    for (int j = 0; j < 88; j++) {
        float f = float(j);
        float seed = td_hash21(vec2(f, 12.03));
        float radius = 0.095 + 0.245 * sqrt(td_hash21(vec2(f, 1.85)));
        float theta = f * 2.39996 + bp.w * 0.14;
        float age = fract(seed + clock * (0.65 + 0.78 * td_hash21(vec2(2.73, f))));
        float h = age * (0.56 + 0.44 * age);
        vec3 tint = (seed > 0.87) ? gold : mix(indigo, turquoise, seed);
        float intensity = (0.45 + 0.55 * seed)
            * smoothstep(0.0, 0.075, h)
            * (1.0 - smoothstep(0.71, 1.0, h))
            * (0.28 + 0.82 * b.w + 0.25 * vel);
        vec3 head = sr_rush_point(h, theta, radius, sway, counter);
        float len_f = (0.025 + 0.26 * thrust) * (0.35 + 0.65 * seed);
        vec3 tail_pt = sr_rush_point(max(0.0, h - len_f), theta, radius, sway, counter);
        vec3 streak = td_trail(o, d, head, tail_pt);
        float width = 0.0014 + 0.0015 * seed;
        float glow_l = td_glow(streak.x, width) * (1.0 - streak.y);
        float sparkle = td_star(head - o, d, width) * 0.42;
        c += tint * intensity * (1.20 * glow_l + sparkle);
    }

    // Golden courier with triple helical ribbons.
    float travel = fract(clock * 0.64);
    vec3 courier = sr_rush_point(travel, 0.0, 0.022, sway, counter);
    float dist = td_ray(courier - o, d);
    float env = smoothstep(0.0, 0.15, travel) * (1.0 - smoothstep(0.76, 1.0, travel));
    c += env * (0.38 + 0.82 * b.z)
        * (gold * td_glow(dist, 0.019) * 1.85 + vec3(1.0) * td_star(courier - o, d, 0.013));
    for (int k = 0; k < 3; k++) {
        vec3 prev_pt = courier;
        for (int i = 1; i <= 12; i++) {
            float h = float(i) / 12.0;
            float a = h * 9.0 + float(k) * TAU / 3.0 - bp.z * 2.4;
            vec3 next_pt = sr_rush_point(max(0.0, travel - h * 0.48), a, 0.090 * h, sway, counter);
            vec3 line = td_trail(o, d, prev_pt, next_pt);
            c += gold * td_glow(line.x, 0.0038) * (1.0 - h) * env * (0.32 + 0.50 * b.z)
                * smoothstep(0.0, 0.08, travel - h * 0.48);
            prev_pt = next_pt;
        }
    }

    return mix(c, max(c, trail), keep(0.40));
}

vec3 comp() {
    return gate_radial_comp(v_uv, gate_comp_drive(), 0.0085, 0.44);
}
