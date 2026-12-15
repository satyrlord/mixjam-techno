// Pine Passage. Dappled sunlight descends into the corridor between the pines.

vec3 scene() {
    RealmCtx c = realm_ctx();
    float shafts = realm_sunbeams(c.b_uv, c.t, c.e, 0.51, 0.12 * sin(c.t * 0.22));
    float glint = exp_flicker(c.b_uv, c.m.b, c.t, c.e, vec2(56.0, 38.0));
    vec3 fresh = vec3(1.0, 0.85, 0.46) * (shafts * 0.29 + glint * 0.16);
    return realm_trail(fresh, prev_at(c.p, 0.81), 0.81);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    vec3 base = textureLod(u_backdrop, c.b_uv, 0.0).rgb;
    base = exp_wind_sway(c.b_uv, c.m.g, c.t, c.e, base);
    vec3 pollen = depth_motes_far_mid(c.p, c.d, c.t, c.e,
        vec3(0.66, 0.92, 0.45), vec3(1.0, 0.86, 0.51), 194.3);
    vec3 haze = depth_sliced_mist(c.p, c.b_uv, c.d, c.m.a, c.t, c.e,
        vec3(0.35, 0.52, 0.26), vec3(0.75, 0.63, 0.41), 0.12, 0.11, 0.10);
    vec3 fx = haze + pollen * (0.18 + 0.38 * u_slow.w);
    return realm_compose(c, base, fx, vec3(0.68, 0.83, 0.54), 0.16, 0.31, 0.32, 0.38);
}
