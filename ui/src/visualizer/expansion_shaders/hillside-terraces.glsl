// Mist Terraces: stepped emerald rice paddies, wind-rippled pools, valley mist, and warm sunlit haze.

vec3 scene() {
    RealmCtx c = realm_ctx();
    float gust = exp_flow_bands(c.b_uv, vec2(0.92, -0.38), c.m.b, 12.0, c.t * 1.15);
    float pool = exp_flicker(c.b_uv, c.m.g, c.t * 0.80, c.e, vec2(24.0, 14.0));
    vec3 fresh = vec3(0.62, 0.92, 0.66) * (gust * 0.18 + pool * 0.18);
    return realm_trail(fresh, prev_at(c.p, 0.82), 0.82);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    vec3 base_srgb = textureLod(u_backdrop, c.b_uv, 0.0).rgb;

    vec3 water_fx = realm_calm_water_pass(
        c.b_uv, c.m.g, c.t, c.e, vec3(0.76, 0.90, 1.00), 0.70, base_srgb
    );

    float rays = realm_sunbeams(c.b_uv, c.t, c.e, 0.62, -0.30 + sin(c.t * 0.12) * 0.10);
    float breeze = exp_flow_bands(c.b_uv, vec2(0.92, -0.38), c.m.b, 11.0, c.t * 1.15);
    vec3 mist = depth_sliced_mist(
        c.p, c.b_uv, c.d, c.m.a, c.t, c.e,
        vec3(0.84, 0.92, 0.96), vec3(0.76, 0.88, 0.80),
        0.20, 0.20, 0.22
    );
    vec3 motes = depth_motes_far_mid(
        c.p, c.d, c.t, c.e,
        vec3(0.88, 0.98, 0.74), vec3(0.96, 1.00, 0.92), 113.7
    );

    vec3 fx = water_fx
        + vec3(0.88, 0.96, 0.80) * (rays * (0.18 + 0.16 * c.e) + breeze * (0.12 + 0.14 * c.e))
        + vec3(0.76, 0.90, 1.00) * (c.m.g * (0.08 + 0.12 * u_slow.w))
        + mist
        + motes * 0.22;

    return realm_compose(
        c,
        base_srgb,
        fx,
        vec3(0.82, 0.90, 0.92),
        0.18,
        0.22,
        0.28,
        0.34
    );
}
