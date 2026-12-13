// Drift Ice: crystalline glacier refraction, silky polar surf mist, and drifting frost spindrift.

vec3 scene() {
    RealmCtx c = realm_ctx();
    float surf = exp_surf(c.b_uv, c.m.g, c.t * 0.75, c.e);
    float glint = exp_flicker(c.b_uv, c.m.b, c.t * 0.85, c.e, vec2(26.0, 16.0));
    vec3 fresh = vec3(0.56, 0.88, 1.00) * (glint * 0.28 + surf * 0.18);
    return realm_trail(fresh, prev_at(c.p, 0.80), 0.80);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    vec3 base_srgb = textureLod(u_backdrop, c.b_uv, 0.0).rgb;

    float surf = exp_surf(c.b_uv, c.m.g, c.t * 0.75, c.e);
    float prism = exp_sweep(c.b_uv, c.m.b, c.t * 0.08, 0.18);
    float glint = exp_flicker(c.b_uv, c.m.b, c.t * 0.85, c.e, vec2(24.0, 14.0));
    vec3 mist = depth_sliced_mist(
        c.p, c.b_uv, c.d, c.m.a, c.t, c.e,
        vec3(0.76, 0.88, 0.96), vec3(0.68, 0.84, 0.95),
        0.12, 0.14, 0.16
    );
    vec3 snow_tiers = depth_snow_layers(c.p, c.d, c.t, c.e, u_slow.x, 0.28, 0.16, vec2(41.2, 19.7));
    vec3 snow = vec3(0.76, 0.90, 1.00) * (snow_tiers.x * 0.24 + snow_tiers.y * 0.34 + snow_tiers.z * 0.18);
    vec3 motes = depth_motes_far_mid(
        c.p, c.d, c.t, c.e,
        vec3(0.72, 0.92, 1.00), vec3(0.94, 0.98, 1.00), 43.9
    );

    vec3 fx = vec3(0.56, 0.86, 1.00) * (glint * 0.16 + prism * (0.18 + 0.16 * u_slow.w))
        + vec3(0.74, 0.88, 0.96) * (surf * 0.18)
        + portal_water_reflection(c.b_uv, c.m.g, vec2(surf * 0.06, 0.0), c.t, c.e)
        + mist
        + snow
        + motes * 0.14;

    return realm_compose(
        c,
        base_srgb,
        fx,
        vec3(0.74, 0.86, 0.94),
        0.20,
        0.26,
        0.32,
        0.34
    );
}
