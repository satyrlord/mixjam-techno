// Mercury Singularity — Studio-lit ferrofluid chrome jets inside an orbital stardust plasma ring adapted from gokayfem/glsl-studies
// (`vfx_animated/lib/09_morphing_liquid_mercury_singularity.glsl`, MIT License, Copyright (c) 2026 Gökay Aydoğan).

const int LM_NUM_SPIKES = 18;
const vec3 LM_SPIKE_DIRS[LM_NUM_SPIKES] = vec3[LM_NUM_SPIKES](
    vec3( 0.000,  1.000,  0.000),
    vec3( 0.000, -1.000,  0.000),
    vec3( 0.809,  0.588,  0.000),
    vec3(-0.809,  0.588,  0.000),
    vec3( 0.405,  0.588,  0.701),
    vec3(-0.405,  0.588,  0.701),
    vec3( 0.405,  0.588, -0.701),
    vec3(-0.405,  0.588, -0.701),
    vec3( 1.000,  0.000,  0.000),
    vec3(-1.000,  0.000,  0.000),
    vec3( 0.000,  0.000,  1.000),
    vec3( 0.000,  0.000, -1.000),
    vec3( 0.707,  0.000,  0.707),
    vec3(-0.707,  0.000,  0.707),
    vec3( 0.707,  0.000, -0.707),
    vec3(-0.707,  0.000, -0.707),
    vec3( 0.809, -0.588,  0.000),
    vec3(-0.809, -0.588,  0.000)
);

const float LM_SPIKE_BASE_LEN[LM_NUM_SPIKES] = float[LM_NUM_SPIKES](
    1.18, 1.08, 1.15, 1.14, 1.13, 1.12, 1.14, 1.11,
    1.16, 1.14, 1.15, 1.13, 1.12, 1.14, 1.13, 1.11, 1.10, 1.09
);

const float LM_SPIKE_PHASE[LM_NUM_SPIKES] = float[LM_NUM_SPIKES](
    0.00, 3.14, 0.70, 2.10, 1.40, 3.80, 2.70, 4.90,
    0.40, 2.50, 1.10, 3.90, 4.40, 5.40, 1.80, 3.30, 5.10, 0.90
);

const int LM_NUM_DROPLETS = 8;
const vec4 LM_DROPLETS[LM_NUM_DROPLETS] = vec4[LM_NUM_DROPLETS](
    vec4(0.125, 1.62, 0.00,  1.65),
    vec4(0.088, 1.85, 0.78,  1.44),
    vec4(0.115, 2.14, 1.57,  1.76),
    vec4(0.095, 1.98, 2.36,  1.24),
    vec4(0.105, 1.72, 3.14,  1.92),
    vec4(0.072, 2.28, 3.93,  1.40),
    vec4(0.118, 1.92, 4.71,  1.15),
    vec4(0.085, 2.06, 5.50,  1.88)
);

float lm_sq(float x) {
    return x * x;
}

vec3 lm_droplet_pos(int i, float phase) {
    vec4 d = LM_DROPLETS[i];
    float ang = d.z + TAU * phase;
    float r = d.y * (1.0 + 0.018 * sin(TAU * phase + d.z * 2.0));
    float bob = d.w + 0.055 * sin(2.0 * TAU * phase + d.z * 1.5);
    return vec3(cos(ang) * r, bob, sin(ang) * r);
}

float lm_map(vec3 p, vec3 orb_center, float phase, float pulse, vec4 tips[LM_NUM_SPIKES]) {
    vec3 q = p - orb_center;
    float r = length(q);
    if (r > 1.73) {
        return r - 1.61;
    }
    float t = TAU * phase;
    float wave = sin(4.0 * q.x - 2.2 * q.z + t) * sin(4.3 * q.y + q.x - 2.0 * t);
    float d = r - 0.806 + 0.087 * pulse + 0.062 * wave + 0.022 * sin(5.0 * q.z - 3.0 * q.y + t);
    d += 0.018 * sin(dot(q, vec3(6.0, -5.0, 3.0)) + 2.0 * t + 1.3 * wave)
        * cos(dot(q, vec3(3.0, 7.0, -5.0)) - t);
    for (int i = 0; i < LM_NUM_SPIKES; i++) {
        vec3 v = tips[i].xyz;
        float span_l = tips[i].w;
        float h = dot(q, v);
        float w = (span_l - h) / max(span_l - 0.53, 0.36);
        float u = -td_smin(-td_smin(w, 1.0, 0.35), 0.0, 0.06);
        float width = 0.012 + 0.186 * u * (0.33 + 0.67 * u);
        float tip = length(q - v * clamp(h, 0.53, span_l)) - width;
        d = td_smin(d, tip, 0.225);
    }
    return d;
}

