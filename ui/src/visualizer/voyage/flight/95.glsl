// Violet Smoke. Successive translucent plumes billow into the channel.
// Violet and blue mark the shadows. Amber traces the curl at the lit edge.
vec3 scene() {
    vec2 p = scene_pos();
    float r = length(p);
    vec4 b = u_band_energy;
    vec4 phase = u_band_phase;
    float travel = 0.82 * u_travel;
    vec3 c = vec3(0.007, 0.002, 0.016);
    for (int i = 5; i >= 0; --i) {
        float z = float(i + 1) - fract(travel);
        float index = floor(travel) + float(i);
        float scale = z / 0.86;
        float radius = scale * r;
        if (radius > 2.25 || radius < 0.18) {
            continue;
        }
        vec2 q = rot(0.29 * sin(index + phase.y * 0.64)) * p * scale;
        vec3 base = vec3(q * 1.54 - vec2(0.0, 0.084 * phase.x), index);
        vec2 drift = vec2(turbulence(base + phase.z * 0.08), turbulence(base - 5.79));
        vec3 curl = base + vec3(drift, 0.0) * 2.26;
        float smoke = turbulence(curl + 1.32 * turbulence(curl.yzx + 9.41));
        float distance_to_cloud = radius - 1.04 + (drift.x - 0.51) * 0.88;
        float opacity = smoothstep(-0.42, 0.16, distance_to_cloud)
            * smoothstep(0.29, 0.64, smoke) * fade_out(1.43, 2.25, radius);
        float edge = glint(smoke - 0.56, 0.046);
        vec3 hue = mix(vec3(0.32, 0.028, 0.55), vec3(0.015, 0.19, 0.74),
                       smoothstep(0.38, 0.62, drift.y));
        vec3 cloud = hue * (0.26 + 0.74 * edge + 0.38 * b.y);
        cloud += vec3(1.1, 0.24, 0.11) * edge * smoothstep(0.41, 0.61, drift.x) * (0.79 + b.w);
        cloud += vec3(0.84, 0.46, 0.25) * glint(distance_to_cloud, 0.094) * (0.29 + b.x);
        c = mix(c, cloud, opacity * plane_fade(z, 6.0));
    }
    vec2 outflow = gate_warp_pos(p, 0.001, 0.009, 0.003, 0.0);
    return mix(c, prev_at(outflow, 1.0), keep(0.46));
}

vec3 comp() {
    return gate_radial_comp(v_uv, gate_comp_drive(), 0.001, 0.31);
}
