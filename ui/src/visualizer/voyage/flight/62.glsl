// Chronoshatter. Split the shell into independently tumbling sapphire
// triangles. The etched gold borders catch the light as each face turns.
vec3 scene() {
    vec2 p = scene_pos();
    float r = length(p);
    float a = polar_angle(p);
    float travel = u_travel * 1.42;
    vec4 phase = u_band_phase;
    vec4 b = u_band_energy;
    vec3 blue = vec3(0.055, 0.47, 1.0);
    vec3 gold = vec3(1.0, 0.53, 0.097);
    vec3 c = vec3(0.006, 0.016, 0.042);
    for (int i = 8; i >= 0; --i) {
        float z = float(i + 1) - fract(travel);
        float index = floor(travel) + float(i);
        // Nine fragments per plane. Only the nearest sector can hit the ray.
        float sector = (a - 0.18 * phase.y - index * 1.079) * 9.0 / TAU + 0.5;
        float theta = (fract(sector) - 0.5) * TAU / 9.0;
        vec2 seed = hash22(vec2(mod(floor(sector), 9.0), index));
        float surge = 0.5 + 0.5 * cos(phase.x * 2.0 + z + seed.x * 3.0);
        float scale = z / 0.86;
        vec2 q = radial(theta) * r * scale;
        float size = 0.18 + 0.1 * seed.y;
        q.x -= 1.0 + seed.y * 0.28 + surge * (0.22 + 0.12 * b.x);
        q = rot(seed.y * TAU + (seed.x - 0.5) * phase.z) * q;
        float tilt = sin(phase.y * 0.83 + TAU * seed.x + index) * 1.32;
        q.x /= cos(tilt);
        float tri = max(q.x, abs(q.y) * 0.8660254 - q.x * 0.5) / size;
        float edge = tri - 0.5;
        float aa = scale / (u_resolution.y * size);
        float fade = plane_fade(z, 9.0);
        float shine = glint(sin(tilt + 0.46 * q.x + 0.64 * seed.x), 0.31);
        float fracture = turbulence(vec3(q * 15.0, seed.x * 15.0 + phase.w * 0.32));
        vec3 facet = vec3(0.036, 0.13, 0.36) * (0.46 + 1.27 * fracture);
        facet += blue * (0.53 * shine + 0.27 * glint(fracture - 0.47, 0.041));
        facet += gold * filament(edge + 0.13, 0.018, aa) * (0.78 + b.z);
        c = mix(c, facet, fade * fade_out(-aa, aa, edge));
        c += blue * fade * (filament(edge, 0.032, aa) + glint(edge, 0.18) * 0.12);
        c += vec3(0.86, 0.94, 1.0) * fade * glint(length(q / size), 0.076) * (0.87 + b.w);
    }
    float sparks = gate_star_streaks(p, -travel, 0.48, b.w, 0.84);
    c += gold * sparks * (0.27 + 0.42 * b.w);
    return mix(c, prev_at(gate_warp_pos(p, 0.002, 0.017, 0.005, 0.0), 1.0), keep(0.38));
}

vec3 comp() {
    return gate_radial_comp(v_uv, gate_comp_drive(), 0.003, 0.61);
}
