// Basalt Surf: surging volcanic sea foam, coastal mist, and diffused sky rays.

vec3 scene() {
    RealmCtx c = realm_ctx();
    float surf = exp_surf(c.b_uv, c.m.g, c.t, c.e);
    float crest = c.m.b * (0.25 + 0.55 * clamp(u_fast.x + u_punch.x * 0.6, 0.0, 1.0));
    vec3 fresh = vec3(0.68, 0.86, 0.95) * (surf * 0.26 + crest * 0.18);
    return realm_trail(fresh, prev_at(c.p, 0.78), 0.78);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    vec3 base_srgb = textureLod(u_backdrop, c.b_uv, 0.0).rgb;
    float surf = exp_surf(c.b_uv, c.m.g, c.t, c.e);
    float rays = realm_sunbeams(c.b_uv, c.t, c.e, 0.34, sin(c.t * 0.18) * 0.35);
    vec3 mist = depth_sliced_mist(
        c.p, c.b_uv, c.d, c.m.a, c.t, c.e,
        vec3(0.76, 0.84, 0.90), vec3(0.84, 0.90, 0.94),
        0.24, 0.20, 0.28
    );
    vec3 motes = depth_motes_far_mid(
        c.p, c.d, c.t, c.e,
        vec3(0.82, 0.92, 0.98), vec3(0.95, 0.98, 1.00), 11.3
    );

    vec3 fx = vec3(0.74, 0.88, 0.96) * (surf * 0.42 + c.m.b * (0.14 + 0.22 * u_slow.w))
        + vec3(0.84, 0.90, 0.96) * (rays * (0.20 + 0.16 * c.e))
        + mist
        + motes * 0.18;

    return realm_compose(
        c,
        base_srgb,
        fx,
        vec3(0.74, 0.82, 0.88),
        0.22,
        0.24,
        0.34,
        0.34
    );
}
