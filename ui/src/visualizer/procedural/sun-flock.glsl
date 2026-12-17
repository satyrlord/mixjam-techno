// Sun Flock. Adapted from octopus7/rustlab (MIT).
// sfxlab/effects/starling-flock/effect.wgsl

// Keep the faint red floor separate from the brighter studio used by the other sculptures.
vec3 dusk_floor(vec3 ro, vec3 rd) {
    vec3 c = vec3(0.002, 0.003, 0.009) + vec3(0.008, 0.010, 0.018) * exp(-7.0 * abs(rd.y));
    if (rd.y >= -0.0001) {
        return c;
    }
    vec2 p = ro.xz - rd.xz * ro.y / rd.y;
    return c + vec3(0.25, 0.053, 0.024) * exp(-dot(p, p) / (0.37 * 0.37)) *
                   (0.72 + 0.38 * td_noise3(vec3(p * 47.0, 1.0)));
}

vec4 facet(vec3 ro, vec3 rd, vec3 a, vec3 b, vec3 c, vec3 ink) {
    vec3 x = b - a;
    vec3 y = c - a;
    vec3 v = cross(rd, y);
    float det = dot(v, x);
    if (abs(det) < 0.000001) {
        return vec4(0.0, 0.0, 0.0, 10.0);
    }
    vec3 q = ro - a;
    float u = dot(q, v) / det;
    float w = dot(rd, cross(q, x)) / det;
    if (min(u, w) < 0.0 || u + w > 1.0) {
        return vec4(0.0, 0.0, 0.0, 10.0);
    }
    float depth = dot(y, cross(q, x)) / det;
    vec3 n = normalize(cross(x, y));
    float light = abs(dot(n, normalize(vec3(0.15, 0.61, 0.88))));
    float line = 1.0 - smoothstep(0.016, 0.092, min(min(u, w), 1.0 - u - w));
    return vec4(ink * (0.55 + 0.79 * light) + vec3(1.0, 0.63, 0.23) * line * 0.68, depth);
}

vec4 first(vec4 a, vec4 b) {
    return ((b.w < a.w) ? (b) : (a));
}

vec3 flock(float phase, float k, float t) {
    float lane = ((k >= 12.0) ? (1.0) : (-1.0));
    float a = phase + 0.071 * sin(1.4 * t + 2.98 * k);
    float twist = 2.0 * a + 0.65 * t;
    float r = 0.271 + lane * 0.068 * cos(twist) + 0.012 * sin(3.24 * k);
    vec2 u = td_polar(a) * r;
    vec2 v = rot(0.23 + 0.39 * sin(t * 0.75)) *
             vec2(u.y, 0.114 * lane * sin(twist) + 0.031 * cos(5.31 * k));
    return vec3(u.x, v);
}

vec4 bird(vec3 o, vec3 d, float k, float t, float scale) {
    vec3 tip = vec3(0.0, 0.08, 0.86) * scale;
    vec3 tail = vec3(0.0, 0.0, -0.57) * scale;
    vec3 ridge = vec3(0.0, 0.17, 0.31) * scale;
    float fold = 0.88 * sin(13.7 * t + 2.5 * k);
    vec3 color = mix(((k >= 12.0) ? (vec3(0.99, 0.39, 0.045)) : (vec3(0.41, 0.022, 0.23))),
                     vec3(1.0, 0.64, 0.16), 0.52 * td_hash21(vec2(k, 9.8)));
    vec4 hit = vec4(0.0, 0.0, 0.0, 10.0);
    for (int j = 0; j < 2; j++) {
        float side = ((j == 0) ? (1.0) : (-1.0));
        vec3 shoulder = vec3(0.14 * side, -0.042, 0.01) * scale;
        vec3 wrist = vec3(0.62 * side * cos(fold), 0.62 * sin(fold), 0.32) * scale;
        vec3 outer =
            wrist + vec3(0.51 * side * cos(fold - 0.41), 0.51 * sin(fold - 0.41), -0.68) * scale;
        vec3 rear = vec3(0.39 * side, -0.024, -1.05) * scale;
        hit = first(hit, facet(o, d, tip, shoulder, ridge, color));
        hit = first(hit, facet(o, d, shoulder, ridge, tail, color));
        hit = first(hit, facet(o, d, tail, ridge, wrist, color));
        hit = first(hit, facet(o, d, wrist, outer, tail, color * 0.66));
        hit = first(hit, facet(o, d, tail, rear, shoulder, color * 0.77));
    }
    return hit;
}

