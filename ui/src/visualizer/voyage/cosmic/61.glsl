// Pulsar flyby. Dipole field and polar jets adapted from octopus7/rustlab
// (sfxlab/effects/pulsar, MIT License, Copyright (c) 2026 octopus7).
// Invert the projection of each rotating meridian, then trace its dipole
// line r = L sin^2(theta). A meridian fades when viewed edge-on.
vec3 magnetic_loops(vec2 p, float spin, float tilt, float surface) {
    vec3 light = vec3(0);
    float incline = sqrt(1.0 - tilt * tilt);
    for (int i = 0; i < 12; ++i) {
        float a = float(i) * TAU / 12.0 + spin;
        float c = cos(a);
        if (abs(c) < 0.08 || c * p.x <= 0.0) {
            continue;
        }
        float x = p.x / c;
        float z = sin(a) * x;
        float y = (p.y - tilt * z) / incline;
        float r = length(vec2(x, y));
        float shell = 0.23 + 0.041 * sin(5.0 * a - spin * 4.0);
        float dist = r - shell * square(x) / max(square(r), 1e-8);
        float path = polar_angle(vec2(x, y));
        float flow = 0.55 + 0.45 * cos(13.0 * path - u_band_phase.z * 4.8 + a);
        float fade = smoothstep(0.08, 0.40, abs(c)) * step(surface, incline * z - tilt * y);
        float wire = exp2(-square(dist * 270.0)) + 0.18 * exp2(-square(dist * 67.0));
        light += mix(vec3(0.94, 0.06, 0.19), vec3(1.0, 0.57, 0.13), flow)
            * wire * (0.32 + flow) * fade;
    }
    return light * (0.66 + 0.54 * u_band_energy.z);
}

vec3 scene() {
    vec2 p = scene_pos();
    vec3 ice = vec3(0.16, 0.92, 1.0);
    vec3 blue = vec3(0.042, 0.28, 1.0);
    vec3 sky = deep_space(p, blue, vec3(0.74, 0.12, 0.59));
    float orbit = u_travel * 0.21;
    float spin = u_time * 0.58 + u_band_phase.y * 0.54;
    float tilt = 0.44 * sin(spin);
    vec2 star = vec2(-0.355 - 0.042 * sin(orbit), 0.075 + 0.035 * cos(orbit));
    float scale = clamp(aspect() * 0.77, 0.51, 1.0);
    vec2 q = rot(0.26 + 0.52 * cos(spin)) * (p / scale - star);
    float radius = 0.069 + 0.005 * kick();
    float r = length(q);
    float surface = -1.0;
    vec3 color = sky + blue * 0.22 * exp2(-r * 11.0);

    if (r < radius) {
        surface = sqrt(max(0.0, square(radius) - square(r)));
        vec3 n = vec3(q, surface) / radius;
        n.yz = rot(asin(tilt)) * n.yz;
        n.xz = rot(spin * 2.0 + 1.7 * n.y) * n.xz;
        float gas = cloud(n * vec3(3.2, 8.0, 3.2) + vec3(0, spin, 0));
        color = mix(blue * 0.45, ice * 2.1, smoothstep(0.30, 0.69, gas));
    }
    color += ice * exp2(-square((r - radius) * 182.0));
    if (r < 0.31) {
        color += magnetic_loops(q, spin * 0.61, tilt, surface);
    }

    float height = abs(q.y) / sqrt(1.0 - tilt * tilt);
    float nozzle = exp2(-square((height - radius) * 49.0));
    float width = 0.008 + 0.068 * height + 0.016 * nozzle;
    float x = q.x / width;
    float life = smoothstep(0.040, radius, height) * fade_out(0.28, 0.72, height);
    if (life > 0.0 && abs(x) < 6.0 && -tilt * q.y > surface) {
        float phase = height * 31.0 - u_band_phase.x * 5.2 - u_time * 2.8;
        float gas = cloud(vec3(x * 1.7, phase, spin));
        float wave = x + sin(phase * 2.0) * 0.13 + (gas - 0.5) * 0.62;
        vec3 jet = ice * (1.35 + nozzle) * exp2(-square(wave * 2.7))
            + blue * (0.64 * exp2(-square(x * 0.45)) + 0.45 * exp2(-square((abs(wave) - 0.83) * 7.0)));
        color += jet * life * (0.42 + 2.1 * gas * gas) * (0.75 + 0.51 * u_band_energy.x);
    }
    color += drift_stars(p, ice);
    return mix(color, prev_at(p, 1.0), keep(0.47));
}

vec3 comp() {
    return starlight(0.88);
}
