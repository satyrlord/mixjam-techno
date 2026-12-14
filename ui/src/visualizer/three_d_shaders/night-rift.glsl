// Night Rift — 3D dimensional portal with constellation parallax adapted from octopus7/rustlab
// (`sfxlab/effects/night-rift`, MIT License, Copyright (c) 2026 octopus7).

vec3 nr_constellations(vec3 direction, float t, float twinkle_drive, float guide_drive) {
    vec2 q = direction.xy / max(0.34, abs(direction.z));
    vec3 seed = vec3(q * 3.74 + vec2(3.8, 9.2), t * 0.069);
    float cloud = td_fbm3(seed);
    float ink = td_fbm3(seed * 1.81 + vec3(cloud * 2.5));
    float stream = abs(q.y + 0.82 * q.x + 0.06 + 0.25 * (ink - 0.5));
    float veil = exp(-10.0 * stream);
    vec3 night = mix(vec3(0.027, 0.013, 0.08), vec3(0.11, 0.023, 0.23), cloud);
    vec3 col = night + vec3(0.24, 0.19, 0.58) * ink * ink + vec3(0.16, 0.48, 0.81) * veil * ink;

    for (int layer = 0; layer < 3; layer++) {
        float size = 13.0 + 11.0 * float(layer);
        vec2 v = q * size + vec2(t * 0.042, 5.48 * float(layer));
        vec2 cell = floor(v);
        vec2 f = fract(v) - vec2(0.2) - 0.6 * vec2(td_hash21(cell), td_hash21(cell + vec2(26.2, 0.0)));
        float light = td_hash21(cell + vec2(6.3, 4.1));
        float twinkle = 0.72 + 0.32 * cos(11.7 * light + t * 2.9);
        float pin = exp(-dot(f, f) * 237.0) + 0.19 * exp(-dot(f, f) * 40.0);
        col += vec3(0.94, 1.12, 1.33) * pin * twinkle * smoothstep(0.45, 0.96, light) * twinkle_drive;
    }

    for (int k = 0; k < 6; k++) {
        float s = float(k);
        float a = (s - 2.5) * 0.172 + 0.018 * sin(t + s * 3.8);
        vec2 star = abs(q - vec2(a, -a * 0.79 + 0.076 * cos(s * 2.4)));
        float pin = length(star);
        float beams = exp(-min(star.x, star.y) * 407.0 - max(star.x, star.y) * 26.0);
        col += mix(vec3(0.30, 0.90, 1.50), vec3(1.60, 0.68, 1.00), 0.5 + 0.5 * sin(s))
            * (0.39 + 0.54 * pow(0.5 + 0.5 * cos(t * 2.0 + s * 7.2), 2.0))
            * (beams + td_glow(pin, 0.009)) * guide_drive;
    }
    return col;
}

