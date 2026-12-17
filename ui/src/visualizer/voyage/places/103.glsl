// Sun Flock. Two formations climb and bank around a sun above the mesas.
vec2 sun_path(float a, float lane, float t) {
    vec2 path = vec2(cos(a), sin(a));
    float twist = cos(2.0 * a + 0.41 * t);
    path *= vec2(0.332, 0.14) + lane * vec2(0.052, 0.037) * twist;
    path.y += 0.024 * sin(3.0 * a + 0.48 * t);
    return rot(0.18 * sin(0.58 * t) + 0.16 * lane) * path;
}

vec3 sun_bird(vec2 q, float id, float t, vec3 tint, float aa) {
    float flap = sin(t * 11.6 + 7.1 * id);
    float wing = abs(q.y);
    float fold = flap * 0.19 * sign(q.y);
    float span = 0.86 + 0.16 * cos(flap * 2.4);
    float wrist = 0.46 * span;
    float leading = 0.55 - 0.84 * wing + fold;
    float trailing = -0.22 + 0.52 * wing;
    float outer = max(0.0, wing - wrist);
    float shape = min(leading - q.x - 0.51 * outer, q.x - trailing + (1.66 - fold) * outer);
    float body = 0.117 - abs(q.y) - 0.18 * abs(q.x + 0.07);
    float edge = max(body, min(shape, span - wing));
    float glint = place_glow(q.x - leading + 0.48 * outer, 0.05 + aa);
    vec3 col = tint * (0.68 + 0.26 * flap * sign(q.y));
    col *= 1.0 - 0.26 * smoothstep(wrist, wrist + aa, wing);
    col += vec3(1.0, 0.82, 0.39) * (glint + 0.51 * place_glow(edge, 0.052 + aa));
    return col * smoothstep(-aa, aa, edge);
}

vec4 detail(vec2 buv) {
    if (textureLod(u_scene_mask, buv, 0.0).r < 0.01) return vec4(0.0);
    vec2 p = place_offset(buv - 0.44 * u_parallax.xy, vec2(0.502, 0.71));
    float t = u_time * 0.73 + u_band_phase.y * 0.09;
    float r = length(p);
    vec3 col = vec3(1.0, 0.19, 0.045) * exp(-6.5 * r) * (0.86 + 0.32 * u_band_energy.x);
    col += vec3(1.0, 0.84, 0.48) * place_glow(r, 0.051);
    col += vec3(1.0, 0.65, 0.21) * (place_glow(p.y, 0.002) + place_glow(p.x, 0.0015))
        * exp(-7.3 * r) * 0.32;
    float px = 0.7 / (u_resolution.y * u_cam.z);
    for (int i = 0; i < 24; i++) {
        float id = float(i);
        float lane = i < 12 ? -1.0 : 1.0;
        float a = t * 1.19 + id * (TAU / 12.0) + lane * 0.14 + 0.037 * sin(7.7 * id + t);
        vec2 pos = sun_path(a, lane, t);
        vec2 offset = p - pos;
        float size = (0.022 + 0.010 * hash11(id)) * (1.0 - 0.33 * sin(a));
        vec3 tint = lane > 0.0 ? vec3(1.0, 0.56, 0.19) : vec3(1.0, 0.26, 0.29);
        vec2 next = sun_path(a - 0.25, lane, t);
        float trail = sd_segment(p, pos, next);
        col += tint * place_glow(trail, 0.0014) * max(0.0, 1.0 - 12.0 * length(offset)) * 0.33;
        float d = length(offset) / size;
        if (d < 2.7) {
            vec2 tangent = sun_path(a + 0.015, lane, t) - pos;
            vec2 dir = tangent / max(length(tangent), 0.00001);
            vec2 bird = vec2(dot(offset, dir), dot(offset, vec2(-dir.y, dir.x))) / size;
            col += tint * place_glow(d, 1.14) * (0.10 + u_band_energy.z * 0.12);
            col += sun_bird(bird, id, t, tint, px / size);
        }
    }
    return vec4(1.0 - exp(-col), 1.0);
}

vec3 inhabit(vec2 uv, vec2 buv, vec3 base) {
    vec4 mask = textureLod(u_scene_mask, buv, 0.0);
    float sky = smoothstep(0.09, 0.62, mask.r) * fade_out(0.07, 0.22, scene_depth(buv) * u_has_depth);
    vec3 dusk = base * mix(vec3(0.52, 0.40, 0.52), vec3(0.37, 0.26, 0.36), mask.r);
    dusk += vec3(0.048, 0.008, 0.074) * mask.r;
    vec3 flock = soft_detail(1.32).rgb;
    return dusk + (1.0 - dusk) * flock * sky * 0.79;
}
