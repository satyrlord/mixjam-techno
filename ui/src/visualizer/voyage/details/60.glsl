// Broken traces of bronze and verdigris in the stone around the gate.
vec4 detail(vec2 buv) {
    vec2 p = offset_from(buv, u_cam_gate) * 1.08;
    float r = length(p);
    float a = polar_angle(p);
    if (r > 0.206) return vec4(0.0);
    float phase = u_band_phase.y * 0.105;
    float wave = cs_field(rot(phase) * p * 1.62, u_band_phase.y, u_time, u_slow.w);
    float dust = vnoise(p * 735.0 + vec2(0.0, u_time * 2.0));
    float nodes = profile(wave, 0.134) * (0.56 + 0.55 * dust);
    float rim = profile(r - 0.179, 0.0035) + profile(r - 0.087, 0.003);
    float runes = smoothstep(0.30, 0.85, cos(48.0 * (a + phase))) * profile(r - 0.166, 0.008);
    float wear = vnoise(p * 43.0) * 0.45 + vnoise(p * 128.0) * 0.55;
    float drum = smoothstep(0.078, 0.092, r) * fade_out(0.179, 0.193, r);
    vec3 metal = vec3(0.86, 0.67, 0.38) * (rim + 0.71 * runes) * (0.57 + 0.20 * sin(a));
    vec3 jade = vec3(0.26, 0.71, 0.61) * (0.50 + 0.47 * u_slow.x + 0.55 * u_gate_light.a);
    vec3 pattern = metal + nodes * jade * fade_out(0.144, 0.163, r);
    return vec4(pattern, 0.53) * drum * (0.32 + wear);
}

vec3 inhabit(vec2 uv, vec2 buv, vec3 base) {
    float visible = fade_out(0.59, 0.73, scene_depth(buv) * u_has_depth);
    vec4 seal = soft_detail(1.13) * visible * (1.0 - 0.5 * smoothstep(1.25, 2.8, u_cam.z));
    vec3 patina = mix(base, base * vec3(0.43, 0.57, 0.52), seal.a);
    return illuminate(patina, seal.rgb * (0.94 + 0.54 * luma(base)));
}
