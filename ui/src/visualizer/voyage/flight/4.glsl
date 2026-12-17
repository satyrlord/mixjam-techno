// Harmonograph. Wrap the 3:4 harmonics around a central void. The secondary
// oscillation makes each ribbon weave over and under its neighboring arc.
vec3 scene() {
    vec2 p = scene_pos();
    float a = polar_angle(p);
    float r = length(p);
    vec4 phase = u_band_phase;
    vec4 b = u_band_energy;
    float travel = u_travel * 0.97;
    vec3 c = vec3(0.003, 0.002, 0.009);
    for (int i = 0; i < 6; ++i) {
        float z = float(i + 1) - fract(travel);
        float index = floor(travel) + float(i);
        float q = a + index * 0.63 - 0.31 * phase.y;
        float u = sin(3.0 * q + 0.67 * phase.z);
        float v = cos(4.0 * q - phase.x);
        float h = sin(5.0 * q + phase.w * 0.53);
        float amplitude = 0.26 + 0.055 * b.x;
        vec2 radius = 1.0 + amplitude * vec2(u, v) + vec2(0.13 * v, -0.13 * u) + 0.09 * h;
        vec2 d = r * z / 0.72 - radius;
        vec2 aa = fwidth(d);
        vec3 color = 0.52 + 0.48 * cos(q + 0.67 * index + phase.z + vec3(0.0, 2.1, 4.2));
        vec2 line = vec2(filament(d.x, 0.011, aa.x), filament(d.y, 0.011, aa.y));
        vec2 echo = vec2(glint(d.x, 0.05), glint(d.y, 0.05));
        vec2 spark = line * (1.02 + 0.69 * b.y) + 0.27 * echo;
        float intersection = echo.x * echo.y;
        c += plane_fade(z, 6.0) * (color * spark.x + color.brg * spark.y
            + (0.8 + b.w) * intersection);
    }
    vec2 outflow = gate_warp_pos(p, 0.002, 0.017, 0.003, 0.006);
    return max(c, hue_rotate(prev_at(outflow, 0.89), 0.026 * u_frame_scale));
}

vec3 comp() {
    return gate_radial_comp(v_uv, gate_comp_drive(), 0.003, 0.67);
}
