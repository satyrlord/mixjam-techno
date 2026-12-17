// Stone Aqueduct: sunlit Roman arches, river shimmer, slanting valley rays, and warm dust motes.

vec3 scene() {
    RealmCtx c = realm_ctx();
    float sweep = exp_sweep(c.b_uv, c.m.b, c.t * 0.055, 0.22);
    float glint = exp_flicker(c.b_uv, c.m.g, c.t * 1.10, c.e, vec2(32.0, 18.0));
    vec3 fresh = vec3(1.00, 0.86, 0.56) * (sweep * 0.20 + glint * 0.18);
    return realm_trail(fresh, prev_at(c.p, 0.80), 0.80);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    vec3 base_srgb = textureLod(u_backdrop, c.b_uv, 0.0).rgb;

    float rip = sin(c.b_uv.y * 140.0 + c.t * 2.1 + vnoise(c.b_uv * 22.0 + vec2(c.t * 0.5, 0.0)) * 4.0);
    vec3 reflection = exp_river(c, c.m.g, rip, 0.0012 + 0.0015 * c.e, 0.78, base_srgb);

    float rays = realm_sunbeams(c.b_uv, c.t, c.e, 0.58, -0.26 + sin(c.t * 0.14) * 0.10);
    float sparkle = exp_flicker(c.b_uv, c.m.g, c.t * 1.25, c.e, vec2(36.0, 20.0));
    vec3 mist = depth_sliced_mist(
        c.p, c.b_uv, c.d, c.m.a, c.t, c.e,
        vec3(0.92, 0.90, 0.80), vec3(0.84, 0.80, 0.66),
        0.08, 0.09, 0.10
    );
    vec3 motes = depth_motes_far_mid(
        c.p, c.d, c.t, c.e,
        vec3(1.00, 0.92, 0.70), vec3(1.00, 0.98, 0.86), 71.8
    );

    vec3 fx = vec3(1.00, 0.90, 0.68) * (rays * (0.20 + 0.16 * c.e) + sparkle * 0.24)
        + vec3(0.96, 0.80, 0.56) * (c.m.b * (0.08 + 0.12 * u_slow.z))
        + reflection
        + mist
        + motes * (0.24 + 0.16 * u_slow.w);

    return realm_compose(
        c,
        base_srgb,
        fx,
        vec3(0.90, 0.88, 0.78),
        0.18,
        0.22,
        0.28,
        0.34
    );
}
