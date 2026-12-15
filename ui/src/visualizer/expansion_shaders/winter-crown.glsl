// Winter Crown. Snow crosses the towers while light travels across the castle stone.

vec3 scene() {
    RealmCtx c = realm_ctx();
    float lamps = exp_flicker(c.b_uv, c.m.b, c.t, c.e, vec2(67.0, 55.0));
    float gleam = exp_sweep(c.b_uv, c.m.b, c.t * 0.051, 0.17);
    vec3 fresh = vec3(1.0, 0.63, 0.24) * lamps * 0.15 + vec3(0.48, 0.76, 1.0) * gleam * 0.23;
    return realm_trail(fresh, prev_at(c.p, 0.82), 0.82);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    vec3 base;
    vec3 lake = fjord_water(c, vec3(0.54, 0.88, 1.0), 0.60, base);
    vec3 clouds = realm_depth_clouds_mist(c.p, c.b_uv, c.d, c.m.r, c.m.a, c.t, c.e,
        vec3(0.87, 0.79, 0.85), vec3(0.43, 0.61, 0.83), 0.14, 0.21);
    vec3 flakes = depth_snow_layers(c.p, c.d, c.t, c.e, u_slow.x, 0.34, 0.19, vec2(41.8, 63.4));
    vec3 snow = vec3(0.77, 0.87, 1.0) * dot(flakes, vec3(0.21, 0.35, 0.24));
    return realm_compose(c, base, lake + clouds + snow, vec3(0.57, 0.71, 0.95), 0.16, 0.24, 0.31, 0.36);
}
