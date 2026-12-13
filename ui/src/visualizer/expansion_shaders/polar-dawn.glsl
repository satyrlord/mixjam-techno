// Polar Dawn: rose-gold mountain alpenglow, glassy twilight lake shimmer, and high-latitude snow.

vec3 scene() {
    RealmCtx c = realm_ctx();
    float glow = exp_sweep(c.b_uv, c.m.b, c.t * 0.04, 0.28);
    float peak = c.m.b * (0.24 + 0.45 * clamp(u_slow.y + u_punch.y * 0.4, 0.0, 1.0));
    vec3 fresh = vec3(1.00, 0.62, 0.58) * (glow * 0.26 + peak * 0.18);
    return realm_trail(fresh, prev_at(c.p, 0.84), 0.84);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    vec3 base_srgb = textureLod(u_backdrop, c.b_uv, 0.0).rgb;

    vec3 water_fx = realm_calm_water_pass(
        c.b_uv, c.m.g, c.t, c.e, vec3(0.96, 0.62, 0.60), 0.72, base_srgb
    );

    float alpenglow = c.m.b * (0.18 + 0.24 * c.e + 0.14 * sin(c.t * 0.35));
    float sweep = exp_sweep(c.b_uv, c.m.b + c.m.g * 0.35, c.t * 0.04, 0.26);
    vec3 mist = depth_sliced_mist(
        c.p, c.b_uv, c.d, c.m.a, c.t, c.e,
        vec3(0.56, 0.48, 0.68), vec3(0.86, 0.56, 0.62),
        0.11, 0.12, 0.14
    );
    vec3 snow_tiers = depth_snow_layers(c.p, c.d, c.t, c.e, u_slow.x, 0.22, 0.14, vec2(82.4, 31.7));
    vec3 snow = vec3(0.92, 0.84, 0.94) * (snow_tiers.x * 0.24 + snow_tiers.y * 0.34 + snow_tiers.z * 0.18);
    vec3 motes = depth_motes_far_mid(
        c.p, c.d, c.t, c.e,
        vec3(1.00, 0.74, 0.72), vec3(0.76, 0.84, 1.00), 85.1
    );

    vec3 fx = water_fx
        + vec3(1.00, 0.60, 0.54) * (alpenglow + sweep * 0.22)
        + mist
        + snow
        + motes * 0.22;

    return realm_compose(
        c,
        base_srgb,
        fx,
        vec3(0.68, 0.54, 0.66),
        0.20,
        0.30,
        0.32,
        0.38
    );
}
