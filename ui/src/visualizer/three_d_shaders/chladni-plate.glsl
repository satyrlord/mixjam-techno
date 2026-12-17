// Chladni Plate — Brushed-steel standing-wave resonator with vibrating mineral sand grains adapted from gokayfem/glsl-studies
// (`resonance/lib/03_chladni_plate.glsl`, MIT License, Copyright (c) 2026 Gökay Aydoğan).

float cp_bell(float x) {
    return exp2(-x * x);
}

vec3 cp_rnd(vec2 p) {
    vec3 a = fract(p.xyx * vec3(0.1031, 0.1030, 0.0973));
    a += dot(a, a.yxz + 33.33);
    return fract((a.xxy + a.yxx) * a.zyx);
}

float cp_noise(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(cp_rnd(i).x, cp_rnd(i + vec2(1.0, 0.0)).x, f.x),
        mix(cp_rnd(i + vec2(0.0, 1.0)).x, cp_rnd(i + 1.0).x, f.x),
        f.y
    );
}

vec2 cp_spin(vec2 v) {
    return vec2(v.x * v.x - v.y * v.y, 2.0 * v.x * v.y);
}

vec3 cp_mode(vec2 u, float r, float f) {
    vec2 two = cp_spin(u);
    vec2 four = cp_spin(two);
    vec2 six = vec2(dot(four, two * vec2(1.0, -1.0)), dot(four, two.yx));
    float blend = smoothstep(0.12, 0.71, f);
    float angular = mix(four.x, six.x, blend);
    float k = (1.44 + f * 1.18) * TAU;
    float phase = k * r - 1.71;
    float subphase = k * 0.62 * r + 0.40;
    float wave = sin(phase);
    float dr = k * (cos(phase) * angular - 0.2108 * sin(subphase));
    float da = (wave * mix(-4.0 * four.y, -6.0 * six.y, blend) + 0.28 * four.x) / r;
    return vec3(wave * angular + 0.34 * cos(subphase) + 0.07 * four.y, dr * u + da * vec2(-u.y, u.x));
}

