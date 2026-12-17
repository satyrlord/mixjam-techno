// Solar Arc flyby. Field coordinates adapted from gokayfem/glsl-studies
// (astronomy/lib/02_solar_prominence_at_the_limb.glsl, MIT License).
// Follow plasma up one leg and back down the other. The thin filaments
// advect faster than the surrounding hot gas.
float prominence(vec2 p, float seed, float time) {
    vec2 q = vec2(p.x - 0.22 * p.y, 0.745 * p.y);
    float r = length(q);
    if (abs(r - 0.365) > 0.29) {
        return 0.0;
    }
    float s = polar_angle(vec2(-q.x, max(0.0001, q.y + 0.018)));
    float twist = seed + sin(time * 0.38 + seed) * 0.72;
    float d = r - 0.365 - 0.057 * sin(s * 2.0 + twist) - 0.013 * sin(s * 5.0 - twist * 0.7);
    float w = 0.019 + 0.039 * sin(s) * (0.78 + 0.31 * cos(s * 3.0 + twist));
    float flow = s - time * 0.36;
    float warp = cloud(vec3(s * 6.0, d * 17.0, seed + time * 0.25));
    d += 0.052 * (warp - 0.5) + 0.008 * sin(6.0 * s + twist + time) * sin(s);
    float lane = gas_noise(vec3(s * 2.6, d * 83.0, seed));
    float fine = cloud(vec3(flow * 6.0, d * 254.0, seed + time * 0.22));
    float pulse = gas_noise(vec3(flow * 2.7, d * 28.0, seed));
    float plasma = exp2(5.5 * lane + 8.0 * fine + 5.1 * pulse - 10.1);
    float profile = square(d / w);
    return 0.17 * exp2(-0.49 * profile) + plasma * exp2(-1.72 * profile);
}

// The near hemisphere slides beneath the camera. Project onto its tangent
// plane with a finite distance to the limb, where the granules thin out.
float photosphere(vec2 p, float height, float hot) {
    float z = 1.0 / (0.15 + max(0.0, -height));
    vec3 surface = vec3(p.x * z, z + u_travel * 0.49, u_band_phase.y * 0.21);
    float convection = cloud(surface * 3.2);
    float grain = cloud(surface * 16.0 + convection * 3.1);
    float cells = gas_noise(surface * 43.0 + grain * 2.4);
    float pattern = exp2(4.0 * convection + 3.3 * grain + 1.7 * cells - 4.5);
    float density = mix(pattern, 1.0, 0.63 * smoothstep(3.9, 6.65, z));
    return (0.116 + hot * exp2(height * 14.0) * 0.71) * density;
}

vec3 scene() {
    vec2 p = scene_pos();
    vec3 gold = vec3(1.0, 0.38, 0.073);
    vec3 hot = vec3(1.0, 0.187, 0.019);
    vec3 sky = deep_space(p, vec3(0.22, 0.13, 0.49), vec3(0.93, 0.21, 0.04));
    float orbit = u_travel * 0.24;
    float time = u_time * 0.66 + u_band_phase.z * 0.45;
    float height = p.y + 0.236 + 0.18 * p.x + 0.241 * p.x * p.x + 0.012 * sin(orbit);
    float h = max(0.0, height);
    float scale = clamp(aspect() * 0.534, 0.55, 0.93);
    float x = p.x / scale + 0.478 + 0.031 * sin(orbit);
    float roots = exp2(-square((x + 0.344) * 10.0)) + 0.87 * exp2(-square((x - 0.34) * 12.0));
    vec2 arc = vec2(x, height / scale);
    float gas = 0.0;
    if (height > -0.024) {
        float mid = prominence(arc, -0.6, time);
        float front = prominence(arc * vec2(0.89, 1.15) - vec2(0.04, 0), 1.95, time);
        gas = mid * 0.41 * exp2(-front * 0.26) + front * 0.27;
        gas *= 0.82 + 0.51 * u_band_energy.x;
    }
    float warp = cloud(vec3(x * 21.0, height * 8.5, time * 0.53));
    float spicule = gas_noise(vec3(x * 246.0 + warp * 7.4, height * 34.0, time));
    float turbulence = 1.0 - 0.6 * (warp + spicule);
    float edge = smoothstep(-0.004, 0.006, height + 0.011 * turbulence);
    float jets = exp2(-h * 76.0 - turbulence * 5.1);
    vec3 color = sky + hot * (gas + (0.052 + roots * 0.41) * exp2(-h * 9.0));
    color += gold * jets * (0.87 + roots) * (0.84 + 0.35 * u_band_energy.y);
    if (edge < 1.0) {
        color = mix(hot * photosphere(p, height, roots), color, edge);
    }
    color += gold * exp2(-abs(height) * 83.0) * 0.31;
    color += drift_stars(p, gold) * edge;
    return mix(color, prev_at(p, 1.0), keep(0.48));
}

vec3 comp() {
    return starlight(0.95);
}