vec3 lm_normal(vec3 p, vec3 orb_center, float phase, float pulse, vec4 tips[LM_NUM_SPIKES]) {
    const float h = 0.0014;
    const vec2 k = vec2(1.0, -1.0);
    return normalize(
        k.xyy * lm_map(p + k.xyy * h, orb_center, phase, pulse, tips)
        + k.yyx * lm_map(p + k.yyx * h, orb_center, phase, pulse, tips)
        + k.yxy * lm_map(p + k.yxy * h, orb_center, phase, pulse, tips)
        + k.xxx * lm_map(p + k.xxx * h, orb_center, phase, pulse, tips)
    );
}

vec3 lm_studio(vec3 v) {
    float y = v.y;
    vec3 c = vec3(0.009, 0.012, 0.022)
        + vec3(0.39, 0.44, 0.54) * exp(-lm_sq((y + 0.44 + 0.16 * v.x) / 0.135));
    vec3 side = mix(vec3(0.014, 0.62, 1.00), vec3(0.63, 0.095, 0.89), smoothstep(-0.62, 0.68, v.x));
    float roof = y - 0.31 * v.x;
    float edge = v.x + 0.38 * y;
    c += vec3(0.75, 0.83, 0.92) * exp(-lm_sq((edge + 0.56) / 0.11))
        * smoothstep(-0.20, 0.37, v.z) * (1.0 - smoothstep(0.02, 0.39, y));
    c += vec3(0.27, 0.31, 0.39) * exp(-lm_sq((edge - 0.54) / 0.05)) * smoothstep(0.04, 0.38, v.z);
    c += vec3(0.85, 0.94, 1.00) * smoothstep(0.65, 0.92, -y);
    c += side * 0.56 * exp(-lm_sq((y + 0.64) / 0.048));
    float win = smoothstep(0.57, 0.61, roof) * (0.04 + 2.8 * exp(-lm_sq((roof - 0.63) / 0.142)));
    win *= 0.18 + 0.82 * smoothstep(-0.52, -0.44, v.z);
    win += 0.75 * exp(-lm_sq((roof - 0.515) / 0.023)) * smoothstep(-0.42, 0.24, v.z);
    float strip = smoothstep(0.69, 0.76, abs(v.x))
        * smoothstep(-0.50, -0.08, y) * (1.0 - smoothstep(0.16, 0.52, y));
    c += side * (strip * 0.85 + 0.38 * exp(-lm_sq((y + 0.11) / 0.051)));
    c += vec3(0.89, 0.95, 1.00) * (win + 1.25 * exp(-lm_sq((y + 0.18) / 0.038)));
    c += side * 1.3 * smoothstep(0.62, 0.83, -v.z);
    return c;
}

vec3 lm_haze(vec3 rd) {
    vec3 side = mix(vec3(0.03, 0.51, 0.89), vec3(0.57, 0.12, 0.86), smoothstep(-0.24, 0.24, rd.x));
    float pool = exp(-lm_sq((rd.y - 0.065) / 0.135) - lm_sq(rd.x / 0.34));
    return vec3(0.004, 0.006, 0.014) + side * (pool * 0.089 + 0.026 * exp(-lm_sq(rd.y / 0.031)));
}