#ifndef INHABITED
vec3 scene() {
    vec2 uv = scene_pos();
    vec4 b = u_band_energy;
    float kk = kick();

    vec3 trail_bg = prev_at(warp_from(uv, 1.001 + 0.003 * kk, 0.0), 0.45);

    float t = TAU * fract(u_time / 3.0);
    float f = clamp(0.18 + 0.48 * b.x + 0.24 * b.z + 0.10 * sin(u_time * 0.45), 0.05, 0.95);
    float agitation = clamp(0.25 * b.w + 0.55 * kk, 0.0, 1.0);

    vec2 q = uv;
    q.y -= 0.055;
    vec2 p = q * vec2(1.81, 2.30) / (1.0 - 0.25 * q.y);
    float r = length(p);
    float px = 2.0 / max(u_resolution.y, 1.0);

    vec2 light_dir = vec2(-0.82, 0.572);
    float h = dot(p, light_dir);
    float bv = dot(p, vec2(-light_dir.y, light_dir.x));
    float key = cp_bell((h - 0.58) * 1.65);
    float shine = cp_bell((bv - 0.38) * 3.4) + 0.40 * cp_bell((bv + 0.38) * 6.0);

    vec3 warm = vec3(1.00, 0.56, 0.24);
    vec3 cool = vec3(0.32, 0.63, 0.89);
    vec3 col = vec3(0.012, 0.019, 0.025) * (0.55 + cp_noise(p * 4.0))
        + cool * 0.08 * cp_bell((h - 1.1) * 4.0)
        + warm * 0.04 * cp_bell((bv + 0.76) * 6.0) * key;

    if (r < 1.005) {
        float n = cp_noise(p * 64.0);
        float m = cp_noise(p * 184.0);
        float dust = cp_rnd(floor(p * 550.0)).z;
        float brush = cp_noise(vec2(28.0 * p.x, 800.0 * (p.y + 0.18 * p.x)));
        float light = 0.23 + 1.30 * key + 0.57 * shine;
        float throw_len = 0.92;
        float lathe = cp_noise(vec2(r * 1260.0, dot(p, vec2(0.72, 0.61)) * 12.0));
        col = (vec3(0.009, 0.017, 0.025)
            + cool * (0.009 + 0.092 * shine) * key
            + warm * 0.026 * cp_bell((h + 0.82) * 5.0))
            * (0.45 + 0.24 * n + 0.20 * m + 0.46 * brush + 0.15 * dust);
        col *= 0.68 + 0.56 * lathe;
        col += cool * key * shine
            * (0.035 * cp_bell((lathe - 0.83) * 24.0) + 0.014 * cp_bell((brush - 0.91) * 40.0));

        if (r > 0.064 && r < 0.989) {
            vec3 field = cp_mode(p / r, r, f);
            float inv_slope = inversesqrt(34.0 + dot(field.yz, field.yz));
            vec2 normal = field.yz * inv_slope;
            float d = (field.x + 0.029 * (n - 0.5) + 0.009 * (m - 0.5)) * inv_slope;
            float slope = dot(light_dir, normal);
            float width = 1.0 + 0.28 * agitation + 0.22 * (n - 0.5);
            float z = d / width;
            float ridge = cp_bell(z * 82.0);
            float pile = cp_bell(z * 105.0) * (0.31 + 0.93 * n + 0.56 * m);
            float flank = slope * z * 125.0 * ridge;
            light *= max(0.15, 1.0 + 1.68 * throw_len * flank);
            col *= 1.0 - 0.85 * cp_bell((d + 0.012 * throw_len * slope) * 65.0);
            col += warm * 0.43 * pile * light * (0.24 + dust) * (0.85 + 0.40 * b.y);

            float density = (pile + 0.24 * cp_bell(z * 31.0) + 0.011) * (1.0 - smoothstep(0.979, 0.989, r));
            vec2 s = p * 209.0 + normal * d * (126.0 * cp_bell(d * 18.0)) + vec2(n, m) * 0.31;
            vec2 base = floor(s);
            vec2 vibration = vec2(sin(17.0 * t), cos(13.0 * t)) * (1.0 - ridge) * (0.062 + 0.060 * agitation);
            float opacity = 0.0;
            float shadow = 0.0;
            vec2 local = vec2(0.0);
            vec3 mineral = vec3(0.0);
            float aa = min(0.225, px * 88.0);
            for (int j = 0; j < 2; j++) {
                for (int i = 0; i < 2; i++) {
                    vec2 cell = base + vec2(float(i), float(j));
                    vec3 seed = cp_rnd(cell);
                    vec3 v = fract(seed.yzx * vec3(23.41, 15.3, 33.1));
                    vec2 x = s - cell - (seed.xy - 0.5) * 0.59 + vibration * (2.0 * v.xy - 1.0);
                    float rad = 0.225 + 0.18 * v.z;
                    float den = clamp((density - seed.z) * 18.0 + 0.5, 0.0, 1.0);
                    vec2 oc = x + 0.13 * light_dir;
                    shadow = max(shadow, den * clamp(1.0 - 3.9 * dot(oc, oc), 0.0, 1.0));
                    float cover = den * (1.0 - smoothstep(rad - aa, rad + aa, length(x)));
                    if (cover > opacity) {
                        opacity = cover;
                        local = x / rad;
                        mineral = v;
                    }
                }
            }
            float lit_s = clamp(0.48 + dot(local, light_dir) * 0.91, 0.0, 1.0);
            vec3 sand = mix(vec3(0.35, 0.094, 0.018), vec3(1.00, 0.84, 0.57), mineral.x)
                * (0.13 + lit_s * 1.68) * light;
            vec2 facet = local - 0.51 * light_dir;
            float spec = exp2(-6.0 * dot(facet, facet)) * mineral.y * light;
            col = mix(col * (1.0 - 0.90 * shadow), sand + spec, opacity);
        }

        if (r > 0.982) {
            float rim = cp_bell((r - 0.993) * 290.0) + 0.30 * cp_bell((r - 0.986) * 500.0);
            col = mix(
                col,
                (cool + 0.32) * (0.028 + shine * shine + 0.74 * key + 0.45 * cp_bell((bv + 0.47) * 16.0))
                    * (0.80 + 0.20 * dust),
                rim
            );
        }

        col *= 1.0 - 0.87 * (1.0 - smoothstep(0.051, 0.079, length(p + light_dir * 0.038)));
        col *= 0.18 + 0.82 * smoothstep(0.064, 0.077, r);
        if (r < 0.068) {
            vec2 u = p / max(0.0001, r);
            float glint = cp_bell((dot(u, light_dir) - 0.78) * 8.0) + cp_bell(dot(u, light_dir) * 7.0);
            col = warm * (0.09 + glint + 0.24 * key + 0.62 * cp_bell((r - 0.066) * 800.0))
                * (0.80 + 0.16 * sin(1900.0 * r) + dust * 0.29);
            col *= 0.16 + 0.84 * smoothstep(0.043, 0.059, length(p + light_dir * 0.011));
        }
        vec2 w = p - vec2(0.0, 0.019);
        vec2 abs_w = abs(w);
        float hex = max(abs_w.x, dot(abs_w, vec2(0.5, 0.866)));
        if (max(abs(p.x), dot(vec2(abs(p.x), max(0.0, -p.y)), vec2(0.5, 0.866))) < 0.045 && w.y < 0.0) {
            col = warm * (0.05 + 0.34 * cp_bell((w.x + 0.023) * 125.0)
                + 0.88 * cp_bell((abs(w.x) - 0.044) * 570.0) + 0.05 * dust);
        }
        if (hex < 0.045) {
            vec2 fac = (abs_w.x > 1.732 * abs_w.y) ? vec2(1.0, 0.0) : vec2(0.5, 0.866);
            float face = dot(sign(w) * fac, light_dir);
            float hex_r = length(w);
            col = warm * (0.23 + 0.64 * cp_bell((w.x + 0.013) * 60.0) + 0.12 * dust + 0.08 * sin(hex_r * 1730.0));
            if (hex > 0.039) {
                col = warm * (0.09 + 1.40 * cp_bell((face - 0.70) * 4.0)
                    + 0.20 * dust + 0.55 * cp_bell((hex - 0.040) * 710.0));
            }
            if (hex_r < 0.027) {
                col = warm * (0.035 + 0.32 * cp_bell((hex_r - 0.026) * 1200.0));
            }
            if (hex_r < 0.023) {
                col = (cool + 0.22) * (0.09 + 0.38 * cp_bell(w.y * 117.0)
                    + 0.08 * dust + 0.70 * cp_bell((hex_r - 0.021) * 820.0));
            }
            if (max(abs_w.y, dot(abs_w, vec2(0.866, 0.5))) < 0.013) {
                col = vec3(0.004 + 0.039 * smoothstep(0.005, 0.013, w.y));
            }
        }
    } else if (length(p + vec2(0.0, 0.032)) < 1.006) {
        float v = (r - 1.005) / max(0.001, -p.y * 0.032);
        col = (cool + 0.10) * 0.013 * (cool + 0.10)
            + (0.009 + 0.066 * shine + 0.47 * cp_bell((bv + 0.47) * 16.0) + 0.16 * cp_bell((bv - 0.21) * 9.0))
            * (0.45 + 0.35 * cp_bell(v * 3.0) + 0.38 * cp_bell((v - 0.91) * 22.0) + 0.12 * sin(31.0 * v));
    }

    vec3 res = col + vec3(0.0035);
    return mix(res, max(res, trail_bg * 0.22), keep(0.14));
}

vec3 comp() {
    return td_comp_srgb(v_uv, 0.22, 1.15 + 0.18 * energy());
}
#endif
