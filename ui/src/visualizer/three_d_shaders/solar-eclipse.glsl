// Solar Eclipse — Fissured dark sun with volumetric spiral corona, plasma loops, and moons adapted from octopus7/rustlab
// (`sfxlab/effects/eclipse`, MIT License, Copyright (c) 2026 octopus7).

vec3 ec_corona(vec3 ray, float t) {
    vec3 v = normalize(ray + vec3(0.00001));
    vec2 swirl = vec2(cos(t * 0.36), sin(t * 0.36));
    vec3 gas = vec3(dot(v.xz, swirl), v.y, dot(v.xz, vec2(-swirl.y, swirl.x)));
    float cloud = td_fbm3(4.1 * gas + vec3(0.0, t * 0.54, 0.0));
    float thread = td_noise3(gas * 22.0 + vec3(0.0, cloud * 5.3, t * 0.8));
    return vec3(1.63, 0.31 + 0.64 * cloud, 0.107)
        * (0.24 + cloud * cloud * 1.42 + 0.37 * thread);
}

vec3 scene() {
    vec2 uv_p = scene_pos();
    vec4 b = u_band_energy;
    vec4 bp = u_band_phase;
    float kk = kick();
    float t_clk = u_time * 0.85 + 0.38 * bp.y;

    vec3 trail_bg = prev_at(warp_from(uv_p, 1.003 + 0.005 * kk, 0.0), 0.58);

    vec3 ro;
    vec3 rd;
    td_camera(uv_p, 0.18 * sin(u_time * 0.25), 0.21, 1.48 - 0.12 * u_travel_speed, 1.72, ro, rd);

    vec3 body = vec3(0.0, 0.344 + 0.013 * sin(t_clk * 2.7), 0.0);
    vec3 a = ro - body;
    float drum = sin(t_clk * 2.1);
    float radius = 0.206 + 0.007 * drum + 0.008 * kk;
    float closest = -dot(a, rd);
    vec3 tangent = a + closest * rd;
    float r = length(tangent);
    float d = abs(r - radius);
    float limit = 5.0;

    vec3 gold = vec3(1.41, 0.49, 0.071);
    vec3 ruby = vec3(1.23, 0.094, 0.034);
    vec3 normal = tangent / max(0.00001, r);
    vec3 fiery = ec_corona(normal, t_clk) * (0.85 + 0.48 * b.x + 0.35 * kk);
    vec3 col = td_studio(rd) + fiery * (0.37 * exp(-12.0 * d) + 0.61 * exp(-69.0 * d));

    if (r < radius) {
        limit = closest - sqrt(max(0.0, radius * radius - r * r));
        vec3 p = (a + rd * limit) / radius;
        float relief = td_fbm3(p * 4.9 - vec3(0.28 * t_clk, 0.0, 0.0));
        float crack = abs(td_fbm3(p * 7.31 + vec3(4.63, relief, 9.2)) - 0.473);
        col = vec3(0.015, 0.008, 0.022) + vec3(0.093, 0.064, 0.136) * relief * relief;
        col += ruby * (0.073 + 0.23 * exp(-19.0 * d)) * exp(-131.0 * crack) * (0.85 + 0.65 * b.x);
        col += fiery * (0.63 * exp(-178.0 * d) + 0.058 * exp(-21.0 * d));
    }
    col += vec3(1.83, 1.13, 0.53) * exp(-266.0 * d) * (0.88 + 0.45 * kk);

    float tilt = 0.401 + 0.21 * sin(0.94 * t_clk);
    vec3 n = normalize(vec3(0.298, 1.0, tilt));
    vec3 right = normalize(cross(n, vec3(0.0, 0.0, 1.0)));
    mat3 basis = mat3(right, n, cross(right, n));

    vec2 span = td_box_range(a, rd, vec3(-0.45), vec3(0.45));
    float width = min(span.y, limit) - span.x;
    if (width > 0.0 && r < 0.46) {
        float steps = ceil(min(72.0, width * 105.0));
        float dt = width / max(steps, 1.0);
        int count = int(steps);
        float corona_drive = 0.85 + 0.45 * b.y + 0.30 * b.z;
        for (int i = 0; i < count; i++) {
            vec3 p = (a + rd * (span.x + (float(i) + 0.5) * dt)) * basis;
            float radius3 = length(p);
            float radial = length(p.xz);
            if (radius3 > 0.44) {
                continue;
            }
            float radial_dist = radius3 - radius;
            if (radial_dist < 0.13) {
                vec3 skin = p / max(radius3, 1e-4);
                float distortion = td_fbm3(
                    skin * 5.2 - vec3(0.43 * t_clk, 1.57 * t_clk, 0.0) + radial_dist * 9.0
                );
                float ray = td_noise3(skin * vec3(19.0, 22.0, 19.0) + vec3(t_clk * 0.3, 0.0, 7.0));
                float tongue = smoothstep(0.44, 0.79, distortion + 0.24 * ray - 4.3 * radial_dist);
                col += ruby * tongue * exp(-18.0 * radial_dist) * dt
                    * mix(5.0, 12.0, smoothstep(0.11, 0.21, r)) * corona_drive;
            }
            if (radial < 0.207 || abs(p.y) > 0.078) {
                continue;
            }
            float angle = polar_angle(vec2(p.z, p.x));
            float phase = 3.0 * angle + 3.3 * t_clk + 35.0 * radial;
            float lane = radial + 0.009 * sin(phase);
            float light = exp(-16.0 * max(0.0, lane - 0.229))
                * (1.0 - smoothstep(0.383, 0.442, radial));
            float lifted = p.y + 0.012 * sin(phase + 0.03 * t_clk);
            float soot = td_fbm3(vec3(4.0 * cos(phase), 54.0 * lane, 4.0 * sin(phase) + lifted * 52.0));
            float band = exp(-6340.0 * lifted * lifted);
            float ring = 0.50 + 0.50 * sin(242.0 * lane + 4.4 * soot);
            float heat = band * light * (0.16 + soot * soot * 1.74 + 0.53 * ring);
            col += dt * heat * mix(ruby, gold, ring) * 32.0 * corona_drive;
        }
    }

    for (int j = 0; j < 4; j++) {
        float id = float(j);
        float angle = 1.66 * id + t_clk * (0.71 + 0.17 * id);
        vec3 moon = basis * vec3(
            cos(angle) * (0.32 + 0.021 * id),
            0.054 * sin(3.53 * angle),
            sin(angle) * 0.351
        );
        vec3 delta = moon - a;
        float t = dot(delta, rd);
        vec3 side = t * rd - delta;
        float size = 0.038 - 0.006 * id;
        float gap = size * size - dot(side, side);
        if (t < limit) {
            col += gold * 0.32 * td_glow(length(side) - size, 0.0017);
        }
        if (t < limit && gap > 0.0) {
            limit = t - sqrt(gap);
            vec3 face = (side - rd * sqrt(gap)) / size;
            float key = max(0.0, dot(face, -normalize(moon)));
            float lunar = td_fbm3(face * 4.2);
            col = vec3(0.048, 0.032, 0.074) + gold * (0.24 + 0.70 * lunar) * key;
            col += gold * 0.35 * td_glow(length(side) - size, 0.0013);
            col += vec3(0.21, 0.17, 0.42) * lunar * max(0.0, face.y);
            col += gold * pow(clamp(1.0 + dot(rd, face), 0.0, 1.0), 4.2);
        }
    }

    float flare_drive = 0.78 + 0.55 * b.z + 0.35 * kk;
    for (int i = 0; i < 7; i++) {
        float id = float(i);
        float phase = fract(0.32 * t_clk + 0.618 * id);
        float phi = 2.4 * id + t_clk * 0.29;
        vec2 radial = td_polar(phi);
        vec3 axis = basis * vec3(0.84 * radial.x, ((i % 2 == 1) ? -0.542 : 0.542), 0.84 * radial.y);
        vec3 tang = basis * vec3(-radial.y, 0.0, radial.x);
        vec3 prev_pt = axis * radius;
        vec2 flare = vec2(1.0, 0.0);
        for (int j = 0; j <= 16; j++) {
            float u = float(j) / 16.0;
            float crest = sin(PI * u);
            vec3 point = axis * (radius - 0.015 + crest * phase * 0.154)
                + tang * (u - 0.5) * 0.106;
            if (j > 0) {
                vec3 trail = td_trail(a, rd, prev_pt, point);
                if (trail.z < limit && trail.x < flare.x) {
                    flare = vec2(trail.x, crest);
                }
            }
            prev_pt = point;
        }
        col += mix(ruby, gold, flare.y)
            * td_glow(flare.x, 0.0021 + 0.0011 * flare.y) * sin(PI * phase) * 0.62 * flare_drive;
    }

    float spark_drive = 0.78 + 0.60 * b.w + 0.35 * u_punch.w;
    for (int i = 0; i < 52; i++) {
        float id = float(i);
        float s = td_hash21(vec2(2.8, id));
        float age = fract(0.32 * t_clk + id * 0.61803);
        float a0 = id * 1.74 + 2.3 * age;
        vec2 orbit = td_polar(a0) * (0.218 + age * 0.233);
        vec3 point = basis * vec3(orbit.x, (s - 0.5) * (0.13 + age * 0.24), orbit.y);
        vec3 delta = point - a;
        if (dot(rd, delta) < limit) {
            float d0 = td_ray(delta, rd);
            col += mix(ruby, vec3(1.74, 1.01, 0.29), s)
                * td_glow(d0, 0.0012 + s * s * 0.0022) * sin(PI * age) * spark_drive;
        }
    }
    return mix(col, max(col, trail_bg * 0.36), keep(0.24));
}

vec3 comp() {
    return td_comp_srgb(v_uv, 0.34, 0.88 + 0.22 * energy());
}
