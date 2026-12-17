// Effects shared by the expansion landscapes. They extend the realm helpers.

// Slanted rain sheets in screen space, two depths, hidden behind near ground.
float exp_rain(vec2 p, float scene_d, float t, float density) {
    float acc = 0.0;
    for (int i = 0; i < 2; i++) {
        float fi = float(i);
        float scale = 58.0 + 46.0 * fi;
        vec2 q = vec2(p.x + p.y * 0.16, p.y) * vec2(scale, scale * 0.085);
        q.y += t * (9.5 + 4.0 * fi);
        float col = floor(q.x);
        q.y += hash11(col * 17.3 + fi * 91.0) * 37.0;
        vec2 cell = vec2(col, floor(q.y));
        float h = hash21(cell + 3.7);
        float across = fade_out(0.04, 0.22, abs(fract(q.x) - 0.5));
        float along = fade_out(0.10, 0.50, abs(fract(q.y) - 0.5));
        float hidden = 1.0 - 0.5 * smoothstep(0.55, 0.92, scene_d) * fi;
        acc += step(1.0 - density, h) * across * along * hidden * (0.55 - 0.18 * fi);
    }
    return acc;
}

// Wind bends grass and leaves: the sample point sways where the mask allows.
vec3 exp_wind_sway(vec2 b_uv, float sway_m, float t, float e, vec3 base_srgb) {
    if (sway_m < 0.01) {
        return base_srgb;
    }
    float gust = vnoise(vec2(b_uv.x * 3.2 - t * 0.55, b_uv.y * 2.1));
    float wave = sin(b_uv.x * 38.0 - t * 2.3 + gust * 5.0) * 0.65
        + sin(b_uv.x * 71.0 + b_uv.y * 23.0 - t * 3.1) * 0.35;
    float reach = (0.0014 + 0.0022 * e) * (0.45 + gust) * sway_m;
    vec2 uv = clamp(b_uv + vec2(wave * reach, wave * reach * 0.22), vec2(0.002), vec2(0.998));
    float safe = smoothstep(0.15, 0.60, textureLod(u_scene_mask, uv, 0.0).g);
    return mix(base_srgb, textureLod(u_backdrop, mix(b_uv, uv, safe), 0.0).rgb, sway_m);
}

// Flames and lanterns: each patch of the mask breathes on its own slow noise.
float exp_flicker(vec2 b_uv, float mask_w, float t, float e, vec2 grid) {
    if (mask_w < 0.01) {
        return 0.0;
    }
    vec2 id = floor(b_uv * grid);
    float h = hash21(id + 11.0);
    float n = vnoise(vec2(t * (2.6 + 2.2 * h), h * 41.0));
    float slow = 0.5 + 0.5 * sin(t * (0.9 + h) + h * 30.0);
    return mask_w * (0.30 + 0.48 * n + 0.22 * slow) * (0.55 + 0.45 * e + 0.25 * u_slow.x);
}

// Light that travels along `dir` over the mask, as traffic or a moving stair.
float exp_flow_bands(vec2 b_uv, vec2 dir, float mask_w, float freq, float phase) {
    if (mask_w < 0.01) {
        return 0.0;
    }
    float along = dot((b_uv - 0.5) * vec2(backdrop_aspect(), 1.0), normalize(dir));
    float band = 0.5 + 0.5 * cos(along * freq - phase);
    return mask_w * band * band * band;
}

// White water: foam on the mask surges with the bass and boils between surges.
float exp_surf(vec2 b_uv, float foam_m, float t, float e) {
    if (foam_m < 0.01) {
        return 0.0;
    }
    float boil = realm_fbm(vec2(b_uv.x * 34.0 + t * 0.7, b_uv.y * 46.0 - t * 1.6));
    float swell = 0.5 + 0.5 * sin(b_uv.x * 7.0 - t * 1.3 + realm_fbm(b_uv * 5.0) * 4.0);
    float surge = swell * swell * (0.35 + 0.65 * clamp(u_slow.x + 0.6 * u_punch.x, 0.0, 1.0));
    return foam_m * smoothstep(0.34, 0.80, boil) * (0.35 + 0.65 * surge) * (0.60 + 0.40 * e);
}

// A soft search beam that crosses the frame and lights only the mask.
float exp_sweep(vec2 b_uv, float mask_w, float phase, float width) {
    float cycle = fract(phase);
    float x = cycle * 1.5 - 0.25;
    float d = (b_uv.x + (b_uv.y - 0.5) * 0.25 - x) / width;
    // Wide beams still touch the corners when the sweep wraps.
    float envelope = smoothstep(0.0, 0.12, min(cycle, 1.0 - cycle));
    return mask_w * envelope * exp(-d * d);
}

// Keep ripples inside the water mask, including at the far end of each sample.
vec3 exp_river(RealmCtx c, float rain_mask, float ripple, float amplitude, float strength, inout vec3 base) {
    if (c.m.g < 0.01) {
        return vec3(0.0);
    }
    vec2 wave = vec2(ripple, 0.0);
    vec2 uv = clamp(c.b_uv + wave * amplitude * c.m.g, vec2(0.002), vec2(0.998));
    vec3 rain = rain_mirror(c.b_uv, rain_mask, 1, uv);
    float wet = smoothstep(0.12, 0.58, textureLod(u_scene_mask, uv, 0.0).g);
    base = mix(base, textureLod(u_backdrop, uv, 0.0).rgb, wet * c.m.g * strength);
    return rain + portal_water_reflection(c.b_uv, c.m.g, wave * 0.05, c.t, c.e);
}