vec3 scene() {
    vec2 p = scene_pos();
    float tr = u_travel;
    float spd = u_travel_speed;
    vec4 b = u_band_energy;
    vec4 bp = u_band_phase;
    float kk = kick();

    vec3 trail = prev_at(
        gate_warp_pos(p, 0.004, 0.016, 0.014, 0.003 * sin(bp.y * 0.32)),
        0.70
    );

    vec3 ro;
    vec3 rd;
    td_camera(p, 0.30 * sin(u_time * 0.24), 0.18, 1.52 - 0.16 * spd, 1.75, ro, rd);

    float yaw = 0.266 + 0.165 * sin(u_time * 0.92);
    vec3 axis = vec3(sin(yaw), 0.0, cos(yaw));
    mat3 basis = mat3(vec3(axis.z, 0.0, -axis.x), vec3(0.0, 1.0, 0.0), axis);
    vec3 origin = TD_CENTER + vec3(0.0, 0.025 + 0.008 * cos(u_time * 1.86), 0.0);
    vec3 a = (ro - origin) * basis;
    vec3 d = normalize(rd * basis);

    vec3 purple = vec3(0.61, 0.124, 1.31);
    vec3 ice = vec3(0.26, 0.72, 1.31);

    float floor_t = (rd.y < 0.0) ? (-ro.y / min(-0.00001, rd.y)) : 12.0;
    vec3 g = a + floor_t * d;
    float floor_dist = length(g.xz * vec2(1.0, 2.4));
    float reflection = exp(-12.0 * floor_dist * floor_dist) * td_fbm3(g * vec3(31.0, 7.0, 170.0));
    vec3 col = vec3(0.004, 0.003, 0.012) + purple * reflection * (0.14 + 0.22 * b.x);
    float depth = floor_t;

    float safe_dz = (abs(d.z) < 0.00001) ? 0.00001 : d.z;
    float t_ap = -a.z / safe_dz;
    if (t_ap > 0.0 && t_ap < depth) {
        vec3 pt = a + t_ap * d;
        vec2 q = pt.xy / vec2(0.237, 0.301);
        float angle = polar_angle(q);
        float radius = length(q) + 0.017 * sin(angle * 7.0 - u_time * 3.6);
        if (radius < 1.0) {
            vec2 distort = q * (0.45 + 0.42 * radius * radius) + 0.20 * d.xy;
            vec3 stars = nr_constellations(
                normalize(vec3(distort, -1.0)),
                u_time + tr * 0.35,
                0.55 + 0.75 * b.w,
                0.45 + 0.75 * b.z
            );
            col = stars * (1.0 - 0.55 * radius * radius)
                + purple * pow(max(0.0, radius), 7.0) * (0.38 + 0.42 * b.x);
            depth = t_ap;
        }
    }

    vec2 span = td_box_range(a, d, vec3(-0.39, -0.41, -0.16), vec3(0.39, 0.44, 0.16));
    float extent = min(depth, span.y) - span.x;
    float rim_drive = 0.46 + 0.65 * b.x + 0.45 * b.y + 0.28 * kk;
    if (extent > 0.0) {
        float steps = min(44.0, ceil(extent * 96.0));
        float ds = extent / max(steps, 1.0);
        int count = int(steps);
        for (int i = 0; i < count; i++) {
            vec3 pos = a + (span.x + (float(i) + 0.5) * ds) * d;
            vec2 q = pos.xy * vec2(1.0, 0.787);
            float radius = length(q);
            float base = length(vec2(radius - 0.237, pos.z));
            if (base > 0.157) {
                continue;
            }
            float angle = polar_angle(q);
            float phase = angle * 5.0 - bp.y * 2.2;
            vec3 wind = vec3(
                radius * 19.0 - u_time * 0.4,
                7.3 * sin(angle - u_time),
                7.3 * cos(angle - u_time) + pos.z * 12.0
            );
            float noise = td_fbm3(wind) + 0.21 * (td_noise3(pos * vec3(91.0, 84.0, 73.0) - vec3(u_time * 3.5)) - 0.5);
            float edge = abs(radius - 0.237 + 0.004 * sin(angle * 7.0 - u_time * 3.6));
            float center = exp(-23800.0 * (edge * edge + pos.z * pos.z));
            float flow = length(vec2(radius - 0.246 - 0.027 * sin(phase), pos.z - 0.038 * cos(phase)));
            float wire = flow + 0.027 * (noise - 0.5);
            float flame = exp(-98.0 * abs(base + 0.115 * (noise - 0.54)));
            float wisp = exp(-3580.0 * wire * wire);
            col += ds * rim_drive * (
                vec3(0.91, 0.68, 1.32) * (center * 96.0)
                + ice * (wisp * 13.0)
                + purple * (flame * 19.0 + exp(-28.0 * base) * 4.0)
            );
        }
    }

    float braid_drive = 0.45 + 0.80 * b.z + 0.30 * b.w;
    for (int k = 0; k < 3; k++) {
        vec3 prev_pt = vec3(0.0);
        for (int m = 0; m <= 16; m++) {
            float u = float(m) / 16.0;
            float ph = float(k) * TAU / 3.0 + bp.z * 0.78 + u * 1.91;
            float radius = 0.28 + 0.029 * sin(ph * 3.0 - u_time * 2.7);
            vec3 pt = vec3(td_polar(ph) * vec2(radius, radius * 1.19), 0.096 * cos(3.0 * ph - u_time * 2.7));
            if (m > 0) {
                vec3 arc = td_trail(a, d, prev_pt, pt);
                if (arc.z < depth && arc.x < 0.034) {
                    col += mix(purple, ice, u) * (u * u * 0.42 * braid_drive) * td_glow(arc.x, 0.0015);
                }
            }
            if (m == 16 && dot(pt - a, d) < depth) {
                col += ice * td_star(pt - a, d, 0.0044) * braid_drive;
            }
            prev_pt = pt;
        }
    }

    for (int j = 0; j < 28; j++) {
        float seed = float(j);
        float bv = td_hash21(vec2(5.71, seed));
        float phase = seed * 2.39996 + bp.y * (0.45 + 0.55 * bv);
        vec2 perp = vec2(cos(phase), sin(phase));
        float dist = 0.262 + 0.082 * bv;
        vec3 piece = vec3(perp * vec2(dist, dist * 1.16), 0.108 * sin(2.9 * seed + u_time * 2.3));
        vec3 offset = piece - a;
        float z = dot(offset, d);
        vec3 delta = offset - d * z;
        if (z > depth || dot(delta, delta) > 0.002) {
            continue;
        }
        float u = dot(delta.xy, perp);
        float v = dot(delta.xy, vec2(-perp.y, perp.x));
        float side = abs(u) + 0.39 * abs(v) + abs(delta.z) * 0.59;
        float scale = 0.003 + 0.008 * bv;
        float mask = smoothstep(0.29, 0.87, 0.5 + 0.5 * sin(phase * 4.0 + seed));
        vec3 solid = mix(vec3(0.05, 0.019, 0.114), ice * (0.30 + 0.64 * mask), smoothstep(-0.002, 0.002, u));
        col = mix(col, solid, 1.0 - smoothstep(scale * 0.81, scale, side));
        col += purple * (0.28 + 0.42 * mask) * exp(-210.0 * abs(side - scale)) * (0.5 + 0.6 * b.y);
    }

    col += ice * gate_star_streaks(p, tr, 2.7, b.w, 0.85) * (0.10 + 0.60 * b.w);
    return mix(col, max(col, trail), keep(0.28));
}

vec3 comp() {
    return gate_radial_comp(v_uv, gate_comp_drive(), 0.0055, 0.44);
}
