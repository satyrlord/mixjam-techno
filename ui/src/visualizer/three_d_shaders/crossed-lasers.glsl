// Crossed Volumetric Lasers — Two chromatic aerosol laser cones scattering through swirling haze adapted from gokayfem/glsl-studies
// (`volumes/lib/11_crossed_aerosol_beams.glsl` and `volumes/lib/00_common.glsl`, MIT License, Copyright (c) 2026 Gökay Aydoğan).

struct ClLamp {
    vec3 dir;
    float reach;
    vec3 irradiance;
};

struct ClMedium {
    vec3 extinction;
    vec3 scattering;
    float g;
};

vec3 cl_domain_extent() {
    return vec3(1.93, 1.37, 1.42);
}

float cl_phase_hg(float mu, float g) {
    float d = 1.0 + g * g - 2.0 * g * clamp(mu, -1.0, 1.0);
    return (1.0 - g * g) / (12.5663706 * d * sqrt(d));
}

float cl_lattice(vec3 cell) {
    uvec3 c = uvec3(ivec3(cell));
    uint h = c.x * 1597334677u + c.y * 3812015801u + c.z * 2798796415u;
    h = (h ^ (h >> 16u)) * 2246822519u;
    return float((h ^ (h >> 13u)) >> 8u) / 16777216.0;
}

float cl_grain(vec3 p) {
    vec3 i = floor(p);
    vec3 f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    vec4 a = vec4(
        cl_lattice(i),
        cl_lattice(i + vec3(0.0, 1.0, 0.0)),
        cl_lattice(i + vec3(0.0, 0.0, 1.0)),
        cl_lattice(i + vec3(0.0, 1.0, 1.0))
    );
    i.x += 1.0;
    vec4 bv = vec4(
        cl_lattice(i),
        cl_lattice(i + vec3(0.0, 1.0, 0.0)),
        cl_lattice(i + vec3(0.0, 0.0, 1.0)),
        cl_lattice(i + vec3(0.0, 1.0, 1.0))
    );
    vec4 v = mix(a, bv, f.x);
    return mix(mix(v.x, v.y, f.y), mix(v.z, v.w, f.y), f.z);
}

float cl_billow(vec3 p) {
    return 0.56 * cl_grain(p) + 0.29 * cl_grain(p * 2.07 + 3.1) + 0.15 * cl_grain(p * 4.19 - 2.8);
}

vec2 cl_volume_span(vec3 o, vec3 d) {
    vec3 extent = cl_domain_extent();
    vec3 a = o / extent;
    vec3 bv = d / extent;
    float v = dot(a, bv);
    float q = dot(bv, bv);
    float h = v * v - q * (dot(a, a) - 1.0);
    if (h <= 0.0) {
        return vec2(1.0, 0.0);
    }
    return (-v + vec2(-1.0, 1.0) * sqrt(h)) / q;
}

float cl_envelope(vec3 p) {
    return 1.0 - smoothstep(0.77, 1.0, length(p / cl_domain_extent()));
}

vec3 cl_segment_weight(vec3 sigma, float ds) {
    vec3 x = sigma * ds;
    vec3 exact = (1.0 - exp(-x)) / max(sigma, vec3(1e-20));
    return mix(exact, ds * (1.0 - 0.5 * x + x * x / 6.0), lessThan(x, vec3(0.002)));
}

ClMedium cl_optics(vec3 p, float t_vol) {
    float n = 0.35 + 0.25 * cl_billow(3.0 * p + vec3(0.0, 0.12 * t_vol, 0.0));
    float offset = (p.y + 0.12 + 0.31 * sin(3.2 * p.x + 1.7 * p.z + 0.28 * t_vol)) / 0.15;
    float ribbon = exp(-offset * offset);
    n = 0.30 * n + ribbon * (0.4 + 1.1 * cl_billow(5.0 * p));
    return ClMedium(vec3(n), vec3(0.95, 0.94, 0.91) * n, 0.27);
}

ClLamp cl_source_at(vec3 p, int j, float t_aim) {
    bool left = (j == 0);
    vec3 o = left ? vec3(-1.6, 0.9, -0.24) : vec3(1.6, 0.88, -0.12);
    vec3 v = o - p;
    float r = max(length(v), 0.001);
    vec3 aim = normalize(vec3(left ? 1.0 : -1.0, -0.56 + 0.13 * sin(0.6 * t_aim + float(j)), 0.15));
    float cone = smoothstep(0.978, 0.993, dot(-v / r, aim));
    return ClLamp(v / r, r, (left ? vec3(42.0, 12.0, 3.0) : vec3(3.0, 22.0, 45.0)) * cone / (0.18 + r * r));
}

