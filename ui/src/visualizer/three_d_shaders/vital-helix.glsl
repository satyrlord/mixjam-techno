// Vital Helix — Occluded 3D double helix with upward scanning activation wave adapted from octopus7/rustlab
// (`sfxlab/effects/vital-helix`, MIT License, Copyright (c) 2026 octopus7).

const vec3 VH_MINT = vec3(0.064, 0.93, 0.69);
const vec3 VH_AZURE = vec3(0.025, 0.42, 1.00);
const vec3 VH_CORAL = vec3(1.00, 0.23, 0.29);
const vec3 VH_CITRUS = vec3(1.00, 0.76, 0.14);

vec3 vh_radial(float a, float radius, float y) {
    vec2 v = td_polar(a) * radius;
    return vec3(v.x, y, v.y);
}

vec3 vh_strand(float u, float side, float t) {
    float a = 11.61 * u + t * 1.29 + PI * side;
    float r = 1.11 + 0.11 * sin(u * 8.27 - t * 3.09);
    return vh_radial(a, r, (u - 0.5) * 6.93);
}

vec4 vh_bead(vec3 o, vec3 d, vec3 center, float radius, vec3 hue, vec4 old_hit) {
    vec2 depth = td_ball(o - center, d, radius);
    if (depth.y < depth.x || depth.x > old_hit.w) {
        return old_hit;
    }
    vec3 n = normalize(o + d * depth.x - center);
    float shine = pow(max(dot(reflect(d, n), normalize(vec3(-0.74, 0.2, 0.77))), 0.0), 13.0);
    float edge = pow(1.0 - abs(dot(n, d)), 2.0);
    float light = dot(n, normalize(vec3(-0.79, 1.0, 0.32)));
    return vec4(
        hue * (0.69 + 0.27 * light) + vec3(0.92, 0.97, 1.00) * (shine + 0.68 * edge),
        depth.x
    );
}

