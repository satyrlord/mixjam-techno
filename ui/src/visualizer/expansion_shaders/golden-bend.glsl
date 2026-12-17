// Golden Bend. Passing clouds open shafts of light on the meadow.

vec3 scene() {
    RealmCtx c = realm_ctx();
    float patch = exp_sweep(c.b_uv, c.m.b, c.t * 0.056, 0.28);
    float beams = realm_sunbeams(c.b_uv, c.t, c.e, 0.32, -0.22);
    vec3 fresh = vec3(1.0, 0.72, 0.29) * (patch * (0.12 + 0.16 * u_slow.y) + beams * 0.19);
    return realm_trail(fresh, prev_at(c.p, 0.80), 0.80);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    vec3 base = textureLod(u_backdrop, c.b_uv, 0.0).rgb;
    float rip = sin(c.b_uv.y * 143.0 + c.t * 2.1 + vnoise(c.b_uv * 21.0) * 5.0);
    vec3 stream = exp_river(c, c.m.g, rip, 0.0016 + 0.0011 * c.e, 0.71, base);
    vec3 haze = realm_depth_clouds_mist(c.p, c.b_uv, c.d, c.m.r, c.m.a, c.t, c.e,
        vec3(0.83, 0.93, 1.0), vec3(0.88, 0.77, 0.59), 0.17, 0.15);
    vec3 flecks = vec3(1.0, 0.83, 0.43) * exp_surf(c.b_uv, c.m.g, c.t, c.e) * 0.18;
    return realm_compose(c, base, stream + haze + flecks, vec3(0.84, 0.81, 0.68), 0.17, 0.32, 0.28, 0.32);
}
