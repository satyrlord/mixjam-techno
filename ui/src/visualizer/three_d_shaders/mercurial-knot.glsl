// Mercurial Knot — Specular chrome trefoil knot with traveling energy pulses adapted from octopus7/rustlab
// (`sfxlab/effects/mercurial-knot`, MIT License, Copyright (c) 2026 octopus7).

vec3 mk_knot(float a, float t) {
    float r = 0.226 + 0.099 * cos(3.0 * a);
    vec3 p = vec3(r * td_polar(2.0 * a + 0.47 * t), 0.116 * sin(3.0 * a));
    return vec3(p.x, rot(0.37 * sin(t * 1.39)) * p.yz);
}

vec3 trefoil(vec2 uv_p) {
    vec4 b = u_band_energy;
    vec4 bp = u_band_phase;
    float kk = kick();
    float t = u_time * 0.85 + 0.42 * bp.y;

    vec3 ro;
    vec3 rd;
    td_camera(uv_p, 0.20 * sin(u_time * 0.26), 0.21, 1.48 - 0.12 * u_travel_speed, 1.72, ro, rd);

    vec3 o = ro - vec3(0.0, 0.308, 0.0);
    vec3 silver = vec3(0.74, 0.83, 0.96);
    vec3 cold = vec3(0.023, 0.817, 0.92);
    vec3 heat = vec3(1.00, 0.392, 0.039);
    vec3 c = td_floor(ro, rd, mix(cold, heat, 0.5) * (0.19 + 0.16 * b.x), 0.336);

    vec3 a0 = mk_knot(0.0, t);
    float cut = 7.0;
    vec3 axis = vec3(0.0);
    float phase = 0.0;
    vec3 halo = vec3(0.0);
    float pulse_gain = 0.009 + 0.004 * b.x + 0.004 * kk;

    for (int i = 1; i <= 96; i++) {
        float a = float(i) * TAU / 96.0;
        vec3 bv = mk_knot(a, t);
        vec3 p = td_trail(o, rd, a0, bv);
        float u = a - (1.0 - p.y) * TAU / 96.0;
        float pulse = 0.5 + 0.5 * cos(6.0 * u - 5.1 * t);
        float radius = 0.029 + pulse_gain * pulse;
        vec3 tint = mix(cold, heat, 0.5 + 0.5 * sin(3.0 * u - 2.55 * t));
        if (p.x < radius) {
            float depth = p.z - sqrt(max(0.0, radius * radius - p.x * p.x));
            if (depth < cut) {
                cut = depth;
                axis = mix(a0, bv, p.y);
                phase = u;
            }
        }
        halo = max(halo, tint * exp(-39.0 * max(0.0, p.x - radius)) * (0.28 + 0.20 * b.z));
        a0 = bv;
    }
    c += halo;

    if (cut < 7.0) {
        vec3 hit = o + rd * cut;
        for (int k = 0; k < 3; k++) {
            axis = mk_knot(phase, t);
            vec3 tangent = (mk_knot(phase + 0.002, t) - mk_knot(phase - 0.002, t)) * 250.0;
            phase += dot(hit - axis, tangent) / max(0.001, dot(tangent, tangent));
        }
        vec3 n = normalize(hit - mk_knot(phase, t));
        float edge = pow(1.0 - clamp(-dot(n, rd), 0.0, 1.0), 2.47);
        vec3 tint = mix(cold, heat, 0.5 + 0.5 * sin(3.0 * phase - 2.55 * t));
        float pulse = 0.5 + 0.5 * cos(6.0 * phase - 5.1 * t);
        float line = td_glow(sin(27.0 * phase - 4.84 * t), 0.093);
        c = td_brass(n, rd, mix(silver, tint, 0.71)) * 0.79
            + tint * (0.117 + 0.63 * edge + (0.31 + 0.25 * b.y) * pulse);
        c += silver * line * (0.51 + 0.35 * b.z);
    }

    float star_drive = 0.75 + 0.65 * b.w + 0.35 * u_punch.w;
    for (int j = 0; j < 44; j++) {
        float f = float(j);
        float u = f * TAU / 44.0 + t * 0.71;
        vec2 offset = td_polar(u * 9.0 + 1.19 * t);
        vec3 q = mk_knot(u, t) + vec3(offset * 0.078, 0.059 * cos(u * 3.0 + t));
        vec3 delta = q - o;
        if (dot(delta, rd) > cut) {
            continue;
        }
        vec3 tint = mix(cold, heat, 0.5 + 0.5 * sin(3.0 * u - 2.55 * t));
        float size = 0.0017 + 0.0011 * cos(t * 3.41 + f);
        c += tint * td_star(delta, rd, size) * star_drive;
    }
    return c;
}

#ifndef INHABITED
vec3 scene() {
    vec2 uv_p = scene_pos();
    vec3 trail_bg = prev_at(warp_from(uv_p, 1.003 + 0.005 * kick(), 0.0), 0.56);
    vec3 c = trefoil(uv_p);
    return mix(c, max(c, trail_bg * 0.32), keep(0.20));
}

vec3 comp() {
    return td_comp_srgb(v_uv, 0.34, 0.90 + 0.22 * energy());
}
#endif
