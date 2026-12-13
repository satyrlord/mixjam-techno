// Metro Viaduct: pulsing elevated train trail, river reflections, and evening drizzle.

vec3 scene() {
    RealmCtx c = realm_ctx();
    float pulse = exp_flow_bands(c.b_uv, vec2(1.0, -0.18), c.m.b, 26.0, u_time * 2.2);
    float rain = exp_rain(c.p, c.d, c.t, 0.14 + 0.10 * c.e);
    vec3 fresh = vec3(0.95, 0.72, 0.34) * (pulse * 0.32 * (0.45 + 0.55 * c.e))
        + vec3(0.45, 0.82, 1.00) * (rain * 0.14);
    return realm_trail(fresh, prev_at(c.p, 0.84), 0.84);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    vec3 base_srgb = textureLod(u_backdrop, c.b_uv, 0.0).rgb;
    vec3 water_fx = realm_calm_water_pass(
        c.b_uv,
        c.m.g,
        c.t,
        c.e,
        vec3(1.00, 0.72, 0.38),
        0.82,
        base_srgb
    );
    float pulse = exp_flow_bands(c.b_uv, vec2(1.0, -0.18), c.m.b, 26.0, u_time * 2.2);
    float lamps = window_hearth_glow(c.b_uv, c.m.b, vec2(72.0, 48.0), c.t, c.e, c.k);
    float rain = exp_rain(c.p, c.d, c.t, 0.14 + 0.10 * c.e);
    vec3 mist = depth_sliced_mist(
        c.p, c.b_uv, c.d, c.m.a, c.t, c.e,
        vec3(0.30, 0.44, 0.68), vec3(0.40, 0.56, 0.80),
        0.20, 0.18, 0.22
    );
    vec3 motes = depth_motes_far_mid(
        c.p, c.d, c.t, c.e,
        vec3(0.46, 0.84, 1.00), vec3(1.00, 0.74, 0.38), 23.7
    );

    vec3 fx = water_fx
        + vec3(1.00, 0.74, 0.36) * (pulse * 0.42 * (0.45 + 0.55 * c.e) + lamps * 0.30)
        + vec3(0.46, 0.84, 1.00) * (rain * 0.16)
        + mist
        + motes * 0.18;

    return realm_compose(
        c,
        base_srgb,
        fx,
        vec3(0.38, 0.58, 0.88),
        0.20,
        0.14,
        0.44,
        0.38
    );
}
