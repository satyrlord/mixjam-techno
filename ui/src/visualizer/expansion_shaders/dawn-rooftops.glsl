// Dawn Skyline: blazing Manhattanhenge sunrise shafts, shimmering glass towers, and rooftop haze.

vec3 scene() {
    RealmCtx c = realm_ctx();
    float sweep = exp_sweep(c.b_uv, c.m.b, c.t * 0.08, 0.20);
    float canyon = exp_flow_bands(c.b_uv, vec2(0.0, 1.0), c.m.g, 16.0, c.t * 1.90);
    vec3 fresh = vec3(1.00, 0.72, 0.30) * (canyon * (0.24 + 0.32 * u_fast.y) + sweep * 0.22);
    return realm_trail(fresh, prev_at(c.p, 0.80), 0.80);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    vec3 base_srgb = textureLod(u_backdrop, c.b_uv, 0.0).rgb;

    float rays = realm_sunbeams(c.b_uv, c.t, c.e, 0.44, 0.06 + sin(c.t * 0.14) * 0.10);
    float glint = exp_flicker(c.b_uv, c.m.b, c.t * 0.95, c.e, vec2(42.0, 26.0));
    float canyon = exp_flow_bands(c.b_uv, vec2(0.0, 1.0), c.m.g, 16.0, c.t * 1.90);
    vec3 mist = depth_sliced_mist(
        c.p, c.b_uv, c.d, c.m.a, c.t, c.e,
        vec3(1.00, 0.80, 0.50), vec3(0.96, 0.70, 0.38),
        0.18, 0.18, 0.16
    );
    vec3 motes = depth_motes_far_mid(
        c.p, c.d, c.t, c.e,
        vec3(1.00, 0.86, 0.54), vec3(1.00, 0.96, 0.84), 183.4
    );

    vec3 fx = vec3(1.00, 0.76, 0.34) * (rays * (0.24 + 0.20 * c.e) + canyon * (0.18 + 0.22 * c.e))
        + vec3(1.00, 0.88, 0.64) * (glint * 0.22)
        + mist
        + motes * (0.24 + 0.18 * u_slow.w);

    return realm_compose(
        c,
        base_srgb,
        fx,
        vec3(0.96, 0.78, 0.52),
        0.18,
        0.24,
        0.30,
        0.34
    );
}
