// Night Port: pulsing red container cranes, sweeping dock searchlight, and shimmering black harbor water.

vec3 scene() {
    RealmCtx c = realm_ctx();
    float lamps = exp_flicker(c.b_uv, c.m.b, c.t * 1.15, c.e, vec2(28.0, 18.0));
    float sweep = exp_sweep(c.b_uv, c.m.a + c.m.b * 0.6, c.t * 0.09, 0.14);
    vec3 fresh = vec3(1.00, 0.42, 0.22) * (lamps * 0.32)
        + vec3(0.32, 0.78, 1.00) * (sweep * (0.20 + 0.35 * u_fast.z));
    return realm_trail(fresh, prev_at(c.p, 0.82), 0.82);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    vec3 base_srgb = textureLod(u_backdrop, c.b_uv, 0.0).rgb;

    // Smooth calm harbor reflections using the shared realm calm-water pass.
    vec3 water_fx = realm_calm_water_pass(
        c.b_uv, c.m.g, c.t, c.e, vec3(1.00, 0.42, 0.24), 0.78, base_srgb
    );

    float lamps = exp_flicker(c.b_uv, c.m.b, c.t * 1.15, c.e, vec2(26.0, 16.0));
    float sweep = exp_sweep(c.b_uv, c.m.a * 0.8 + c.m.b * 0.5, c.t * 0.09, 0.14);
    float beacon = window_hearth_glow(c.b_uv, c.m.b, vec2(18.0, 12.0), c.t, c.e, c.k);
    vec3 mist = depth_sliced_mist(
        c.p, c.b_uv, c.d, c.m.a, c.t, c.e,
        vec3(0.24, 0.20, 0.28), vec3(0.34, 0.22, 0.20),
        0.16, 0.14, 0.18
    );
    vec3 ember_tiers = depth_rising_embers(c.p, c.d, c.t, c.e, u_slow.x, 0.24, vec2(57.3, 23.1));
    vec3 sparks = vec3(1.00, 0.52, 0.22) * (ember_tiers.x * 0.18 + ember_tiers.y * 0.28 + ember_tiers.z * 0.20);

    vec3 fx = water_fx
        + vec3(1.00, 0.46, 0.22) * (lamps * 0.36 + beacon * 0.28)
        + vec3(0.34, 0.78, 1.00) * (sweep * (0.24 + 0.28 * u_slow.z))
        + mist
        + sparks;

    return realm_compose(
        c,
        base_srgb,
        fx,
        vec3(0.28, 0.22, 0.26),
        0.24,
        0.34,
        0.30,
        0.42
    );
}
