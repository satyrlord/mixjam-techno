// Snow Pines: deep powder forest, sparkling sun-dusted frost, and three-layer alpine snowfall.

vec3 scene() {
    RealmCtx c = realm_ctx();
    float sparkle = exp_flicker(c.b_uv, c.m.b, c.t * 1.10, c.e, vec2(36.0, 22.0));
    float sweep = exp_sweep(c.b_uv, c.m.g, c.t * 0.05, 0.22);
    vec3 fresh = vec3(0.76, 0.90, 1.00) * (sparkle * 0.22 + sweep * 0.16);
    return realm_trail(fresh, prev_at(c.p, 0.82), 0.82);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    vec3 base_srgb = textureLod(u_backdrop, c.b_uv, 0.0).rgb;

    float rays = realm_sunbeams(c.b_uv, c.t, c.e, 0.28, 0.34 + sin(c.t * 0.12) * 0.08);
    float sparkle = exp_flicker(c.b_uv, c.m.b, c.t * 1.20, c.e, vec2(40.0, 24.0));
    vec3 mist = depth_sliced_mist(
        c.p, c.b_uv, c.d, c.m.a, c.t, c.e,
        vec3(0.78, 0.88, 0.98), vec3(0.62, 0.76, 0.94),
        0.16, 0.18, 0.22
    );
    vec3 snow_tiers = depth_snow_layers(c.p, c.d, c.t, c.e, u_slow.x, 0.28, 0.18, vec2(124.5, 47.3));
    vec3 snow = vec3(0.84, 0.92, 1.00) * (snow_tiers.x * 0.36 + snow_tiers.y * 0.54 + snow_tiers.z * 0.30);

    vec3 fx = vec3(0.84, 0.92, 1.00) * (rays * (0.18 + 0.14 * c.e) + sparkle * 0.24)
        + mist
        + snow;

    return realm_compose(
        c,
        base_srgb,
        fx,
        vec3(0.78, 0.86, 0.96),
        0.18,
        0.24,
        0.30,
        0.34
    );
}
