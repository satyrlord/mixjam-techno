// Sunstone Arch. Warm sandstone catches the low sun above a cool, snow-covered basin.
vec3 scene() {
    RealmCtx c = realm_ctx();
    float light = exp_sweep(c.b_uv, c.m.b, c.t * 0.026, 0.31);
    vec3 rock = vec3(1.0, 0.55, 0.22) * light * (0.044 + 0.064 * u_slow.y);
    vec3 snow = vec3(0.58, 0.78, 1.0) * c.m.g * (0.025 + 0.065 * u_slow.w);
    return realm_trail(rock + snow, prev_at(c.p, 0.78), 0.78);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    vec3 base = textureLod(u_backdrop, c.b_uv, 0.0).rgb;
    vec3 haze = realm_depth_clouds_mist(
        c.p, c.b_uv, c.d, c.m.r, c.m.a, c.t, c.e,
        vec3(0.85, 0.91, 1.0), vec3(0.67, 0.76, 0.94), 0.11, 0.12
    );
    // Keep detail in the brightest facets of the rim as the bass rises.
    float warmth = c.m.b * (1.0 - base.r) * (0.12 + 0.22 * c.e);
    vec3 fx = haze + vec3(1.0, 0.61, 0.27) * warmth;
    return realm_compose(c, base, fx, vec3(0.60, 0.76, 0.94), 0.14, 0.16, 0.24, 0.22);
}
