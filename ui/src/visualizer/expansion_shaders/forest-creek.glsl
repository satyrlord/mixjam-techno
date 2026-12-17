// Mossy Creek: rippling woodland brook, dappled canopy sunbeams, and glowing forest motes.

vec3 scene() {
    RealmCtx c = realm_ctx();
    float flow = exp_surf(c.b_uv, c.m.g, c.t * 0.85, c.e);
    float moss = c.m.b * (0.16 + 0.36 * clamp(u_slow.y + u_punch.y * 0.4, 0.0, 1.0));
    vec3 fresh = vec3(0.46, 0.86, 0.62) * (flow * 0.20 + moss * 0.14);
    return realm_trail(fresh, prev_at(c.p, 0.80), 0.80);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    vec3 base_srgb = textureLod(u_backdrop, c.b_uv, 0.0).rgb;

    float rip = sin(c.b_uv.y * 120.0 - c.t * 2.4 + vnoise(c.b_uv * 18.0 + vec2(0.0, c.t * 0.6)) * 4.5);
    vec3 reflection = exp_river(c, c.m.g, rip, 0.0011 + 0.0014 * c.e, 0.72, base_srgb);

    float flow = exp_surf(c.b_uv, c.m.g, c.t * 0.85, c.e);
    float rays = realm_sunbeams(c.b_uv, c.t, c.e, 0.42, 0.24 + sin(c.t * 0.16) * 0.14);
    vec3 mist = depth_sliced_mist(
        c.p, c.b_uv, c.d, c.m.a, c.t, c.e,
        vec3(0.76, 0.88, 0.78), vec3(0.56, 0.74, 0.58),
        0.18, 0.18, 0.22
    );
    vec3 motes = depth_motes_far_mid(
        c.p, c.d, c.t, c.e,
        vec3(0.62, 0.96, 0.54), vec3(0.92, 1.00, 0.72), 61.3
    );

    vec3 fx = vec3(0.70, 0.92, 0.84) * (flow * 0.26)
        + vec3(0.84, 0.96, 0.74) * (rays * (0.18 + 0.16 * c.e))
        + vec3(0.50, 0.86, 0.42) * (c.m.b * (0.07 + 0.10 * u_slow.y))
        + reflection
        + mist
        + motes * (0.28 + 0.22 * u_slow.w);

    return realm_compose(
        c,
        base_srgb,
        fx,
        vec3(0.72, 0.86, 0.74),
        0.18,
        0.24,
        0.30,
        0.36
    );
}
