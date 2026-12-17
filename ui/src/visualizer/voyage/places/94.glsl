// Blue Shoal. The rock arches sit below a blue surface, with a bright school
// sweeping through the channel and a second stream close to the camera.
// Fish and wake adapted from gokayfem/glsl-studies (MIT), coupled/lib/09.
vec4 reef_fish(vec4 col, vec2 q, float seed, float beat, float aa, float light) {
    float x = 0.48 - q.x;
    float u = clamp(x * 1.24, 0.0, 1.0);
    float y = q.y - 0.064 * u * u * sin(beat - 6.3 * x);
    float r = sqrt(max(0.0, u * (1.0 - u))) * (0.28 - 0.2 * u) + 0.015 * u;
    float side = max(abs(y) - r, max(-x, x - 0.81));
    float tail = max(abs(y) - 0.132, max(0.72 + 1.74 * abs(y) - x, x - 0.86 - 1.13 * abs(y)));
    float dorsal = max(abs(x - 0.43 + 0.65 * y) + 1.14 * y - 0.19, 0.04 - y);
    float fin = min(tail, dorsal);
    vec3 cyan = vec3(0.08, 0.73, 1.0);
    col = mix(col, vec4(cyan * (0.19 + 0.5 * place_glow(fin, 0.013)) * light, 1.0), fade_out(-aa, aa, fin));
    if (side > aa) {
        return col;
    }
    float n = clamp(y / max(0.01, r), -1.0, 1.0);
    float roll = sin(6.7 * seed + 0.32 * beat + 2.8 * x);
    float scales = hash21(vec2(53.0 * x, floor(n * 6.0)) + seed);
    float glint = place_glow(n - 0.21 * roll, 0.18 + 0.15 * scales);
    vec3 body = vec3(0.026, 0.13, 0.21) * (1.0 - 0.64 * n);
    body += vec3(0.61, 0.96, 1.0) * glint * (0.42 + 0.42 * scales) * (0.73 + 0.3 * roll);
    body += cyan * place_glow(n - 0.82, 0.15) * 0.37;
    body *= 1.0 - 0.75 * place_glow(x - 0.21 + 4.3 * y * y, 0.01);
    vec2 eye = vec2(x - 0.098, y - 0.012);
    body = mix(body, vec3(0.002, 0.016, 0.04), fade_out(0.024 - aa, 0.024 + aa, length(eye)));
    body += vec3(0.72, 0.94, 1.0) * place_glow(length(eye + vec2(0.012, -0.01)), 0.008);
    return mix(col, vec4(max(vec3(0.0), body) * light, 1.0), fade_out(-aa, aa, side));
}

