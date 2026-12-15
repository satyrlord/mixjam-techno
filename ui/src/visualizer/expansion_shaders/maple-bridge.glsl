// Maple Bridge. Sunlit branches brighten in sequence across the pond.

vec3 scene() {
    RealmCtx c = realm_ctx();
    float canopy = exp_flicker(c.b_uv, c.m.b, c.t * 0.62, c.e, vec2(39.0, 27.0));
    float sweep = exp_sweep(c.b_uv, c.m.b, c.t * 0.039, 0.17);
    vec3 fresh = vec3(1.0, 0.35, 0.08) * (canopy * 0.17 + sweep * 0.18);
    return realm_trail(fresh, prev_at(c.p, 0.81), 0.81);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    return realm_comp_2d(c, vec3(0.82, 0.93, 1.0), 0.10, vec3(0.93, 0.59, 0.37), 0.11,
        vec3(1.0, 0.64, 0.24), 0.0, 0.70, vec3(1.0, 0.53, 0.15), 0.09,
        vec3(1.0, 0.72, 0.16), vec3(0.91, 0.27, 0.09), 0.14, 215.2, 0.21, 0.26, 0.17, 0.26);
}
