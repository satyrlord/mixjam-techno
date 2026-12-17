// A molten prism hangs over the sandstone shelf. The changing light
// reveals the rock strata and the fault lines below the tetrahedron.
vec4 detail(vec2 buv) {
    vec2 p = offset_from(buv, vec2(0.64, 0.575)) + u_parallax.xy * 0.43;
    float r = length(p);
    if (r > 0.33) return vec4(0.0);
    vec3 lit = max(prism(p / 0.50) - 0.022, vec3(0.0));
    vec3 glow = (1.0 - exp(-1.55 * lit)) * vec3(1.0, 0.83, 0.63);
    return vec4(glow, 1.0) * fade_out(0.22, 0.33, r);
}

vec3 inhabit(vec2 uv, vec2 buv, vec3 base) {
    vec2 p = offset_from(buv, vec2(0.64, 0.575)) + u_parallax.xy * 0.43;
    float fault = vnoise(buv * vec2(12.0, 33.0) + vnoise(buv * 56.0));
    float hot = profile(fault - 0.46, 0.026) * smoothstep(0.24, 0.76, scene_depth(buv));
    vec3 fire = vec3(1.0, 0.23, 0.035) * (0.58 + 0.51 * u_slow.x + 0.17 * sin(u_time * 2.1));
    float r = length(p);
    base *= vec3(0.84, 0.69, 0.65);
    vec3 reflected = fire * (0.45 * profile(r, 0.27) + 0.53 * hot * profile(r, 0.49));
    vec3 light = soft_detail(1.39).rgb;
    return illuminate(base, reflected + light * 1.24);
}
