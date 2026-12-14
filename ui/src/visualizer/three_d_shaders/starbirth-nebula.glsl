// Starbirth Nebula — Front-to-back raymarched bipolar cavity around an ignited protostar adapted from octopus7/rustlab
// (`sfxlab/effects/starbirth`, MIT License, Copyright (c) 2026 octopus7).

vec3 sb_cloud_frame(vec3 p, float t) {
    vec2 tilt = rot(0.36 + 0.23 * sin(t * 0.46)) * p.xy;
    vec2 yaw = rot(t * 0.25) * vec2(tilt.x, p.z);
    return vec3(yaw.x, tilt.y, yaw.y);
}

vec3 scene() {
    vec2 uv_p = scene_pos();
    float tr = u_travel;
    float spd = u_travel_speed;
    vec4 b = u_band_energy;
    vec4 bp = u_band_phase;
    float kk = kick();
    float t_clk = u_time * 0.85 + 0.25 * bp.y + 0.18 * tr;

    vec3 trail = prev_at(
        gate_warp_pos(uv_p, 0.004, 0.016, 0.012, 0.003 * sin(bp.z * 0.28)),
        0.66
    );

    vec3 ro;
    vec3 rd;
    td_camera(uv_p, 0.22 * sin(u_time * 0.24), 0.20, 1.44 - 0.16 * spd, 1.72, ro, rd);

    vec3 o = sb_cloud_frame(ro - TD_CENTER, t_clk);
    vec3 d = sb_cloud_frame(rd, t_clk);
    vec2 bounds = td_ball(o, d, 0.439);

    vec3 aqua = vec3(0.124, 0.805, 1.00);
    vec3 amber = vec3(1.00, 0.42, 0.12);
    vec3 orchid = vec3(0.56, 0.12, 0.92);
    vec3 pink = vec3(0.95, 0.091, 0.34);

    float star = td_ray(o, d);
    float birth = clamp(0.5 + 0.5 * sin(t_clk * 1.9) + 0.40 * kk, 0.0, 1.4);
    vec3 bg = td_studio(rd)
        + aqua * gate_star_streaks(uv_p, tr, 2.5, b.w, 0.86) * (0.08 + 0.45 * b.w);
    vec3 c = bg;
    if (bounds.x > bounds.y) {
        return mix(c, max(c, trail * 0.42), keep(0.24));
    }

    float span = bounds.y - bounds.x;
    float march_step = span / 68.0;
    float absorb = 1.0;
    float core_att = 1.0;
    float center = -dot(o, d);
    vec3 gas = vec3(0.0);
    float neb_drive = 0.78 + 0.52 * b.y + 0.38 * b.z;

    for (int i = 0; i < 68; i++) {
        float t = bounds.x + (float(i) + 0.5) * march_step;
        vec3 p = o + d * t;
        float r = length(p);
        float h = abs(p.y);
        vec2 a = rot(4.0 * p.y - 0.31 * t_clk) * p.xz;
        float rho = length(a * vec2(1.0, 1.42));
        float shape = 0.042 + 0.158 * sin(min(2.95, 9.6 * h)) + 0.009 * birth;
        vec3 q = vec3(a.x, h - 0.039 * t_clk, a.y);
        float lump = td_fbm3(q * 12.0 + vec3(0.0, 0.0, 11.4 * sign(p.y)));
        float dust = td_fbm3(
            (p * 33.0 + vec3(2.1 * lump, 0.33 * t_clk, lump)) * vec3(1.13, 0.72, 1.27)
        );
        float mass = (lump - 0.5) * 0.18 + (dust - 0.5) * 0.064;
        float wall = rho - shape + mass;
        float cloud = 1.0 - smoothstep(0.277, 0.396, r);
        float shell = exp(-46.0 * abs(wall)) * cloud;
        float veil = exp(-17.0 * abs(wall)) * cloud;
        vec3 emission = mix(aqua, mix(orchid, pink, lump), smoothstep(0.07, 0.258, h + mass));
        float front = 0.5 + 0.5 * cos(42.0 * h - 2.6 * t_clk - mass * 62.0);
        float highlight = pow(dust, 2.3) + front * 0.31;
        float density = (1.0 - smoothstep(0.255, 0.397, r)) * smoothstep(0.12, 0.85, lump);
        float dark = 0.29 * veil + smoothstep(0.51, 0.79, dust) * density;
        float belt = exp(-92.0 * abs(p.y + mass * 0.22) - 19.0 * abs(rho - 0.135));
        vec3 hot = mix(emission, amber, smoothstep(0.61, 0.83, dust));
        gas += absorb * march_step
            * (hot * (shell * highlight * 23.0 + veil * 2.5) * density * 2.4 * neb_drive
                + amber * belt * 32.0 * (0.82 + 0.55 * b.x));
        absorb *= exp(-march_step * (dark * 14.0 + 0.79 * shell + belt * 12.0));
        if (t < center) {
            core_att = absorb;
        }
    }

    c += gas;
    c += core_att * (
        vec3(1.00, 0.81, 0.52) * td_star(o, d, 0.017) * (0.85 + 0.65 * kk)
        + aqua * td_glow(star, 0.059) * (0.84 + 0.72 * birth)
    );

    float cluster_drive = 0.78 + 0.60 * b.w + 0.35 * u_punch.w;
    for (int j = 0; j < 120; j++) {
        float id = float(j);
        float x = td_hash21(vec2(id, 1.2));
        float y = td_hash21(vec2(id, 3.7));
        float theta = 2.3999 * id;
        vec2 ring = td_polar(theta) * (0.12 + 0.24 * x);
        vec3 p = vec3(ring.x, 0.58 * (y - 0.5), ring.y);
        float z = length(p);
        float flicker = 0.73 + 0.26 * sin(t_clk * 3.0 + id);
        float w = 0.0011 + 0.0021 * pow(y, 5.0);
        float visibility = mix(absorb, 1.0, smoothstep(-0.09, 0.09, center - dot(p - o, d)));
        c += mix(amber, aqua, x) * td_star(p - o, d, w) * flicker * visibility
            * (1.0 - smoothstep(0.36, 0.434, z)) * cluster_drive;
    }
    vec3 res = mix(c, bg, smoothstep(0.376, 0.438, star));
    return mix(res, max(res, trail * 0.44), keep(0.24));
}

vec3 comp() {
    float drive = gate_comp_drive();
    return td_comp_srgb(v_uv, 0.34 + 0.14 * drive, 0.88 + 0.22 * energy());
}
