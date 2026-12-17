// Cymatic Seal — 3D Chladni standing-wave resonator adapted from octopus7/rustlab
// (`sfxlab/effects/cymatic-seal`, MIT License, Copyright (c) 2026 octopus7).

float cs_field(vec2 q, float mode_t, float shimmer_t, float spec_drive) {
    vec2 a = q * 5.61;
    vec2 m = cos(a * 3.0);
    vec2 n = cos(a * 5.0);
    vec2 r = cos(a * 2.0);
    float cross_mode = m.x * n.y - m.y * n.x;
    float low_mode = m.x * r.y - r.x * m.y;
    float w = 0.5 + 0.5 * cos(mode_t * 0.72 - 1.42);
    return mix(low_mode, cross_mode, w)
        + (0.18 + 0.14 * spec_drive) * sin(shimmer_t * 3.6) * cos(q.x * 11.0) * cos(q.y * 11.0);
}

vec2 cs_stone(vec3 p) {
    vec3 q = vec3(abs(p.x), p.y, abs(p.z));
    float top = td_box(p, vec3(0.268, 0.009, 0.268)) - 0.012;
    float step_edge = td_box(p, vec3(0.278, 0.003, 0.278)) - 0.011;
    float lock = td_box(q - vec3(0.249, 0.002, 0.249), vec3(0.031, 0.023, 0.031)) - 0.007;
    float pin = length(abs(p) - vec3(0.247, 0.029, 0.247)) - 0.017;
    float rim = min(step_edge, lock);
    if (pin < min(top, rim)) {
        return vec2(pin, 3.0);
    }
    return (rim < top) ? vec2(rim, 2.0) : vec2(top, 1.0);
}

