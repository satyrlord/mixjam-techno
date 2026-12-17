// Vital Helix. Follow the axis of the molecule. The crossbars retract as
// they approach, leaving the two strands and their glowing nucleotides.
vec3 scene() {
    vec2 p = scene_pos();
    float r = length(p);
    float travel = u_travel * 2.7;
    vec4 phase = u_band_phase;
    vec4 b = u_band_energy;
    vec3 c = vec3(0.005, 0.012, 0.025);
    vec3 mint = vec3(0.038, 0.93, 0.69);
    vec3 coral = vec3(1.0, 0.17, 0.23);
    float pitch = 0.414;
    float turn = phase.y * 0.36;
    float extent = 1.64 + 0.05 * b.x;
    float depth = extent / max(r, 0.055);
    float world = depth + travel;
    float wave = glint(sin(world * 0.28 + phase.z), 0.32);
    float a = polar_angle(p) - pitch * world - turn;
    float across = sin(a);
    float aa = fwidth(across);
    float core = filament(across, 0.035, aa);
    vec3 strand = mix(mint, coral, smoothstep(-0.2, 0.2, cos(a)));
    c += fade_out(12.0, 20.0, depth) * (
        strand * (0.25 * glint(across, 0.24) + filament(across, 0.084, aa))
        + vec3(0.86, 0.95, 1.0) * core * (0.43 + wave));
    for (int i = 19; i >= 0; --i) {
        float z = float(i + 1) - fract(travel);
        float index = floor(travel) + float(i + 1);
        float pulse = glint(sin(index * 0.28 + phase.z), 0.32);
        float scale = z / extent;
        vec2 q = rot(-pitch * index - turn) * p * scale;
        float px = scale / u_resolution.y;
        float opening = 0.69 - 0.34 * smoothstep(3.0, 15.0, z);
        vec2 local = vec2(abs(q.x), q.y);
        float gap = max(max(opening - local.x, local.x - 1.0), 0.0);
        float dist = length(vec2(gap, q.y));
        vec3 hue = (q.x > 0.0) ? mix(mint, vec3(0.035, 0.29, 1.0), pulse)
            : mix(coral, vec3(1.0, 0.76, 0.14), pulse);
        float rung = filament(dist, 0.017, px) + 0.12 * glint(dist, 0.067);
        float fade = plane_fade(z, 20.0);
        c += hue * rung * fade * (0.66 + b.y + pulse);
        float bead = 0.074 + 0.034 * pulse + 0.012 * b.x;
        vec2 center = (local - vec2(1.0, 0.0)) / bead;
        float d = length(center);
        float edge = smoothstep(0.7, 1.0, d);
        float gleam = glint(length(center - vec2(-0.36, 0.36)), 0.23);
        vec3 pearl = hue * (0.36 + 0.36 * (center.y + 0.5) + 0.45 * pulse);
        pearl += 0.36 * edge + gleam * (1.0 + b.w);
        c = mix(c, pearl, fade * fade_out(0.89, 1.10, d));
        c += hue * glint(d, 1.9) * (0.16 + 0.22 * pulse) * fade;
    }
    c += vec3(0.48, 0.81, 0.84) * gate_star_streaks(p, -travel, 0.21, b.w, 0.81) * 0.32;
    return mix(c, prev_at(gate_warp_pos(p, 0.001, 0.013, 0.003, 0.0), 1.0), keep(0.32));
}

vec3 comp() {
    return gate_radial_comp(v_uv, gate_comp_drive(), 0.002, 0.52);
}
