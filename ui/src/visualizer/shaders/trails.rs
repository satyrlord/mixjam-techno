//! Shader bodies for the five trail presets.

/// A vortex that pulls the spectrum's ring out into spiral arms with band-split accents.
pub(super) const EVENT_HORIZON_BODY: &str = r#"
vec3 scene() {
    vec2 p = scene_pos();
    float r = length(p);
    float a = polar_angle(p);
    float tr = u_travel;
    float spd = u_travel_speed;
    vec4 b = u_band_energy;
    vec4 bp = u_band_phase;

    // Energy-scaled travel zoom and gentle orbital curl.
    float zoom = gate_warp_zoom(0.0025 + 0.003 * r, 0.015, 0.012);
    float turn = (0.004 + 0.008 * b.y) * (0.25 + 0.75 * spd) * sin(bp.y * 0.25) / (r + 0.30);
    vec2 q = warp_from(p, zoom, turn);
    q += 0.0028 * u_frame_scale * (0.2 + 0.8 * b.z) * (0.25 + 0.75 * spd)
        * vec2(sin(q.y * 9.0 + bp.z * 0.8), cos(q.x * 9.0 - bp.z * 0.7));
    vec3 col = prev_at(q, 0.84);

    // High-mid illuminates the main spectral horizon ring in magenta-gold hues.
    float u = abs(fract(a / TAU + 0.25) * 2.0 - 1.0);
    float s = sample_spec(0.03 + 0.90 * u);
    float ring_r = 0.115 + 0.025 * b.x + 0.15 * s * (0.35 + 0.75 * b.z);
    float ring = fade_out(0.0, 0.0032 + 0.004 * b.z, abs(r - ring_r));
    vec3 hue = mix(
        cosine_palette(
            u * 0.45 + bp.z * 0.12,
            vec3(0.55), vec3(0.45), vec3(1.0), vec3(0.02, 0.35, 0.68)
        ),
        vec3(1.00, 0.56, 0.28),
        0.35 * b.z
    );
    col += hue * ring * (0.24 + 0.78 * b.z + 0.40 * s);

    // Low-mid drives the rotating emerald-teal inner accretion chevron ring.
    float inner_ring = gate_chevron_ring(p, 0.085 + 0.016 * b.y, 0.0045, bp.y * 0.55, 8.0, 0.46 + 0.14 * b.y);
    col += vec3(0.10, 0.92, 0.84) * inner_ring * (0.20 + 0.90 * b.y);

    // Treble throws crisp ice-white sparks off the ring plus distant star-streaks.
    float cells = 48.0;
    float ci = floor((a / TAU + 0.5) * cells);
    float h = hash21(vec2(ci, floor(bp.w * 5.5)));
    float ca = (ci + 0.5) / cells * TAU - PI;
    vec2 sp = vec2(cos(ca), sin(ca)) * (ring_r + 0.03 + 0.09 * h);
    float spark = step(1.0 - (0.08 + 0.36 * b.w), h) * fade_out(0.0, 0.0055, length(p - sp));
    col += vec3(0.92, 0.97, 1.00) * spark * (0.18 + 1.05 * b.w);

    float stars = gate_star_streaks(p, tr, 3.0, b.w, 0.84);
    col += vec3(0.86, 0.94, 1.00) * stars * (0.12 + 0.78 * b.w);

    // Deep cobalt-amber gravitational core breathing with compressed bass.
    col += vec3(0.28, 0.54, 1.00) * fade_out(0.0, 0.052 + 0.012 * b.x, r) * (0.20 + 0.48 * b.x);

    // 3D tilted volumetric accretion disk and gravitational lensing star glints.
    vec3 ro;
    vec3 rd;
    td_camera(p, 0.12 * sin(bp.y * 0.30), 0.14 + 0.05 * cos(bp.z * 0.25), 1.32, 1.72, ro, rd);
    vec3 eye = ro - TD_CENTER;
    vec3 disk_n = normalize(vec3(0.18 * sin(bp.y * 0.35), 0.86, 0.48));
    float disk_hit = td_plane(eye, rd, disk_n, 0.0);
    if (disk_hit > 0.0) {
        vec3 hp = eye + rd * disk_hit;
        float dr = length(hp);
        float shell = smoothstep(0.10, 0.16, dr) * (1.0 - smoothstep(0.28, 0.46, dr));
        if (shell > 0.001) {
            vec2 dq = rot(-bp.y * 0.55 - 0.32 / (dr + 0.08)) * hp.xz;
            float wisp = td_fbm3(vec3(dq * 12.0, tr * 0.65));
            vec3 acc_col = mix(vec3(0.36, 0.14, 0.98), vec3(1.00, 0.52, 0.18), 1.0 - smoothstep(0.12, 0.34, dr));
            col += acc_col * shell * (0.16 + 0.84 * wisp * wisp) * (0.24 + 0.62 * b.y + 0.36 * b.z);
        }
    }
    for (int i = 0; i < 5; i++) {
        float fi = float(i);
        float oa = fi * (TAU / 5.0) + bp.w * 0.62;
        vec3 star_pt = vec3(td_polar(oa) * 0.24, 0.14 * sin(oa * 2.0 + tr * 1.1));
        col += vec3(0.96, 0.88, 1.00) * td_star(star_pt - eye, rd, 0.0046) * (0.16 + 0.68 * b.w);
    }
    return col;
}

