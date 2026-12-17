// Iris Reflex. Adapted from gokayfem/glsl-studies (MIT).
// animal/lib/01_human_iris_fibres_responding_to_pupil_dilation.glsl

// Hash adapted from David Hoskins, Hash without Sine. See CREDITS.md.

float pixel() {
    return 2.0 / min(u_resolution.x, u_resolution.y);
}
vec2 screen() {
    return (gl_FragCoord.xy - 0.5 * u_resolution) * pixel();
}
float sat(float x) {
    return clamp(x, 0.0, 1.0);
}
float hash(vec2 p) {
    vec3 q = fract(vec3(p.xyx) * vec3(0.1031, 0.1030, 0.0973));
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

float noise2(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x),
               mix(hash(i + vec2(0, 1)), hash(i + 1.0), f.x), f.y);
}

float fbm(vec2 p) {
    return 0.56 * noise2(p) + 0.28 * noise2(p * 2.07 + 11.0) + 0.16 * noise2(p * 4.13 - 5.0);
}

const float limbus = 0.91;
float periodicNoise(float angle, float cells, float radius) {
    float u = angle * cells / 6.2831853;
    vec2 id = vec2(mod(floor(u), cells), floor(radius));
    vec2 nextID = vec2(mod(id.x + 1.0, cells), id.y);
    vec2 f = vec2(fract(u), fract(radius));
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(id), hash(nextID), f.x),
               mix(hash(id + vec2(0, 1)), hash(nextID + vec2(0, 1)), f.x), f.y);
}

float sq(float x) {
    return x * x;
}
float bell(float x) {
    return exp(-x * x);
}
float pn(float a, float n, float y) {
    return periodicNoise(a, n, y) - 0.5;
}
float pore(vec2 p, float count, float seed) {
    float x = p.x * count / TAU, d = 3.0;
    for (int i = -1; i <= 1; i++) {
        float k = floor(x) + float(i);
        vec2 id = vec2(mod(k, count), seed);
        float u = (x - k - 0.15 - 0.7 * hash(id)) / (0.13 + 0.46 * hash(id + 11.0));
        float v = (p.y - 0.21 * pn(k * TAU / count, 17.0, seed) - 0.16 * (hash(id + 2.0) - 0.5)) /
                  (0.038 + 0.16 * hash(id + 5.0));
        d = min(d, length(vec2(u, v)) + 0.66 * smoothstep(0.5, 0.9, hash(id + 4.0)));
    }
    return d;
}

