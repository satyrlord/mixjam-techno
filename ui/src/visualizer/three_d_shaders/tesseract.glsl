// Tesseract — 4D projected hypercube adapted from octopus7/rustlab
// (`sfxlab/effects/tesseract`, MIT License, Copyright (c) 2026 octopus7).

vec4 ts_portal_point(int index, vec4 ph) {
    float x = ((index & 1) != 0) ? 1.0 : -1.0;
    float y = ((index & 2) != 0) ? 1.0 : -1.0;
    float z = ((index & 4) != 0) ? 1.0 : -1.0;
    float w = ((index & 8) != 0) ? 1.0 : -1.0;
    vec2 xw = rot(ph.x * 0.58) * vec2(x, w);
    vec2 yz = rot(ph.y * 0.36 + 0.25) * vec2(y, z);
    vec2 zw = rot(ph.z * 0.48) * vec2(yz.y, xw.y);
    vec2 xy = rot(ph.w * 0.40) * vec2(xw.x, yz.x);
    float k = 5.4 / (5.4 - zw.y);
    return vec4(vec3(xy, zw.x) * (k * 0.185), k);
}

vec3 scene() {
    vec2 p = scene_pos();
    float tr = u_travel;
    float spd = u_travel_speed;
    vec4 b = u_band_energy;
    vec4 bp = u_band_phase;
    float k = kick();

    vec3 trail = prev_at(
        gate_warp_pos(p, 0.005, 0.018, 0.016, 0.004 * sin(bp.z * 0.35)),
        0.74
    );

    vec3 ro;
    vec3 rd;
    td_camera(
        p,
        0.24 * sin(u_time * 0.28),
        0.18 + 0.07 * cos(u_time * 0.22),
        1.56 - 0.14 * spd,
        1.75,
        ro,
        rd
    );

    vec3 o = ro - TD_CENTER;
    float rd2 = td_ray(o, rd);
    vec3 pink = vec3(0.98, 0.14, 0.56);
    vec3 blue = vec3(0.11, 0.66, 1.00);
    vec3 opal = vec3(0.64, 0.94, 1.00);

    vec3 col = vec3(0.005, 0.004, 0.015) + vec3(0.065, 0.028, 0.155) * exp(-22.0 * rd2 * rd2);

    vec4 points[16];
    for (int i = 0; i < 16; i++) {
        points[i] = ts_portal_point(i, bp);
    }

    float nearest = 8.0;
    vec3 radiance = vec3(0.0);
    float node_drive = 0.36 + 0.64 * b.w + 0.35 * u_punch.w;
    float edge_drive = 0.42 + 0.58 * mix(b.y, b.z, 0.5) + 0.35 * k;

    for (int i = 0; i < 16; i++) {
        vec4 a = points[i];
        float seed = td_hash21(vec2(float(i), 1.1));
        vec3 tint = mix(blue, pink, smoothstep(0.77, 1.26, a.w));
        float radius = (0.0155 + 0.004 * b.x) * a.w;
        vec2 sphere = td_ball(o - a.xyz, rd, radius);
        if (sphere.x < sphere.y && sphere.x < nearest) {
            nearest = sphere.x;
            vec3 n = normalize(o + rd * nearest - a.xyz);
            float fres = 1.0 - clamp(-dot(rd, n), 0.0, 1.0);
            col = td_brass(n, rd, vec3(0.43, 0.36, 0.72)) + tint * (0.55 + 0.45 * b.x) + opal * fres * fres;
        }
        float twinkle = pow(0.5 + 0.5 * sin(u_time * 3.8 + seed * TAU), 6.0);
        radiance += tint * td_glow(td_ray(o - a.xyz, rd), radius) * (0.24 + 0.22 * b.y)
            + opal * td_star(a.xyz - o, rd, 0.005) * twinkle * node_drive;

        for (int j = 0; j < 4; j++) {
            int other = i ^ (1 << j);
            if (other < i) {
                continue;
            }
            vec4 bv = points[other];
            vec3 segment = td_trail(o, rd, a.xyz, bv.xyz);
            float along = segment.y;
            float w = mix(a.w, bv.w, along);
            float width = w * (0.0042 + 0.0014 * b.x);
            vec3 accent = mix(blue, pink, smoothstep(0.72, 1.35, w));
            float front = segment.z - sqrt(max(0.0, width * width - segment.x * segment.x));
            if (front < nearest && segment.x < width) {
                nearest = front;
                vec3 n = normalize(o + rd * front - mix(a.xyz, bv.xyz, along));
                float facets = 0.52 + 0.32 * cos(14.0 * TAU * along);
                col = td_brass(n, rd, vec3(0.21, 0.19, 0.32)) + accent * facets * (0.75 + 0.55 * b.z);
            }
            float pulse = fract(u_time * 0.65 + float(j) * 0.25 + seed);
            float delta = length(vec2(segment.x, (along - pulse) * 0.24));
            float sparks = td_glow(delta, 0.0055) * sin(PI * pulse);
            radiance += accent * td_glow(segment.x, width) * (0.28 + 0.36 * edge_drive)
                + mix(accent, opal, 0.63) * sparks * (0.45 + 0.75 * b.w);
        }
    }

    float ripple = fract(u_beat_phase);
    col += blue * td_glow(rd2 - 0.36 * ripple, 0.007) * sin(ripple * PI) * (0.14 + 0.32 * b.x);
    // Subtle forward travel frames and hyperspace streaks for continuous gate passage.
    for (int f_idx = 0; f_idx < 4; f_idx++) {
        float fh = fract(float(f_idx) * 0.25 + tr * 0.30);
        float hit = td_plane(o, rd, vec3(0.0, 0.0, 1.0), mix(-0.48, 0.44, fh));
        if (hit > 0.0) {
            vec2 qp = (o + rd * hit).xy;
            float sq = max(abs(qp.x), abs(qp.y));
            float fade = sin(PI * fh) * smoothstep(0.08, 0.45, abs(rd.z));
            col += mix(blue, pink, fh) * td_glow(sq - 0.34, 0.0034) * fade * (0.10 + 0.28 * spd + 0.22 * b.y);
        }
    }
    col += opal * gate_star_streaks(p, tr, 2.8, b.w, 0.85) * (0.10 + 0.65 * b.w);
    col += radiance;

    return mix(col, max(col, trail), keep(0.32));
}

vec3 comp() {
    return gate_radial_comp(v_uv, gate_comp_drive(), 0.0055, 0.42);
}