vec3 comp() {
    return gate_radial_comp(v_uv, gate_comp_drive(), 0.0055, 0.42);
}
"#;

/// Polygons that change their sides at each bar, in a kaleidoscope that
/// echoes them outward in turning colors.
pub(super) const MANDALA_ENGINE_BODY: &str = r#"
vec2 fold(vec2 p, float n) {
    float a = polar_angle(p);
    float seg = TAU / n;
    a = abs(mod(a + seg * 0.5, seg) - seg * 0.5);
    return vec2(cos(a), sin(a)) * length(p);
}

float sd_poly(vec2 p, float radius, float n) {
    float seg = TAU / n;
    float a = polar_angle(p);
    return cos(floor(0.5 + a / seg) * seg - a) * length(p) - radius;
}

vec3 scene() {
    vec2 p = scene_pos();
    float k = kick();
    float bar = floor(u_beat_index / 4.0);
    float sides = 3.0 + mod(bar, 5.0);

    // The echoes grow outward, turn, and shift their hue; the fold keeps
    // them symmetric.
    vec2 q = warp_from(p, 1.012 + 0.020 * k, 0.004 + 0.008 * u_slow.y);
    vec3 col = prev_at(fold(q, 8.0), 0.93);
    col = hue_rotate(col, 0.025 * u_frame_scale);

    vec2 fp = fold(p, 6.0);
    for (int i = 0; i < 3; i++) {
        float fi = float(i);
        float dir = (i == 1) ? -1.0 : 1.0;
        vec2 rp = rot(u_time * (0.20 + 0.08 * fi) * dir) * fp;
        float radius = 0.07 + 0.075 * fi + 0.05 * u_fast.x * (1.0 - 0.3 * fi) + 0.025 * k;
        float d = abs(sd_poly(rp, radius, sides + fi));
        float line = fade_out(0.0, 0.0045, d);
        vec3 c = cosine_palette(
            fi * 0.21 + bar * 0.13 + u_time * 0.03,
            vec3(0.5), vec3(0.5), vec3(1.0), vec3(0.0, 0.33, 0.67)
        );
        col += c * line * (0.35 + 1.4 * sample_spec(0.06 + fi * 0.28));
    }

    // Beads ride out along the fold over each bar, lit by the highs.
    float bead_r = 0.06 + 0.34 * u_bar_phase;
    vec2 bead = vec2(cos(0.26), sin(0.26)) * bead_r;
    float beads = fade_out(0.0, 0.012, length(fp - bead));
    col += vec3(0.95, 0.92, 1.0) * beads * (0.2 + 1.2 * u_fast.w);

    // 3D perspective sacred brass-neon mandala ring and diffraction vertices.
    vec3 ro;
    vec3 rd;
    td_camera(p, 0.20 * sin(u_time * 0.24), 0.28 + 0.08 * cos(u_time * 0.20), 1.48, 1.75, ro, rd);
    vec3 eye = ro - TD_CENTER;
    float hit = td_plane(eye, rd, vec3(0.0, 1.0, 0.0), -0.04);
    if (hit > 0.0 && hit < 3.5) {
        vec2 qp = (eye + rd * hit).xz;
        float qr = length(qp);
        vec3 f3 = td_fold(rot(u_time * 0.22) * qp, 8.0);
        float spokes = td_glow(f3.y, 0.0045) * smoothstep(0.08, 0.14, qr) * (1.0 - smoothstep(0.32, 0.40, qr));
        float rim = td_glow(qr - (0.31 + 0.025 * k), 0.0052);
        vec3 seal_col = mix(vec3(0.22, 0.88, 1.00), vec3(1.00, 0.68, 0.26), 0.5 + 0.5 * sin(u_time * 0.4 + f3.z));
        col += seal_col * (rim * 0.45 + spokes * 0.30) * (0.24 + 0.72 * u_slow.y + 0.40 * k);
    }
    for (int j = 0; j < 6; j++) {
        float oa = float(j) * (TAU / 6.0) + u_time * 0.35;
        vec3 node = vec3(td_polar(oa) * 0.31, 0.06 * sin(oa * 3.0 + u_time * 1.2)).xzy;
        col += vec3(1.00, 0.94, 0.82) * td_star(node - eye, rd, 0.0044) * (0.16 + 0.64 * u_fast.w);
    }
    return col;
}