// A displaced network with two independent families of bridging fascicles.
vec4 layer(float a, float t, vec2 uv) {
    float broad = pn(a, 22.0, t * 3.0);
    float grain = fbm(uv * 85.0) - 0.5;
    float b = a + 0.057 * broad + 0.021 * pn(a, 49.0, 6.0 * t) + 0.008 * pn(a, 93.0, t * 14.0) +
              0.004 * grain;
    float y = t + 0.051 * pn(b, 66.0, t * 9.0) + 0.017 * pn(b, 133.0, t * 22.0) + 0.016 * grain;
    float collar =
        0.284 + 0.19 * pn(a, 16.0, 0.5) + 0.108 * pn(b, 43.0, 2.0) + 0.04 * pn(b, 97.0, 4.0);
    float h = y - collar;
    float d = pore(vec2(b + 0.009 * pn(a, 181.0, t * 8.0), y - 0.37), 37.0, 19.0) +
              0.43 * pn(b, 201.0, t * 19.0) + 0.52 * grain + 0.32 * pn(b, 111.0, t * 7.0);
    float hole = 1.0 - smoothstep(0.26, 1.16, d);
    float lip = bell((d - 0.93) * 4.0);
    float lace = bell(h * 40.0) + 0.45 * bell((h + 0.048 + 0.08 * broad) * 61.0);
    float strand = pn(b, 182.0, t * 5.2) + 0.51 * pn(b + 0.011 * broad, 334.0, 8.0 * y);
    float silk = pn(b + 0.005 * strand, 558.0, t * 11.0);
    float root = pn(a - 0.02 * pn(a, 29.0, t * 4.0), 112.0, t * 4.0);
    float mesh = smoothstep(-0.17, 0.37, strand + 0.42 * silk + 0.17 * broad);
    float fold = 0.0;
    for (int i = 0; i < 4; i++) {
        float j = float(i);
        float gap = t - 0.64 - 0.078 * j - 0.092 * pn(a, 8.0, j + 9.0) - 0.025 * pn(a, 32.0, j) -
                    0.009 * root - 0.007 * grain;
        fold += bell(gap * 87.0) * smoothstep(-0.09, 0.31, pn(a, 9.0, j * 5.0) + grain * 0.38);
    }
    float arc = pn(b + 0.032 * pn(a, 39.0, y * 6.0), 83.0, 5.0 * y) + 0.26 * pn(b, 214.0, y * 9.0);
    float cable = bell((arc - 0.05) * 8.0) * smoothstep(-0.4, 0.28, root + strand * 0.4);
    float bridge = bell((pn(b - 0.04 * broad, 135.0, t * 8.0) + 0.28 * grain) * 10.0) *
                   smoothstep(-0.26, 0.36, strand);
    // Slender superficial fibres arch over deeper discontinuities.
    float web = 0.0;
    for (int i = 0; i < 2; i++) {
        float j = float(i);
        float path = a + 0.046 * broad + 0.038 * pn(a, 37.0, 4.0 * t + j * 13.0) +
                     0.014 * pn(a, 88.0, 8.0 * t + j) + 0.004 * grain;
        float u = path * (197.0 + 52.0 * j) / TAU;
        float id = mod(floor(u), 197.0 + 52.0 * j);
        float offset = 0.21 + 0.58 * hash(vec2(id, 13.0));
        float width = 0.074 + 0.083 * hash(vec2(id, 77.0));
        web += bell((fract(u) - offset) / width) *
               smoothstep(-0.16, 0.36, pn(path, 75.0, y * 8.0 + j * 27.0));
    }
    float ridge =
        0.27 * web + lace * (0.56 + 0.55 * strand) + 0.43 * lip + 0.6 * cable + 0.47 * bridge;
    float depth = 0.004 * mesh + 0.002 * silk + 0.006 * root + 0.008 * ridge - 0.014 * hole -
                  0.005 * fold + 0.014 * broad + 0.0022 * grain;
    float pigment = smoothstep(-0.21, 0.18, -h + 0.18 * strand + 0.092 * root + 0.16 * grain);
    float tone = 0.43 + 0.31 * root + 0.28 * broad + 0.16 * strand + 0.134 * mesh + 0.1 * silk +
                 0.17 * grain;
    return vec4(depth, pigment, tone * (1.0 - 0.56 * hole - 0.38 * fold), ridge);
}

