// Tidal Silk. Adapted from gokayfem/glsl-studies (MIT).
// fluids/lib/05_shear_waves_between_colored_layers.glsl

float noise2(vec2 p) {
    ivec2 i = ivec2(floor(p));
    vec2 f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    uvec4 a = uint(i.x) * 1597334677u + uint(i.y) * 3812015801u +
              uvec4(0u, 1597334677u, 3812015801u, 1114383182u);
    a = (a ^ (a >> 16)) * 2246822519u;
    a ^= a >> 13;
    vec4 h = vec4(a) * (2.0 / 4294967296.0) - 1.0;
    vec2 s = mix(h.xz, h.yw, f.x);
    return mix(s.x, s.y, f.y);
}

float cloud(vec2 p) {
    float v = 0.0, w = 0.55;
    for (int i = 0; i < 4; i++) {
        v += w * noise2(p);
        p = mat2(1.67, 1.23, -1.23, 1.67) * p + 11.6;
        w *= 0.54;
    }
    return v;
}

vec2 roll(vec2 p, vec2 c, float r, float a) {
    vec2 d = p - c;
    float b = a * exp(-dot(d, d) / (r * r));
    return c + mat2(cos(b), sin(b), -sin(b), cos(b)) * d;
}

vec3 tidal_silk(vec2 uv) {
    float t = 6.2831853 * fract((u_time / 12.0 + 0.116667));
    float k = 0.5 - 0.5 * cos(t);
    vec2 p = uv;
    p.y -= 0.115 * p.x + 0.038 * sin(6.0 * p.x + 0.45 * sin(t));
    vec2 current = p - vec2(0.09 * k * clamp(p.y * 6.0, -1.0, 1.0), 0.018 * sin(t));
    vec2 bend = 0.048 * vec2(noise2(current * 4.0), noise2(current * 4.0 + 34.0));
    // Transport small eddies separately from the bulk displacement.
    bend += 0.009 * vec2(cloud(15.0 * current), cloud(15.0 * current + 17.0));
    vec3 col = vec3(0.0);
    float lit = exp(-4.7 * dot(uv - vec2(-0.18, 0.14), uv - vec2(-0.18, 0.14)));
    for (int j = 0; j < 2; j++) {
        float z = float(j);
        vec2 q = p + bend + vec2(0.035 * sin(t + 0.9), 0.012 * z);
        q = roll(q, vec2(-0.535, -0.02), 0.17, 1.7 + 5.8 * k + 0.6 * z + 0.8 * sin(t));
        q = roll(q, vec2(0.511, 0.016), 0.14, 2.0 + 6.5 * k + z - 0.9 * sin(t));
        q = roll(q, vec2(0.03, 0.0), 0.237,
                 1.2 + (8.9 - 3.6 * (0.18 * u_slow.x + 0.10 * u_slow.w)) * k - 0.56 * z);
        q = roll(q, vec2(0.29, -0.064), 0.063, 2.0 + 3.0 * k);
        q = roll(q, vec2(-0.283, 0.061), 0.085, 3.0 + 3.0 * k);
        q = roll(q, vec2(0.13, 0.12), 0.044, 1.9 * k);
        q = roll(q, vec2(-0.092, -0.094), 0.053, 2.8 * k);
        q.y += 0.033 * noise2(q * 6.0 + 3.0) + 0.027 * sin(13.0 * q.x + sin(t) * 0.4);
        q.x -= 0.24 * k * q.y * inversesqrt(0.02 + q.y * q.y);
        vec2 s = q * vec2(6.0, 26.0);
        float plume = cloud(s);
        float spread = length(fwidth(s));
        float silk = cloud(s * vec2(2.0, 4.0) + plume) * (0.45 + 0.55 * z) / (1.0 + spread * 2.0);
        float h = q.y + 0.021 * plume + 0.005 * silk;
        float dye = smoothstep(-0.003, 0.003, h);
        float rim = exp(-abs(h + 0.012) * (31.0 + 90.0 * z));
        float vein = noise2(s * vec2(6.0, 16.0) + plume * 2.0) / (1.0 + spread * 9.0);
        float flake = noise2(q * 390.0) * 0.65 + 0.35 * noise2(q * 671.0);
        float dust = smoothstep(0.46, 0.92, flake) / (1.0 + spread * 6.0);
        float dens = exp(2.1 * plume + 1.35 * silk + 0.52 * vein - abs(h) * 5.0);
        vec3 oil = mix(vec3(0.68, 0.062, 0.009), vec3(0.004, 0.17, 0.214), dye);
        vec3 tint = mix(vec3(1.0, 0.55, 0.15), vec3(0.3, 0.96, 1.0), dye);
        vec3 ink = oil * dens * (0.23 + lit) + tint * rim * (1.6 + silk);
        ink += tint *
               (max(0.0, silk + 0.38 * vein - 0.13) * dens + dust * (0.35 + lit) * (0.4 + dens));
        ink += vec3(1.0, 0.76, 0.4) * exp(-abs(h + 0.026 + 0.004 * plume) * 460.0) *
               (0.55 + 0.5 * plume);
        col = mix(col, ink,
                  1.0 - z * clamp(0.28 - 0.19 * plume - 0.29 * silk - 0.22 * rim, 0.04, 0.65));
    }
    col = sqrt(tonemap(col + vec3(0.006, 0.011, 0.019)));
    return spectral_tint(col);
}

#ifndef INHABITED
vec3 scene() {
    vec2 uv = (gl_FragCoord.xy - 0.5 * u_resolution) / u_resolution.y;
    return shutter(tidal_silk(uv), prev_at(scene_pos(), 1.0));
}

vec3 comp() {
    return img(v_uv);
}
#endif