vec3 comp() {
    vec2 uv = v_uv;
    vec3 c = img(uv);
    // A thin bright edge on every shape, like neon tubes.
    vec3 edge = max(c - soft(uv, 2.0), 0.0);
    c += edge * 0.8 + bloom(uv) * 0.5;
    return tonemap(c * 1.05) * vignette(uv);
}
"#;

/// Veins of light in a slowly folding marble, carried by a flow without
/// sinks; the spectrum lights each vein.
pub(super) const INK_FLOW_BODY: &str = r#"
float flow_noise(vec2 p) {
    return 0.65 * vnoise(p) + 0.35 * vnoise(p * 2.03 + 17.1);
}

// The curl of a noise field: it swirls, and nothing piles up in it.
vec2 curl(vec2 p) {
    const float e = 0.05;
    float n = flow_noise(p);
    float nx = flow_noise(p + vec2(e, 0.0));
    float ny = flow_noise(p + vec2(0.0, e));
    return vec2(ny - n, n - nx) / e;
}

float fbm(vec2 p) {
    float sum = 0.0;
    float amp = 0.5;
    for (int i = 0; i < 5; i++) {
        sum += amp * vnoise(p);
        p = rot(0.6) * p * 2.02 + 11.7;
        amp *= 0.5;
    }
    return sum;
}

vec3 scene() {
    vec2 p = scene_pos();
    float k = kick();
    float e = energy();
    vec2 v = curl(p * 1.3 + vec2(0.0, u_time * 0.06));
    float speed = (0.002 + 0.004 * u_slow.y + 0.006 * k) * u_frame_scale;
    vec3 col = prev_at(p - v * speed, 0.90);

    // A marble folded twice: its veins are where the noise is at its middle.
    float t = u_time * 0.05;
    vec2 w = p * 1.8;
    vec2 o1 = vec2(fbm(w + vec2(0.0, t)), fbm(w + vec2(5.2, 1.3) - t));
    vec2 o2 = vec2(
        fbm(w + 3.0 * o1 + vec2(1.7, 9.2) + t * 0.7),
        fbm(w + 3.0 * o1 + vec2(8.3, 2.8))
    );
    float n = fbm(w + (2.5 + 0.8 * e) * o2);
    float vein = pow(1.0 - abs(n * 2.0 - 1.0), 14.0);
    vec3 hue = cosine_palette(
        o2.x * 1.4 + length(o1) * 0.6 + t * 0.4,
        vec3(0.5), vec3(0.5), vec3(1.0), vec3(0.0, 0.33, 0.67)
    );
    float band = sample_spec(0.05 + 0.8 * fract(o1.x * 1.7));
    col += hue * vein * (0.10 + 0.9 * band + 0.6 * k) * 0.12 * u_frame_scale;

    // 3D volumetric marble currents drifting smoothly through Z in u_volume_noise.
    vec3 vpos = vec3(p * 2.6 + o1 * 1.15, u_time * 0.16);
    float v_field = td_fbm3(vpos);
    float v_vein = pow(1.0 - abs(v_field * 2.0 - 1.0), 10.0);
    vec3 v_tint = mix(hue, vec3(0.45, 0.92, 1.00), 0.38);
    col += v_tint * v_vein * (0.12 + 0.65 * e + 0.45 * k) * 0.10 * u_frame_scale;
    return col;
}

