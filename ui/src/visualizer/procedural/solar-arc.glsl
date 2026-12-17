// Solar Arc. Adapted from gokayfem/glsl-studies (MIT).
// astronomy/lib/02_solar_prominence_at_the_limb.glsl

float t, phase;
vec2 orbit;
float n(vec2 p) {
    uvec2 i = uvec2(ivec2(floor(p)));
    uint h = i.x * 1597334677u + i.y * 3812015801u;
    uvec4 a = h + uvec4(0u, 1597334677u, 3812015801u, 1114383182u);
    a = (a ^ (a >> 16)) * 2246822519u;
    vec2 f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    vec2 v = mix(vec2(a.xz), vec2(a.yw), f.x);
    return mix(v.x, v.y, f.y) * (2.0 / 4294967296.0) - 1.0;
}

float fb(vec2 p) {
    mat2 m = mat2(1.67, 1.27, -1.27, 1.67);
    float f = n(p);
    p = m * p;
    f += 0.56 * n(p);
    p = m * p;
    f += 0.32 * n(p);
    p = m * p;
    return f + 0.19 * n(p);
}

float sq(float x) {
    return x * x;
}
float flow(vec2 p, float speed) {
    return mix(n(p - vec2(speed * phase, 0)), n(p + vec2(speed * (1.0 - phase), 0)),
               smoothstep(0.0, 1.0, phase));
}
// Inverse field coordinates in each emitting sheet, from lift to drainage.
vec2 arch(vec2 p, float seed, float twist) {
    vec2 q = vec2(p.x - 0.25 * p.y, p.y * 0.745);
    float r = length(q);
    if (abs(r - 0.365) > 0.31) {
        return vec2(0.0);
    }
    float s = polar_angle(vec2(-q.x, max(0.001, q.y + 0.018)));
    float a = s + seed;
    float d = r - 0.365 - 0.057 * sin(s * 2.0 + twist) - 0.013 * sin(s * 5.0 - twist * 0.7);
    d -= 0.009 * sin(6.0 * s + twist + t) * sin(s);
    float w = 0.024 + 0.042 * sin(s) * (0.78 + 0.31 * cos(s * 3.0 + twist));
    float edge = abs(d) / (w * 3.1 + 0.014);
    if (edge >= 1.0) {
        return vec2(0);
    }
    d += 0.012 * fb(vec2(a * 3.0, d * 13.0) + 0.14 * orbit);
    vec2 curl = vec2(a * 10.0, d * 38.0) - 0.18 * orbit;
    d += 0.003 * n(curl) + 0.0014 * n(curl * 3.1);
    float b = d / w;
    float lane = n(vec2(a * 1.4, d * 66.0));
    float pulse = flow(vec2(a * 2.8, d * 18.0), 2.0);
    float halo = (1.0 - smoothstep(0.79, 1.0, edge)) * exp2(-0.51 * b * b + lane + 0.85 * pulse);

    float fine = flow(vec2(a * 4.0, d * 186.0), 4.0);
    float hair = flow(vec2(a * 12.0, d * 480.0), 8.0);
    float frost = n(vec2(a * 58.0, d * 685.0) + 0.22 * orbit);
    float mass =
        exp2(-1.7 * b * b + 2.5 * lane + 2.25 * fine + 1.95 * hair + 2.35 * pulse + 0.96 * frost);
    return vec2(mass, halo);
}
// Soft distant arcade needs only the broad density bands.
vec2 distant(vec2 p) {
    vec2 q = vec2(p.x - 0.25 * p.y, p.y * 0.745);
    float r = length(q);
    if (abs(r - 0.36) > 0.255) {
        return vec2(0);
    }
    float s = polar_angle(vec2(-q.x, max(0.001, q.y + 0.018)));
    float d = r - 0.365 - 0.057 * sin(2.0 * s + 2.2) - 0.013 * sin(5.0 * s - 1.54);
    d += 0.013 * n(vec2(s * 6.0, d * 29.0) + 0.15 * orbit);
    float b = d / (0.028 + 0.032 * sin(s));
    float f = exp2(-0.64 * b * b + n(vec2(s * 2.0 + 17.0, d * 65.0)) +
                   0.8 * n(vec2(s * 4.0, d * 21.0) + 0.24 * orbit));
    return vec2(f * f, f);
}

