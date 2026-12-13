// Stone Cloister: slanting sunlit arcade shafts, warm sandstone shimmer, and floating courtyard dust.

vec3 scene() {
    RealmCtx c = realm_ctx();
    float sweep = exp_sweep(c.b_uv, c.m.b, c.t * 0.045, 0.24);
    float warmth = c.m.b * (0.18 + 0.42 * clamp(u_slow.y + u_punch.y * 0.5, 0.0, 1.0));
    vec3 fresh = vec3(1.00, 0.82, 0.52) * (sweep * 0.24 + warmth * 0.14);
    return realm_trail(fresh, prev_at(c.p, 0.82), 0.82);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    vec3 base_srgb = textureLod(u_backdrop, c.b_uv, 0.0).rgb;

    float rays = realm_sunbeams(c.b_uv, c.t, c.e, 0.22, 0.42 + sin(c.t * 0.12) * 0.08);
    float bounce = exp_flicker(c.b_uv, c.m.b, c.t * 0.55, c.e, vec2(12.0, 8.0));
    vec3 mist = depth_sliced_mist(
        c.p, c.b_uv, c.d, c.m.a, c.t, c.e,
        vec3(0.96, 0.86, 0.72), vec3(0.92, 0.76, 0.56),
        0.14, 0.16, 0.14
    );
    vec3 motes = depth_motes_far_mid(
        c.p, c.d, c.t, c.e,
        vec3(1.00, 0.90, 0.68), vec3(1.00, 0.96, 0.84), 31.4
    );

    vec3 fx = vec3(1.00, 0.84, 0.56) * (rays * (0.24 + 0.20 * c.e) + bounce * 0.12)
        + vec3(0.98, 0.78, 0.50) * (c.m.g * (0.06 + 0.10 * u_slow.y))
        + mist
        + motes * (0.28 + 0.20 * u_slow.w);

    return realm_compose(
        c,
        base_srgb,
        fx,
        vec3(0.96, 0.84, 0.66),
        0.16,
        0.24,
        0.28,
        0.36
    );
}
