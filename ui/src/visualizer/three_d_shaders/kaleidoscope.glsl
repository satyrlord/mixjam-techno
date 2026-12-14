// Kaleidoscope — 3D refractive cuboctahedron adapted from octopus7/rustlab
// (`sfxlab/effects/kaleidoscope`, MIT License, Copyright (c) 2026 octopus7).

struct KsFacets {
    float entry;
    float exit_t;
    vec3 normal_in;
    vec3 normal_out;
};

KsFacets ks_polytope(vec3 o, vec3 d, float size) {
    float entry = -10.0;
    float exit_t = 10.0;
    vec3 first = vec3(0.0);
    vec3 last = vec3(0.0);
    vec3 axes[7] = vec3[7](
        vec3(1.0, 0.0, 0.0),
        vec3(0.0, 1.0, 0.0),
        vec3(0.0, 0.0, 1.0),
        vec3(1.0, 1.0, 1.0),
        vec3(-1.0, 1.0, 1.0),
        vec3(1.0, -1.0, 1.0),
        vec3(1.0, 1.0, -1.0)
    );
    for (int i = 0; i < 7; i++) {
        vec3 n = axes[i];
        float proj = dot(n, d);
        float span = ((i >= 3) ? 1.82 : 1.0) * size;
        if (abs(proj) < 1e-7) {
            if (abs(dot(n, o)) > span) {
                entry = 11.0;
            }
            continue;
        }
        float a = (-span - dot(n, o)) / proj;
        float b = (span - dot(n, o)) / proj;
        float lo = min(a, b);
        float hi = max(a, b);
        if (lo > entry) {
            entry = lo;
            first = -sign(proj) * normalize(n);
        }
        if (hi < exit_t) {
            exit_t = hi;
            last = sign(proj) * normalize(n);
        }
    }
    return KsFacets(entry, exit_t, first, last);
}

float ks_gem_edge(vec3 p, float size) {
    vec3 q = abs(p);
    float max_face = max(q.x, max(q.y, q.z));
    float next_face = min(max(q.x, q.y), min(max(q.z, q.y), max(q.x, q.z)));
    float diag = (1.82 * size - dot(q, vec3(1.0))) * 0.57735;
    float next_diag = diag + 1.1547 * min(min(q.x, q.y), q.z);
    return min(min(size - next_face, next_diag), max(diag, size - max_face));
}