vec4 detail(vec2 buv) {
    vec2 p = realm_bpos(buv);
    float t = u_time + 0.08 * u_band_phase.y;
    float depth = scene_depth(buv);
    float shaft = realm_fbm(vec2((p.x + 0.18) * 23.0 / (0.95 - p.y), t * 0.43));
    float lamp = exp(-2.51 * length(p - vec2(-0.18, 0.54))) * (0.43 + 1.04 * shaft);
    vec3 blue = vec3(0.12, 0.61, 1.0);
    vec4 col = vec4(0.0);
    vec2 gate = place_offset(buv, u_cam_gate);
    float open = smoothstep(0.055, 0.133, length(gate)) * fade_out(1.53, 3.36, u_cam.z);
    if (open <= 0.0) {
        return col;
    }
    // The camera push drives the bend so the ignition burst cannot jerk the fish.
    float lift = (0.023 + 0.12 * smoothstep(1.05, 2.2, u_cam.z)) * place_glow(gate.x, 0.27);
    float fleck = hash21(p * 700.0 + vec2(t * 3.2, 0.0));
    float wake = realm_fbm(p * vec2(23.0, 64.0) + 0.7 * t);
    for (int j = 0; j < 11; j++) {
        float lane = float(j);
        float near = lane * 0.1;
        float offset = hash11(13.0 + lane);
        float size = 0.043 + 0.138 * near * near;
        float step_x = size * 1.94;
        vec2 st = p + (near - 0.26) * u_parallax.xy;
        float wave = 4.3 * st.x - 0.67 * sin(t) + offset * 0.64;
        float center = 0.127 * sin(wave) + 0.15 * st.x + (offset - 0.56) * 0.32;
        float slope = 0.546 * cos(wave) + 0.15;
        center += lift;
        slope -= lift * 2.0 * gate.x / (0.27 * 0.27);
        float m = inversesqrt(1.0 + slope * slope);
        float y = (st.y - center) * m / size;
        if (abs(y) > 1.34) {
            continue;
        }
        float k = (st.x - (0.112 + 0.152 * near) * t) / step_x + 6.0 * offset;
        for (int i = -1; i <= 2; i++) {
            float cell = floor(k) + float(i);
            vec2 seed = hash22(vec2(cell, lane));
            float beat = t * (11.4 - 4.0 * near) + seed.y * 24.0;
            float b = y - (seed.x - 0.5) * 1.52 - 0.1 * sin(t + seed.y * 11.0);
            float x = (k - cell - 0.25 - seed.y * 0.5) * step_x / (size * m) + slope * b;
            if (x > 0.56 || x < -2.35 || abs(b) > 0.52) {
                continue;
            }
            float age = max(0.0, -x - 0.32);
            float ripple = b + 0.052 * sin(beat - 4.8 - age * 10.0) + (wake - 0.46) * (0.17 + 0.39 * age);
            float splash = place_glow(ripple, 0.039 + 0.097 * age) * (0.13 + wake * wake * 1.8 + pow(fleck, 9.0));
            float glow = smoothstep(0.1, 0.48, -x) * exp(-2.34 * age) * (0.4 + seed.x + 0.22 * u_slow.w);
            float light = (0.48 + 0.64 * near) * (0.47 + lamp + shaft * 0.46 + seed.y * 0.43);
            float visibility = open * mix(fade_out(0.29, 0.65, depth * u_has_depth), 1.0,
                                          smoothstep(0.03, 0.43, near));
            vec4 c = col;
            c.rgb += blue * glow * light * (0.61 * splash + 0.14 * place_glow(b, 0.31));
            if (abs(x) < 0.55 && abs(b) < 0.24) {
                float aa = 0.73 / (size * u_resolution.y * u_cam.z);
                c = reef_fish(c, vec2(x, b), seed.x, beat, aa, light);
            }
            col = mix(col, c, visibility * (0.53 + 0.47 * near));
        }
    }
    return col;
}

vec3 inhabit(vec2 uv, vec2 buv, vec3 base) {
    vec2 p = realm_bpos(buv);
    float t = u_time + 0.08 * u_band_phase.y;
    vec4 mask = textureLod(u_scene_mask, buv, 0.0);
    float depth = scene_depth(buv);
    vec2 surface = vec2(p.x, 1.0) / (0.71 - p.y);
    float swell = realm_fbm(surface * vec2(3.0, 7.0) - 0.31 * t);
    float caustic = realm_fbm(surface * vec2(18.0, 31.0) + 6.0 * swell + 0.7 * t);
    float shaft = realm_fbm(vec2((p.x + 0.18) * 23.0 / (0.95 - p.y), t * 0.43));
    float lamp = exp(-2.51 * length(p - vec2(-0.18, 0.54))) * (0.43 + 1.04 * shaft);
    vec3 blue = vec3(0.12, 0.61, 1.0);
    vec3 deep = vec3(0.003, 0.014, 0.053);
    float rock = luma(base) * luma(base) * (0.34 + 0.17 * shaft) * (1.0 - 0.81 * mask.g);
    vec3 col = deep + vec3(0.063, 0.63, 0.84) * rock;
    col += blue * lamp * (0.21 + 0.32 * shaft + 0.58 * mask.r * caustic);
    col += vec3(0.46, 0.94, 1.0) * lamp * caustic * caustic * smoothstep(0.16, 0.52, p.y);
    col += blue * (0.084 + 0.086 * u_slow.z) * place_glow(caustic - 0.51, 0.03) * rock;
    col += vec3(0.026, 0.14, 0.25) * (1.0 - depth);

    // The deeper lanes lose contrast to the backscatter in the water.
    vec4 fish = soft_detail(1.21) * 0.79;
    vec3 water = col + vec3(0.04, 0.061, 0.063) * base;
    return (water * (1.0 - fish.a) + fish.rgb) * mix(0.72, 1.0, vignette(uv));
}