vec3 flock_light(vec3 ro, vec3 rd, float time) {
    vec3 o = ro - TD_CENTER - vec3(0.0, 0.036, 0.0);
    vec3 d = rd;
    float r = td_ray(o, d);
    vec3 color = vec3(1.0, 0.128, 0.074);
    float pulse = 0.5 + 0.5 * sin(time * 4.0);
    vec3 col = 0.12 * dusk_floor(ro, rd);
    col += color * 0.74 * td_glow(r, 0.042 + 0.017 * pulse);
    col += vec3(1.0, 0.81, 0.33) * td_star(-o, d, 0.018 + 0.005 * pulse);
    vec4 result = vec4(col, 9.0);
    vec3 haze = vec3(0.0);
    for (int i = 0; i < 24; i++) {
        float k = float(i);
        float seed = td_hash21(vec2(k, 4.1));
        float scale = 0.031 + 0.035 * seed;
        float phase = 1.37 * time + k * TAU / 12.0 + ((k >= 12.0) ? (0.27) : (0.0));
        vec3 p = flock(phase, k, time);
        vec3 offset = o - p;
        float delta = td_ray(offset, d);
        if (delta > 2.11 * scale) {
            continue;
        }
        vec3 velocity = flock(phase + 0.017, k, time + 0.011) - p;
        vec3 z = normalize(velocity);
        vec3 x = normalize(cross(vec3(0.0, 1.0, 0.0), z));
        vec3 y = cross(z, x);
        mat3 orient = transpose(mat3(x, y, z));
        vec4 hit = bird(orient * offset, orient * d, k, time, scale);
        if (r > 0.039 || hit.w < dot(-o, d)) {
            result = first(result, hit);
        }
        vec3 trail = td_trail(o, d, p - z * scale * 0.38, p - z * scale * 1.61);
        haze += color * td_glow(delta, 0.42 * scale) * 0.27 *
                (1.0 - smoothstep(0.87, 2.10, delta / scale));
        haze += vec3(1.0, 0.49, 0.12) * td_glow(trail.x, 0.0026) * (1.0 - trail.y) * 0.86;
    }
    for (int lane = 0; lane < 2; lane++) {
        float k = float(lane) * 12.0;
        vec3 ink = ((lane == 1) ? (vec3(1.0, 0.55, 0.10)) : (vec3(0.83, 0.068, 0.28)));
        vec3 prev = flock(0.0, k, time);
        for (int i = 1; i <= 78; i++) {
            float a = TAU * float(i) / 78.0;
            vec3 next = flock(a, k, time);
            vec3 s = td_trail(o, d, prev, next);
            prev = next;
            if (s.x > 0.037 || s.z > result.w) {
                continue;
            }
            float u = a - (1.0 - s.y) * TAU / 78.0;
            float glint = pow(0.5 + 0.5 * cos(12.0 * (u - 1.37 * time) - k * 0.27), 7.0);
            haze += ink * td_glow(s.x, 0.0015) * (0.21 + 0.42 * glint);
        }
    }
    return result.rgb + haze;
}

vec3 effect_main(vec3 ro, vec3 rd, float time) {
    vec3 delta = 0.23 * (dFdx(rd) - dFdy(rd));
    return 0.5 * (flock_light(ro, normalize(rd + delta), time) +
                  flock_light(ro, normalize(rd - delta), time));
}

vec3 scene() {
    float yaw = 0.18 * sin(u_time * 0.28) + 0.075 * (u_band_energy.y - 0.35);
    float pitch = 0.21 + 0.06 * cos(u_time * 0.21);
    float dist = 1.48 - 0.038 * u_band_energy.x - 0.016 * kick();
    vec3 ro, rd;
    td_camera(scene_pos(), yaw, pitch, dist, 1.72, ro, rd);
    float t = u_time + u_band_phase.y * 0.08;
    vec3 color = sculpture_light(effect_main(ro, rd, t));
    return shutter(color, prev_at(scene_pos(), 1.0));
}

vec3 comp() {
    return img(v_uv);
}
