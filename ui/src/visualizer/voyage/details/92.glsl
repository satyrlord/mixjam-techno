// Stretch the shear layer over water. Keep the stones, sky and gate dry.
vec4 detail(vec2 buv) {
    vec2 p = offset_from(buv, vec2(0.51, 0.155));
    p.x *= 0.83 / max(0.64, 1.0 - p.y * 1.64);
    p.y *= 1.34;
    p.y += 0.006 * sin(p.y * 190.0 + p.x * 11.0 + u_time * 1.9);
    return vec4(tidal_silk(p), 1.0);
}

vec3 inhabit(vec2 uv, vec2 buv, vec3 base) {
    float water = textureLod(u_scene_mask, buv, 0.0).g * fade_out(0.24, 0.36, buv.y);
    vec3 silk = soft_detail(1.64).rgb;
    // The dusk sky colors the current. Retain the host's ripples and foam.
    vec3 tint = mix(silk, vec3(1.0, 0.65, 0.92) * luma(silk), 0.31);
    float weight = smoothstep(0.05, 0.84, water) * (0.28 + 0.125 * u_slow.z);
    return mix(base, base * (0.54 + 0.30 * tint) + 0.72 * tint, weight);
}