vec3 scene() {
    vec2 uv_p = scene_pos();
    vec4 b = u_band_energy;
    vec4 bp = u_band_phase;
    float kk = kick();
    float t = u_time * 0.85 + 0.32 * bp.y;

    vec3 trail_bg = prev_at(warp_from(uv_p, 1.003 + 0.005 * kk, 0.0), 0.56);

    vec3 ro;
    vec3 rd;
    td_camera(uv_p, 0.18 * sin(u_time * 0.25), 0.21, 1.48 - 0.12 * u_travel_speed, 1.72, ro, rd);

    vec3 eye = (ro - TD_CENTER) * 10.0;
    mat2 axis = rot(0.51 + 0.16 * sin(t));
    vec3 o = vec3(axis * eye.xy, eye.z);
    vec3 d = vec3(axis * rd.xy, rd.z);

    vec4 img_hit = vec4(td_floor(ro, rd, VH_MINT * (0.14 + 0.10 * b.x), 0.27), 1e4);
    float wave = fract(0.29 * t) * 1.48 - 0.24;
    float activation = sin(PI * clamp(wave, 0.0, 1.0)) * (0.85 + 0.45 * b.z);
    float bead_gain = 1.0 + 0.16 * b.x + 0.12 * kk;

    for (int i = 0; i <= 19; i++) {
        float u = float(i) / 19.0;
        float dv = (u - wave) / 0.106;
        float pulse = exp(-dv * dv);
        vec3 a = vh_strand(u, 0.0, t);
        vec3 bv = vh_strand(u, 1.0, t);
        float r = (0.128 + 0.065 * pulse) * (1.0 + 0.12 * sin(u * 26.21 + t * 2.6)) * bead_gain;
        img_hit = vh_bead(o, d, a, r, mix(VH_AZURE, VH_MINT, u), img_hit);
        img_hit = vh_bead(o, d, bv, r, mix(VH_CORAL, VH_CITRUS, u), img_hit);
    }

    float occlusion = img_hit.w;
    for (int side = 0; side < 2; side++) {
        vec3 last = vh_strand(0.0, float(side), t);
        for (int i = 1; i <= 40; i++) {
            vec3 p = vh_strand(float(i) / 40.0, float(side), t);
            vec3 hit = td_trail(o, d, last, p);
            if (hit.x < 0.068) {
                occlusion = min(occlusion, hit.z + 0.11);
            }
            last = p;
        }
    }

    vec3 rgb = img_hit.rgb;
    float rung_drive = 0.80 + 0.50 * b.y + 0.35 * kk;
    for (int i = 0; i <= 19; i++) {
        float u = float(i) / 19.0;
        float d1 = (u - wave) / 0.091;
        float d2 = (u - wave - 0.112) / 0.081;
        float pulse = exp(-d1 * d1);
        float opening = 0.87 * exp(-d2 * d2);
        vec3 a = vh_strand(u, 0.0, t);
        vec3 bv = vh_strand(u, 1.0, t);
        vec3 hit = td_trail(o, d, a, bv);
        float gap = (1.0 - 2.0 * abs(hit.y - 0.5)) - 1.0 + opening;
        float dist = length(vec2(hit.x, max(gap, 0.0)));
        if (hit.z < occlusion) {
            vec3 hue = mix(mix(VH_AZURE, VH_MINT, u), mix(VH_CORAL, VH_CITRUS, u), smoothstep(0.45, 0.55, hit.y));
            rgb += hue * (0.59 + 0.63 * pulse) * td_glow(dist, 0.038 + 0.021 * pulse) * rung_drive;
            rgb += vec3(0.81, 1.00, 0.93) * pulse * td_glow(dist, 0.016) * rung_drive;
        }
    }

    for (int j = 0; j < 2; j++) {
        float side = float(j);
        vec3 last = vh_strand(0.0, side, t);
        vec3 core = vec3(0.0);
        for (int i = 1; i <= 54; i++) {
            float u = float(i) / 54.0;
            vec3 p = vh_strand(u, side, t);
            vec3 hit = td_trail(o, d, last, p);
            if (hit.z < occlusion) {
                float d_p = (u - wave) / 0.086;
                float pulse = exp(-d_p * d_p);
                vec3 hue = mix(mix(VH_AZURE, VH_MINT, u), mix(VH_CORAL, VH_CITRUS, u), side);
                vec3 band = hue * (td_glow(hit.x, 0.076) * 0.84 + td_glow(hit.x, 0.22) * 0.084);
                core = max(core, band + vec3(0.86, 1.00, 0.95) * td_glow(hit.x, 0.031) * (0.62 + 0.76 * pulse));
            }
            last = p;
        }
        rgb += core * (0.85 + 0.40 * b.y);
    }

    vec3 center = vec3(0.0, (wave - 0.5) * 6.93, 0.0);
    if (activation > 0.0) {
        vec3 last = center + vh_radial(0.0, 1.71, 0.0);
        vec3 scan = vec3(0.0);
        for (int i = 1; i <= 48; i++) {
            float a = float(i) * TAU / 48.0;
            vec3 p = center + vh_radial(a, 1.71, 0.0);
            vec3 hit = td_trail(o, d, last, p);
            float angle = a - (1.0 - hit.y) * TAU / 48.0;
            vec3 hue = mix(VH_CITRUS, VH_MINT, 0.5 + 0.5 * cos(angle + t));
            float tick = pow(max(cos(angle * 22.0 + t * 4.3), 0.0), 6.0);
            if (hit.z < occlusion) {
                scan = max(scan, hue * td_glow(hit.x, 0.019 + 0.025 * tick));
            }
            last = p;
        }
        rgb += scan * activation;
    }

    float r_ray = td_ray(o - center, d) / 1.59;
    rgb += VH_MINT * activation * 0.21 * exp(-r_ray * r_ray);

    float spark_drive = 0.78 + 0.55 * b.w + 0.35 * u_punch.w;
    for (int i = 0; i < 45; i++) {
        float j = float(i);
        float a = fract(0.32 * t + 0.61803 * j);
        vec3 p = vh_radial(j * 3.73 + a * 2.46, 1.66 + 0.61 * td_hash21(vec2(j, 93.0)), 7.2 * a - 3.6);
        if (dot(p - o, d) > img_hit.w) {
            continue;
        }
        float width = 0.014 + 0.033 * td_hash21(vec2(j, 31.0));
        vec3 hue = mix(VH_MINT, VH_CITRUS, 0.5 + 0.5 * cos(j * 2.43));
        rgb += hue * td_star(p - o, d, width) * 0.61 * sin(PI * a) * spark_drive;
    }
    return mix(rgb, max(rgb, trail_bg * 0.34), keep(0.22));
}

vec3 comp() {
    return td_comp_srgb(v_uv, 0.36, 0.90 + 0.22 * energy());
}
