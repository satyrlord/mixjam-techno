// Amber Loop. Reflected light follows the curve of the tiled walkway.

vec3 scene() {
    RealmCtx c = realm_ctx();
    vec2 offset = (c.b_uv - vec2(0.508, 0.29)) * vec2(backdrop_aspect(), 1.0);
    float arc = 0.5 + 0.5 * cos(length(offset) * 29.0 + c.t * 2.8);
    float floor_light = exp_flow_bands(c.b_uv, vec2(-0.2, 1.0), c.m.g, 23.0, c.t * 2.36);
    vec3 fresh = vec3(1.0, 0.38, 0.06) * c.m.b * arc * arc * (0.11 + 0.18 * u_slow.y)
        + vec3(1.0, 0.77, 0.51) * floor_light * (0.06 + 0.08 * u_slow.x);
    return realm_trail(fresh, prev_at(c.p, 0.77), 0.77);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    vec3 base = textureLod(u_backdrop, c.b_uv, 0.0).rgb;
    float sweep = exp_sweep(c.b_uv, c.m.b, c.t * 0.11, 0.13);
    vec3 fx = vec3(1.0, 0.63, 0.23) * sweep * (0.12 + 0.12 * u_slow.z);
    vec3 lit = realm_compose(c, base, fx, vec3(1.0, 0.64, 0.28), 0.04, 0.0, 0.24, 0.23);
    // Keep reflected light on visible surfaces. The gate is drawn separately.
    return mix(base, lit, smoothstep(0.0, 0.12, luma(base)));
}
