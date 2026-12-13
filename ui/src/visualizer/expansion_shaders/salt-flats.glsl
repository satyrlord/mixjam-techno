// Salt Mirror: mirror-still flooded sunrise salt flats, golden sky rays, and drifting horizon sheen.

vec3 scene() {
    RealmCtx c = realm_ctx();
    float sweep = exp_sweep(c.b_uv, c.m.g + c.m.b * 0.6, c.t * 0.05, 0.26);
    float gold = c.m.b * (0.20 + 0.42 * clamp(u_slow.y + u_punch.y * 0.4, 0.0, 1.0));
    vec3 fresh = vec3(1.00, 0.78, 0.44) * (sweep * 0.24 + gold * 0.16);
    return realm_trail(fresh, prev_at(c.p, 0.82), 0.82);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    vec3 base_srgb = textureLod(u_backdrop, c.b_uv, 0.0).rgb;

    vec3 water_fx = realm_calm_water_pass(
        c.b_uv, c.m.g, c.t, c.e, vec3(1.00, 0.82, 0.54), 0.68, base_srgb
    );

    float rays = realm_sunbeams(c.b_uv, c.t, c.e, 0.68, -0.28 + sin(c.t * 0.14) * 0.10);
    float sweep = exp_sweep(c.b_uv, c.m.g * 0.65 + c.m.b * 0.55, c.t * 0.05, 0.24);
    vec3 mist = depth_sliced_mist(
        c.p, c.b_uv, c.d, c.m.a, c.t, c.e,
        vec3(0.98, 0.84, 0.66), vec3(0.76, 0.84, 0.94),
        0.16, 0.16, 0.18
    );
    vec3 motes = depth_motes_far_mid(
        c.p, c.d, c.t, c.e,
        vec3(1.00, 0.86, 0.56), vec3(0.86, 0.94, 1.00), 102.4
    );

    vec3 fx = water_fx
        + vec3(1.00, 0.82, 0.52) * (rays * (0.20 + 0.16 * c.e) + sweep * 0.22 + c.m.b * (0.10 + 0.14 * u_slow.z))
        + mist
        + motes * (0.22 + 0.18 * u_slow.w);

    return realm_compose(
        c,
        base_srgb,
        fx,
        vec3(0.94, 0.82, 0.68),
        0.18,
        0.24,
        0.30,
        0.34
    );
}
