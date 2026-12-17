// Four rotating panes seen through the haze above the abbey door.
// Let the hillside show through the glass and the spaces between the ribs.
vec4 detail(vec2 buv) {
    vec2 p = offset_from(buv, u_cam_gate) - vec2(0.0, 0.229);
    float r = length(p);
    if (r > 0.156) return vec4(0.0);
    float a = polar_angle(p);
    float rim = profile(r - 0.141, 0.0032) + 0.49 * profile(r - 0.133, 0.002);
    float ribs = profile(sin(8.0 * a), 0.078) * smoothstep(0.066, 0.12, r);
    vec3 frame = vec3(0.81, 0.58, 0.34) * (rim * 0.58 + ribs * 0.28);
    vec3 light = rose(p / 0.285);
    float glass = fade_out(0.131, 0.151, r);
    return vec4((frame + light) * glass, 0.54 * glass);
}

vec3 inhabit(vec2 uv, vec2 buv, vec3 base) {
    vec2 p = offset_from(buv, u_cam_gate) - vec2(0.0, 0.229);
    float a = polar_angle(p);
    float ray = 0.5 + 0.5 * cos(12.0 * a + u_band_phase.y + 0.6 * sin(6.0 * a));
    vec3 tint = mix(vec3(0.23, 0.54, 0.86), vec3(1.0, 0.56, 0.21), ray);
    float haze = profile(length(p), 0.226) * (0.10 + 0.14 * u_slow.z);
    vec4 glass = soft_detail(1.05);
    vec3 stone = base * vec3(0.84, 0.86, 0.95) * (1.0 - glass.a * 0.68);
    return illuminate(stone, tint * haze + 1.18 * glass.rgb);
}
