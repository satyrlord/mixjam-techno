// Orbital Dial. The eight counter-rotating scales of the astrolabe line the route.
vec3 scene() {
    vec2 p = scene_pos();
    float r = length(p);
    float a = polar_angle(p);
    float travel = u_travel * 1.65;
    vec4 b = u_band_energy;
    vec4 phase = u_band_phase;
    vec3 ice = vec3(0.075, 0.63, 1.0);
    vec3 sun = vec3(1.0, 0.29, 0.045);
    vec3 c = vec3(0.003, 0.008, 0.02);
    for (int i = 0; i < 8; ++i) {
        float z = float(i + 1) - fract(travel);
        float index = mod(floor(travel) + float(i), 8.0);
        float scale = z / (0.85 + 0.035 * b.x);
        float px = scale / u_resolution.y;
        float d = r * scale - 1.0;
        float spin = mod(index, 2.0) < 1.0 ? phase.y : -phase.z;
        float q = a + index * 4.3 + spin * (0.14 + 0.018 * index);
        float teeth = 24.0 + index * 12.0;
        float tick = abs(fract(q * teeth / TAU + 0.5) - 0.5) * TAU / teeth;
        float major = abs(fract(q * teeth / (6.0 * TAU) + 0.5) - 0.5);
        float mask = smoothstep(-0.65, 0.6, cos(q * (2.0 + mod(index, 4.0))));
        vec3 hue = mod(index, 3.0) == 1.0 ? sun : ice;
        float marks = filament(tick, 0.007, px) * glint(d, 0.06 + 0.085 * glint(major, 0.08));
        float bezel = filament(d + 0.06, 0.004, px) + filament(d, 0.008, px);
        float arc = filament(d - 0.082, 0.015, px) * smoothstep(0.66, 0.74, mask);
        float pin = glint(major, 0.06) * filament(d + 0.115, 0.022, px);
        vec3 dial = hue * ((0.32 + mask) * (0.48 * bezel + arc + marks) + 0.055 * glint(d, 0.11));
        dial += (hue + 0.38) * pin * (1.2 + b.w);
        c += dial * plane_fade(z, 8.0);
    }
    // A rotating sweep grazes the teeth without crossing the opening.
    float ray = abs(sin(a - phase.w * 0.68)) * r;
    c += sun * (filament(ray, 0.0015, 1.0 / u_resolution.y) + 0.15 * glint(ray, 0.024))
        * smoothstep(0.14, 0.23, r) * fade_out(0.43, 0.7, r);
    return mix(c, prev_at(gate_warp_pos(p, 0.001, 0.012, 0.003, 0.0), 1.0), keep(0.33));
}

vec3 comp() {
    return gate_radial_comp(v_uv, gate_comp_drive(), 0.002, 0.57);
}
