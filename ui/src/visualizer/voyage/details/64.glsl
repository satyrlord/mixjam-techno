// A suspended mobile behind the crest of the atrium roof.
vec2 knot_pos(vec2 buv) {
    vec2 p = offset_from(buv, vec2(0.515, 0.678)) + 0.72 * u_parallax.xy;
    p.y += 0.013 * cos(0.7 * u_time);
    return p;
}

vec4 detail(vec2 buv) {
    vec2 p = knot_pos(buv);
    if (length(p) > 0.235) return vec4(0.0);
    vec3 c = trefoil(p / 0.344);
    float mask = smoothstep(0.08, 0.41, max(c.r, max(c.g,c.b))) * fade_out(0.16, 0.21, length(p));
    vec3 chrome = pow(tonemap(c), vec3(0.48));
    chrome = mix(chrome, vec3(0.78, 0.88, 1.0) * luma(chrome), 0.42);
    return vec4(chrome, 1.0) * mask;
}

vec3 inhabit(vec2 uv, vec2 buv, vec3 base) {
    vec2 p = knot_pos(buv);
    vec3 tint = mix(vec3(0.22,0.73,1.0), vec3(1.0,0.62,0.39), 0.5 + 0.5 * sin(u_band_phase.y + p.x * 9.0));
    float shadow = length((p + vec2(-0.01, 0.18)) * vec2(1.0, 2.5));
    float sky = u_has_depth > 0.5 ? fade_out(0.05, 0.23, scene_depth(buv))
        : smoothstep(0.10, 0.40, textureLod(u_scene_mask, buv, 0.0).r);
    base *= vec3(0.75, 0.84, 0.94) * (1.0 - 0.21 * profile(shadow, 0.18) * (1.0 - sky));
    base = illuminate(base, tint * (0.11 + u_slow.z * 0.17) * profile(shadow, 0.24));
    vec4 knot = soft_detail(1.25) * (0.68 * sky);
    return base * (1.0 - knot.a) + knot.rgb;
}
