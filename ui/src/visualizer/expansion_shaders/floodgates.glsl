// Floodgates. Sodium lamps illuminate the spillways and the rising spray.

vec3 scene() {
    RealmCtx c = realm_ctx();
    float lamps = exp_flicker(c.b_uv, c.m.b, c.t * 0.71, c.e, vec2(15.0, 9.0));
    float foam = exp_surf(c.b_uv, c.m.g, c.t * 1.19, c.e);
    vec3 fresh = vec3(1.0, 0.53, 0.11) * lamps * 0.29 + vec3(0.68, 0.83, 0.96) * foam * 0.21;
    return realm_trail(fresh, prev_at(c.p, 0.76), 0.76);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    vec3 base = textureLod(u_backdrop, c.b_uv, 0.0).rgb;
    vec3 water = realm_waterfall_flow(c.b_uv, c.m.g, c.t, c.e, vec3(0.89, 0.78, 0.61), 3.65, base);
    vec3 spray = depth_sliced_mist(c.p, c.b_uv, c.d, c.m.a, c.t, c.e,
        vec3(0.66, 0.73, 0.81), vec3(0.90, 0.58, 0.27), 0.21, 0.25, 0.24);
    return realm_compose(c, base, water + spray, vec3(0.61, 0.53, 0.42), 0.10, 0.11, 0.39, 0.35);
}