vec3 scene() {
    phase = fract((u_time / 6.0 + 0.116667));
    t = TAU * phase;
    orbit = vec2(cos(t), sin(t));
    vec2 uv = (gl_FragCoord.xy - 0.5 * u_resolution) / u_resolution.y;
    vec2 p = uv;
    float x = p.x + 0.045;
    float y = p.y + 0.239 + 0.225 * p.x + 0.245 * p.x * p.x;
    float h = max(y, 0.0);
    float hot = exp2(-sq((x + 0.354) * 10.0)) + 0.77 * exp2(-sq((x - 0.34) * 12.0)) +
                0.39 * exp2(-sq((x - 0.52) * 15.0));
    float haze = exp2(-h * 9.0 + 0.72 * n(vec2(x * 5.0, h * 3.0) + 0.05 * orbit));
    float e = 0.029 * haze;
    float glow = 0.018 * haze;
    if (y > -0.019) {
        vec2 pos = vec2(x, y);
        vec2 rear = distant(pos * vec2(1.09, 1.33) + vec2(0.046, 0));
        vec2 mid = arch(pos, 0.0, -0.6);
        vec2 front = arch(pos * vec2(0.89, 1.15) - vec2(0.04, 0), 21.0, 1.95);
        float tr = exp2(-0.44 * front.x);
        float emit = 0.062 * rear.x + 0.26 * mid.x;
        e += mix(emit * tr + 0.24 * front.x, emit, (0.42 * u_band_energy.x + 0.13 * u_slow.w));
        glow +=
            0.032 * (rear.y + mid.y + front.y * (1.0 - (0.42 * u_band_energy.x + 0.13 * u_slow.w)));
    }
    float root = hot * exp2(-h * 14.0);
    e += 0.35 * root;
    glow += 0.24 * root;
    if (y < 0.15) {
        vec2 v = vec2(x + (x * 0.45 + 0.07) * y, y);
        float warp = fb(v * 19.0 + 0.075 * orbit);
        float sp = n(vec2(v.x * 270.0 + warp * 2.0, y * 28.0) + 0.17 * orbit);
        float jets = exp2(-h * 63.0 + 1.6 * warp + 1.7 * sp + 0.92 * n(v * 420.0));
        float surface = 1.0 - smoothstep(-0.004, 0.006, y - 0.004 * warp - 0.003 * sp);
        e += 0.17 * jets * (1.0 + hot) * (1.0 - smoothstep(0.098, 0.15, y));
        if (y < 0.019) {
            vec2 tex = vec2(x, sqrt(max(0.0001, -y)));
            float grain = fb(tex * 48.0 + 0.08 * orbit);
            float cells = fb(tex * 169.0 + grain + 0.12 * orbit);
            float disk = (0.119 + 0.32 * hot) * exp2(0.75 * warp + 0.9 * grain + 0.8 * cells);
            // Foreshortened ribbons extend from the magnetic footpoints onto the disk.
            float ribbon = x + 0.016 * warp + 0.009 * grain - 0.13 * tex.y;
            float plage =
                exp2(-sq((ribbon + 0.354) * 26.0)) + 0.6 * exp2(-sq((ribbon - 0.331) * 31.0));
            disk += plage * exp2(y * 37.0 + cells + 0.6 * grain) * 2.9;
            e = mix(e, disk, surface);
        }
        glow += 0.08 * exp2(-abs(y) * 29.0);
    }
    float dust = n(p * 735.0);
    e *= 1.0 + 0.136 * dust;
    vec3 rgb = vec3(1.0, 0.209, 0.047) * e + vec3(1.0, 0.103, 0.024) * glow;
    vec3 color = sqrt(tonemap(rgb)) + vec3(0.028, 0.018, 0.025);
    return shutter(spectral_tint(min(color, vec3(1.0))), prev_at(scene_pos(), 1.0));
}

vec3 comp() {
    return img(v_uv);
}
