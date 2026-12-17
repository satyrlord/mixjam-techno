// Violet Smoke. Inspired by kevinraymond/fosfora (MIT).
// assets/shaders/drift.wgsl

float hash(vec2 p) {
    return fract(sin(dot(mod(p, 113.0), vec2(23.37, 67.17))) * 17654.136);
}
float noise(vec2 p) {
    vec2 a = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(a), hash(a + vec2(1, 0)), f.x),
               mix(hash(a + vec2(0, 1)), hash(a + 1.0), f.x), f.y);
}

float fb(vec2 p) {
    float s = 0.0, w = 0.52;
    for (int i = 0; i < 6; i++) {
        s += w * noise(p);
        p = rot(0.78) * p * 2.03 + 4.0;
        w *= 0.51;
    }
    return s;
}

vec3 scene() {
    vec2 p = scene_pos();
    float t = u_time, lo = u_band_energy.x, hi = u_band_energy.w;
    vec3 c = vec3(0.002, 0.003, 0.008);

    vec2 z = rot(0.27 * sin(t * 0.5236)) * p * 2.6;
    vec2 field = vec2(fb(z + vec2(0.15 * t, 0.17 * cos(t * 0.5236))), fb(z - vec2(0.05 * t, 3.8)));
    vec2 q = z + 1.45 * field + vec2(0.0, -0.12 * t);
    float cloud = fb(q + fb(q + 7.13) * 2.0 + 0.05 * lo);
    float plume = fb(z * 0.92 + cloud * 2.9 + vec2(t * 0.09, 0.0));
    float edge = light_line(cloud - 0.47, 0.071);
    c += vec3(0.26, 0.021, 0.5) * pow(plume, 3.0) * 5.2;
    c += vec3(0.024, 0.29, 0.88) * smoothstep(0.32, 0.68, cloud) * (0.36 + 2.0 * edge);
    c += vec3(1.45, 0.19, 0.076) * pow(smoothstep(0.35, 0.76, plume), 2.0) * (0.46 + hi) * edge *
         3.0;
    c += vec3(1.3, 0.77, 0.48) * light_line(plume + 0.3 * cloud - 0.85, 0.031) * (0.22 + lo * 0.43);
    c *= 0.14 + smoothstep(0.22, 0.58, plume);

    return shutter(luminous_ink(c, p), prev_at(scene_pos(), 1.0));
}

vec3 comp() {
    return img(v_uv);
}