vec3 scene() {
    vec2 p = scene_pos();
    float tr = u_travel;
    float spd = u_travel_speed;
    vec4 b = u_band_energy;
    vec4 bp = u_band_phase;
    float k = kick();

    vec3 trail = prev_at(
        gate_warp_pos(p, 0.005, 0.018, 0.016, 0.004 * sin(bp.y * 0.40)),
        0.74
    );

    vec3 ro;
    vec3 rd;
    td_camera(p, 0.0, 0.21, 1.56 - 0.14 * spd, 1.75, ro, rd);

    mat2 heading = rot(bp.y * 0.44 - 0.71);
    mat2 roll = rot(0.43 * sin(bp.z * 0.58));
    vec2 u = heading * ro.xz;
    vec2 v = heading * rd.xz;
    vec3 o = vec3(roll * vec2(u.x, ro.y - 0.30 - 0.018 * sin(u_time * 1.4)), u.y);
    vec3 d = normalize(vec3(roll * vec2(v.x, rd.y), v.y));

    float size = 0.212 + 0.016 * b.x + 0.014 * k;
    KsFacets body = ks_polytope(o, d, size);
    vec3 violet = vec3(0.83, 0.065, 0.85);
    vec3 aqua = vec3(0.12, 0.97, 1.00);
    vec3 yellow = vec3(1.00, 0.69, 0.14);

    float rd2 = td_ray(o, d);
    vec3 col = vec3(0.004, 0.003, 0.012) + vec3(0.075, 0.026, 0.135) * exp(-18.0 * rd2 * rd2);

    float spec = sample_spec(clamp(0.15 + 0.70 * abs(p.x), 0.0, 1.0));
    float inner_drive = 0.55 + 0.65 * b.y + 0.55 * b.z + 0.35 * spec;

    if (body.exit_t > body.entry && body.exit_t > 0.0) {
        vec3 surface = o + body.entry * d;
        vec3 n = body.normal_in;
        vec3 dir = refract(d, n, 0.82);
        vec3 pt = surface + dir * 0.0001;
        float weight = 0.58;
        float edge = ks_gem_edge(surface, size);
        vec3 metal = td_brass(n, d, vec3(0.42, 0.51, 0.89));
        col = metal * (0.28 + 0.22 * b.x) + vec3(0.016, 0.023, 0.091);

        for (int i = 0; i < 6; i++) {
            KsFacets hit = ks_polytope(pt, dir, size);
            vec3 q = pt + dir * hit.exit_t;
            vec3 fold = td_fold(rot(bp.y * 0.52) * q.xy, 7.0);
            float ray_d = td_ray(pt, dir);
            float inner = abs(fold.x - 0.122) + 1.72 * abs(fold.y) - 0.062;
            vec3 ink = 0.48 + 0.44 * cos(vec3(0.0, 2.09, 4.19) + 31.0 * q.y + 23.0 * q.z + u_time);
            vec3 base = mix(ink, yellow, 0.5 + 0.5 * cos(41.0 * q.x - u_time * 1.2));
            float trim = td_glow(ks_gem_edge(q, size), 0.0025);
            col += weight * inner_drive * (ink * trim + base * td_glow(inner, 0.0047));
            col += weight * vec3(0.90, 0.74, 0.91) * td_star(-pt, dir, 0.008) * (0.5 + 0.6 * b.w);
            col += weight * ink * 0.27 * exp(-ray_d * 15.0) * (0.5 + 0.6 * b.y);
            weight *= 0.64;
            dir = reflect(dir, hit.normal_out);
            pt = q + dir * 0.0001;
        }
        col = mix(col, vec3(0.02, 0.03, 0.16), 0.42 * exp(-edge * 79.0));
        col += mix(aqua, violet, 0.5 + 0.5 * sin(18.0 * surface.z + u_time))
            * td_glow(edge, 0.0028) * (0.70 + 0.65 * k + 0.45 * b.z);
        col += pow(max(0.0, 1.0 - abs(dot(n, d))), 2.4) * vec3(0.35, 0.39, 0.61);
    }

    float star_drive = 0.35 + 0.85 * b.w + 0.35 * u_punch.w;
    for (int i = 0; i < 18; i++) {
        float f = float(i);
        float a = TAU * f / 18.0;
        float angle = a + bp.w * 0.45;
        vec2 su = td_polar(angle) * 0.365;
        vec3 pos = vec3(su.x, 0.125 * sin(3.0 * angle - u_time * 0.51), su.y);
        float t = dot(pos - o, d);
        if (body.exit_t > body.entry && t > body.entry) {
            continue;
        }
        vec3 ink = 0.57 + 0.42 * cos(vec3(0.0, 2.09, 4.19) + a);
        col += ink * td_star(pos - o, d, 0.0036) * star_drive;
    }

    // Forward travel prism rings and crystalline star-streaks around the gem.
    for (int f_idx = 0; f_idx < 4; f_idx++) {
        float fh = fract(float(f_idx) * 0.25 + tr * 0.30);
        float hit = td_plane(ro - TD_CENTER, rd, vec3(0.0, 0.0, 1.0), mix(-0.48, 0.44, fh));
        if (hit > 0.0) {
            vec2 qp = (ro - TD_CENTER + rd * hit).xy;
            vec3 fold = td_fold(rot(bp.y * 0.28 + fh) * qp, 7.0);
            float fade = sin(PI * fh) * smoothstep(0.08, 0.45, abs(rd.z));
            col += mix(aqua, violet, fh) * td_glow(abs(fold.x - 0.35), 0.0032) * fade * (0.10 + 0.28 * spd + 0.22 * b.z);
        }
    }
    col += mix(aqua, yellow, 0.35) * gate_star_streaks(p, tr, 2.7, b.w, 0.85) * (0.10 + 0.60 * b.w);

    return mix(col, max(col, trail), keep(0.34));
}

vec3 comp() {
    return gate_radial_comp(v_uv, gate_comp_drive(), 0.0060, 0.45);
}
