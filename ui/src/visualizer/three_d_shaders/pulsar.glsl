// Pulsar — Precessing magnetized neutron star and polar ion jets adapted from octopus7/rustlab
// (`sfxlab/effects/pulsar`, MIT License, Copyright (c) 2026 octopus7).

vec3 ps_magnet_frame(vec3 p, float spin) {
    vec2 head = rot(-0.32) * p.xy;
    vec2 orbit = rot(spin) * vec2(head.x, p.z);
    vec2 pole = rot(0.55) * vec2(orbit.x, head.y);
    return vec3(pole, orbit.y);
}

vec3 scene() {
    vec2 uv_p = scene_pos();
    vec4 b = u_band_energy;
    vec4 bp = u_band_phase;
    float kk = kick();
    float t = u_time + 0.14 * bp.y;

    vec3 trail = prev_at(warp_from(uv_p, 1.004 + 0.004 * kk, 0.0), 0.56);

    vec3 ro;
    vec3 rd;
    td_camera(uv_p, 0.18 * sin(u_time * 0.25), 0.20, 1.48 - 0.12 * u_travel_speed, 1.72, ro, rd);

    vec3 eye = ro - TD_CENTER;
    float spin = t * 1.65 + bp.y * 0.65;
    vec3 o = ps_magnet_frame(eye, spin);
    vec3 d = ps_magnet_frame(rd, spin);

    float radius = 0.086 + 0.008 * kk;
    vec3 blue = vec3(0.12, 0.49, 1.00);
    vec3 mint = vec3(0.35, 0.99, 1.00);
    vec3 coral = vec3(0.98, 0.16, 0.31);
    float dist = td_ray(o, d);
    vec3 c = td_studio(rd) + blue * td_glow(dist, 0.101) * (0.11 + 0.12 * b.x);

    vec2 core = td_ball(o, d, radius);
    float end = 5.0;
    if (core.x < core.y) {
        end = core.x;
        vec3 surface = (o + d * end) / radius;
        vec2 curl = rot(surface.y * 2.65 - t * 2.5) * surface.xz;
        float gas = td_fbm3(vec3(curl * 3.8, surface.y * 9.5) + vec3(0.0, 0.0, t));
        float rim = 1.0 - clamp(-dot(surface, d), 0.0, 1.0);
        c = mix(blue * 0.34, mint * 1.6, smoothstep(0.21, 0.69, gas));
        c += vec3(0.62, 0.78, 1.00) * pow(rim, 2.4)
            + vec3(0.90) * pow(abs(surface.y), 12.0) * (0.85 + 0.55 * kk);
    }
    c += mint * td_glow(dist - radius, 0.0043) * (0.58 + 0.42 * b.z);

    vec2 field = td_ball(o, d, 0.425);
    float begin = field.x;
    float finish = min(end, field.y);
    if (begin <= finish) {
        float march_step = (finish - begin) / 104.0;
        float jet_drive = 0.72 + 0.65 * b.x + 0.42 * b.y + 0.48 * kk;
        float arc_drive = 0.75 + 0.65 * b.z + 0.45 * b.w;
        vec3 flux = vec3(0.0);
        for (int j = 0; j < 104; j++) {
            vec3 p = o + d * (begin + march_step * (float(j) + 0.47));
            float h = abs(p.y);
            float r = length(p.xz);
            float jet = (0.011 + 0.032 * h + 0.035 * exp(-24.0 * abs(h - radius)))
                * (1.0 + 0.18 * b.x);
            if (r < jet * 5.8 && h < 0.413) {
                vec2 twist = rot(37.0 * p.y + t * 5.0) * p.xz;
                float wave = sin(103.0 * h - t * 17.0);
                float eddy = td_noise3(vec3(84.0 * twist, (h - t * 0.43) * 18.0));
                float f = r / jet;
                float brightness = (1.0 - smoothstep(0.22, 0.405, h)) * (0.28 + 1.54 * eddy);
                flux += (mint * exp(-4.8 * f * f) * 2.5 + blue * exp(-f * f * 0.37) * 0.45)
                    * brightness * jet_drive;
                flux += blue * 0.53 * exp(-12.0 * abs(f - 1.25 - 0.28 * wave))
                    * brightness * jet_drive;
            }
            if (r > 0.029 && r < 0.35 && h < 0.16) {
                float rho = length(p);
                float shell_l = rho * rho * rho / (r * r);
                vec3 sector = td_fold(p.xz, 9.0);
                float jitter = 0.014 * sin(1.71 * sector.z + 2.3 * t);
                float track = abs(shell_l - 0.257 - 0.061 * sin(2.8 * sector.z) - jitter) * r / rho;
                float wire = length(vec2(track, sector.y));
                float along = 0.38 + 0.62 * pow(
                    0.5 + 0.5 * sin(14.0 * polar_angle(vec2(r, p.y)) - 5.4 * t + sector.z),
                    4.0
                );
                flux += mix(coral, vec3(1.0, 0.62, 0.33), along)
                    * td_glow(wire, 0.0042) * along * 1.24 * arc_drive;
            }
        }
        c += flux * march_step * 40.0;
    }

    float star_drive = 0.65 + 0.65 * b.w + 0.35 * u_punch.w;
    for (int j = 0; j < 2; j++) {
        vec3 pole = vec3(0.0, (j == 0 ? 1.0 : -1.0) * radius, 0.0);
        if (dot(pole - o, d) < end + 0.003) {
            c += mint * td_star(pole - o, d, 0.014) * star_drive;
        }
    }
    return mix(c, max(c, trail * 0.42), keep(0.24));
}

vec3 comp() {
    return td_comp_srgb(v_uv, 0.36, 0.92 + 0.22 * energy());
}
