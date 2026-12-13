// Polar Outpost: swaying southern aurora ribbons, crimson lab beacons, starlight, and polar snow.

vec3 scene() {
    RealmCtx c = realm_ctx();
    float curtain = exp_flow_bands(c.b_uv, vec2(0.92, -0.38), c.m.g, 12.0, c.t * 0.85);
    float beacon = exp_flicker(c.b_uv, c.m.b, c.t * 1.15, c.e, vec2(20.0, 12.0));
    vec3 fresh = vec3(0.28, 0.96, 0.54) * (curtain * (0.24 + 0.32 * u_slow.y))
        + vec3(1.00, 0.22, 0.18) * (beacon * 0.34);
    return realm_trail(fresh, prev_at(c.p, 0.84), 0.84);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    vec3 base_srgb = textureLod(u_backdrop, c.b_uv, 0.0).rgb;

    float curtain = exp_flow_bands(c.b_uv, vec2(0.92, -0.38), c.m.g, 10.0, c.t * 0.85);
    float wave = 0.5 + 0.5 * sin(c.b_uv.x * 16.0 - c.t * 0.70 + vnoise(c.b_uv * 6.0 + vec2(c.t * 0.15, 0.0)) * 3.0);
    float beacon = window_hearth_glow(c.b_uv, c.m.b, vec2(20.0, 12.0), c.t, c.e, c.k);
    vec3 mist = depth_sliced_mist(
        c.p, c.b_uv, c.d, c.m.a, c.t, c.e,
        vec3(0.16, 0.38, 0.30), vec3(0.20, 0.44, 0.36),
        0.16, 0.18, 0.20
    );
    vec3 snow_tiers = depth_snow_layers(c.p, c.d, c.t, c.e, u_slow.x, 0.24, 0.15, vec2(167.8, 71.9));
    vec3 snow = vec3(0.76, 0.94, 0.88) * (snow_tiers.x * 0.24 + snow_tiers.y * 0.36 + snow_tiers.z * 0.22);
    vec3 motes = depth_motes_far_mid(
        c.p, c.d, c.t, c.e,
        vec3(0.42, 1.00, 0.66), vec3(0.86, 0.94, 1.00), 171.2
    );

    vec3 fx = vec3(0.28, 0.96, 0.52) * (c.m.g * (0.14 + 0.22 * wave + 0.18 * c.e) + curtain * 0.22)
        + vec3(1.00, 0.24, 0.20) * (beacon * 0.46 + c.m.b * 0.24)
        + mist
        + snow
        + motes * 0.20;

    return realm_compose(
        c,
        base_srgb,
        fx,
        vec3(0.22, 0.40, 0.36),
        0.22,
        0.34,
        0.32,
        0.42
    );
}
