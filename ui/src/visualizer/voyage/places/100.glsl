// Ember Passage. Twin braziers occupy the stone posts at the end of the bridge.
vec3 court_fire(vec2 p, float seed, float heat) {
    float t = u_time * 2.4 + seed;
    vec2 q = p / vec2(0.031, 0.141 + 0.055 * heat);
    float h = max(0.0, q.y);
    float rim = smoothstep(-0.035, 0.02, q.y + 0.016 * (1.0 - q.x * q.x));
    float wind = (0.25 * sin(t * 0.87 - 7.0 * h) + 0.31 * sin(1.7 * t - 5.0 * h)) * h;
    q.x += wind;
    vec2 field = q * vec2(1.9, 3.2) - vec2(seed, t);
    float drift = realm_fbm(field);
    float tongues = realm_fbm(field * 2.8 + drift * 3.0);
    float density = 1.07 - abs(q.x + (drift - 0.43) * (0.75 + h)) - h;
    density += (0.48 * drift + 0.52 * tongues - 0.46) * 2.25;
    vec3 flame = mix(vec3(1.0, 0.13, 0.01), vec3(1.0, 0.72, 0.09), smoothstep(0.0, 0.41, density));
    flame += vec3(0.0, 0.33, 0.7) * smoothstep(0.47, 0.85, density);
    float ember = smoothstep(0.86, 0.99, hash21(floor(field * 3.0)));
    float sparks = place_glow(length(fract(field * 3.0) - 0.5), 0.17) * ember;
    sparks *= place_glow(q.x, 1.38) * fade_out(0.3, 1.8, h);
    return rim * fade_out(1.72, 1.98, h)
        * (flame * smoothstep(-0.22, 0.12, density) + sparks * vec3(1.0, 0.44, 0.06));
}

vec4 detail(vec2 buv) {
    bool left = buv.x < 0.5;
    vec2 p = place_offset(buv, vec2(left ? 0.217 : 0.781, 0.342));
    float seed = left ? 11.6 : 32.8;
    float heat = 0.34 + 0.4 * u_band_energy.x + 0.26 * vnoise(vec2(u_time * 4.7, seed));
    vec4 mask = textureLod(u_scene_mask, buv, 0.0);
    vec3 col = vec3(0.0);
    vec3 gold = vec3(1.0, 0.34, 0.065);
    float spread = length((p - vec2(0.0, 0.06)) * vec2(1.0, 0.82));
    vec3 normal = surface_normal(surface_map(buv));
    float bounce = max(0.0, dot(normal, normalize(vec3(-p, 0.16))));
    col += gold * place_glow(spread, 0.23) * (0.15 + 0.23 * bounce) * heat;
    col += gold * place_glow(spread, 0.083) * (0.27 + heat * 0.23);
    if (abs(p.x) < 0.24 && p.y > -0.02 && p.y < 0.5) {
        col += court_fire(p, seed, heat) * vec3(1.37, 1.10, 0.71);
    }

    // The light pools turn inward across the wet stone, towards the gate.
    float ripple = vnoise(buv * vec2(37.0, 290.0) + u_time * 0.75);
    float d = abs(p.x) - (0.04 - p.y * 0.76) + 0.035 * (ripple - 0.5);
    float pool = place_glow(d, 0.10) * mask.g * (0.25 + 0.95 * ripple * ripple);
    col += gold * pool * heat * 0.63;
    vec2 gate = place_offset(buv, u_cam_gate);
    col += gold * place_glow(length(gate), 0.125) * (0.11 + 0.17 * heat);
    return vec4(1.0 - exp(-1.35 * col), 1.0);
}

vec3 inhabit(vec2 uv, vec2 buv, vec3 base) {
    vec3 room = base * vec3(0.72, 0.62, 0.58);
    vec3 fire = soft_detail(1.37).rgb;
    return room + (1.0 - room) * fire * 0.92;
}
