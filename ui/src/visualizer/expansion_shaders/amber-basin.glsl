// Amber Basin. Sunset glances across the ridge and reflects on the tarns.

vec3 scene() {
    RealmCtx c = realm_ctx();
    float gold = exp_sweep(c.b_uv, c.m.b, c.t * 0.033, 0.32);
    float ripple = exp_flow_bands(c.b_uv, vec2(0.12, -1.0), c.m.g, 87.0, c.t * 1.92);
    vec3 fresh = vec3(1.0, 0.46, 0.14) * (gold * (0.14 + 0.18 * u_slow.y) + ripple * 0.045);
    return realm_trail(fresh, prev_at(c.p, 0.86), 0.86);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    return realm_comp_2d(c, vec3(0.58, 0.74, 0.84), 0.15, vec3(0.91, 0.58, 0.41), 0.12,
        vec3(1.0, 0.55, 0.19), 0.0, 0.91, vec3(1.0, 0.46, 0.13), 0.15,
        vec3(0.71, 0.83, 0.95), vec3(1.0, 0.83, 0.47), 0.08, 232.4, 0.30, 0.31, 0.14, 0.24);
}
