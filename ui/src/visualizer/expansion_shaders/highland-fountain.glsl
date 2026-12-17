// Highland Fountain. White spray shines against the shaded hedge.

vec3 scene() {
    RealmCtx c = realm_ctx();
    float spray = exp_surf(c.b_uv, c.m.g, c.t * 1.18, c.e);
    float facets = exp_sweep(c.b_uv, c.m.b, c.t * 0.047, 0.21);
    vec3 fresh = vec3(0.72, 0.97, 1.0) * spray * 0.39
        + vec3(1.0, 0.86, 0.54) * facets * (0.11 + 0.12 * u_slow.z);
    return realm_trail(fresh, prev_at(c.p, 0.74), 0.74);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    vec3 base = textureLod(u_backdrop, c.b_uv, 0.0).rgb;
    float jet = c.m.g * smoothstep(0.08, 0.16, c.b_uv.y);
    vec3 spray = realm_waterfall_flow(c.b_uv, jet, c.t, c.e, vec3(0.79, 0.94, 1.0), 2.45, base);
    float pool = c.m.g * fade_out(0.07, 0.09, c.b_uv.y);
    vec3 basin = realm_surface_pass(c.b_uv, c.m.g - jet, pool, c.t, c.e, vec3(0.62, 0.93, 0.84), 0.76, base);
    vec3 air = realm_depth_clouds_mist(c.p, c.b_uv, c.d, c.m.r, c.m.a, c.t, c.e,
        vec3(0.87, 0.96, 1.0), vec3(0.61, 0.85, 0.76), 0.19, 0.16);
    return realm_compose(c, base, air + basin + spray, vec3(0.74, 0.89, 0.95), 0.21, 0.28, 0.27, 0.28);
}
