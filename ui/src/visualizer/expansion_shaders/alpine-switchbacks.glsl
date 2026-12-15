// Alpine Switchbacks. A soft glittering front passes over the snowfields.

vec3 scene() {
    RealmCtx c = realm_ctx();
    float crust = exp_flicker(c.b_uv, c.m.g, c.t, c.e, vec2(256.0, 144.0));
    float sweep = exp_sweep(c.b_uv, c.m.b, c.t * 0.075, 0.24);
    vec3 fresh = vec3(0.65, 0.83, 1.0) * (crust * 0.08 + sweep * (0.12 + 0.19 * u_slow.w));
    return realm_trail(fresh, prev_at(c.p, 0.73), 0.73);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    vec3 base = textureLod(u_backdrop, c.b_uv, 0.0).rgb;
    vec3 clouds = realm_depth_clouds_mist(c.p, c.b_uv, c.d, c.m.r, c.m.a, c.t, c.e,
        vec3(0.84, 0.94, 1.0), vec3(0.46, 0.68, 0.95), 0.19, 0.17);
    vec3 drift = depth_snow_layers(c.p, c.d, c.t, c.e, u_slow.x, 0.38, 0.21, vec2(28.1, 23.9));
    vec3 snow = vec3(0.86, 0.95, 1.0) * dot(drift, vec3(0.23, 0.39, 0.32));
    return realm_compose(c, base, clouds + snow, vec3(0.61, 0.79, 0.98), 0.16, 0.34, 0.18, 0.25);
}
