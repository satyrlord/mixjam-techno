// Aurora Inlet. The photographed curtain ripples in place above the inlet.

vec3 scene() {
    RealmCtx c = realm_ctx();
    float fold = vnoise(c.b_uv * vec2(17.0, 3.0) - vec2(c.t * 0.39, 0.0));
    float veil = 0.51 + 0.49 * sin(c.b_uv.x * 32.0 + fold * 6.0 - c.t * 1.13);
    float stars = realm_sky_stars(depth_plane_pos(c.p, -0.78), c.m.r, c.t, u_slow.w, vec2(46.7, 16.9));
    vec3 fresh = vec3(0.12, 1.0, 0.54) * c.m.b * veil * (0.14 + 0.26 * u_slow.y)
        + vec3(0.79, 0.76, 1.0) * stars * 0.47;
    return realm_trail(fresh, prev_at(c.p, 0.89), 0.89);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    vec3 base;
    vec3 water = fjord_water(c, vec3(0.22, 0.91, 0.65), 0.58, base);
    vec3 haze = depth_sliced_mist(c.p, c.b_uv, c.d, c.m.a, c.t, c.e,
        vec3(0.36, 0.23, 0.46), vec3(0.20, 0.43, 0.33), 0.11, 0.13, 0.10);
    return realm_compose(c, base, water + haze, vec3(0.21, 0.52, 0.43), 0.12, 0.10, 0.32, 0.28);
}
