// Glacial Vault. Refracted blue caustics run beneath the ice arch.

vec3 scene() {
    RealmCtx c = realm_ctx();
    float ridge = exp_flow_bands(c.b_uv, vec2(0.47, 1.0), c.m.b, 31.0, c.t * 1.71);
    float facets = exp_flow_bands(c.b_uv, vec2(-0.74, 0.56), c.m.b, 23.0, c.t * 1.38);
    vec3 fresh = vec3(0.06, 0.65, 1.0) * (ridge + facets) * (0.09 + 0.15 * u_slow.z);
    return realm_trail(fresh, prev_at(c.p, 0.84), 0.84);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    vec3 base = textureLod(u_backdrop, c.b_uv, 0.0).rgb;
    float rip = sin(c.b_uv.y * 115.0 + c.t * 2.26 + vnoise(c.b_uv * 21.0) * 4.0);
    vec3 melt = exp_river(c, 0.0, rip, 0.0014 + c.e * 0.0012, 0.66, base);
    vec3 vapor = depth_sliced_mist(c.p, c.b_uv, c.d, c.m.a, c.t, c.e,
        vec3(0.11, 0.38, 0.73), vec3(0.19, 0.71, 0.98), 0.10, 0.13, 0.11);
    vec3 foam = vec3(0.39, 0.87, 1.0) * exp_surf(c.b_uv, c.m.g, c.t, c.e) * 0.25;
    return realm_compose(c, base, melt + vapor + foam, vec3(0.13, 0.44, 0.68), 0.10, 0.13, 0.38, 0.32);
}