float cl_light_trans(vec3 p, ClLamp lamp, float t_vol) {
    float end = min(lamp.reach, cl_volume_span(p, lamp.dir).y);
    if (end <= 0.0) {
        return 1.0;
    }
    float ds = end / 5.0;
    float tau = 0.0;
    for (int j = 0; j < 5; j++) {
        vec3 q = p + lamp.dir * ((float(j) + 0.5) * ds);
        tau += cl_optics(q, t_vol).extinction.x * cl_envelope(q) * ds;
    }
    return exp(-tau);
}

vec3 scene() {
    vec2 p_uv = scene_pos();
    vec2 uv = 2.0 * p_uv;
    float tr = u_travel;
    vec4 b = u_band_energy;
    vec4 bp = u_band_phase;
    float kk = kick();
    float t_vol = u_time * 1.45 + tr * 0.35;
    float t_aim = u_time * 1.25 + bp.y * 0.45;

    vec3 trail = prev_at(
        gate_warp_pos(p_uv, 0.004, 0.015, 0.010, 0.002 * sin(bp.z * 0.24)),
        0.54
    );

    vec3 eye = vec3(0.18, 0.26, 3.85 - 0.22 * u_travel_speed);
    vec3 f = normalize(vec3(0.0, -0.04, 0.0) - eye);
    vec3 right = normalize(cross(f, vec3(0.0, 1.0, 0.0)));
    vec3 rd = normalize(2.45 * f + uv.x * right + uv.y * cross(right, f));

    vec2 span = cl_volume_span(eye, rd);
    float floor_t = (rd.y < -0.0001) ? (-1.0 - eye.y) / rd.y : 1e4;
    vec3 sky_low = vec3(0.018, 0.022, 0.034);
    vec3 sky_high = vec3(0.035, 0.049, 0.072);
    vec3 floor_tint = vec3(0.14, 0.13, 0.12);
    vec3 bg = mix(sky_low, sky_high, smoothstep(-0.12, 0.47, rd.y));

    if (floor_t < 16.0) {
        vec3 p = eye + floor_t * rd;
        vec3 bounce = vec3(0.0);
        for (int j = 0; j < 2; j++) {
            ClLamp lamp = cl_source_at(p, j, t_aim);
            float pulse = (j == 0) ? (0.65 + 1.25 * b.x + 0.65 * kk) : (0.65 + 1.25 * b.z + 0.45 * b.w);
            bounce += lamp.irradiance * pulse * max(lamp.dir.y, 0.0) * 0.04 * cl_light_trans(p, lamp, t_vol);
        }
        vec3 floor_col = floor_tint * (0.35 + 0.65 * (0.92 + 0.08 * cl_grain(18.0 * p))) + bounce;
        bg = mix(floor_col, bg, smoothstep(3.0, 16.0, floor_t));
    }

    float lo = max(0.0, span.x);
    float hi = min(floor_t, span.y);
    vec3 trans_acc = vec3(1.0);
    vec3 scatter = vec3(0.0);
    if (hi > lo) {
        float ds = (hi - lo) / 32.0;
        for (int i = 0; i < 32; i++) {
            vec3 p = eye + rd * (lo + (float(i) + 0.5) * ds);
            float env = cl_envelope(p);
            if (env <= 0.001) {
                continue;
            }
            ClMedium med = cl_optics(p, t_vol);
            vec3 sigma = med.extinction * env;
            if (max(sigma.x, max(sigma.y, sigma.z)) <= 1e-4) {
                continue;
            }
            vec3 source = vec3(0.04, 0.05, 0.08);
            for (int j = 0; j < 2; j++) {
                ClLamp lamp = cl_source_at(p, j, t_aim);
                float pulse = (j == 0) ? (0.70 + 1.35 * b.x + 0.85 * kk) : (0.70 + 1.35 * b.z + 0.65 * b.w);
                float ltr = cl_light_trans(p, lamp, t_vol);
                source += lamp.irradiance * pulse * cl_phase_hg(dot(rd, lamp.dir), med.g) * ltr;
            }
            vec3 w = cl_segment_weight(sigma, ds);
            scatter += trans_acc * w * (med.scattering * env * source);
            trans_acc *= exp(-sigma * ds);
        }
    }

    vec3 lin = scatter + trans_acc * bg;
    lin += vec3(0.35, 0.72, 1.00) * gate_star_streaks(p_uv, tr, 2.2, b.w, 0.90) * (0.04 + 0.24 * b.w);
    return mix(lin, max(lin, trail * 0.42), keep(0.22));
}

vec3 comp() {
    float drive = gate_comp_drive();
    return td_comp_srgb(v_uv, 0.30 + 0.14 * drive, 1.02 + 0.22 * energy());
}
