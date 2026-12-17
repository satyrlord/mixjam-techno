// Afterglow. Six colored comets repeat down a single twisting channel.
vec3 scene() {
    vec2 p = scene_pos();
    float r = length(p);
    float a = polar_angle(p);
    vec4 phase = u_band_phase;
    vec4 b = u_band_energy;
    float wall = 1.0 + 0.22 * cos(3.0 * a + phase.y) + 0.086 * sin(7.0 * a + phase.z);
    float z = (0.62 + 0.04 * b.x) * wall / max(r, 0.04);
    float travel = u_travel * 1.26;
    float world = z + travel;
    float envelope = fade_out(3.4, 7.3, z) * smoothstep(0.14, 0.61, z);
    vec3 c = vec3(0.003, 0.005, 0.012);
    for (int i = 0; i < 6; ++i) {
        float j = float(i);
        float angle = a - j * (TAU / 6.0) - 0.58 * phase.y - world * 0.94;
        float trail = abs(sin(angle * 0.5)) * 2.0;
        float dist = length(vec2(trail, 0.55 * sin(PI * (world + j / 3.0))));
        float pulse = 0.52 + 0.48 * cos((world + j / 3.0) * TAU);
        vec3 col = 0.52 + 0.48 * cos(vec3(0.25, 2.1, 4.3) + j * 0.66 + phase.w * 0.52);
        float aa = min(length(fwidth(vec2(sin(angle), cos(angle)))), 0.42);
        float rail = filament(trail, 0.018, aa) + 0.24 * glint(trail, 0.10)
            + 0.075 * glint(trail, 0.22);
        float head = 4.0 * filament(dist, 0.052, aa) + 0.47 * glint(dist, 0.20);
        c += envelope * (col * rail * (0.32 + pulse) + (col + 0.32) * head * (0.9 + b.w));
    }
    return max(c, prev_at(gate_warp_pos(p, 0.002, 0.018, 0.005, 0.004), 0.86));
}

vec3 comp() {
    return gate_radial_comp(v_uv, gate_comp_drive(), 0.002, 0.65);
}