vec3 lm_ring_layer(
    vec3 rro,
    vec3 rrd,
    vec3 orb_center,
    mat3 ring_mat_inv,
    float phase,
    float ring_drive,
    float plane_y,
    float t_max,
    bool main_plane,
    float layer_seed
) {
    if (abs(rrd.y) < 1e-4) {
        return vec3(0.0);
    }
    float t = (plane_y - rro.y) / rrd.y;
    if (t <= 0.02 || t >= t_max) {
        return vec3(0.0);
    }
    vec3 q = rro + rrd * t;
    float r = length(q.xz);
    if (r < 1.18 || r > 2.75) {
        return vec3(0.0);
    }
    float ang = polar_angle(q.xz);
    float t1 = TAU * phase;
    vec3 wpos = orb_center + ring_mat_inv * q;
    float side_mix = smoothstep(-1.55, 1.55, wpos.x + 0.35 * (wpos.y - orb_center.y));
    vec3 cyan_c = vec3(0.08, 0.94, 1.00);
    vec3 violet_c = vec3(0.68, 0.26, 1.00);
    vec3 mag_c = vec3(0.95, 0.38, 0.96);
    vec3 ring_c = mix(cyan_c, mix(violet_c, mag_c, 0.35 + 0.35 * sin(ang * 2.0 - t1)), side_mix);

    vec3 accum = vec3(0.0);
    if (main_plane) {
        float r0 = 1.90 + 0.042 * sin(3.0 * ang - t1);
        float r1 = 2.00 + 0.048 * sin(2.0 * ang + t1 + 1.2);
        float r2 = 2.09 + 0.036 * sin(4.0 * ang - 2.0 * t1 + 2.4);
        float f0 = exp(-lm_sq((r - r0) / 0.010)) * (0.65 + 0.35 * sin(2.0 * ang - t1));
        float f1 = exp(-lm_sq((r - r1) / 0.015)) * (0.68 + 0.32 * cos(3.0 * ang - t1 + 0.7));
        float f2 = exp(-lm_sq((r - r2) / 0.009)) * (0.55 + 0.45 * sin(2.0 * ang + t1 + 2.1));
        float aura = exp(-lm_sq((r - 1.99) / 0.18)) * 0.22;
        float view_boost = clamp(0.65 + 0.35 / max(abs(rrd.y), 0.22), 0.7, 1.45);
        accum += ring_c * (f0 * 0.95 + f1 * 0.85 + f2 * 0.70 + aura) * view_boost;
        accum += vec3(0.88, 0.96, 1.00) * (f0 * 0.45 + f2 * 0.35);

        float ak1 = -2.35 + t1;
        float ak2 = 0.72 + t1;
        float dk1 = length(q.xz - vec2(cos(ak1), sin(ak1)) * 1.98);
        float dk2 = length(q.xz - vec2(cos(ak2), sin(ak2)) * 2.00);
        float flare1 = exp(-dk1 * 9.0) * 1.35 + exp(-dk1 * 28.0) * 1.6;
        float flare2 = exp(-dk2 * 9.0) * 1.35 + exp(-dk2 * 28.0) * 1.6;
        accum += mix(cyan_c, vec3(0.92, 0.98, 1.00), 0.55) * (flare1 + flare2);
    }

    float radial_mask = exp(-lm_sq((r - 1.98) / 0.34));
    if (radial_mask > 0.02) {
        const float N_ANG = 84.0;
        const float N_RAD = 9.0;
        float rot_ang = mod(ang - t1 + TAU * 2.0, TAU);
        vec2 u_coord = vec2(rot_ang * (N_ANG / TAU), (r - 1.35) * (N_RAD / 1.30));
        vec2 base_cell = floor(u_coord - 0.5);
        vec2 metric = vec2(TAU * r / N_ANG, 1.30 / N_RAD);
        for (int ox = 0; ox <= 1; ox++) {
            for (int oy = 0; oy <= 1; oy++) {
                vec2 c = base_cell + vec2(float(ox), float(oy));
                float cid_a = mod(c.x + N_ANG, N_ANG);
                if (step(0.34, fract(sin(dot(vec2(cid_a + 7.1, c.y + layer_seed * 31.0), vec2(127.1, 311.7))) * 43758.5453)) < 0.5) {
                    continue;
                }
                vec2 rnd = hash22(vec2(cid_a, c.y + layer_seed * 19.0));
                vec2 d_metric = (u_coord - (c + 0.20 + 0.60 * rnd)) * metric;
                float dist2 = dot(d_metric, d_metric);
                float sz = mix(0.000026, 0.00020, rnd.x * rnd.y);
                float twinkle = 0.62 + 0.38 * sin(2.0 * t1 + rnd.x * TAU * 3.0);
                float spark = exp(-dist2 / sz) * twinkle * radial_mask;
                accum += mix(ring_c, vec3(0.95, 0.99, 1.00), 0.45 + 0.40 * rnd.y)
                    * spark * (main_plane ? 0.95 : 0.52);
            }
        }
    }
    return accum * 0.62 * ring_drive;
}