#ifndef INHABITED
vec3 scene() {
    vec2 p = scene_pos();
    vec4 b = u_band_energy;
    vec4 bp = u_band_phase;
    float kk = kick();

    vec3 trail = prev_at(warp_from(p, 1.003 + 0.006 * kk, 0.0), 0.68);

    vec3 ro;
    vec3 rd;
    td_camera(p, 0.0, 0.24, 1.50, 1.75, ro, rd);

    mat2 turn = rot(-0.96 + bp.y * 0.22);
    mat2 tilt = rot(-0.66 - 0.12 * sin(u_time * 0.74));
    vec3 origin = ro - TD_CENTER - vec3(0.0, 0.014 * sin(u_time * 3.1), 0.0);
    vec2 a = tilt * origin.yz;
    vec2 bv = tilt * rd.yz;
    vec2 m = turn * vec2(origin.x, a.y);
    vec2 n = turn * vec2(rd.x, bv.y);
    vec3 o = vec3(m.x, a.x, m.y);
    vec3 d = normalize(vec3(n.x, bv.x, n.y));

    vec3 teal = vec3(0.13, 0.85, 0.79);
    vec3 gold = vec3(0.96, 0.58, 0.17);
    float spec_drive = sample_spec(clamp(0.15 + 0.70 * abs(p.x), 0.0, 1.0));
    float wave_drive = 0.50 + 0.78 * b.y + 0.45 * b.z + 0.28 * kk;
    float salt_drive = 0.42 + 0.85 * b.x + 0.45 * b.w + 0.35 * kk;

    float rd2 = td_ray(o, d);
    vec3 col = vec3(0.003, 0.007, 0.010) + vec3(0.025, 0.070, 0.085) * exp(-12.0 * rd2 * rd2);

    float limit = 10.0;
    vec2 area = td_box_range(o, d, vec3(-0.30, -0.048, -0.30), vec3(0.30, 0.058, 0.30));
    float t = area.x;
    for (int i = 0; i < 40 && t < area.y; i++) {
        vec3 pos = o + d * t;
        vec2 hit = cs_stone(pos);
        if (hit.x < 0.00042) {
            limit = t;
            vec2 e = vec2(0.0005, -0.0005);
            vec3 normal = normalize(
                e.xyy * cs_stone(pos + e.xyy).x
                + e.yyx * cs_stone(pos + e.yyx).x
                + e.yxy * cs_stone(pos + e.yxy).x
                + e.xxx * cs_stone(pos + e.xxx).x
            );
            vec3 spec = td_brass(normal, d, vec3(0.036, 0.079, 0.123));
            col = spec * 0.58 + vec3(0.061, 0.052, 0.10) * td_noise3(pos * 182.0);
            if (hit.y > 1.5) {
                col = td_brass(normal, d, gold);
            }
            if (hit.y > 2.5) {
                col = td_brass(normal, d, teal) + teal * (0.14 + 0.24 * b.z);
            }
            if (hit.y < 1.5 && abs(normal.y) > 0.51) {
                vec2 q = pos.xz;
                float edge = max(abs(q.x), abs(q.y));
                float trace = abs(cs_field(q, bp.y, u_time, spec_drive));
                float crest = pow(max(0.0, 1.0 - abs(trace - 0.42) * 9.0), 2.0);
                float salt = pow(td_noise3(pos * 490.0 + vec3(0.0, u_time * 1.6, 0.0)), 2.5);
                float mask = 1.0 - smoothstep(0.239, 0.258, edge);
                float line = exp(-trace * 14.0);
                vec3 light = mix(teal, gold, 0.5 + 0.5 * cos(length(q) * 27.0 - u_time * 3.0));
                col += mask * light * wave_drive * (0.83 * line + 0.13 * crest + 3.2 * salt * exp(-trace * 6.0));
                col += gold * (0.55 + 0.45 * b.z) * td_glow(abs(edge - 0.259) - 0.003, 0.0015);
            }
            break;
        }
        t += hit.x * 0.92;
    }

    for (int face = 0; face < 2; face++) {
        float sign_y = (face == 0) ? 1.0 : -1.0;
        vec3 axis = vec3(1.0, sign_y, 1.0);
        vec2 volume = td_box_range(o * axis, d * axis, vec3(-0.257, 0.022, -0.257), vec3(0.257, 0.162, 0.257));
        float end = min(limit, volume.y);
        if (end > volume.x) {
            float ds = (end - volume.x) / 20.0;
            float jitter = td_hash21(floor(rd.xy * u_resolution * 5.0));
            for (int j = 0; j < 20; j++) {
                vec3 pos = o + d * (volume.x + ds * (float(j) + jitter));
                vec2 q = pos.xz;
                float h = (abs(pos.y) - 0.022) / 0.14;
                float wind = sin(31.0 * length(q) - u_time * 3.76);
                float mask = 1.0 - smoothstep(0.232, 0.254, max(abs(q.x), abs(q.y)));
                float wave = abs(cs_field(q * (1.0 + h * 0.11), bp.y - h * 0.19, u_time - h * 0.19, spec_drive));
                float density = exp(-wave * 15.0) * (1.0 - h) * (1.0 + wind) * mask;
                col += teal * density * ds * (6.8 * wave_drive);
            }
        }
        for (int i = 0; i < 36; i++) {
            float k = float(i);
            vec2 q = vec2(td_hash21(vec2(k, 1.2)), td_hash21(vec2(1.5, k))) * 0.48 - 0.24;
            float lift = exp(-abs(cs_field(q, bp.y, u_time, spec_drive)) * 3.1);
            float age = fract(k * 0.618 + u_time * 0.97);
            float h = 0.026 + (0.36 + 0.24 * b.x + 0.16 * kk) * lift * age * (1.0 - age);
            vec3 v = vec3(q.x, sign_y * h, q.y) - o;
            if (dot(v, d) < limit) {
                col += mix(gold, teal, lift) * td_glow(td_ray(v, d), 0.0025) * lift * salt_drive;
            }
        }
    }

    return mix(col, max(col, trail), keep(0.24));
}

vec3 comp() {
    return td_comp(v_uv, 0.44, 1.02);
}
#endif
