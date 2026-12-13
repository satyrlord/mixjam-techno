// Metro Escalator: ascending LED stair pulses, sleek metallic reflections, and vaulted station energy.

vec3 scene() {
    RealmCtx c = realm_ctx();
    float climb = exp_flow_bands(c.b_uv, vec2(0.0, 1.0), c.m.g, 28.0, c.t * 3.20);
    float rails = exp_flow_bands(c.b_uv, vec2(0.0, 1.0), c.m.b, 14.0, c.t * 2.10);
    vec3 fresh = vec3(0.48, 0.78, 1.00) * (climb * (0.24 + 0.36 * u_fast.x))
        + vec3(0.92, 0.96, 1.00) * (rails * (0.18 + 0.28 * u_fast.w));
    return realm_trail(fresh, prev_at(c.p, 0.76), 0.76);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    vec3 base_srgb = textureLod(u_backdrop, c.b_uv, 0.0).rgb;

    float climb = exp_flow_bands(c.b_uv, vec2(0.0, 1.0), c.m.g, 28.0, c.t * 3.20);
    float rails = exp_flow_bands(c.b_uv, vec2(0.0, 1.0), c.m.b, 14.0, c.t * 2.10);
    float sweep = exp_sweep(c.b_uv, c.m.b + c.m.r * 0.4, c.t * 0.14, 0.16);
    vec3 mist = depth_sliced_mist(
        c.p, c.b_uv, c.d, c.m.a, c.t, c.e,
        vec3(0.76, 0.84, 0.96), vec3(0.84, 0.90, 0.98),
        0.12, 0.14, 0.16
    );
    vec3 motes = depth_motes_far_mid(
        c.p, c.d, c.t, c.e,
        vec3(0.62, 0.86, 1.00), vec3(0.96, 0.98, 1.00), 137.2
    );

    vec3 fx = vec3(0.52, 0.82, 1.00) * (climb * (0.26 + 0.30 * c.e))
        + vec3(0.90, 0.95, 1.00) * (rails * (0.20 + 0.22 * u_slow.z) + sweep * 0.18)
        + mist
        + motes * 0.18;

    return realm_compose(
        c,
        base_srgb,
        fx,
        vec3(0.80, 0.86, 0.94),
        0.16,
        0.24,
        0.28,
        0.36
    );
}
