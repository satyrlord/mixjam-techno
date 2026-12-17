// Jade Cyclone. Adapted from gokayfem/glsl-studies (MIT).
// vfx_stylized/lib/09_jade_wind_tornado_ribbons.glsl

float leaf_hash(float p) {
    p = fract(p * 0.1031);
    p *= p + 33.33;
    p *= p + p;
    return fract(p);
}

float hash12(vec2 p) {
    vec3 p3 = fract(vec3(p.xyx) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

float noise2D(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    vec2 u = f * f * (3.0 - 2.0 * f);
    float a = hash12(i);
    float b = hash12(i + vec2(1.0, 0.0));
    float c = hash12(i + vec2(0.0, 1.0));
    float d = hash12(i + vec2(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

// Hash without Sine by David Hoskins, ACES fit by Krzysztof Narkowicz.
float t, px, spread;

vec3 light;
float sq(float a) {
    return a * a;
}
float bell(float a) {
    return exp(-a * a);
}
float sat(float a) {
    return clamp(a, 0.0, 1.0);
}
float stroke(float d, float w, float aa) {
    return 1.0 - smoothstep(w - aa, w + aa, abs(d));
}
float wrap(float x) {
    return fract(x + 0.5) - 0.5;
}

// Perspective ray from the mouth of the funnel intersects nested conical sheets.
// z is distance along the travel axis and h measures height from the far tip.
void sheet(inout vec3 c, vec2 p, float scale, float id) {
    float a = polar_angle(p);
    float u = a + t;
    float radial = length(p);
    float sway =
        0.075 * sin(3.0 * a + t + id) + 0.034 * sin(5.0 * a - 2.0 * t) + 0.03 * cos(7.0 * a + t);
    float size = scale * spread * (1.0 + sway);
    float z = 1.46 * size / (radial + 0.235 * size);
    float h = 2.78 - 0.50 * z;
    float rise = 1.12 * h + 0.94 * log(1.0 + max(h, 0.0) * 2.75);
    float flutter = 0.065 * sin(2.0 * u + 2.1 * h + id) + 0.048 * cos(3.0 * u - 4.0 * h + t);
    float s = rise - u / TAU + id + flutter;
    float v = wrap(s);
    float taper = smoothstep(-0.035, 0.25, h) * (1.0 - smoothstep(2.4, 2.82, h));
    float w = (0.108 + 0.046 * sin(u + id * 4.0 - h * 2.0) + 0.031 * cos(2.0 * u + h)) * taper;
    if (id > 0.6) {
        w *= 0.20 * (0.72 + 0.48 * sin(u + h));
    }
    float aa = clamp(0.65 * length(fwidth(vec2(cos(TAU * s), sin(TAU * s)))) / TAU, 0.002, 0.08);
    float alpha = stroke(v, w, aa) * smoothstep(0.0, aa, w);
    float q = v / max(0.005, w);
    float facing = clamp(0.24 + 0.27 * h + 0.2 * sin(u + h), 0.1, 1.0);
    vec3 n = normalize(vec3(cos(a), -0.38 + 0.28 * q, sin(a)));
    float key = dot(n, light);
    float band = 0.25 + 0.33 * smoothstep(-0.17, -0.12, key) + 0.4 * smoothstep(0.53, 0.58, key);
    float fres = pow(1.0 - sat(facing), 5.0);
    float feather =
        sin(17.0 * v + u + id) + 0.5 * sin(36.0 * v + 2.0 * u) + 0.26 * sin(97.0 * v - u);
    // Stretched pigment breaks and fine flow lines in unwrapped sheet coordinates.
    vec2 st = vec2(h * 4.0 + sin(u), v * 41.0);
    float drift = noise2D(st * 0.41);
    float bristle = noise2D(st * vec2(1.0, 1.4) + drift * 2.0);
    float cut =
        (bristle - 0.5) * 0.16 + drift * 0.32 - 0.16 + q + 0.19 * feather + 0.25 * sin(3.0 * u - h);
    vec3 jade =
        mix(vec3(0.002, 0.046, 0.069), vec3(0.008, 0.48, 0.23), smoothstep(-0.62, -0.55, cut));
    jade = mix(jade, vec3(0.14, 1.12, 0.54), smoothstep(0.46, 0.51, cut));
    jade *= band * (0.72 + 0.26 * h);
    jade *= 0.77 + 0.48 * bristle;
    jade *= 1.0 - 0.58 * smoothstep(0.48, 0.78, bristle) * smoothstep(0.35, 0.57, drift);
    float vein =
        stroke(v + w * (0.13 + 0.16 * sin(u + h)), 0.004, aa) * smoothstep(0.38, 0.7, drift);
    jade += vein * vec3(0.24, 0.62, 0.32);
    float slash = stroke(v - w * 0.76, w * (0.094 + 0.09 * cos(2.0 * u + h)), aa);
    slash += stroke(v + w * 0.42, w * 0.021, aa) * smoothstep(-0.1, 0.3, sin(u + h));
    jade += vec3(0.65, 1.3, 0.91) * (slash + 0.38 * fres);
    jade = mix(jade, vec3(0.002, 0.018, 0.034), 0.9 * smoothstep(0.83, 0.96, -q));
    if (id > 0.6) {
        jade = mix(vec3(0.018, 0.45, 0.35), vec3(1.2, 1.8, 1.45),
                   smoothstep(-0.52, -0.32, q + 0.4 * cos(u)));
        jade *= (0.72 + 0.26 * cos(u));
    }
    jade *= mix(0.12, 1.0, smoothstep(0.18, 2.65, h));
    float opacity = 1.0 - exp(-2.5 / (0.34 + facing));
    c = mix(c, jade, alpha * opacity);
    c += vec3(0.002, 0.053, 0.033) * bell(v / (w + 0.066)) * taper * (id > 0.6 ? 0.34 : 1.0) *
         smoothstep(0.22, 1.15, h) * 0.42;
}

void debris(inout vec3 c, vec2 p) {
    for (int i = 0; i < 78; i++) {
        float f = float(i), seed = leaf_hash(f + 4.5);
        float life = fract(t / TAU + seed);
        float z = 5.5 - 5.0 * life;
        float a = f * 2.4 - t - 2.7 * life;
        float r = (0.23 + 0.82 * life + 0.42 * leaf_hash(f + 21.0)) * spread;
        vec2 pos = r * vec2(cos(a), sin(a)) / z;
        vec2 d = p - pos;
        float sz = (i < 12 ? 0.095 + 0.08 * seed : i < 23 ? 0.114 : 0.013 + 0.04 * seed) / z;
        sz *= smoothstep(0.0, 0.13, life) * (1.0 - smoothstep(0.84, 1.0, life));
        if (abs(d.x) + abs(d.y) > 1.65 * sz || sz < 0.001) {
            continue;
        }
        vec2 along = normalize(vec2(sin(a), -cos(a)) + 0.46 * vec2(cos(a), sin(a)));
        vec2 q = vec2(dot(d, along), dot(d, vec2(-along.y, along.x))) / sz;
        float x = q.x;
        q.y -= 0.21 * (x * x - 0.35);
        float width = (i < 10   ? 0.365
                       : i < 15 ? 0.165
                                : 0.295) *
                      (0.62 + 0.38 * sin(f + 4.0 * t)) * max(0.0, 1.0 - x * x);
        float aa = 0.74 * px / sz;
        float edge = min(width - abs(q.y), 1.0 - abs(x));
        float coverage = smoothstep(-aa, aa, edge) * smoothstep(0.0, aa, width);
        float front = smoothstep(0.03, 0.20, life) * (1.0 - smoothstep(0.82, 0.99, life));
        vec3 leaf =
            mix(vec3(0.094, 0.36, 0.012), vec3(0.63, 1.15, 0.045), smoothstep(-aa, aa, q.y));
        float rib = abs(fract(3.5 * (x - 1.6 * abs(q.y))) - 0.5);
        leaf *= 0.64 + 0.42 * sat(0.65 + x) + 0.27 * stroke(rib, 0.045, 0.09);
        leaf += vec3(0.43, 0.39, 0.06) * stroke(q.y, 0.023, aa);
        if (i >= 10) {
            leaf = mix(vec3(0.04, 0.57, 0.41), vec3(0.86, 1.45, 1.05), smoothstep(-aa, aa, q.y));
        }
        leaf = mix(vec3(0.003, 0.028, 0.035), leaf, smoothstep(0.001, 0.028 + aa, edge));
        c = mix(c, leaf * (0.45 + 0.65 * front), coverage * front);
    }
}

vec3 scene() {
    t = (u_travel * 0.80 + u_band_phase.y * 0.20) * TAU / 6.0;
    light = normalize(vec3(0.58, 0.72, 0.65));
    spread = 0.998 + 0.09 * u_band_energy.x;

    px = 1.85 / u_resolution.y;
    vec2 p = (gl_FragCoord.xy - 0.5 * u_resolution) * px;
    float r = length(p);
    float a = polar_angle(p);
    vec3 c = vec3(0.00016, 0.00078, 0.002);
    c += vec3(0.001, 0.009, 0.009) * bell((r - 0.41) / 0.36) *
         (0.52 + 0.3 * sin(6.0 * a + 2.0 * t - 5.0 * r));
    c += vec3(0.0, 0.009, 0.005) * bell((r - 0.13) / 0.074);
    sheet(c, p, 1.42, 0.79);
    sheet(c, p, 1.17, 0.23);
    sheet(c, p, 0.91, 0.58);
    sheet(c, p, 0.75, 0.93);
    sheet(c, p, 0.58, 0.04);
    debris(c, p);
    c = max(c, vec3(0.00013));
    c = pow(clamp(c * (2.51 * c + 0.03) / (c * (2.43 * c + 0.59) + 0.14), 0.0, 1.0),
            vec3(0.454545));
    vec3 color = c * vec3(0.9 + 0.19 * u_slow.x, 0.93 + 0.12 * u_slow.y, 0.89 + 0.2 * u_slow.w);
    vec2 from = gate_warp_pos(scene_pos(), 0.0008, 0.004, 0.002, 0.0003);
    return mix(color, prev_at(from, 1.0), keep(0.075));
}

vec3 comp() {
    float drive = gate_comp_drive();
    return img(v_uv) + bloom(v_uv) * (0.018 + 0.036 * drive);
}
