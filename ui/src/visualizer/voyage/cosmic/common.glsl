// Layered dust in camera space. Each slice keeps its world seed until the
// camera overtakes it. The streak length comes from its projected velocity.
float gas_noise(vec3 p) {
    return textureLod(u_volume_noise, p / 64.0, 0.0).r;
}

float cloud(vec3 p) {
    return gas_noise(p) * 0.52 + gas_noise(p.zxy * 2.13) * 0.27
        + gas_noise(p.yzx * 4.49) * 0.14 + gas_noise(p * 9.16) * 0.07;
}

float square(float x) {
    return x * x;
}

vec3 drift_stars(vec2 p, vec3 tint) {
    float z = u_travel * 1.14;
    vec3 dust = vec3(0.0);
    for (int i = 1; i <= 7; ++i) {
        float depth = float(i) - fract(z);
        vec2 grid = p * depth * 2.9;
        vec2 key = floor(grid) + vec2(23.0, 37.0) * (float(i) + floor(z));
        vec2 d = fract(grid) - 0.17 - 0.66 * hash22(key);
        float seed = hash21(key + 357.0);
        float width = max(0.009 + 0.014 * seed, depth * 2.4 / u_resolution.y);
        float streak = sd_segment(d, vec2(0), -p * (0.023 + 0.079 * u_travel_speed));
        float light = exp2(-square(streak / width)) + 0.085 * exp2(-square(length(d) / (3.4 * width)));
        float fade = smoothstep(0.42, 1.6, depth) * fade_out(4.0, 7.0, depth);
        float sparkle = 0.84 + 0.16 * sin(23.0 * seed + u_band_phase.w * 2.0);
        dust += light * fade * sparkle * mix(tint, vec3(1), seed) * (0.11 + 0.89 * square(seed));
    }
    return dust * (0.49 + 0.31 * u_band_energy.w);
}

// Haze on the two banks of the flight path. Distant stars barely shift
// against the moving dust and the nearer filaments of ionized gas.
vec3 deep_space(vec2 p, vec3 cool, vec3 warm) {
    vec2 grid = p * 53.0 + vec2(0.18, 0.06) * sin(u_travel * 0.21);
    vec2 d = fract(grid) - 0.12 - 0.76 * hash22(floor(grid));
    float size = max(0.042, 32.0 / u_resolution.y);
    float field = exp2(-dot(d, d) / square(size)) * pow(hash21(grid + 29.0), 5.0);
    vec3 sky = vec3(0.002, 0.003, 0.008) + field * mix(cool, vec3(1), 0.6) * 0.21;
    float r = length(p);
    vec3 pos = vec3(p, 0.83) / max(r, 0.09);
    pos.z += u_travel * 0.36;
    float f = cloud(pos * 1.6);
    float g = cloud(pos * 4.6 + f * 3.3);
    float ridge = 0.12 + 1.8 * square(max(0.0, f + g - 0.76));
    float veil = exp2(-square((p.y - p.x * 0.38 + 0.28 * (f - 0.5)) * 4.5));
    return sky + mix(cool, warm, smoothstep(0.28, 0.75, g))
        * smoothstep(0.08, 0.36, r) * ridge * (0.029 + 0.19 * veil);
}

vec3 starlight(float exposure) {
    vec3 color = img(v_uv) + bloom(v_uv) * 0.33;
    return sqrt(tonemap(color * exposure)) * (0.63 + 0.37 * vignette(v_uv));
}
