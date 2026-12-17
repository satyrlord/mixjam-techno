// Glass Atrium: sunlit futuristic glass pavilion, turquoise mirror pool ripples, prism sweeps, and sky rays.

vec3 scene() {
    RealmCtx c = realm_ctx();
    float sweep = exp_sweep(c.b_uv, c.m.b, c.t * 0.10, 0.20);
    float band = exp_flow_bands(c.b_uv, vec2(0.84, -0.54), c.m.b, 16.0, c.t * 1.80);
    vec3 fresh = vec3(0.24, 0.72, 0.98) * (sweep * 0.12 + band * (0.06 + 0.12 * u_fast.z));
    return realm_trail(fresh, prev_at(c.p, 0.76), 0.76);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    vec3 base_srgb = textureLod(u_backdrop, c.b_uv, 0.0).rgb;

    // The green channel also includes glass above the pool.
    float pool = c.m.g * fade_out(0.11, 0.14, c.b_uv.y);
    vec3 water_fx = realm_surface_pass(
        c.b_uv, c.m.g, pool, c.t, c.e, vec3(0.46, 0.88, 0.96), 0.64, base_srgb
    );

    float rays = realm_sunbeams(c.b_uv, c.t, c.e, 0.34, 0.26 + sin(c.t * 0.16) * 0.10);
    float sweep = exp_sweep(c.b_uv, c.m.b, c.t * 0.10, 0.20);
    float band = exp_flow_bands(c.b_uv, vec2(0.84, -0.54), c.m.b, 16.0, c.t * 1.75);
    vec3 mist = depth_sliced_mist(
        c.p, c.b_uv, c.d, c.m.a, c.t, c.e,
        vec3(0.76, 0.88, 0.98), vec3(0.58, 0.82, 0.94),
        0.05, 0.06, 0.07
    );
    vec3 motes = depth_motes_far_mid(
        c.p, c.d, c.t, c.e,
        vec3(0.42, 0.88, 1.00), vec3(0.90, 0.96, 1.00), 94.6
    );

    vec3 fx = water_fx
        + vec3(0.22, 0.68, 0.96) * (sweep * (0.09 + 0.10 * c.e) + band * (0.04 + 0.08 * u_slow.z))
        + vec3(0.84, 0.94, 1.00) * (rays * (0.09 + 0.09 * c.e) + c.m.b * (0.02 + 0.03 * u_slow.w))
        + mist
        + motes * 0.16;

    return realm_compose(
        c,
        base_srgb,
        fx,
        vec3(0.72, 0.86, 0.96),
        0.12,
        0.16,
        0.24,
        0.30
    );
}
