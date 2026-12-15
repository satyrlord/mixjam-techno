// Corona Arch. Low sun filters through windblown dust inside the natural opening.

vec3 scene() {
    RealmCtx c = realm_ctx();
    float shaft = exp_flow_bands(c.b_uv, vec2(0.64, -1.0), c.m.b, 15.0, c.t * 0.78);
    vec3 fresh = vec3(1.0, 0.52, 0.17) * (shaft * 0.23 + realm_rim_shimmer(c, 0.83, 9.0) * 0.14);
    return realm_trail(fresh, prev_at(c.p, 0.85), 0.85);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    vec3 base = textureLod(u_backdrop, c.b_uv, 0.0).rgb;
    vec3 dust = depth_motes_far_mid(c.p, c.d, c.t, c.e,
        vec3(0.93, 0.48, 0.18), vec3(1.0, 0.83, 0.46), 213.7);
    vec3 air = depth_sliced_mist(c.p, c.b_uv, c.d, c.m.a, c.t, c.e,
        vec3(0.75, 0.32, 0.18), vec3(0.96, 0.60, 0.28), 0.14, 0.17, 0.15);
    vec3 fx = air + dust * c.m.g * (0.32 + 0.43 * u_slow.z);
    return realm_compose(c, base, fx, vec3(1.0, 0.64, 0.37), 0.17, 0.14, 0.31, 0.36);
}
