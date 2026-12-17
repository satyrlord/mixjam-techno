// Blue Shoal. Adapted from gokayfem/glsl-studies (MIT).
// coupled/lib/09_a_shoal_lighting_up_a_night_sea.glsl

const float T = 6.283185307;
float sat(float a) {
    return clamp(a, 0.0, 1.0);
}
float sq(float x) {
    return x * x;
}
float h(vec2 p) {
    uvec2 q = floatBitsToUint(p + 321.0);
    uint a = q.x * 1597334677u + q.y * 3812015801u;
    a = (a ^ (a >> 16)) * 2246822519u;
    a = (a ^ (a >> 13)) * 3266489917u;
    return float(a ^ (a >> 16)) * 2.3283064e-10;
}

float noise(vec2 p) {
    vec2 i = floor(p), f = p - i;
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(h(i), h(i + vec2(1, 0)), f.x), mix(h(i + vec2(0, 1)), h(i + 1.0), f.x), f.y);
}

float water(vec2 p) {
    mat2 m = mat2(1.85, 1.13, -1.13, 1.85);
    return 0.51 * noise(p) + 0.27 * noise(m * p) + 0.15 * noise(m * m * p) +
           0.07 * noise(m * m * m * p);
}

float t, px;
vec2 tide;
float disk(vec2 p, float r, float aa) {
    return 1.0 - smoothstep(r - aa, r + aa, length(p));
}
vec3 fish(vec3 bg, vec2 p, float id, float beat, float aa, float light) {
    float x = 0.49 - p.x;
    float u = sat(x / 0.84);
    float bank = sin(id * 54.0 + t + sin(beat) * 0.19);
    float y = p.y / (0.89 + 0.11 * bank + 0.085 * sin(id * 193.0)) -
              (0.004 + 0.053 * u * u * u) * sin(beat - 5.6 * x) + 0.014 * sq(2.0 * u - 1.0);
    float a = sqrt(max(0.0, u * (1.0 - u)));
    float r = 0.209 * a * (1.18 - 0.75 * u) + 0.024 * smoothstep(0.58, 0.82, u);
    float d = max(abs(y) - r, max(-x, x - 0.848));
    float v = abs(y);
    float tail =
        max(max(0.775 + 1.52 * v - x, x - 0.884 - 1.14 * v - 0.014 * sin(v * 32.0)), v - 0.126);
    tail = max(tail, x - 1.008 - 0.016 * sin(beat));
    float dorsal = max(max(0.393 + (y - 0.072) * 0.55 - x, x - 0.634 + 1.04 * y),
                       y - 0.137 - 0.013 * bank + 0.015 * sin(x * 32.0));
    dorsal = max(dorsal, 0.041 - y);
    float fin =
        min(tail, min(dorsal, max(abs(x - 0.686 + y * 0.63) - 0.064, abs(y + 0.041) - 0.018)));
    float rays = x > 0.76 ? sin(42.0 * polar_angle(vec2(max(0.001, x - 0.785), v)))
                          : sin(x * 291.0 - y * 154.0);
    vec3 membrane =
        vec3(0.038, 0.19, 0.235) * light * (0.56 + 0.29 * rays + 0.65 * exp(-abs(fin) * 125.0));
    if (x > 0.77) {
        membrane = vec3(0.009, 0.043, 0.062) * light * (0.75 + 0.47 * rays) +
                   vec3(0.07, 0.31, 0.42) * exp(-abs(tail) * 156.0);
    }
    bg = mix(bg, membrane,
             (x > 0.77 ? 0.91 + 0.065 * rays : 0.57 + 0.21 * rays) *
                 (1.0 - smoothstep(-aa, aa, fin)));
    if (d > aa) {
        return bg;
    }
    float n = clamp(y / max(0.001, r), -1.0, 1.0);
    float roll = sin(id * 54.0 + t + 3.0 * x + sin(beat) * 0.19);
    float g = x - 0.216 + 4.9 * y * y + 0.012 * sin(36.0 * y);
    vec2 st = vec2(x * 55.0, n * 6.0);
    st.x += 0.5 * floor(st.y);
    vec2 tile = fract(st) - 0.5;
    float scaleEdge = exp(-sq(11.0 * (length(tile * vec2(0.86, 1.0)) - 0.435)));
    float sc = h(floor(st) + id);
    sc += 0.31 * scaleEdge * smoothstep(0.19, 0.26, x);
    float f = n + 0.26 * roll + 0.08 * sin(beat - 6.0 * x) + 0.16 * (sc - 0.5);
    vec3 body = mix(vec3(0.075, 0.17, 0.21), vec3(0.004, 0.032, 0.055), smoothstep(0.05, 0.52, f));
    body *= 0.34 + 0.66 * sqrt(max(0.0, 1.0 - n * n));
    body += vec3(0.65, 0.92, 1.0) * (0.4 + sc) * exp(-sq((f + 0.11) * 6.0)) *
            (0.07 + 1.3 * sq(sat(roll + 0.35)));
    body += vec3(0.036, 0.22, 0.29) * (0.63 + 0.37 * bank) * exp(-sq((n - 0.88) * 9.0));
    body *= 1.0 - 0.78 * disk(vec2((fract(x * 21.0) - 0.5) / 21.0, y - 0.019), 0.009, aa) *
                      smoothstep(0.23, 0.28, x);
    body *= 1.0 - 0.74 * exp(-sq(g * 184.0));
    body += vec3(0.052, 0.105, 0.12) * exp(-sq((g + 0.011) * 138.0));
    float pec = max(max(0.216 - x, x - 0.39),
                    abs(y + 0.023 + 0.23 * (x - 0.22)) - 0.015 + 0.068 * (x - 0.22));
    body = mix(body, vec3(0.029, 0.07, 0.087) * (0.85 + 0.42 * sin(480.0 * y + 105.0 * x)),
               0.77 * (1.0 - smoothstep(-aa, aa, pec)));
    body += vec3(0.06, 0.17, 0.23) * exp(-sq((n + 0.94) * 13.0));
    body *= 0.78 + 0.22 * noise(vec2(x * 83.0, n * 15.0) + id);
    if (g < 0.0) {
        body += vec3(0.14, 0.18, 0.16) * exp(-sq(31.0 * (g + 0.048))) * exp(-sq(y * 22.0));
        body *= 1.0 -
                0.8 * exp(-sq((y + 0.007 + 0.19 * x) * 220.0)) * (1.0 - smoothstep(0.06, 0.11, x));
        vec2 e = vec2(x - 0.104, y - 0.012);
        body = mix(body, vec3(0.175, 0.16, 0.092) * (0.7 + 10.0 * e.y), disk(e, 0.030, aa));
        body = mix(body, vec3(0.001, 0.004, 0.009), disk(e, 0.021, aa));
        body += disk(e + vec2(0.009, -0.013), 0.005, aa) * vec3(0.6, 0.92, 1.0);
        body += vec3(0.07, 0.13, 0.15) * exp(-sq((length(e) - 0.025) * 250.0)) * sat(e.y * 50.0);
        body *= 0.91 + 0.09 * sin(115.0 * g + sin(y * 100.0));
    }
    body *= light * (0.53 + 0.47 * sat(0.65 + bank));
    body += vec3(0.004, 0.043, 0.075) * smoothstep(0.44, 0.9, x) * (1.0 - n * 0.85) *
            (1.0 - (0.42 * u_band_energy.x + 0.13 * u_slow.w));
    return mix(bg, body, 1.0 - smoothstep(-aa, aa, d));
}

