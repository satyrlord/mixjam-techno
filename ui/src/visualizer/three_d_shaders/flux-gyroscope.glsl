// Flux Gyroscope — Nested rotating metallic gimbals and arc bearings adapted from octopus7/rustlab
// (`sfxlab/effects/flux-gyroscope`, MIT License, Copyright (c) 2026 octopus7).

vec3 fg_local_gimbal(vec3 p, float t, int layer) {
    vec2 xz = rot(t * 0.71 - 0.41) * p.xz;
    vec3 q = vec3(xz.x, p.y, xz.y);
    vec3 a = vec3(q.x, rot(t * 1.38) * q.yz);
    if (layer == 0) {
        return a;
    }
    vec3 b = vec3(rot(-t * 1.97 + 1.36) * a.xy, a.z);
    if (layer == 1) {
        return b;
    }
    return vec3(b.x, rot(2.71 * t) * b.yz);
}

vec3 fg_gimbal(vec3 p, float t) {
    vec3 hit = vec3(length(p) - 0.092, 4.0, -1.0);
    for (int i = 0; i < 3; i++) {
        vec3 q = fg_local_gimbal(p, t, i);
        float f = float(i);
        float r = 0.329 - f * 0.078;
        float radius = length(q.xz);
        float ring = max(abs(radius - r) - 0.011, abs(q.y) - 0.020) - 0.004;
        vec3 axis = (i == 0) ? q.zxy : q.xzy;
        float axle = td_rod(abs(axis), vec3(r - 0.085, 0.0, 0.0), vec3(r + 0.017, 0.0, 0.0)) - 0.012;
        float edge = length(vec2(radius - r, abs(q.y) - 0.021)) - 0.005;
        float bearing = length(vec3(abs(axis.x) - r, axis.yz)) - 0.035;
        float housing = min(min(edge, bearing), axle);
        float cap = length(vec3(abs(axis.x) - r - 0.027, axis.yz)) - 0.018;
        float strip = length(vec2(radius - r - 0.015, q.y)) - 0.0035;
        if (ring < hit.x) {
            hit = vec3(ring, 1.0, f);
        }
        if (housing < hit.x) {
            hit = vec3(housing, 2.0, f);
        }
        float emit_d = min(cap, strip);
        if (emit_d < hit.x) {
            hit = vec3(emit_d, 3.0, f);
        }
    }
    return hit;
}

