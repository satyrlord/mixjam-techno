// Rainbow Basin. Steam rises from the spring and disperses under the storm front.

vec3 scene() {
    RealmCtx c = realm_ctx();
    vec2 drift = vec2(c.t * 0.17, c.t * 0.62);
    float steam = realm_fbm(c.b_uv * vec2(16.0, 8.0) - drift);
    vec3 fresh = vec3(0.73, 0.91, 1.0) * c.m.a * smoothstep(0.34, 0.78, steam)
        * (0.13 + 0.19 * u_slow.y);
    return realm_trail(fresh, prev_at(c.p, 0.84), 0.84);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    vec3 base;
    vec3 water = fjord_water(c, vec3(0.25, 0.92, 1.0), 0.87, base);
    vec3 clouds = realm_depth_clouds_mist(c.p, c.b_uv, c.d, c.m.r, c.m.a, c.t, c.e,
        vec3(0.51, 0.61, 0.68), vec3(0.81, 0.93, 1.0), 0.16, 0.23);
    vec3 rim = vec3(1.0, 0.47, 0.12) * realm_rim_shimmer(c, 1.18, 12.0) * 0.16;
    return realm_compose(c, base, water + clouds + rim, vec3(0.52, 0.70, 0.85), 0.17, 0.32, 0.25, 0.27);
}
