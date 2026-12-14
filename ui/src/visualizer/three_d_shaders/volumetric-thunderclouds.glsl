// Volumetric Thunderclouds — Domain-warped FBM & Worley storm deck with audio lightning flashes adapted from kevinraymond/fosfora
// (`assets/shaders/storm.wgsl`, MIT OR Apache-2.0 — used under the MIT License, Copyright (c) 2025-2026 Kevin Raymond).

float vt_fbm(vec2 p, int octaves, float gain) {
    float val = 0.0;
    float amp = 0.5;
    float freq = 1.0;
    for (int i = 0; i < 6; i++) {
        if (i >= octaves) {
            break;
        }
        val += amp * td_noise3(vec3(p * freq, 0.5));
        freq *= 2.0;
        amp *= gain;
    }
    return val;
}

float vt_worley(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    float k = 20.0;
    float res = 0.0;
    for (int y = -1; y <= 1; y++) {
        for (int x = -1; x <= 1; x++) {
            vec2 nb = vec2(float(x), float(y));
            vec2 pt = hash22(i + nb);
            vec2 diff = nb + pt - f;
            res += exp(-k * dot(diff, diff));
        }
    }
    return sqrt(max(0.0, -(1.0 / k) * log(max(res, 1e-6))));
}

vec3 scene() {
    vec2 p = scene_pos();
    float tr = u_travel;
    vec4 b = u_band_energy;
    vec4 bp = u_band_phase;
    float kk = kick();
    float e = energy();

    vec3 trail = prev_at(
        gate_warp_pos(p, 0.004, 0.015, 0.012, 0.003 * sin(bp.y * 0.25)),
        0.58
    );

    float flow_t = tr * 0.45 + u_time * 0.25;
    float ws = 0.75 * (1.0 + b.x * 0.42);
    vec2 wq = vec2(
        vt_fbm(p * 2.0 + vec2(0.0, flow_t * 0.25), 4, 0.5),
        vt_fbm(p * 2.0 + vec2(5.2, flow_t * 0.30), 4, 0.5)
    );
    vec2 qw = p + (wq - 0.5) * 0.30 * ws;
    vec2 wr = vec2(
        vt_fbm(qw * 2.0 + vec2(1.7, flow_t * 0.15), 3, 0.5),
        vt_fbm(qw * 2.0 + vec2(8.3, flow_t * 0.20), 3, 0.5)
    );
    vec2 wp = p + (wr - 0.5) * 0.25 * ws;
    vec2 toff = vec2(flow_t * 0.08);
    float density = vt_fbm(wp * 2.5 + toff, 5, 0.55) - vt_worley(wp * 2.0 + toff * 0.3) * 0.22;
    float cloud = smoothstep(0.18, 0.48, density);

    vec2 ldir = normalize(vec2(0.3, 0.5));
    float trans = 1.0;
    for (int i = 1; i <= 4; i++) {
        float sd = vt_fbm(wp + ldir * 0.03 * float(i) * 2.5 + toff, 3, 0.55);
        trans *= exp(-smoothstep(0.2, 0.5, sd) * 4.5 * 0.03);
    }

    float silver = cloud * (1.0 - cloud) * 4.0 * trans;
    float bright = cloud * trans * 0.65 + silver * 0.55 + cloud * 0.08;
    // One strike per two beats, at most 2.5 per second at 300 BPM.
    // Keep its position fixed until the light has faded.
    float phase = mod(u_beat_index, 2.0) + u_beat_phase;
    float flash_env = pow(1.0 - smoothstep(0.0, 0.42, phase), 2.0) * (0.45 + 0.95 * kk);
    float bidx = floor(u_beat_index * 0.5);
    vec2 fctr = (vec2(td_hash21(vec2(bidx, 0.0)), td_hash21(vec2(bidx, 1.0))) - 0.5)
        * vec2(aspect() * 0.6, 0.4);
    float fd = length(p - fctr);
    float flash_loc = exp(-fd * fd / 0.22) * flash_env;

    vec3 col = mix(vec3(0.010, 0.016, 0.040), vec3(0.024, 0.038, 0.095), cloud);
    col += mix(vec3(0.02, 0.07, 0.24), vec3(0.18, 0.42, 0.92), trans) * bright * (0.48 + 0.42 * e);
    col += mix(vec3(0.14, 0.32, 0.78), vec3(0.72, 0.86, 1.00), trans) * bright * flash_loc * 1.9;
    col += vec3(0.45, 0.75, 1.00) * gate_star_streaks(p, tr, 2.2, b.w, 0.90) * (0.04 + 0.25 * b.w);

    return mix(col, max(col, trail * 0.45), keep(0.24));
}

vec3 comp() {
    float drive = gate_comp_drive();
    return td_comp_srgb(v_uv, 0.28 + 0.14 * drive, 0.98 + 0.22 * energy());
}
