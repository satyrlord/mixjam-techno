// Prairie Wind: rolling gusts bending sunlit tallgrass, golden sun shafts, and drifting seed motes.

vec3 scene() {
    RealmCtx c = realm_ctx();
    float gust = realm_fbm(c.b_uv * vec2(8.0, 22.0) - vec2(c.t * 0.48, 0.0)) * c.m.g;
    float glow = c.m.b * (0.20 + 0.45 * clamp(u_slow.y + u_punch.y * 0.4, 0.0, 1.0));
    vec3 fresh = vec3(1.00, 0.78, 0.44) * (gust * 0.035 + glow * 0.10);
    return realm_trail(fresh, prev_at(c.p, 0.80), 0.80);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    vec3 raw_srgb = textureLod(u_backdrop, c.b_uv, 0.0).rgb;
    vec3 base_srgb = exp_wind_sway(c.b_uv, c.m.g, c.t, c.e, raw_srgb);

    float rays = realm_sunbeams(c.b_uv, c.t, c.e, 0.76, -0.32 + sin(c.t * 0.14) * 0.12);
    float sheen = realm_fbm(c.b_uv * vec2(6.0, 24.0) - vec2(c.t * 0.36, 0.0)) * c.m.g;
    vec3 mist = depth_sliced_mist(
        c.p, c.b_uv, c.d, c.m.a, c.t, c.e,
        vec3(0.98, 0.84, 0.66), vec3(0.94, 0.74, 0.48),
        0.18, 0.16, 0.18
    );
    vec3 motes = depth_motes_far_mid(
        c.p, c.d, c.t, c.e,
        vec3(1.00, 0.88, 0.58), vec3(1.00, 0.96, 0.80), 21.7
    );

    vec3 fx = vec3(1.00, 0.80, 0.46) * (sheen * (0.012 + 0.052 * c.e) + c.m.b * (0.08 + 0.10 * u_slow.z))
        + vec3(1.00, 0.86, 0.62) * (rays * (0.20 + 0.18 * c.e))
        + mist
        + motes * (0.24 + 0.18 * u_slow.w);

    return realm_compose(
        c,
        base_srgb,
        fx,
        vec3(0.96, 0.82, 0.62),
        0.18,
        0.22,
        0.30,
        0.34
    );
}
