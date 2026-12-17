// Mandala Engine. Two mirrored polygons and a brass rim form each rosette.
vec3 scene() {
    vec2 p = scene_pos();
    float r = length(p);
    float a = polar_angle(p);
    float travel = 1.29 * u_travel;
    vec4 phase = u_band_phase;
    vec4 b = u_band_energy;
    vec3 c = vec3(0.005, 0.002, 0.013);
    for (int i = 0; i < 8; ++i) {
        float z = float(i + 1) - fract(travel);
        float index = floor(travel) + float(i);
        float sides = 4.0 + mod(index, 5.0);
        float scale = z / (0.82 + 0.026 * b.x);
        float d = r * scale;
        float px = scale / u_resolution.y;
        float turn = phase.y * 0.21 + index * 2.1;
        float q = mod(a + turn + PI / sides, TAU / sides) - PI / sides;
        float skew = 0.78 + 0.14 * sin(phase.z * 0.62 + index);
        float dist = min(abs(d * cos(abs(q) - skew) - 0.86),
                         abs(d * cos(PI / sides - abs(q)) - 0.76));
        vec3 hue = cosine_palette(index * 0.22 + phase.x * 0.06,
            vec3(0.53), vec3(0.47), vec3(1.0), vec3(0.0, 0.33, 0.67));
        vec3 brass = vec3(1.0, 0.58, 0.16);
        float petal = d - 1.03 - 0.17 * cos(q * sides * 2.0);
        float rim = filament(d - 1.1, 0.007, px) + 1.45 * filament(petal, 0.007, px);
        float spokes = filament(q, 0.009, px) * glint(d - 1.0, 0.14);
        float bead_d = length(vec2(d - 1.1, q));
        float bead = filament(bead_d, 0.025, px) + 0.22 * glint(bead_d, 0.085);
        float lace = filament(dist, 0.012, px) + 0.16 * glint(dist, 0.072);
        vec3 flower = hue * lace * (0.75 + 0.48 * b.y);
        flower += brass * (0.33 * rim + 0.58 * spokes);
        flower += vec3(1.0, 0.92, 0.72) * bead * (0.9 + b.w);
        c += flower * plane_fade(z, 8.0);
    }
    vec2 outflow = gate_warp_pos(p, 0.002, 0.016, 0.003, 0.004);
    return max(c, prev_at(outflow, 0.82));
}

vec3 comp() {
    return gate_radial_comp(v_uv, gate_comp_drive(), 0.003, 0.46);
}
