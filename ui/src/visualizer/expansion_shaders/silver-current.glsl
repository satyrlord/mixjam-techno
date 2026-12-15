// Silver Current. Opposing light bands converge on the tunnel vanishing point.

vec3 scene() {
    RealmCtx c = realm_ctx();
    vec2 delta = (c.b_uv - vec2(0.50, 0.455)) * vec2(backdrop_aspect(), 1.0);
    float distance_phase = log(1.0 + 8.0 * length(delta)) * 14.0;
    float ceiling = 0.5 + 0.5 * cos(distance_phase + c.t * 3.6);
    float floor_light = 0.5 + 0.5 * cos(distance_phase + c.t * 3.6 - 0.68);
    vec3 fresh = vec3(0.25, 0.69, 1.0) * c.m.b * ceiling * ceiling * (0.15 + 0.20 * u_slow.w)
        + vec3(0.58, 0.48, 1.0) * c.m.g * floor_light * floor_light * (0.06 + 0.16 * u_slow.x);
    return realm_trail(fresh, prev_at(c.p, 0.79), 0.79);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    vec3 base = textureLod(u_backdrop, c.b_uv, 0.0).rgb;
    float arc = exp_sweep(c.b_uv, c.m.b, c.t * 0.14, 0.11);
    vec3 fx = vec3(0.57, 0.82, 1.0) * arc * (0.08 + 0.13 * u_slow.z);
    return realm_compose(c, base, fx, vec3(0.58, 0.74, 0.95), 0.06, 0.0, 0.30, 0.28);
}