vec3 comp() {
    vec2 uv = v_uv;
    vec3 c = img(uv);
    // Light the ink as a liquid: its blurred brightness is its height.
    vec2 px = vec2(3.0) / max(u_resolution, vec2(1.0));
    float hl = luma(soft(uv - vec2(px.x, 0.0), 1.0));
    float hr = luma(soft(uv + vec2(px.x, 0.0), 1.0));
    float hd = luma(soft(uv - vec2(0.0, px.y), 1.0));
    float hu = luma(soft(uv + vec2(0.0, px.y), 1.0));
    vec3 n = normalize(vec3(hl - hr, hd - hu, 0.06));
    float shine = pow(max(dot(n, normalize(vec3(-0.45, 0.55, 0.70))), 0.0), 28.0);
    c = c * (0.80 + 0.35 * n.z) + vec3(shine) * 0.30 * smoothstep(0.02, 0.25, luma(c));
    c += bloom(uv) * 0.45;
    return tonemap(c * 1.15) * vignette(uv);
}
"#;

/// A neon curve of turning harmonics, shaped by the spectrum, whose echoes
/// fall into the center in rainbow colors.
pub(super) const HARMONOGRAPH_BODY: &str = r#"
vec2 curve(float s, float t, float e) {
    float a = s * TAU;
    vec2 pt = vec2(sin(3.0 * a + t), sin(4.0 * a + t * 0.71 + 0.5));
    pt += 0.25 * vec2(sin(5.0 * a - t * 0.53), cos(2.0 * a + t * 0.37));
    float spec = sample_spec(0.04 + 0.85 * abs(fract(s * 2.0) * 2.0 - 1.0));
    return pt * (0.20 + 0.05 * e) * (1.0 + 0.30 * spec);
}

vec3 scene() {
    vec2 p = scene_pos();
    float k = kick();
    float e = energy();
    vec2 q = warp_from(p, 0.993 - 0.010 * k, 0.004);
    vec3 col = hue_rotate(prev_at(q, 0.95), 0.035 * u_frame_scale);

    float t = u_time * 0.25;
    const int N = 56;
    float best = 1e3;
    float best_s = 0.0;
    vec2 last = curve(0.0, t, e);
    for (int i = 1; i <= N; i++) {
        float s = float(i) / float(N);
        vec2 pt = curve(s, t, e);
        float d = sd_segment(p, last, pt);
        if (d < best) {
            best = d;
            best_s = s;
        }
        last = pt;
    }
    vec3 hue = cosine_palette(
        best_s + u_time * 0.05,
        vec3(0.55), vec3(0.45), vec3(1.0), vec3(0.0, 0.33, 0.67)
    );
    float line = fade_out(0.0, 0.0045, best);
    col += mix(hue, vec3(1.0), 0.35) * line * (0.35 + 0.9 * e + 0.6 * k);

    // 3D orbiting Lissajous ribbon with perspective depth and harmonic star nodes.
    vec3 ro;
    vec3 rd;
    td_camera(p, 0.28 * sin(u_time * 0.22), 0.22 * cos(u_time * 0.19), 1.48, 1.75, ro, rd);
    vec3 eye = ro - TD_CENTER;
    vec3 prev3 = vec3(0.0);
    for (int j = 0; j <= 20; j++) {
        float u = float(j) / 20.0;
        float a = u * TAU;
        vec3 pt3 = vec3(
            0.27 * sin(3.0 * a + t * 1.2),
            0.24 * sin(4.0 * a + t * 0.85 + 0.4),
            0.25 * cos(2.0 * a - t * 0.95)
        ) * (1.0 + 0.14 * e);
        if (j > 0) {
            vec3 seg = td_trail(eye, rd, prev3, pt3);
            vec3 r_hue = cosine_palette(
                u + u_time * 0.08,
                vec3(0.55), vec3(0.45), vec3(1.0), vec3(0.15, 0.45, 0.78)
            );
            col += r_hue * td_glow(seg.x, 0.0028) * (0.14 + 0.45 * e + 0.25 * k);
        }
        if ((j % 5) == 0 && j > 0) {
            col += vec3(0.96, 0.94, 1.00) * td_star(pt3 - eye, rd, 0.0042) * (0.14 + 0.55 * u_fast.w);
        }
        prev3 = pt3;
    }
    return col;
}

vec3 comp() {
    vec2 uv = v_uv;
    vec3 c = img(uv) + bloom(uv) * 0.65;
    return tonemap(c * 1.05) * vignette(uv);
}
"#;

