// Countercurrent. Adapted from gokayfem/glsl-studies (MIT).
// Place the merging vortices on opposite walls of the same travel channel.
vec2 eddy(vec2 eye, float twist) {
    return rot(-twist / (1.0 + 8.0 * dot(eye, eye))) * eye;
}

vec3 scene() {
    vec2 p = scene_pos();
    vec4 b = u_band_energy;
    vec4 phase = u_band_phase;
    float travel = u_travel * 1.05;
    vec3 c = vec3(0.008, 0.017, 0.024);
    for (int i = 4; i >= 0; --i) {
        float z = float(i + 1) - fract(travel);
        float index = floor(travel) + float(i);
        vec2 q = rot(0.38 * sin(index * 2.13 + phase.y * 0.47)) * p * z / 0.74;
        if (length(q) > 1.76 || length(q) < 0.45) {
            continue;
        }
        float merge = 0.5 + 0.5 * cos(phase.x * 0.8 - index);
        vec3 drift = vec3(q * 3.1, 0.12 * phase.y + index);
        q += 0.14 * (vec2(turbulence(drift), turbulence(drift + 13.0)) - 0.5);
        float wall = length(q);
        vec2 core = vec2(1.13 - 0.25 * merge, 0.18 * sin(index - phase.z * 0.41));
        float twist = 14.0 + 1.6 * merge + 0.36 * b.x;
        float r = min(length(q - core), length(q + core));
        float transfer = smoothstep(-0.52, 0.52, q.x);
        vec2 flow = mix(eddy(q + core, twist), eddy(q - core, twist), transfer);
        vec3 noise_coord = vec3(flow * 3.6, index + phase.z * 0.18);
        float n = turbulence(noise_coord);
        float mica = turbulence(noise_coord * 4.23 + 1.26 * n);
        float pigment = (n - 0.5) + 0.42 * (mica - 0.5) + 0.13 * flow.y;
        float vein = glint(pigment - 0.054, 0.031);
        vec3 dye = mix(vec3(0.97, 0.39, 0.066), vec3(0.025, 0.43, 0.62), transfer);
        dye = mix(dye, vec3(0.94, 0.88, 0.7), smoothstep(0.06, 0.31, pigment));
        float shadow = smoothstep(0.02, 0.22, r);
        vec3 ink = dye * (0.16 + 0.35 * vein + 0.32 * mica) * exp2(5.1 * pigment);
        ink += vec3(0.95, 0.9, 0.78) * glint(r - 0.16, 0.026) * (0.11 + 0.15 * b.w);
        float alpha = smoothstep(0.56, 0.85, wall) * fade_out(1.25, 1.65, wall);
        c = mix(c, ink * shadow, alpha * plane_fade(z, 5.0));
    }
    vec2 outflow = gate_warp_pos(p, 0.001, 0.012, 0.003, 0.0);
    return mix(c, prev_at(outflow, 1.0), keep(0.49));
}

vec3 comp() {
    return gate_radial_comp(v_uv, gate_comp_drive(), 0.001, 0.25);
}
