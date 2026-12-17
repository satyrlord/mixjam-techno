// Kilonova flyby. Coalescing binary and ejecta adapted from octopus7/rustlab
// (sfxlab/effects/kilonova, MIT License, Copyright (c) 2026 octopus7).
vec2 orbit_at(float age) {
    float collapse = max(0.0, 1.0 - age * age * age);
    float phi = 3.2 * age + 8.7 * (1.0 - sqrt(collapse));
    return vec2(cos(phi), 0.63 * sin(phi)) * 0.229 * pow(collapse, 0.61);
}

vec3 binary(vec2 q, float age, vec3 tint) {
    vec2 head = orbit_at(age);
    float d = length(q - head);
    float star = exp2(-square(d * 15.0)) + 2.7 * exp2(-square(d * 34.0));
    float tail = 0.0;
    for (int j = 1; j <= 18; ++j) {
        float t = float(j) / 18.0;
        vec2 past = orbit_at(max(0.0, age - t * 0.32));
        float w = mix(0.019, 0.003, t);
        float glow = exp2(-square(sd_segment(q, past, head) / w));
        tail = max(tail, glow * (1.0 - t) * smoothstep(0.0, 0.11, age - t * 0.32));
        head = past;
    }
    return tint * (star + tail * (0.75 + 0.63 * u_band_energy.y))
        + vec3(1.0) * exp2(-square(d * 53.0)) * (2.1 + u_band_energy.z);
}

// A thin expanding shell above the denser, slower equatorial shock.
// Sample ejecta along the unit direction to keep both sides of the sky joined.
vec3 ejecta(vec2 q, float impact, vec3 amber, vec3 rose) {
    float r = length(q);
    float blast = 1.0 - exp(-1.85 * impact);
    vec2 dir = q / max(r, 1e-5);
    float seed = gas_noise(vec3(dir * 127.0, 0.0));
    float spread = blast * (0.36 + 0.18 * seed);
    float streak = exp2(-square((r - spread) / (0.085 - 0.063 * blast)));
    float shell = exp2(-square((r - blast * 0.45) * 112.0));
    float disk = length(q * vec2(1.0, 2.1));
    float wave = exp2(-square((disk - blast * 0.58) * 75.0));
    float fade = smoothstep(0.0, 0.08, impact) * fade_out(0.44, 1.66, impact);
    vec3 dust = mix(rose, amber, seed) * (1.6 * streak * pow(seed, 4.0) + 0.16 * shell);
    return fade * (dust + mix(amber, rose, blast) * wave) * (0.78 + 0.44 * u_band_energy.w);
}

vec3 scene() {
    vec2 p = scene_pos();
    vec3 amber = vec3(1.0, 0.318, 0.046);
    vec3 blue = vec3(0.09, 0.35, 1.0);
    vec3 rose = vec3(1.0, 0.046, 0.35);
    vec3 color = deep_space(p, vec3(0.24, 0.08, 0.94), amber);
    float travel = u_travel * 0.29;
    vec2 offset = vec2(0.47 + 0.038 * sin(travel), 0.117 - 0.038 * cos(travel));
    vec2 q = rot(-0.41 + 0.14 * sin(travel)) * (p / clamp(aspect() * 0.54, 0.47, 0.94) - offset);
    float t = u_time * 0.72 + u_band_phase.y * 0.34;
    float phase = mod(t + 0.93, 5.36);
    float impact = phase - 3.68;
    float r = length(q);

    vec2 disk = q * vec2(1.0, 2.1);
    float radius = length(disk);
    if (radius < 0.67) {
        vec2 spiral = rot(radius * 10.0 - t * 0.77) * disk;
        float gas = cloud(vec3(spiral * 14.0, u_band_phase.z * 0.29));
        float waves = 0.7 + 0.3 * sin(radius * 94.0 + gas * 6.0 - t * 3.7);
        float density = 0.038 + 1.95 * pow(gas, 4.0);
        color += mix(blue, rose, smoothstep(-0.23, 0.23, spiral.x)) * waves
            * density * fade_out(0.19, 0.67, radius) * (0.68 + 0.59 * u_band_energy.y);
    }

    if (impact < 0.28 && r < 0.47) {
        float age = min(phase / 3.68, 1.0);
        float light = smoothstep(0.0, 0.62, phase) * fade_out(0.0, 0.28, impact);
        color += (binary(q, age, blue) + binary(-q, age, amber)) * light;
    }
    if (impact > 0.0) {
        color += ejecta(q, impact, amber, rose);
    }
    float impact_glow = exp2(-square(impact * 3.1));
    float afterglow = smoothstep(-0.19, 0.0, impact) * fade_out(0.41, 1.65, impact);
    color += mix(rose, amber, afterglow) * (0.14 + afterglow * 0.91 + 1.23 * impact_glow)
        * exp2(-square(r * 9.0)) * (0.81 + 0.55 * u_band_energy.x);
    color += vec3(1.0, 0.86, 0.64) * (impact_glow + afterglow)
        * (exp2(-square(r * 28.0)) + 0.66 * exp2(-square(q.y * 153.0) - square(q.x * 5.2)));
    color += drift_stars(p, vec3(0.97, 0.55, 0.29));
    return mix(color, prev_at(p, 1.0), keep(0.51));
}

vec3 comp() {
    return starlight(0.94);
}
