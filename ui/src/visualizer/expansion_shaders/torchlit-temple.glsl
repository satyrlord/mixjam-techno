// Torchlit Temple: floodlit ancient Greek Doric colonnade, cobalt twilight sky, flickering torchlight, and rising embers.

vec3 scene() {
    RealmCtx c = realm_ctx();
    vec2 p_sky = depth_plane_pos(c.p, -0.88);
    float stars = realm_sky_stars(p_sky, c.m.r, c.t, 0.55 * u_slow.w + 0.45 * u_fast.w, vec2(43.7, 71.9));
    float hearth = window_hearth_glow(c.b_uv, c.m.b, vec2(26.0, 14.0), c.t, c.e, c.k);
    float sweep = exp_sweep(c.b_uv, c.m.b, c.t * 0.065, 0.22);
    vec3 fresh = vec3(0.76, 0.88, 1.00) * (stars * 0.48)
        + vec3(1.00, 0.62, 0.20) * (hearth * 0.14 + sweep * 0.10);
    return realm_trail(fresh, prev_at(c.p, 0.80), 0.80);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    vec3 base_srgb = textureLod(u_backdrop, c.b_uv, 0.0).rgb;
    float base_peak = max(base_srgb.r, max(base_srgb.g, base_srgb.b));
    float highlight_guard = clamp(1.0 - base_peak * 0.58, 0.28, 1.0);

    float hearth = window_hearth_glow(c.b_uv, c.m.b, vec2(22.0, 12.0), c.t, c.e, c.k);
    float sweep = exp_sweep(c.b_uv, c.m.b, c.t * 0.065, 0.22);
    float mist_mask = c.m.a * smoothstep(0.03, 0.14, base_peak);
    vec3 atmo = realm_depth_clouds_mist(
        c.p, c.b_uv, c.d, c.m.r, mist_mask, c.t, c.e,
        vec3(0.20, 0.42, 0.88), vec3(0.22, 0.20, 0.26),
        0.15, 0.10
    );
    vec3 ember_tiers = depth_rising_embers(c.p, c.d, c.t, c.e, u_slow.x, 0.24, vec2(159.3, 63.7));
    vec3 embers = vec3(1.00, 0.62, 0.20) * (ember_tiers.x * 0.24 + ember_tiers.y * 0.36 + ember_tiers.z * 0.26);

    vec3 fx = vec3(1.00, 0.64, 0.20) * ((hearth * (0.14 + 0.10 * c.e) + sweep * (0.10 + 0.08 * u_slow.y)) * highlight_guard)
        + atmo
        + embers;

    return realm_compose(
        c,
        base_srgb,
        fx,
        vec3(0.32, 0.42, 0.68),
        0.18,
        0.22,
        0.24,
        0.30
    );
}
