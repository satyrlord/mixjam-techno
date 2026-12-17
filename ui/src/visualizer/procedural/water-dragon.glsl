// Water Dragon. Adapted from gokayfem/glsl-studies (MIT).
// vfx_animated/lib/08_spiraling_water_dragon_vortex.glsl

float sq(float x) {
    return x * x;
}

float hash12(vec2 p) {
    vec3 p3 = fract(vec3(p.xyx) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

float wave_noise(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    float a = hash12(i);
    float b = hash12(i + vec2(1.0, 0.0));
    float c = hash12(i + vec2(0.0, 1.0));
    float d = hash12(i + vec2(1.0, 1.0));
    return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}
// Hoskins hash, Quilez smooth distance union and tetrahedral normal,
// Narkowicz ACES fit. See CREDITS.md.
float T, spin;
vec2 axis(float a) {
    return vec2(cos(a), sin(a));
}
float bell(float a) {
    return exp(-a * a);
}
float joinD(float a, float b, float k) {
    return min(a, b) - 0.25 * k * sq(max(0.0, 1.0 - abs(a - b) / k));
}

float noise(vec2 q) {
    return wave_noise(q) - 0.5;
}
float fb(vec2 q) {
    mat2 m = mat2(1.76, 1.16, -1.16, 1.76);
    return noise(q) + 0.48 * noise(m * q) + 0.23 * noise(m * m * q) + 0.11 * noise(m * m * m * q);
}

float travel;
vec4 field(vec3 p) {
    float r = length(p.xz);
    float a = polar_angle(p.xz);
    float y = p.y;
    // Select the nearest helical turn as the camera travels down the water axis.
    float s = a - spin;
    s += TAU * floor(0.5 + (y / 0.31415927 - s) / TAU);
    float f = s - T;
    float amp = 0.14 * sin(2.0 * f + 0.3 * s) + 0.09 * sin(3.0 * s + T);
    float center = 1.54 + 0.12 * sin(s + T) + 0.06 * cos(3.0 * f) + amp + 0.07 * u_band_energy.x;
    float x = r - center;
    float dy = y - (0.31415927 * s + 0.091 * sin(2.0 * s + T) + 0.064 * sin(3.0 * f));
    float width = 0.306 + 0.063 * sin(3.0 * f) + 0.065 * sin(2.0 * s - T) +
                  0.074 * bell((sin(f * 0.5)) * 3.0);
    vec2 q = vec2(x, dy - 0.12 * x - 0.15 * sin(2.0 * f) * x);
    float rough = 0.046 * noise(4.0 * p.xz + axis(T) * 1.7 + y * 4.0) +
                  0.022 * noise(12.0 * p.xz + y * 9.0 + axis(T) * 2.0);
    float d = length(q * vec2(0.81, 1.14)) - width + rough;
    float lip = (0.16 + 0.22 * sq(0.5 + 0.5 * sin(4.0 * f + sin(2.0 * s))) + 0.11 * sin(7.0 * f)) *
                smoothstep(0.0, 0.48, -x);
    float sheet = length(vec2(0.25 * (x + width), q.y - lip)) - 0.31 * width + rough * 1.72;
    d = joinD(d, max(sheet, 0.72 - r), 0.08);
    return vec4(max(d, 0.70 - r), x, dy, a);
}

float D(vec3 p) {
    return field(p).x;
}
vec3 normal(vec3 p) {
    vec2 k = vec2(1.0, -1.0);
    float e = 0.002;
    return normalize(k.xyy * D(p + k.xyy * e) + k.yyx * D(p + k.yyx * e) +
                     k.yxy * D(p + k.yxy * e) + k.xxx * D(p + k.xxx * e));
}

vec3 light;
vec3 env(vec3 v) {
    float sun = max(0.0, dot(v, light));
    return vec3(0.005, 0.012, 0.029) + vec3(0.12, 0.27, 0.44) * smoothstep(0.1, 0.92, v.y) +
           vec3(1.0, 0.94, 0.82) * (16.0 * pow(sun, 65.0) + 1.3 * pow(sun, 8.0)) +
           vec3(0.45, 0.9, 1.0) * (4.0 * bell((v.y - 0.22) * 11.0) * smoothstep(0.1, 0.8, -v.x) +
                                   1.5 * bell((v.y + 0.56) * 6.0));
}

vec3 shade(vec3 p, vec3 rd) {
    vec3 n = normal(p);
    vec4 h = field(p);
    float s = h.w - spin;
    s += TAU * floor(0.5 + (p.y / 0.31415927 - s) / TAU);
    // Track the current in cylindrical space and unroll the radial cross section.
    vec2 local = axis(s - T);
    vec2 flow = local * (1.55 + h.y * 1.7) + vec2(h.z * 2.0, s * 0.43 + h.z * 1.8);
    vec2 base = axis(h.w - T) * (length(p.xz) + 0.1) + vec2(p.y * 2.0, -p.y * 2.0);
    flow = mix(base, flow, 0.82);
    float curl = fb(flow * 2.0);
    vec2 uv = flow * 5.0 + curl * 1.2;
    float ripple = fb(uv);
    // Resolve capillary ripples across folds where the flow chart is foreshortened.
    vec2 cap =
        vec2(dot(p, vec3(0.78, 0.41, -0.46)), dot(p, vec3(-0.26, 0.81, 0.57))) * 13.0 + local * 3.2;
    float crosswave = fb(cap + ripple);
    float micro = 0.66 * fb(uv * 3.4 + ripple * 0.9) + 0.72 * crosswave;
    vec3 bump = vec3(ripple, fb(uv + 12.0), fb(uv - 12.0));
    n = normalize(n + 0.35 * bump + 0.21 * vec3(micro, fb(cap + 6.0), -crosswave));
    float mu = clamp(-dot(rd, n), 0.0, 1.0);
    vec3 tr = refract(rd, n, 0.75);
    float thick = 0.04 + max(0.0, -D(p + 0.13 * tr)) * 2.0 + max(0.0, -D(p + 0.36 * tr)) * 2.0;
    float shadow = exp(-4.0 * (max(0.0, -D(p + 0.24 * light)) + max(0.0, -D(p + 0.68 * light))));
    float key = 0.5 + 0.5 * dot(n, light);
    float line = bell((ripple + 0.32 * curl + 0.18 * crosswave) * 11.0);
    vec3 haze = mix(vec3(0.003, 0.065, 0.21), vec3(0.004, 0.46, 0.36),
                    smoothstep(-0.2, 0.4, curl + 0.32 * n.y)) *
                (0.14 + key * key + 0.58 * line) * shadow;
    vec3 trans = exp(-vec3(8.0, 3.0, 1.8) * thick);
    vec3 col = mix(haze, env(tr) * 0.36 + vec3(0.003, 0.135, 0.19), trans);
    vec3 spec = env(reflect(rd, n));
    col = mix(col, spec * shadow, 0.022 + 0.978 * pow(1.0 - mu, 5.0)) + 0.082 * spec * shadow;
    float foam = smoothstep(0.43, 0.65,
                            min(0.32, h.y * 0.57) + h.z * 0.27 + curl * 0.32 + ripple * 0.43 +
                                micro * 0.4 + 0.24 * fb(cap * 3.0));

    col = mix(col, vec3(0.74, 0.93, 1.0) * (0.19 + key * shadow + ripple * 0.32 + micro * 0.36),
              foam);
    return col;
}

vec3 film(vec3 x) {
    return clamp(x * (2.51 * x + 0.03) / (x * (2.43 * x + 0.59) + 0.14), 0.0, 0.965);
}

vec3 spray(vec3 color, vec2 uv, float depth) {
    for (int i = 0; i < 128; i++) {
        float id = float(i);
        float age = fract(2.0 * T / TAU + hash12(vec2(id, 38.0)));

        float s = TAU * (hash12(vec2(id, 7.0)) - 1.0 - mod(id, 4.0));
        float a = s + spin + age * (0.27 + 0.54 * hash12(vec2(id, 8.0)));
        vec2 radial = axis(a), tangent = vec2(-radial.y, radial.x);
        float z = mod(travel - 0.31415927 * s - 0.28 * age + 8.0, 4.0) + 4.0 * step(64.0, id);
        if (z < 0.8 || z > depth + 0.3) {
            continue;
        }
        vec2 center = radial * (1.22 - age * 0.84 + age * age * 0.52);
        vec2 q = uv * z - center;
        if (dot(q, q) > 0.24) {
            continue;
        }
        for (int j = 0; j < 12; j++) {
            vec2 h = vec2(id, float(j) * 3.45);
            vec2 offset = vec2(hash12(h + 12.0), hash12(h * 1.72 + vec2(9.0, 87.0))) - 0.5;
            vec2 d = q + offset * (0.09 + 0.5 * age);
            float sz = 0.003 + 0.023 * sq(sq(hash12(h * 2.1 + vec2(25.0, 48.0))));
            vec2 vel = normalize(tangent + 0.5 * radial + offset * 0.57);
            d -= vel * clamp(dot(vel, d), -sz * 0.4, sz * 0.4);
            float l = length(d), aa = z * 1.3 / u_resolution.y;
            float alpha = (1.0 - smoothstep(sz - aa, sz + aa, l)) * smoothstep(0.0, 0.16, age) *
                          (1.0 - smoothstep(0.56, 1.0, age));
            alpha *= smoothstep(0.8, 1.52, z) * (1.0 - smoothstep(5.0, 8.0, z)) *
                     smoothstep(0.04, 0.35, abs(z - 4.0));
            color =
                mix(color,
                    vec3(0.42, 0.81, 0.98) * (0.06 + 0.58 * smoothstep(0.2, 1.0, l / sz) +
                                              1.35 * bell(length(d / sz + vec2(0.25, 0.4)) * 3.0)),
                    alpha * min(1.0, sz / aa) * smoothstep(0.0, 0.19, depth - z + 0.075));
        }
    }
    return color;
}

vec3 sampleWater(vec2 shift) {
    T = (u_travel * 0.82 + u_band_phase.z * 0.18) * TAU / 6.0;
    spin = -0.58 + 0.46 * sin(T) + 0.18 * cos(2.0 * T);
    travel = 2.65 - u_travel / 3.0;
    light = normalize(vec3(0.65, 0.83, -0.38));
    vec2 uv = (gl_FragCoord.xy + shift - u_resolution * 0.5) / u_resolution.y * 1.40;
    vec3 rd = normalize(vec3(uv.x, -1.0, uv.y));
    vec3 ro = vec3(0.0, travel, 0.0);
    float t = 0.0, last = 0.0, mist = 0.0;
    bool hit = false;
    for (int i = 0; i < 176; i++) {
        vec3 p = ro + rd * t;
        if (t > 14.0) {
            break;
        }
        float d = D(p);
        if (d < 0.0017) {
            if (d < 0.0) {
                for (int b = 0; b < 5; b++) {
                    float m = (last + t) * 0.5;
                    if (D(ro + rd * m) < 0.0) {
                        t = m;
                    } else {
                        last = m;
                    }
                }
            }
            hit = true;
            break;
        }
        last = t;
        t += clamp(0.42 * d, 0.0005, 0.37);
        mist += (t - last) * bell(6.0 * d) * exp(-t * 0.24);
    }
    vec3 col = vec3(0.0);
    if (hit) {
        float z = -rd.y * t;
        col = shade(ro + rd * t, rd) * vec3(0.38, 0.41, 0.69) * (0.87 + 0.25 * u_slow.w) *
              exp(-0.22 * max(0.0, z - 2.0)) * (1.0 - smoothstep(9.0, 14.0, t));
    }
    col += vec3(0.0005, 0.008, 0.024) * mist * smoothstep(0.04, 0.31, mist);
    col = spray(col, uv, hit ? -t * rd.y : 15.0);
    return pow(film(max(col, vec3(0.0))), vec3(0.4545));
}

vec3 scene() {
    // Supersample the fine spray at preview sizes. Above one megapixel
    // the native pixel grid already resolves the droplets.
    bool supersample = u_resolution.x * u_resolution.y <= 1048576.0;
    vec2 shift = supersample ? vec2(0.23, -0.22) : vec2(0.0);
    vec3 color = sampleWater(shift);
    if (supersample) {
        color = 0.5 * (color + sampleWater(-shift));
    }
    vec2 from = gate_warp_pos(scene_pos(), 0.0008, 0.004, 0.002, 0.0003);
    return mix(color, prev_at(from, 1.0), keep(0.075));
}

vec3 comp() {
    float drive = gate_comp_drive();
    return img(v_uv) + bloom(v_uv) * (0.018 + 0.036 * drive);
}