vec3 scene() {
    t = T * fract((u_time / 6.0 + 0.116667));
    tide = vec2(cos(t), sin(t));

    px = 1.0 / (u_resolution.y);
    vec2 p = (gl_FragCoord.xy - 0.5 * u_resolution) * px;

    float sun = -0.31;
    float z = max(0.045, 0.65 - p.y);
    vec2 s = vec2(p.x / z, 1.0 / z);
    float caustic = 0.0;
    if (p.y > 0.143) {
        float swell = water(s * vec2(3.0, 6.0) + tide * 0.55);
        float rip = water(s * vec2(14.0, 32.0) + swell * 6.0 - tide);

        caustic =
            smoothstep(0.19, 0.57, p.y + 0.09 * (swell - 0.5)) * sq(rip) * (0.2 + 2.0 * swell);
    }
    float shafts = noise(vec2((p.x - sun) / (0.96 - p.y) * 15.0, 1.0) + 0.24 * tide);
    float lamp = exp(-3.0 * length((p - vec2(sun, 0.54)) * vec2(1.24, 1.0)));
    vec3 key = vec3(0.24, 0.66, 1.0);
    vec3 c =
        vec3(0.001, 0.004, 0.012) + key * (0.24 + 0.76 * shafts) * lamp * (0.16 + caustic * 3.6);
    vec2 drift = p * vec2(21.0, 58.0) + 0.7 * tide;
    float fog = water(drift + 4.0 * water(drift * 0.33 - tide));
    float fleck = h(floor(p * 870.0 + tide * 10.0));
    float glow = 1.0 - 0.97 * (0.42 * u_band_energy.x + 0.13 * u_slow.w);
    for (int j = 0; j < 15; j++) {
        float l = float(j), depth = l / 14.0;
        float size = 0.052 + 0.218 * depth * depth;
        float count = floor(1.65 / (size * 1.34));
        float stepX = 1.65 / count;
        float offset = h(vec2(l, 19.0));
        float k = (p.x - 1.65 * t / T) / stepX + offset * count;
        float cell = floor(k);
        float wave = 4.5 * p.x - 0.58 * sin(t) + offset * 0.57;
        float amp = 0.112 + 0.065 * offset;
        float center = amp * sin(wave) + 0.19 * p.x - 0.055 + (0.48 - offset) * 0.38;
        float slope = amp * 4.5 * cos(wave) + 0.19;
        float m = inversesqrt(1.0 + slope * slope);
        float b = (p.y - center) * m / size;
        // Reject the entire stream outside the excursion of any body or wake.
        if (abs(b) > 1.54) {
            continue;
        }
        for (int i = -1; i <= 2; i++) {
            float a = cell + float(i);
            vec2 seed = vec2(mod(a, count), l);
            float id = h(seed), rnd = h(seed + 13.0);
            float dx = (k - a - 0.24 - 0.52 * id) * stepX;
            float dy = b - (rnd - 0.5) * 1.52 - 0.15 * sin(t + id * 23.0);
            float X = dx / (m * size) + slope * dy;
            if (X < -3.6 || X > 0.66 || abs(dy) > 0.62) {
                continue;
            }
            float pitch =
                -0.58 * cos(t) * amp * cos(wave) / 0.55 + 0.11 * cos(t + id * 23.0) * size / 0.26;
            float side = dy - X * pitch * (1.0 - smoothstep(0.45, 1.3, abs(X)));
            float beat = floor(13.0 - 6.0 * depth + id * 3.0) * t + id * 63.0;
            float scale = 0.79 + 0.29 * h(seed + 28.0);
            float age = max(0.0, -X - 0.33 * scale);
            float w = 0.043 + 0.115 * age;
            float eddy =
                side + 0.053 * sin(beat - 4.9 - age * 10.0) + (fog - 0.5) * (0.17 + 0.59 * age);
            float energy = (1.0 - smoothstep(1.7, 2.23, a - k + 0.24 + 0.52 * id)) *
                           (1.0 - smoothstep(0.4, 0.62, abs(dy))) * exp(-age * 2.15) *
                           smoothstep(0.04, 0.49, -X) * (0.12 + id) * (0.08 + 0.67 * depth) *
                           (0.82 + abs(slope));
            float trail = exp(-sq(eddy / w)) * (0.14 + fog * fog * 1.8 + 4.0 * sq(sq(sq(fleck))));
            c +=
                glow * energy *
                (vec3(0.009, 0.67, 1.08) * trail + vec3(0.002, 0.082, 0.235) * exp(-sq(dy / 0.30)));
            if (abs(X) < 0.61 && abs(side) < 0.235) {
                float light = (0.31 + depth * 0.61) * (0.21 + lamp + id * 0.55 + shafts * 0.42);
                vec3 shaded = fish(c, vec2(X, side) / scale, id, beat, px / (size * scale), light);
                c = mix(c, shaded, 0.58 + 0.42 * depth);
            }
        }
    }
    // Suspended marine snow, with a softer near-camera layer.
    for (int i = 0; i < 2; i++) {
        float f = float(i);
        vec2 q = p * (42.0 - 24.0 * f) + (0.18 + 0.12 * f) * tide;
        vec2 cell = floor(q);
        float seed = h(cell);
        float radius = length(fract(q) - 0.25 - 0.5 * vec2(seed, h(cell + 91.0)));
        c += vec3(0.058, 0.23, 0.34) * smoothstep(0.72, 1.0, seed) *
             exp(-sq(radius / (0.032 + 0.035 * f))) * (0.74 - 0.65 * f);
    }
    c = pow(tonemap(c), vec3(0.45455));

    return shutter(spectral_tint(c), prev_at(scene_pos(), 1.0));
}

vec3 comp() {
    return img(v_uv);
}