vec3 eye(vec2 p, float dilation, float px) {
    float r = length(p);
    if (r >= 1.0) {
        return vec3(0);
    }
    float a = polar_angle(p);
    float R = mix(0.27, 0.665, dilation);
    float pupil = R + 0.006 * pn(a, 13.0, 1.0) + 0.003 * pn(a, 81.0, 7.0);
    float s = sat((r - pupil) / (1.0 - pupil));
    // Inverse radial strain map. Both margins remain material boundaries.
    float t = s - 0.36 * dilation * s * (1.0 - s);
    vec2 uv = vec2(cos(a), sin(a)) * (0.35 + 0.65 * t);
    vec3 L = normalize(vec3(-0.62, 0.66, 0.72));

    vec2 radial = vec2(cos(a), sin(a));
    float delta = 0.003;
    float da = dot(vec2(-radial.y, radial.x), L.xy) * delta / max(r, 0.25);
    float dt =
        dot(radial, L.xy) * delta * (1.0 - 0.36 * dilation * (1.0 - 2.0 * s)) / (1.0 - pupil);
    vec4 g = layer(a, t, uv);
    vec4 side = layer(a + da, t + dt, uv + da * vec2(-uv.y, uv.x) + radial * (0.65 * dt));
    float slope = (g.x - side.x) / delta;
    float light = 0.87 + 0.30 * tanh(slope * 1.15);
    // Partial shadow from tissue standing above the crypt floor.
    light *= 1.0 - 0.32 * smoothstep(0.002, 0.012, side.x - g.x);
    float fine = fbm(uv * 210.0) - 0.5;
    float value = sat(g.z + 0.14 * fine);
    vec3 base = mix(vec3(0.017, 0.055, 0.087), vec3(0.58, 0.696, 0.628), value);
    base = mix(base, mix(vec3(0.09, 0.042, 0.026), vec3(0.85, 0.561, 0.226), value), g.y);
    base += vec3(0.233, 0.224, 0.167) * g.w;
    base *= light * (0.99 + 0.18 * fine);
    float spots = smoothstep(0.72, 0.875, fbm(uv * 32.0) + 0.16 * fine) * smoothstep(0.28, 0.5, t);
    base = mix(base, vec3(0.17, 0.076, 0.032), 0.44 * spots);
    base *= 1.0 - 0.29 * dot(L.xy, p);
    base *= 1.0 - 0.79 * smoothstep(0.774, 1.0, t + 0.039 * pn(a, 142.0, t * 8.0));
    float cuff = pn(a, 196.0, t * 5.0);
    base = mix(vec3(0.092, 0.052, 0.039) * (1.12 + 0.87 * cuff), base,
               smoothstep(0.01, 0.054, t + 0.024 * cuff));
    vec3 col = mix(vec3(0.019, 0.026, 0.031), base, smoothstep(-px, px, r - pupil));
    vec2 q = p - 0.56 * L.xy;
    vec2 w = rot(-0.36) * q;
    w.y += 0.71 * sq(w.x);
    float card = length(max(abs(w) - vec2(0.077, 0.029), 0.0)) - 0.009;
    float glint =
        (1.0 - smoothstep(-0.006, 0.009, card)) * (0.95 - 0.74 * bell((w.x - 0.043) * 154.0));
    col += vec3(0.14, 0.179, 0.207) * exp(-9.0 * dot(q, q)) + 0.13 * exp(-120.0 * dot(q, q));
    float sky = bell((length(p + vec2(0.10, 0.18)) - 0.94) * 10.0) * smoothstep(0.28, 0.86, p.y);
    col += vec3(0.068, 0.091, 0.114) * sky;
    col = mix(col, vec3(0.99, 0.99, 0.976), glint);
    vec3 excess = max(col - 0.8, 0.0);
    return (min(col, 0.8) + 0.20 * (1.0 - exp(-5.0 * excess))) * (1.0 - smoothstep(0.936, 1.0, r));
}

vec3 scene() {
    float phase = TAU * fract((u_time / 6.0 + 0.116667));
    float response = 0.5 - 0.5 * cos(phase - 0.49 * (1.0 - cos(phase)));
    // Bass sets the pupil dilation baseline.
    float dilation = mix(0.63 * response, 1.0, sat(0.78 * u_band_energy.x));
    float px = pixel() / limbus;
    vec2 p = screen() / limbus;
    vec2 o = vec2(0.23, 0.17) * px;
    vec2 e = vec2(-o.y, o.x);
    return shutter(spectral_tint(0.25 * (eye(p + o, dilation, px) + eye(p - o, dilation, px) +
                                         eye(p + e, dilation, px) + eye(p - e, dilation, px))),
                   prev_at(scene_pos(), 1.0));
}

vec3 comp() {
    return img(v_uv);
}
