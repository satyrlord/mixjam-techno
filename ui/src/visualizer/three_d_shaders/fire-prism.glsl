// Fire Prism — Copper-framed Sierpinski fractal glass tetrahedron adapted from octopus7/rustlab
// (`sfxlab/effects/fire-prism`, MIT License, Copyright (c) 2026 octopus7).

const vec3 FP_VERTS[4] = vec3[4](
    vec3(1.0, 1.0, 1.0),
    vec3(-1.0, -1.0, 1.0),
    vec3(-1.0, 1.0, -1.0),
    vec3(1.0, -1.0, -1.0)
);

vec3 fp_face_lines(vec3 bary, float t) {
    vec3 uvw = bary;
    vec3 ink = vec3(0.0);
    for (int j = 0; j < 4; j++) {
        float f = float(j);
        float cut = max(uvw.x, max(uvw.y, uvw.z));
        float edge = abs(cut - 0.5);
        float wave = cos(7.32 * t - 13.0 * bary.x - 4.3 * bary.z - 1.71 * f);
        float beam = td_glow(edge, 0.0065 + 0.0019 * f) * (0.82 - 0.124 * f);
        ink += mix(vec3(1.00, 0.118, 0.019), vec3(1.00, 0.881, 0.313), 0.5 + 0.5 * wave) * beam;
        if (cut < 0.5) {
            break;
        }
        uvw = 2.0 * uvw - step(vec3(0.5), uvw);
    }
    return ink;
}

vec3 prism(vec2 uv_p) {
    vec4 b = u_band_energy;
    vec4 bp = u_band_phase;
    float kk = kick();
    float t = u_time * 0.85 + 0.35 * bp.y;

    vec3 ro;
    vec3 rd;
    td_camera(uv_p, 0.18 * sin(u_time * 0.25), 0.21, 1.48 - 0.12 * u_travel_speed, 1.72, ro, rd);

    mat2 yaw = rot(t * 0.827 - 0.41);
    mat2 pitch = rot(0.713 + 0.39 * sin(2.17 * t));
    vec2 px = yaw * ro.xz;
    vec2 qx = yaw * rd.xz;
    vec3 center = vec3(0.0, 0.331 + 0.027 * sin(t * 1.98), 0.0);
    vec3 o = vec3(px.x, pitch * vec2(ro.y - center.y, px.y));
    vec3 d = vec3(qx.x, pitch * vec2(rd.y, qx.y));

    float scale = 0.193 + 0.017 * sin(2.64 * t) + 0.014 * kk;
    float flare = clamp(0.5 + 0.5 * sin(4.2 * t) + 0.45 * b.x + 0.35 * kk, 0.0, 1.5);
    vec3 fire = vec3(1.00, 0.161, 0.014);
    vec3 gold = vec3(1.00, 0.651, 0.168);

    vec3 col = td_floor(ro, rd, fire * (0.179 + 0.156 * flare), 0.281);
    float center_glow = td_ray(-o, d);
    col += fire * 0.41 * exp(-center_glow * center_glow * 84.0) * (0.85 + 0.45 * b.x);
    col += gold * td_star(-o, d, 0.014 + 0.012 * flare);

    float depth = 10.0;
    vec3 reflection = vec3(0.0);
    float line_drive = 0.80 + 0.55 * b.y + 0.40 * b.z;
    for (int j = 0; j < 4; j++) {
        vec3 n = FP_VERTS[j];
        float h = td_plane(o, d, n, -scale);
        vec3 point = o + d * h;
        float av = (dot(point, FP_VERTS[(j + 1) % 4]) / scale + 1.0) * 0.25;
        float bv = (dot(point, FP_VERTS[(j + 2) % 4]) / scale + 1.0) * 0.25;
        float cv = 1.0 - av - bv;
        if (h > 0.0 && min(av, min(bv, cv)) > 0.0) {
            bool front = dot(d, n) > 0.0;
            float mask = front ? 0.83 : 0.23;
            vec3 ink = fp_face_lines(vec3(av, bv, cv), t + 0.47 * float(j)) * line_drive;
            float wave = td_glow(fract(av + 0.41 * bv - t * 0.42) - 0.5, 0.033);
            col += (ink + fire * 0.061 + gold * 0.074 * wave) * mask;
        }
    }

    for (int i = 0; i < 4; i++) {
        vec3 va = scale * FP_VERTS[i];
        for (int j = i + 1; j < 4; j++) {
            vec3 vb = scale * FP_VERTS[j];
            vec3 edge = td_trail(o, d, va, vb);
            float age = fract(t * 0.77 + float(i * 4 + j) * 0.364);
            if (edge.x < 0.126) {
                float edge_dist = edge.x;
                float fade = 1.0 - smoothstep(0.084, 0.126, edge_dist);
                float thread = td_glow(edge_dist, 0.0035);
                float band = td_glow(edge_dist - 0.011, 0.0017);
                float blaze = td_glow(edge.y - age, 0.043);
                reflection += fade * (gold * thread * (0.72 + 0.37 * blaze) + fire * band * 0.59);
                reflection += fade * gold * blaze * td_glow(edge_dist, 0.016) * 0.54;
            }
        }
        vec2 hit = td_ball(o - va, d, 0.024);
        if (hit.x < hit.y && hit.x < depth) {
            depth = hit.x;
            vec3 n = normalize(o + depth * d - va);
            col = td_brass(n, d, gold) + fire * 0.44;
        }
        col += gold * 0.24 * td_star(va - o, d, 0.0051) * (0.85 + 0.45 * b.w);
    }
    col += reflection * (0.85 + 0.40 * b.z);

    float spark_drive = 0.78 + 0.58 * b.w + 0.35 * u_punch.w;
    for (int i = 0; i < 84; i++) {
        float f = float(i);
        float age = fract(t * 0.84 + f * 0.61803);
        vec3 v = FP_VERTS[i % 4];
        vec3 direction = normalize(vec3(sin(f * 8.9), cos(f * 13.7), cos(f * 1.9)));
        vec3 pos = v * (scale + age * 0.039) + direction * 0.095 * age;
        col += mix(gold, fire, age)
            * td_glow(td_ray(pos - o, d), 0.0016 + 0.0012 * abs(direction.x))
            * sin(PI * age) * spark_drive;
    }
    return col;
}

#ifndef INHABITED
vec3 scene() {
    vec2 uv_p = scene_pos();
    vec3 trail_bg = prev_at(warp_from(uv_p, 1.003 + 0.005 * kick(), 0.0), 0.56);
    vec3 col = prism(uv_p);
    return mix(col, max(col, trail_bg * 0.34), keep(0.22));
}

vec3 comp() {
    return td_comp_srgb(v_uv, 0.36, 0.90 + 0.22 * energy());
}
#endif
