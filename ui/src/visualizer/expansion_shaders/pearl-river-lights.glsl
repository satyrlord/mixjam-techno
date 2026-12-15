// Pearl River Lights. Windows wake in waves above the river.

vec3 scene() {
    RealmCtx c = realm_ctx();
    float lamps = window_hearth_glow(c.b_uv, c.m.b, vec2(116.0, 68.0), c.t, c.e, c.k);
    float sweep = exp_sweep(c.b_uv, c.m.b, c.t * 0.097, 0.15);
    vec3 fresh = vec3(0.10, 0.82, 1.0) * lamps * 0.33 + vec3(0.92, 0.19, 0.62) * sweep * 0.20;
    return realm_trail(fresh, prev_at(c.p, 0.81), 0.81);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    vec3 base;
    vec3 river = fjord_water(c, vec3(0.26, 0.73, 1.0), 0.96, base);
    vec3 haze = depth_sliced_mist(c.p, c.b_uv, c.d, c.m.a, c.t, c.e,
        vec3(0.10, 0.28, 0.51), vec3(0.16, 0.36, 0.48), 0.09, 0.12, 0.10);
    float stars = realm_sky_stars(depth_plane_pos(c.p, -0.75), c.m.r, c.t, u_slow.w, vec2(62.1, 21.7));
    vec3 fx = river + haze + vec3(0.61, 0.89, 1.0) * stars * 0.23;
    return realm_compose(c, base, fx, vec3(0.16, 0.38, 0.44), 0.09, 0.10, 0.48, 0.29);
}
