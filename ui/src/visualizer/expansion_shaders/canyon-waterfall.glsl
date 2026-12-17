// Canyon Falls: plunging cliff waterfall foam, churning gorge rapids, and rising spray mist.

vec3 scene() {
    RealmCtx c = realm_ctx();
    float fall = exp_flow_bands(c.b_uv, vec2(0.0, -1.0), c.m.b, 26.0, c.t * 3.40);
    float boil = exp_surf(c.b_uv, c.m.g, c.t * 1.15, c.e);
    vec3 fresh = vec3(0.76, 0.92, 0.96) * (fall * 0.26 + boil * 0.22);
    return realm_trail(fresh, prev_at(c.p, 0.78), 0.78);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    vec3 base_srgb = textureLod(u_backdrop, c.b_uv, 0.0).rgb;

    float rip = sin(c.b_uv.y * 135.0 - c.t * 2.8 + vnoise(c.b_uv * 20.0 + vec2(0.0, c.t * 0.9)) * 4.5);
    vec3 reflection = exp_river(c, 0.0, rip, 0.0012 + 0.0016 * c.e, 0.74, base_srgb);

    float fall = exp_flow_bands(c.b_uv, vec2(0.0, -1.0), c.m.b, 24.0, c.t * 3.40);
    float boil = exp_surf(c.b_uv, c.m.g, c.t * 1.15, c.e);
    float rays = realm_sunbeams(c.b_uv, c.t, c.e, 0.54, 0.14 + sin(c.t * 0.16) * 0.12);
    vec3 mist = depth_sliced_mist(
        c.p, c.b_uv, c.d, c.m.a, c.t, c.e,
        vec3(0.80, 0.90, 0.92), vec3(0.74, 0.86, 0.88),
        0.22, 0.24, 0.28
    );
    vec3 motes = depth_motes_far_mid(
        c.p, c.d, c.t, c.e,
        vec3(0.84, 0.96, 1.00), vec3(0.96, 1.00, 0.96), 148.9
    );

    vec3 fx = vec3(0.86, 0.95, 0.98) * (fall * (0.28 + 0.22 * c.e) + boil * 0.34)
        + vec3(0.90, 0.96, 0.94) * (rays * (0.16 + 0.16 * c.e))
        + reflection
        + mist
        + motes * 0.20;

    return realm_compose(
        c,
        base_srgb,
        fx,
        vec3(0.78, 0.88, 0.90),
        0.20,
        0.24,
        0.32,
        0.34
    );
}
