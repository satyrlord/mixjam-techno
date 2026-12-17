// Lantern Court: breathing warm palace lanterns, wet stone tiles, and gentle night mist.

vec3 scene() {
    RealmCtx c = realm_ctx();
    float glow = exp_flicker(c.b_uv, c.m.b, c.t, c.e, vec2(48.0, 30.0));
    float rain = exp_rain(c.p, c.d, c.t, 0.14 + 0.10 * c.e) * (0.35 + 0.65 * c.m.a);
    vec3 fresh = vec3(1.00, 0.58, 0.20) * (glow * 0.34)
        + vec3(0.95, 0.72, 0.42) * (rain * 0.16);
    return realm_trail(fresh, prev_at(c.p, 0.84), 0.84);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    vec3 base_srgb = textureLod(u_backdrop, c.b_uv, 0.0).rgb;
    // The mask covers wet stone tiles, with no standing pool.
    vec3 water_fx = realm_surface_pass(
        c.b_uv,
        c.m.g,
        0.0,
        c.t,
        c.e,
        vec3(1.00, 0.64, 0.28),
        0.74,
        base_srgb
    );
    float glow = exp_flicker(c.b_uv, c.m.b, c.t, c.e, vec2(48.0, 30.0));
    float rain = exp_rain(c.p, c.d, c.t, 0.14 + 0.10 * c.e);
    vec3 mist = depth_sliced_mist(
        c.p, c.b_uv, c.d, c.m.a, c.t, c.e,
        vec3(0.46, 0.28, 0.20), vec3(0.60, 0.36, 0.22),
        0.18, 0.16, 0.22
    );
    vec3 embers = depth_rising_embers(
        c.p, c.d, c.t, c.e, u_slow.x, 0.26, vec2(17.3, 41.9)
    );
    vec3 sparks = vec3(1.00, 0.56, 0.20) * (embers.x * 0.22 + embers.y * 0.34 + embers.z * 0.26);

    vec3 fx = water_fx
        + vec3(1.00, 0.58, 0.20) * (glow * 0.50)
        + vec3(0.92, 0.72, 0.52) * (rain * 0.12)
        + mist
        + sparks;

    return realm_compose(
        c,
        base_srgb,
        fx,
        vec3(0.86, 0.54, 0.30),
        0.16,
        0.08,
        0.46,
        0.40
    );
}
