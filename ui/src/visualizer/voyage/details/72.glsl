// Project the standing waves onto the receding metal walkway. Grains
// collect along the zeros of the plate's instantaneous vibration mode.
vec4 detail(vec2 buv) {
    vec2 d = offset_from(buv, u_cam_gate);
    float depth = max(-d.y, 0.08);
    vec2 floor_pos = vec2(d.x, 0.74 * (depth - 0.34)) / depth;
    float r = max(0.001, length(floor_pos));
    vec2 unit = floor_pos / r;
    float mode = clamp(0.23 + u_slow.x * 0.54 + 0.15 * sin(u_band_phase.z), 0.0, 1.0);
    vec3 wave = cp_mode(unit, r, mode);
    float grains = cp_noise(floor_pos * 196.0 + 1.8 * wave.x * sin(3.0 * u_time));
    float ridges = cp_bell(6.7 * wave.x) * (0.27 + 1.24 * grains);
    float floor_mask = smoothstep(0.13, 0.29, depth) * fade_out(0.66, 1.69, abs(floor_pos.x));
    vec3 glow = mix(vec3(0.37,0.72,1.0), vec3(0.99,0.85,0.66), 0.5 + 0.5 * sin(8.0 * r - u_band_phase.y));
    vec3 light = glow * ridges * (0.61 + 0.40 * u_slow.w);
    light += vec3(0.09, 0.24, 0.41) * profile(wave.x, 0.36);
    return vec4(light, 1.0) * floor_mask;
}

vec3 inhabit(vec2 uv, vec2 buv, vec3 base) {
    vec4 dust = soft_detail(1.32);
    // Reflections collect in the darker grooves between the metal ridges.
    vec3 plate = base * (1.0 - vec3(0.28, 0.20, 0.14) * dust.a);
    return illuminate(plate, dust.rgb * (1.42 - 0.74 * luma(base)));
}
