// Frost Viaduct: blue-hour snow drift, frosted steel shimmer, and Z-occluded flurries.

vec3 scene() {
    RealmCtx c = realm_ctx();
    float sweep = exp_sweep(c.b_uv, c.m.b, u_time * 0.08, 0.14);
    vec3 snow_tiers = depth_snow_layers(
        c.p, c.d, c.t, c.e, u_slow.x, 0.26, 0.16, vec2(13.7, 29.3)
    );
    float snow = snow_tiers.x * 0.22 + snow_tiers.y * 0.38 + snow_tiers.z * 0.18;
    vec3 fresh = vec3(0.55, 0.80, 1.00) * (sweep * 0.22 + snow * 0.24);
    return realm_trail(fresh, prev_at(c.p, 0.82), 0.82);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    vec3 base_srgb = textureLod(u_backdrop, c.b_uv, 0.0).rgb;
    float sweep = exp_sweep(c.b_uv, c.m.b, u_time * 0.08, 0.14);
    vec3 snow_tiers = depth_snow_layers(
        c.p, c.d, c.t, c.e, u_slow.x, 0.26, 0.16, vec2(13.7, 29.3)
    );
    vec3 snow = vec3(0.76, 0.88, 1.00) * (snow_tiers.x * 0.36 + snow_tiers.y * 0.52 + snow_tiers.z * 0.28);
    vec3 mist = depth_sliced_mist(
        c.p, c.b_uv, c.d, c.m.a, c.t, c.e,
        vec3(0.38, 0.56, 0.82), vec3(0.48, 0.66, 0.90),
        0.24, 0.20, 0.24
    );
    float drift = realm_fbm(vec2(c.b_uv.x * 8.0 - c.t * 0.25, c.b_uv.y * 12.0)) * c.m.g;

    vec3 fx = vec3(0.62, 0.84, 1.00) * (sweep * 0.34 + drift * (0.06 + 0.08 * c.e))
        + snow
        + mist;

    return realm_compose(
        c,
        base_srgb,
        fx,
        vec3(0.42, 0.64, 0.94),
        0.22,
        0.16,
        0.34,
        0.38
    );
}