vec3 scene() {
    vec2 uv_p = scene_pos();
    vec4 b = u_band_energy;
    vec4 bp = u_band_phase;
    float kk = kick();
    float t_clk = u_time * 0.85 + 0.45 * bp.y;

    vec3 trail_bg = prev_at(warp_from(uv_p, 1.003 + 0.005 * kk, 0.0), 0.56);

    vec3 ro;
    vec3 rd;
    td_camera(uv_p, 0.22 * sin(u_time * 0.24), 0.21, 1.48 - 0.12 * u_travel_speed, 1.72, ro, rd);

    vec3 o = ro - TD_CENTER;
    vec2 edge = td_ball(o, rd, 0.39);
    vec3 aether = vec3(0.12, 0.71, 1.00);
    float surge = clamp(pow(0.5 + 0.5 * sin(t_clk * 3.4 + 0.96), 4.0) + 0.55 * b.x + 0.45 * kk, 0.0, 1.6);
    vec3 col = td_floor(ro, rd, aether * (0.10 + 0.11 * surge), 0.35);

    float solid = 10.0;
    float t = edge.x;
    float pulse_light = 0.0;
    for (int i = 0; i < 72 && t < edge.y; i++) {
        vec3 p = o + rd * t;
        vec3 obj = fg_gimbal(p, t_clk);
        if (obj.x < 0.00075) {
            vec2 e = vec2(0.0009, -0.0009);
            vec3 n = normalize(
                e.xyy * fg_gimbal(p + e.xyy, t_clk).x
                + e.yxy * fg_gimbal(p + e.yxy, t_clk).x
                + e.yyx * fg_gimbal(p + e.yyx, t_clk).x
                + e.xxx * fg_gimbal(p + e.xxx, t_clk).x
            );
            float light = 0.33 + 0.64 * max(0.0, dot(n, normalize(vec3(-0.71, 0.72, 0.45))));
            vec3 hue = mix(aether, vec3(0.91, 0.23, 0.04), obj.z * 0.5);
            vec3 material = (obj.y == 2.0) ? vec3(0.96, 0.56, 0.206) : vec3(0.091, 0.20, 0.33);
            col = td_brass(n, rd, material) * (0.49 + light * 0.62);
            col += aether * (0.16 + 0.28 * surge) * max(dot(n, -normalize(p)), 0.0);
            if (obj.y == 1.0) {
                vec3 q = fg_local_gimbal(p, t_clk, int(obj.z));
                vec3 mark = td_fold(q.xz, 48.0);
                float grooves = abs(abs(mark.y) - 0.004) + max(0.0, abs(q.y) - 0.013);
                col += hue * td_glow(grooves, 0.0012)
                    * (0.35 + 0.25 * sin(mark.z * 0.5236 + t_clk * 6.0) + 0.35 * b.z);
            }
            if (obj.y == 3.0) {
                col = hue * (0.72 + 0.35 * surge + 0.35 * abs(dot(n, rd)));
            }
            if (obj.y == 4.0) {
                float cloud = td_fbm3(p * 26.0 - vec3(0.0, t, t_clk * 1.1));
                float crack = td_glow(cloud - 0.49, 0.027);
                col = aether * (0.11 + 0.78 * crack + 0.46 * cloud)
                    + vec3(0.9) * pow(1.0 - abs(dot(n, rd)), 2.0);
            }
            solid = t;
            break;
        }
        float march_step = 0.94 * obj.x;
        pulse_light += exp(-51.0 * obj.x) * march_step * 1.55;
        t += march_step;
    }
    col += pulse_light * aether;

    float arc_drive = 0.35 + 0.85 * b.z + 0.50 * kk;
    for (int k = 0; k < 3; k++) {
        vec3 view = fg_local_gimbal(o, t_clk, k);
        vec3 look = fg_local_gimbal(rd, t_clk, k);
        float radius = 0.329 - 0.078 * float(k);
        vec3 axis = vec3(radius * cos(t_clk * 3.0), 0.0, radius * sin(t_clk * 3.0));
        vec3 hue = mix(aether, vec3(1.00, 0.31, 0.08), 0.5 * float(k));
        float band = td_plane(view, look, vec3(0.0, 1.0, 0.0), 0.0);
        if (band > 0.0 && band < solid) {
            vec2 px = (view + band * look).xz;
            float r = length(px);
            float a = polar_angle(px);
            float trail = exp(-3.5 * fract((3.0 * t_clk - a) / TAU));
            col += hue * td_glow(r - radius - 0.038, 0.0038) * trail;
        }
        if (dot(axis - view, look) < solid + 0.026) {
            col += hue * td_star(axis - view, look, 0.009) * (0.75 + 0.50 * b.w);
        }
        vec3 prev_pt = axis;
        float vein = 0.0;
        for (int j = 1; j <= 10; j++) {
            float h = float(j) / 10.0;
            vec3 u = vec3(float(k), float(j), t_clk * 12.0);
            vec3 n_off = vec3(td_noise3(u), td_noise3(u + 3.7), td_noise3(u - 4.1)) - 0.5;
            vec3 point = mix(axis, vec3(0.0), 0.83 * h) + n_off * 0.078 * sin(h * PI);
            vec3 bolt = td_trail(view, look, prev_pt, point);
            if (bolt.z < solid) {
                vein = max(vein, td_glow(bolt.x, 0.0022));
            }
            prev_pt = point;
        }
        col += hue * vein * (0.33 + 0.94 * surge) * arc_drive;
    }
    return mix(col, max(col, trail_bg * 0.34), keep(0.22));
}

vec3 comp() {
    return td_comp_srgb(v_uv, 0.36, 0.92 + 0.22 * energy());
}
