// Countercurrent. Adapted from gokayfem/glsl-studies (MIT).
// fluids/lib/03_two_vortices_merging.glsl

float noise2(vec2 p) {
    vec2 i = floor(p), f = p - i;
    f = f * f * (3.0 - 2.0 * f);
    vec4 h = fract(sin(dot(i, vec2(41.0, 289.0)) + vec4(0, 41, 289, 330)) * 43758.54);
    return mix(mix(h.x, h.y, f.x), mix(h.z, h.w, f.x), f.y) - 0.5;
}

const mat2 M = mat2(1.64, 1.24, -1.24, 1.64);
float fog(vec2 p) {
    float a = 0.8, v = 0.0;
    for (int i = 0; i < 5; i++) {
        v += a * noise2(p);
        p = M * p + 7.1;
        a *= 0.56;
    }
    return v;
}

vec2 twist(vec2 p, float d, float k) {
    p.x -= d;
    // Rational half-angle rotation preserves radius even on long strands.
    float a = -k / (1.0 + dot(p, p) * 17.0);
    float b = a * a;
    float h = a * (0.5 - b * 0.00833333), g = 1.0 - b * 0.1;
    p = ((g * g - h * h) * p + (2.0 * h * g) * vec2(-p.y, p.x)) / (g * g + h * h);
    p.x += d;
    return p;
}

vec3 scene() {
    float t = 6.2831853 * fract((u_time / 12.0 + 0.116667));
    float merge = smoothstep(-0.65, 0.88, cos(t - 4.55));
    float d = 0.58 * (1.0 - merge);
    vec2 uv = (2.0 * gl_FragCoord.xy - u_resolution) / u_resolution.y;
    vec2 p = rot(-t + 2.12) * uv;
    vec2 drift = vec2(cos(t), sin(t));
    vec2 q = p + 0.059 * vec2(fog(p * 3.0 + drift * 0.35), fog(p * 3.1 - drift * 0.31 + 12.0));
    // Satellite eddies carried on the outer shear layer
    vec2 a = vec2(0.76, 0.49) + 0.075 * drift;
    vec2 b = vec2(-0.54, -0.56) - 0.06 * drift.yx;
    q = a + 0.31 * twist((q - a) / 0.31, 0.0, 1.94);
    q = b + 0.37 * twist((q - b) / 0.37, 0.0, 2.14);
    vec2 eye = q - vec2((2.0 * smoothstep(-0.115, 0.115, q.x) - 1.0) * d, 0.0);
    float r = length(vec2(abs(q.x) - d, q.y));
    vec2 z = q;
    float k = 2.0 * (1.22 - 0.43 * merge + 0.13 * sin(t));
    mat2 orbit = rot(k / (1.0 + 68.0 * d * d) * (1.0 - merge));
    // Coincident vortices commute. Integrate their common angle once.
    if (d == 0.0) {
        float x = -k / (1.0 + 17.0 * dot(z, z));
        vec2 angles = vec2(x, x * 0.5);
        vec2 sq = angles * angles;
        vec2 h = angles * (0.5 - sq * 0.00833333), g = 1.0 - sq * 0.1;
        vec2 halfAngles = vec2(polar_angle(vec2(g.x, h.x)), polar_angle(vec2(g.y, h.y)));
        z = rot(dot(halfAngles, vec2(10.0, 20.0))) * z;
    } else {
        for (int i = 0; i < 5; i++) {
            z = twist(z, d, k * 0.5);
            z = twist(z, -d, k);
            z = orbit * twist(z, d, k * 0.5);
        }
    }
    z = rot(-0.45 * sin(t) - 0.85) * z;
    float n = fog(z * 3.2);
    float m = fog(z * 11.0 + n * 0.64);
    float h = noise2(z * 44.0 + m) + 0.52 * noise2(z * 97.0 + m);
    float mica = noise2(q * 265.0 + h);
    float l = n + 0.4 * m + 0.19 * h;
    float gold = smoothstep(-0.14, 0.17, z.y + 0.25 * z.x + 0.32 * n);
    float body = exp(-1.12 * r * r) * (1.0 - exp(-145.0 * r * r));
    float vein = exp(-22.0 * abs(l - 0.08));
    float ridge = 0.55 * m + 0.45 * h;
    vec2 grad = vec2(dFdx(l), dFdy(l));
    vec2 slope = rot(t - 2.12) * eye * (6.0 * exp(-26.0 * r * r));
    vec3 N = normalize(vec3(-grad * 1.2 - slope, 1));
    vec3 L = normalize(vec3(-0.55, 0.75, 0.83));
    float key = exp(-0.74 * dot(uv + vec2(0.28, -0.39), uv + vec2(0.28, -0.39)));
    float light = (0.34 + 0.78 * max(dot(N, L), 0.0)) * (0.56 + 0.93 * key);
    float spec = pow(max(dot(N, normalize(L + vec3(0, 0, 1))), 0.0), 21.0);
    vec3 tint = mix(vec3(0.024, 0.41, 0.5), vec3(0.96, 0.34, 0.055), gold);
    tint = mix(tint, mix(vec3(0.43, 0.04, 0.14), vec3(0.14, 0.52, 0.55), gold),
               clamp((0.42 * u_band_energy.x + 0.13 * u_slow.w), 0.0, 1.0));
    float milk = smoothstep(0.02, 0.49, l);
    vec3 dye = mix(tint, vec3(1.0, 0.91, 0.72), milk * 0.64);
    vec3 color =
        vec3(0.021, 0.034, 0.05) +
        body * (dye * (0.32 + milk + vein * 0.47) * exp2(2.6 * l + ridge) * light + spec * 0.24);
    float flakes = smoothstep(0.29, 0.48, mica) * smoothstep(-0.16, 0.32, h + m);
    color += body * flakes * (0.25 + 1.7 * spec) *
             mix(vec3(0.48, 0.9, 1.0), vec3(1.0, 0.73, 0.29), gold);
    color = tonemap(color) + vec3(0.008, 0.014, 0.022);
    return shutter(spectral_tint(color), prev_at(scene_pos(), 1.0));
}

vec3 comp() {
    return img(v_uv);
}