pub(super) const FACETED_CRYSTAL_BODY: &str = r#"
vec3 crystal_vert(vec2 g, float t, float motion) {
    vec2 j = (hash22(g) - 0.5) * 0.42;
    vec2 s = g + j;
    vec2 w = vec2(s.x + 0.5 * s.y, 0.8660254 * s.y);
    float ph = hash21(g + 7.3) * 6.28318;
    float z = (0.34 + 0.14 * motion) * sin(t * 0.48 + ph);
    z += 0.10 * motion * cos(w.x * 1.4 - t * 0.7 + ph * 0.5);
    return vec3(w, z);
}

void tri_hit(
    vec2 wp, vec3 a, vec3 b, vec3 c,
    inout vec3 best_n, inout float best_edge, inout bool found
) {
    vec2 v0 = b.xy - a.xy;
    vec2 v1 = c.xy - a.xy;
    vec2 v2 = wp - a.xy;
    float denom = v0.x * v1.y - v1.x * v0.y;
    if (abs(denom) < 1e-5) {
        return;
    }
    float inv = 1.0 / denom;
    float u = (v2.x * v1.y - v1.x * v2.y) * inv;
    float v = (v0.x * v2.y - v2.x * v0.y) * inv;
    float w = 1.0 - u - v;
    if (u >= -0.002 && v >= -0.002 && w >= -0.002) {
        vec3 n = normalize(cross(b - a, c - a));
        if (n.z < 0.0) {
            n = -n;
        }
        float d0 = abs(v) * length(v0);
        float d1 = abs(u) * length(v1);
        float d2 = abs(w) * length(c.xy - b.xy);
        best_n = n;
        best_edge = min(d0, min(d1, d2));
        found = true;
    }
}

vec3 faceted_mesh_color(vec2 p, float t, float en, float kk) {
    vec2 wp = p * 2.45 + vec2(t * 0.055, sin(t * 0.09) * 0.08);
    vec2 base = floor(vec2(wp.x - 0.57735027 * wp.y, 1.1547005 * wp.y));
    vec3 best_n = vec3(0.0, 0.0, 1.0);
    float best_edge = 1.0;
    bool found = false;
    for (int dy = -1; dy <= 1; dy++) {
        for (int dx = -1; dx <= 1; dx++) {
            vec2 c = base + vec2(float(dx), float(dy));
            vec3 p00 = crystal_vert(c, t, en);
            vec3 p10 = crystal_vert(c + vec2(1.0, 0.0), t, en);
            vec3 p01 = crystal_vert(c + vec2(0.0, 1.0), t, en);
            vec3 p11 = crystal_vert(c + vec2(1.0, 1.0), t, en);
            tri_hit(wp, p00, p10, p11, best_n, best_edge, found);
            if (!found) {
                tri_hit(wp, p00, p11, p01, best_n, best_edge, found);
            }
            if (found) {
                break;
            }
        }
        if (found) {
            break;
        }
    }
    vec3 l1 = normalize(vec3(-0.84, 0.24, 0.50));
    vec3 l2 = normalize(vec3(0.84, -0.20, 0.50));
    float d1 = pow(max(dot(best_n, l1), 0.0), 1.45);
    float d2 = pow(max(dot(best_n, l2), 0.0), 1.45);
    float side_l = fade_out(-0.85, 0.95, p.x);
    float side_r = smoothstep(-0.95, 0.85, p.x);
    vec3 violet = mix(vec3(0.24, 0.06, 0.56), vec3(0.66, 0.26, 0.96), d1);
    vec3 magenta = mix(vec3(0.32, 0.04, 0.30), vec3(0.96, 0.16, 0.62), d2);
    float light_boost = 0.65 + 0.55 * en + 0.30 * kk;
    vec3 col = (violet * d1 * side_l + magenta * d2 * side_r) * 0.06 * light_boost;
    vec3 spec_h = normalize(vec3(0.15, 0.30, 0.94));
    float spec = pow(max(dot(best_n, spec_h), 0.0), 18.0);
    float crease = fade_out(0.0, 0.016, best_edge);
    col += mix(violet, magenta, side_r) * (spec * 0.10 + crease * 0.55) * light_boost;
    return col;
}

// The mask is premultiplied and mipmapped. It is sampled in uniform control
// flow, because a branch around `texture` leaves its mip level undefined.
vec4 sample_tribal_mask(vec2 p, float scale) {
    vec2 uv = vec2(p.x, -p.y) / max(scale, 0.001) + 0.5;
    vec2 inside = step(vec2(0.0), uv) * step(uv, vec2(1.0));
    return texture(u_mask, uv) * (inside.x * inside.y);
}

