// The spire's ring feeds the fountain. Reflected plasma breaks up in the
// existing water mask, with a vertical stream between orb and platform.
vec4 detail(vec2 buv) {
    vec2 p = offset_from(buv, u_cam_gate);
    vec2 q = p - vec2(0.0, 0.206);
    if (length(q) > 0.224) return vec4(0.0);
    vec3 metal = max(mercury(q / 0.38) - 0.013, vec3(0.0));
    vec3 reflection = 1.0 - exp(-1.98 * metal - 0.24 * sqrt(metal));
    return vec4(reflection, 1.0) * fade_out(0.15, 0.222, length(q));
}

vec3 inhabit(vec2 uv, vec2 buv, vec3 base) {
    vec2 p = offset_from(buv, u_cam_gate);
    float water = textureLod(u_scene_mask, buv, 0.0).g;
    float ripple = vnoise(buv * vec2(51.0, 316.0) + vec2(0.0, u_time));
    float flow = 0.5 + 0.5 * cos(137.0 * p.y - u_time * 5.0 + 14.0 * ripple);
    vec3 plasma = mix(vec3(0.06, 0.77, 1.0), vec3(0.71, 0.26, 0.99), smoothstep(-0.12, 0.12, p.x));
    float shaft = profile(p.x, 0.005 + 0.006 * flow) * smoothstep(0.037, 0.06, p.y) * fade_out(0.13, 0.21, p.y);
    float gleam = water * profile(p.x + 0.046 * (ripple - 0.5), 0.079) * (0.22 + 0.47 * flow);
    vec3 fountain = plasma * (shaft + gleam) * (0.34 + 0.53 * u_slow.x);
    vec3 metal = soft_detail(1.36).rgb;
    return illuminate(base, fountain + metal * vec3(0.96, 1.09, 1.19));
}