vec3 lm_eval_ring(
    vec3 ro,
    vec3 rd,
    float t_max,
    vec3 orb_center,
    mat3 ring_mat,
    mat3 ring_mat_inv,
    float phase,
    float ring_drive
) {
    vec3 rro = ring_mat * (ro - orb_center);
    vec3 rrd = ring_mat * rd;
    return lm_ring_layer(rro, rrd, orb_center, ring_mat_inv, phase, ring_drive, 0.000, t_max, true, 0.0)
        + lm_ring_layer(rro, rrd, orb_center, ring_mat_inv, phase, ring_drive, 0.085, t_max, false, 1.0)
        + lm_ring_layer(rro, rrd, orb_center, ring_mat_inv, phase, ring_drive, -0.085, t_max, false, 2.0);
}

vec3 mercury(vec2 uv) {
    vec4 b = u_band_energy;
    vec4 bp = u_band_phase;
    float kk = kick();
    float phase = fract((u_time + 0.25 * bp.y) / 3.0);
    float t = TAU * phase;
    float open_v = clamp(0.15 + 0.58 * b.x + 0.38 * kk, 0.0, 1.0);
    float ring_drive = 0.85 + 0.45 * b.z + 0.30 * b.w;

    vec3 orb_center = vec3(0.0, 1.52 + 0.032 * sin(t), 0.0);
    mat2 rx = rot(0.38);
    mat2 rz = rot(-0.21);
    mat2 rr = rot(t);
    vec3 ex = vec3(1.0, 0.0, 0.0);
    vec3 ey = vec3(0.0, 1.0, 0.0);
    vec3 ez = vec3(0.0, 0.0, 1.0);
    ex.yz = rx * ex.yz; ey.yz = rx * ey.yz; ez.yz = rx * ez.yz;
    ex.xy = rz * ex.xy; ey.xy = rz * ey.xy; ez.xy = rz * ez.xy;
    ex.xy = rr * ex.xy; ey.xy = rr * ey.xy; ez.xy = rr * ez.xy;
    mat3 ring_mat_inv = mat3(ex, ey, ez);
    mat3 ring_mat = transpose(ring_mat_inv);
    float pulse = 0.5 + 0.5 * cos(t - 2.55);

    vec4 tips[LM_NUM_SPIKES];
    for (int i = 0; i < LM_NUM_SPIKES; i++) {
        float a = LM_SPIKE_PHASE[i];
        vec3 v = LM_SPIKE_DIRS[i];
        v.xy = rot(0.17 * sin(t + 0.35)) * v.xy;
        v.xz = rot(0.32 * sin(t - 2.40)) * v.xz;
        v = normalize(v + 0.062 * vec3(sin(t + a), cos(t - a), sin(2.0 * t + a)));
        float reach = 0.5 + 0.5 * cos(t - 2.55 + 0.79 * sin(a + 1.0));
        float span_l = mix(0.64, LM_SPIKE_BASE_LEN[i] + 0.085 * sin(2.0 * t + a), reach) + 0.092 * open_v;
        tips[i] = vec4(v, span_l);
    }

    vec3 ro = vec3(0.0, 1.54, 6.42 - 0.30 * u_travel_speed);
    vec3 ta = vec3(0.0, 1.32, 0.0);
    vec3 cw = normalize(ta - ro);
    vec3 cu = normalize(cross(cw, vec3(0.0, 1.0, 0.0)));
    vec3 cv = cross(cu, cw);
    vec3 rd = normalize(uv.x * cu + uv.y * cv + 1.56 * cw);

    float floor_t = (rd.y < -0.001) ? min(32.0, -ro.y / rd.y) : 32.0;
    float end = floor_t;
    vec3 n = vec3(0.0);
    for (int i = 0; i < LM_NUM_DROPLETS; i++) {
        vec3 center = lm_droplet_pos(i, phase);
        vec2 sph = td_ball(ro - center, rd, LM_DROPLETS[i].x);
        if (sph.x < sph.y && sph.x > 0.0 && sph.x < end) {
            end = sph.x;
            n = normalize(ro + rd * sph.x - center);
        }
    }
    vec2 bound = td_ball(ro - orb_center, rd, 1.61);
    float tm = max(0.001, bound.x);
    for (int i = 0; i < 68 && bound.x < bound.y && tm < min(bound.y, end); i++) {
        float d = lm_map(ro + tm * rd, orb_center, phase, pulse, tips);
        if (d < 0.0005) {
            n = lm_normal(ro + tm * rd, orb_center, phase, pulse, tips);
            end = tm;
            break;
        }
        tm += 0.78 * d;
    }

    vec3 col;
    if (end < floor_t) {
        vec3 hit_p = ro + rd * end;
        vec3 refl = reflect(rd, n);
        float f = pow(clamp(1.0 + dot(n, rd), 0.0, 1.0), 5.0);
        vec3 c = lm_studio(refl)
            + lm_eval_ring(hit_p + 0.004 * n, refl, 12.0, orb_center, ring_mat, ring_mat_inv, phase, ring_drive);
        col = c * mix(0.73, 0.99, f) + f * vec3(0.07, 0.10, 0.14);
#ifndef INHABITED
    } else if (end < 32.0) {
        vec3 hit_p = ro + rd * end;
        vec2 fx = hit_p.xz;
        float dl = length(fx);
        float fog = exp(-0.048 * dl * dl);
        if (fog < 0.001) {
            col = lm_haze(rd);
        } else {
            vec3 refl = reflect(rd, vec3(0.0, 1.0, 0.0));
            refl.xz += 0.022 * vec2(vnoise(fx * vec2(5.0, 60.0)) - 0.5, vnoise(fx * vec2(4.0, 45.0)) - 0.5);
            refl = normalize(refl);
            vec3 mirror = lm_eval_ring(hit_p, refl, 10.0, orb_center, ring_mat, ring_mat_inv, phase, ring_drive)
                + 0.35 * lm_studio(refl);
            vec3 spill = mix(vec3(0.03, 0.48, 0.80), vec3(0.59, 0.13, 0.87), smoothstep(-1.5, 1.5, fx.x));
            float diff = 0.045 * (0.40 + 0.60 * td_fbm(fx * vec2(1.0, 8.0))) * smoothstep(0.05, 1.6, dl);
            col = mix(lm_haze(rd), vec3(0.005, 0.007, 0.013) + spill * diff + 0.19 * mirror, fog);
        }
#endif
    } else {
        col = lm_haze(rd);
    }

    col += lm_eval_ring(ro, rd, end, orb_center, ring_mat, ring_mat_inv, phase, ring_drive);
    vec3 to_orb = orb_center - ro;
    float d_ray_orb = length(to_orb - rd * max(dot(to_orb, rd), 0.0));
    vec3 halo_col = mix(vec3(0.06, 0.72, 0.95), vec3(0.68, 0.22, 0.98), smoothstep(-0.35, 0.35, uv.x));
    col += halo_col * exp(-d_ray_orb * 2.15) * (0.036 + 0.024 * b.x);
    vec3 res = max(col, vec3(0.00075, 0.00085, 0.00125));
    return res;
}

#ifndef INHABITED
vec3 scene() {
    vec2 uv = scene_pos();
    vec3 trail_bg = prev_at(warp_from(uv, 1.003 + 0.005 * kick(), 0.0), 0.52);
    vec3 res = mercury(uv);
    return mix(res, max(res, trail_bg * 0.30), keep(0.18));
}

vec3 comp() {
    return td_comp_srgb(v_uv, 0.28, 0.90 + 0.20 * energy());
}
#endif