float tribal_mask_halo(vec2 p, float scale, float radius) {
    float acc = 0.0;
    for (int i = 0; i < 8; i++) {
        float a = float(i) * 0.78539816;
        vec2 off = vec2(cos(a), sin(a)) * radius;
        acc += sample_tribal_mask(p + off, scale).a;
    }
    return acc * 0.125;
}

vec3 crystal_flares_and_dust(vec2 p, float t, float en) {
    vec3 fcol = vec3(0.0);
    vec2 grid = p * 7.5 + vec2(sin(t * 0.18), t * 0.14);
    vec2 id = floor(grid);
    vec2 f = fract(grid) - 0.5 - (hash22(id) - 0.5) * 0.65;
    float lit = step(0.84, hash21(id + 3.1));
    float d = fade_out(0.0, 0.09, length(f)) * lit;
    fcol += vec3(0.95, 0.90, 1.0) * d * (0.28 + 0.35 * en);
    return fcol * (0.72 + 0.35 * en);
}

vec3 composite_tribal_mask(vec3 bg, vec2 p, float t, float en, float kk) {
    float pulse = clamp(kk, 0.0, 1.0);
    float scale = 0.44 * (1.0 + 0.06 * pulse);
    float halo_near = tribal_mask_halo(p, scale, 0.016 + 0.008 * pulse);
    float halo_wide = tribal_mask_halo(p, scale, 0.044 + 0.022 * clamp(en, 0.0, 1.2));
    float spec = sample_spec(fract(abs(polar_angle(p)) / 3.14159265 * 0.85 + t * 0.025));

    vec3 col = bg * (1.0 - 0.58 * halo_near);
    float contour = clamp(halo_near * 0.72 + halo_wide * 0.48, 0.0, 1.0);
    vec3 glow_tint = mix(vec3(0.10, 0.58, 0.72), vec3(0.72, 0.96, 0.84), spec);
    col += glow_tint * contour * (0.26 + 0.45 * en + 0.20 * pulse);

    vec4 mask = sample_tribal_mask(p, scale);
    float mask_luma = dot(mask.rgb / max(mask.a, 0.0001), vec3(0.299, 0.587, 0.114));
    vec3 lift = mask.rgb * (1.0 + smoothstep(0.35, 0.85, mask_luma) * (0.14 * en + 0.10 * pulse));
    return col * (1.0 - mask.a) + min(lift, vec3(mask.a));
}

vec3 scene() {
    float k = kick();
    float e = energy();
    vec2 p = scene_pos() * (1.0 - 0.03 * k);
    float t = u_time;

    vec3 col = faceted_mesh_color(p, t, e, k);
    col += crystal_flares_and_dust(p, t, e);

    // 3D volumetric prism sheen and orbiting crystalline star-glints behind the tribal mask.
    vec3 ro;
    vec3 rd;
    td_camera(p, 0.16 * sin(u_time * 0.22), 0.12 * cos(u_time * 0.18), 1.46, 1.75, ro, rd);
    vec3 eye = ro - TD_CENTER;
    float sheen = td_fbm3(vec3(p * 3.8, u_time * 0.22));
    col += mix(vec3(0.32, 0.12, 0.78), vec3(0.88, 0.22, 0.66), sheen)
        * pow(sheen, 3.0) * (0.10 + 0.18 * e);
    for (int i = 0; i < 10; i++) {
        float fi = float(i);
        float ang = fi * (TAU / 10.0) + u_time * 0.32;
        vec2 su = td_polar(ang) * (0.30 + 0.05 * sin(fi * 2.3 + u_time * 0.6));
        vec3 glint = vec3(su.x, 0.14 * sin(fi * 1.9 - u_time * 0.48), su.y);
        vec3 tint = mix(vec3(0.24, 0.88, 1.00), vec3(0.96, 0.34, 0.84), 0.5 + 0.5 * sin(fi));
        col += tint * td_star(glint - eye, rd, 0.0038) * (0.18 + 0.52 * u_fast.w + 0.20 * k);
    }

    float edge_ca = length(p) * 0.025 * k;
    col.r += edge_ca * 0.45;
    col.b += edge_ca * 0.55;
    vec3 trail = prev_at(warp_from(scene_pos(), 1.012 + 0.03 * k, 0.0), 0.40);
    vec3 bg = mix(col, max(col, trail), keep(0.35));
    return composite_tribal_mask(bg, p, t, e, k);
}

vec3 comp() {
    vec2 uv = v_uv;
    return (img(uv) + bloom(uv) * 0.15) * mix(1.0, vignette(uv), 0.6);
}
"#;
