// An aperture made of overlapping bronze blades. Each blade uncovers
// etched teal fibres as the gate draws power. Leave the throat black.
vec4 detail(vec2 buv) {
    vec2 p = offset_from(buv, u_cam_gate) * 1.17;
    float r = length(p);
    if (r > 0.213) return vec4(0.0);
    float a = polar_angle(p);
    float open = min(1.0, 0.21 + u_slow.x * 0.35 + 0.16 * sin(u_band_phase.y) + smoothstep(1.0, 2.2, u_cam.z));
    float throat = 0.066 + open * 0.069;
    float blade = fract((a + r * 4.1 + open * 0.46) * 16.0 / TAU);
    float fibre = pow(abs(cos(a * 103.0 + sin(17.0 * a + r * 63.0) * 1.7)), 6.0);
    float bevel = profile(blade - 0.06, 0.039);
    float rim = profile(r - 0.193, 0.005) + profile(r - throat, 0.003);
    float edge = smoothstep(throat - 0.002, throat + 0.004, r);
    vec3 brass = vec3(0.95, 0.61, 0.31) * (0.53 + 0.28 * sin(a * 2.0 + 0.8));
    vec3 blade_col = brass * (0.12 + 0.51 * blade + bevel * 0.72) * edge;
    vec3 iris = vec3(0.16, 0.63, 0.64) * fibre * edge * profile(r - throat, 0.046);
    vec3 disk = (blade_col + iris) * fade_out(0.173, 0.179, r) + brass * rim * 1.10;
    float housing = fade_out(0.196, 0.211, r);
    // Keep an opaque opening even as the blades slide over the wall.
    return vec4(disk, 1.0 - 0.10 * edge) * housing;
}

vec3 inhabit(vec2 uv, vec2 buv, vec3 base) {
    vec4 iris = soft_detail(1.14);
    vec2 p = offset_from(buv, u_cam_gate);
    float floor_mask = textureLod(u_scene_mask, buv, 0.0).g;
    float contact = profile(p.x, 0.16) * profile(p.y + 0.173, 0.027);
    float reflected = profile(p.x, 0.11) * profile(p.y + 0.205, 0.074);
    vec3 wall = base * vec3(0.58, 0.62, 0.66);
    wall *= 1.0 - 0.67 * floor_mask * contact;
    wall = illuminate(wall, vec3(0.26, 0.126, 0.046) * reflected * floor_mask);
    return wall * (1.0 - iris.a) + iris.rgb * (0.74 + 0.21 * luma(base));
}
