// Singularity — 3D gravitationally lensed black hole adapted from octopus7/rustlab
// (`sfxlab/effects/singularity`, MIT License, Copyright (c) 2026 octopus7).

vec3 sg_accretion(vec3 p, vec3 d, float spin_phase, float t) {
    float r = max(0.01, length(p.xz));
    float a = polar_angle(p.xz);
    vec2 q = rot(-spin_phase * 0.48 - 0.44 / (r + 0.09)) * p.xz;
    float density = td_fbm3(vec3(q * 26.0, 12.9 + t * 0.55));
    float lane = sin(255.0 * r + 7.4 * density + 4.0 * a + t * 2.6);
    float wisps = td_fbm3(vec3(q * 58.0, 5.1 + t * 0.28));
    float light = (0.13 + 1.64 * density * density + 0.34 * wisps * wisps) * (0.85 + 0.23 * lane);
    float forward = 0.67 + 0.49 * dot(d.xz, normalize(vec2(-p.z, p.x)));
    float hot = 1.0 - smoothstep(0.129, 0.34, r);
    vec3 tint = mix(vec3(0.40, 0.095, 0.98), vec3(1.00, 0.41, 0.07), hot);
    return light * forward * (tint + vec3(1.00, 0.89, 0.55) * pow(hot, 4.0));
}

vec3 sg_cosmos(vec3 rd, float t, float hi) {
    float field = td_fbm3(rd * 4.6 + vec3(17.0, 2.0, 1.7));
    vec3 col = vec3(0.004, 0.005, 0.015) + vec3(0.16, 0.07, 0.34) * pow(field, 3.0);
    for (int i = 0; i < 2; i++) {
        vec3 pos = rd * (60.0 + float(i) * 85.0);
        vec3 cell = floor(pos);
        float seed = td_hash21(cell.xy + cell.z * 3.7);
        vec3 offset = fract(pos) - 0.2 - 0.6 * vec3(
            td_hash21(cell.yz),
            td_hash21(cell.zx),
            td_hash21(cell.xy)
        );
        float glint = exp(-dot(offset, offset) * 56.0) * smoothstep(0.66, 1.0, seed);
        col += vec3(0.61, 0.72, 1.00) * glint * (0.65 + 0.55 * hi)
            * (0.78 + 0.22 * sin(seed * 31.0 + t * 2.0));
    }
    return col;
}

vec3 scene() {
    vec2 p = scene_pos();
    float tr = u_travel;
    float spd = u_travel_speed;
    vec4 b = u_band_energy;
    vec4 bp = u_band_phase;
    float k = kick();

    vec3 trail = prev_at(
        gate_warp_pos(p, 0.004, 0.015, 0.012, 0.003 * sin(bp.y * 0.30)),
        0.68
    );

    vec3 ro;
    vec3 rd;
    td_camera(p, 0.14 * sin(u_time * 0.18), 0.21, 1.56 - 0.16 * spd, 1.75, ro, rd);

    mat2 tilt = rot(0.31 + 0.18 * sin(u_time * 0.43));
    vec3 position = ro - TD_CENTER;
    vec3 origin = vec3(tilt * position.xy, position.z);
    vec3 dir = normalize(vec3(tilt * rd.xy, rd.z));

    float spin_phase = bp.y;
    float disk_drive = 0.50 + 0.72 * b.y + 0.52 * b.z + 0.28 * k;
    float lens_gain = 0.048 + 0.010 * b.x + 0.008 * k;

    vec2 reach = td_ball(origin, dir, 0.71);
    vec3 color = vec3(0.0);
    if (reach.x > reach.y) {
        color = sg_cosmos(dir, u_time, b.w);
        color += vec3(0.76, 0.84, 1.00) * gate_star_streaks(p, tr, 2.6, b.w, 0.86) * (0.08 + 0.55 * b.w);
        return mix(color, max(color, trail * 0.45), keep(0.24));
    }

    vec3 pos = origin + dir * reach.x;
    vec3 d = dir;
    float throughput = 1.0;
    float closest = 1.0;

    for (int i = 0; i < 72; i++) {
        float r = length(pos);
        closest = min(closest, r);
        if (r < 0.088) {
            throughput = 0.0;
            break;
        }
        if (r > 0.708 && dot(pos, d) > 0.0) {
            break;
        }
        float ds = clamp(0.24 * (r - 0.069), 0.007, 0.052);
        float bend = lens_gain / (r * r * r) * (1.0 - smoothstep(0.51, 0.71, r));
        d = normalize(d - ds * bend * pos);
        vec3 prev_p = pos;
        pos += d * ds;

        if (prev_p.y * pos.y <= 0.0 && abs(d.y) > 1e-6) {
            vec3 pt = prev_p - d * (prev_p.y / d.y);
            float dist = length(pt.xz);
            float alpha = smoothstep(0.104, 0.122, dist)
                * (1.0 - smoothstep(0.26, 0.400, dist))
                * smoothstep(0.01, 0.082, abs(d.y));
            color += throughput * sg_accretion(pt, d, spin_phase, u_time) * alpha * (1.55 * disk_drive);
            throughput *= 1.0 - 0.74 * alpha;
        }
        float disc = exp(-62.0 * abs((pos.y + prev_p.y) * 0.5))
            * (1.0 - smoothstep(0.19, 0.42, r))
            * smoothstep(0.09, 0.14, r);
        if (disc > 0.005 && abs(d.y) < 0.115) {
            color += throughput * sg_accretion(pos, d, spin_phase, u_time) * disc * ds * (8.5 * disk_drive)
                * (1.0 - smoothstep(0.02, 0.115, abs(d.y)));
        }
        color += throughput * vec3(1.00, 0.29, 0.09) * disc * ds * (3.4 * disk_drive);
    }

    color += throughput * sg_cosmos(d, u_time, b.w);
    color += vec3(0.88, 0.40, 0.12) * td_glow(closest - 0.095, 0.0032)
        * smoothstep(0.088, 0.093, closest) * (0.55 + 0.75 * b.x + 0.35 * k);

    // Keep the black hole shadow pure black while letting outer filaments trail softly.
    float horizon_mask = smoothstep(0.092, 0.145, closest);
    color += vec3(0.86, 0.80, 1.00) * gate_star_streaks(p, tr, 2.6, b.w, 0.86)
        * horizon_mask * (0.08 + 0.55 * b.w);
    return mix(color, max(color, trail * (0.45 * horizon_mask)), keep(0.24));
}

vec3 comp() {
    return gate_radial_comp(v_uv, gate_comp_drive(), 0.0055, 0.46);
}
