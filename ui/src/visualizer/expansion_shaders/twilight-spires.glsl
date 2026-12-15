// Twilight Spires. Warm window lights drift across the cool evening reflections.

vec3 scene() {
    RealmCtx c = realm_ctx();
    float lamps = window_hearth_glow(c.b_uv, c.m.b, vec2(84.0, 51.0), c.t, c.e, c.k);
    float stars = realm_sky_stars(depth_plane_pos(c.p, -0.78), c.m.r, c.t, u_slow.w, vec2(37.1, 21.3));
    vec3 fresh = vec3(1.0, 0.58, 0.22) * lamps * 0.41 + vec3(0.66, 0.79, 1.0) * stars * 0.29;
    return realm_trail(fresh, prev_at(c.p, 0.87), 0.87);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    vec3 base;
    vec3 river = fjord_water(c, vec3(1.0, 0.65, 0.33), 0.94, base);
    vec3 fog = depth_sliced_mist(c.p, c.b_uv, c.d, c.m.a, c.t, c.e,
        vec3(0.18, 0.26, 0.52), vec3(0.48, 0.36, 0.46), 0.13, 0.13, 0.12);
    return realm_compose(c, base, river + fog, vec3(0.30, 0.42, 0.67), 0.13, 0.14, 0.39, 0.31);
}
