//! Stargate-inspired gate-travel Visualizer shaders (`Celestial Vortex`,
//! `Stargate Wormhole`, `Astral Conduit`, `Chromatic Slipstream`, and
//! `Quantum Aperture`).
//!
//! Pure dynamic algorithmic GLSL shaders (no static backdrop) that interleave
//! between landscapes in the Visualizer's continuous Stargate trip.

/// Shared wormhole projection, chevron-ring SDF, star-streaks, and radial
/// optical aberration helpers concatenated before each gate preset body.
pub(super) const GATE_HELPERS: &str = r#"
// Polar tunnel projection: returns vec3(angle_0_1, reciprocal_depth, radius).
vec3 gate_tunnel(vec2 p, float spin, float twist, float scale) {
    float r = max(length(p), 0.014);
    float a = polar_angle(p) + spin + twist / (r + 0.14);
    float theta = fract(a / TAU);
    float z = scale / r;
    return vec3(theta, z, r);
}

// Wrap the angular lattice over one turn. Depth stays unbounded.
float gate_noise(vec2 p, float angular_cells) {
    vec2 i = floor(p);
    vec2 corners = vec2(0.0, 1.0);
    return noise_cell(mod(i.x + corners, angular_cells), i.y + corners, fract(p));
}

// Energy-scaled feedback zoom keeping ambient travel serene and capping peak zoom.
float gate_warp_zoom(float idle_zoom, float travel_zoom, float bass_kick) {
    return 1.0 + idle_zoom + travel_zoom * u_travel_speed
        + bass_kick * u_band_energy.x * (0.25 + 0.75 * u_travel_speed);
}

// Energy-scaled feedback UV warp coordinate keeping ambient travel serene.
vec2 gate_warp_pos(vec2 p, float idle_zoom, float travel_zoom, float bass_kick, float turn) {
    return warp_from(
        p,
        gate_warp_zoom(idle_zoom, travel_zoom, bass_kick),
        turn * (0.25 + 0.75 * u_travel_speed)
    );
}

// Balanced multi-band driver for post-pass chromatic aberration so bass alone
// does not over-blur the screen.
float gate_comp_drive() {
    return (0.40 * u_band_energy.x + 0.35 * u_band_energy.z + 0.25 * u_band_energy.w)
        * (0.30 + 0.70 * u_travel_speed);
}

// Crisp segmented chevron / iris ring SDF mask at radius `rad`.
float gate_chevron_ring(vec2 p, float rad, float width, float rot_a, float count, float duty) {
    float r = length(p);
    float a = fract((polar_angle(p) + rot_a) / TAU);
    float cell = abs(fract(a * count) - 0.5) * 2.0;
    float arc = fade_out(duty - 0.12, duty, cell);
    float ring = fade_out(0.0, width, abs(r - rad));
    return arc * ring;
}

// Relativistic hyperspace star-streaks rushing outward with energy-scaled speed
// and treble-reactive density.
float gate_star_streaks(vec2 p, float travel, float speed, float hi_band, float density) {
    float r = length(p);
    float a = polar_angle(p);
    float sectors = 96.0;
    float si = floor(fract(a / TAU) * sectors);
    float h = hash11(si * 17.3 + 3.1);
    float h2 = hash11(si * 43.7 + 9.7);
    float cell_z = 0.08 / max(r, 0.025) - travel * speed * (0.7 + 0.6 * h);
    float zi = floor(cell_z);
    float zf = fract(cell_z);
    float thresh = clamp(density + 0.08 - 0.24 * hi_band, 0.52, 0.94);
    float streak_on = step(thresh, hash21(vec2(si, zi)));
    float center_a = (si + 0.5) / sectors * TAU - PI;
    vec2 dir = vec2(cos(center_a), sin(center_a));
    float perp = abs(dot(p, vec2(-dir.y, dir.x)));
    float streak_w = 0.0020 + (0.0018 + 0.0022 * u_travel_speed) * r;
    float z_env = smoothstep(0.05, 0.25, zf) * fade_out(0.55 + 0.18 * u_travel_speed, 0.98, zf);
    return streak_on * z_env * fade_out(0.0, streak_w, perp) * smoothstep(0.03, 0.14, r) * (0.4 + 0.8 * h2);
}

// Radial chromatic aberration + bloom + filmic vignette shared across gates.
vec3 gate_radial_comp(vec2 uv, float drive, float aberration, float bloom_gain) {
    vec2 d = uv - 0.5;
    vec2 shift = d * (aberration * (0.28 + 1.05 * drive));
    vec3 c = vec3(
        img(clamp(uv + shift, 0.0, 1.0)).r,
        img(uv).g,
        img(clamp(uv - shift, 0.0, 1.0)).b
    );
    c += bloom(uv) * bloom_gain;
    return tonemap(c * 1.12) * mix(1.0, vignette(uv), 0.52);
}
"#;

/// Classic electric-blue Stargate wormhole with band-split liquid kawoosh, chevrons, and treble streaks.
pub(super) const STARGATE_WORMHOLE_BODY: &str = r#"
vec3 scene() {
    vec2 p = scene_pos();
    float tr = u_travel;
    float spd = u_travel_speed;
    vec4 b = u_band_energy;
    vec4 bp = u_band_phase;
    float bass_pulse = b.x * (0.55 + 0.45 * exp(-u_beat_phase * 5.0));

    vec2 q = warp_from(
        p,
        gate_warp_zoom(0.005, 0.024, 0.028),
        0.006 * (0.25 + 0.75 * spd) * sin(bp.y * 0.65)
    );
    vec3 trail = prev_at(q, 0.81);

    vec3 tun = gate_tunnel(p, bp.y * 0.28, 0.28 * sin(bp.z * 0.42), 0.38);
    float r = tun.z;
    float flow_z = tun.y - tr * 1.85;

    float rib1 = gate_noise(vec2(tun.x * 18.0, flow_z * 2.2), 18.0);
    float rib2 = gate_noise(vec2(tun.x * 36.0 + rib1 * 2.0, flow_z * 4.8 - bp.y * 0.9), 36.0);
    float spec = sample_spec(0.04 + 0.90 * abs(tun.x * 2.0 - 1.0));
    float walls = pow(clamp(rib1 * 0.62 + rib2 * 0.55, 0.0, 1.0), 1.65)
        * smoothstep(0.03, 0.24, r);

    // Bass drives deep sapphire liquid kawoosh shockwaves without flooding highs.
    float wave = 0.5 + 0.5 * sin(r * 26.0 - bp.x * 4.8 + rib1 * 3.0);
    float puddle = fade_out(0.04, 0.38, r) * (0.24 + 0.76 * pow(wave, 2.2)) * (0.16 + 0.82 * bass_pulse);

    vec3 col = mix(vec3(0.04, 0.28, 0.96), vec3(0.08, 0.84, 0.98), clamp(rib2 * 0.75 + 0.45 * b.y, 0.0, 1.0))
        * walls * (0.16 + 0.78 * b.y + 0.36 * b.x + 0.36 * spec);
    col += vec3(0.18, 0.54, 1.00) * puddle;

    // Low-mid rotates inner turquoise chevrons; high-mid counter-rotates gold-magenta arcs.
    float chev = gate_chevron_ring(p, 0.345 + 0.020 * b.y, 0.010 + 0.004 * b.y, bp.y * 0.45, 9.0, 0.48 + 0.16 * b.y);
    float outer_arc = gate_chevron_ring(p, 0.405 + 0.016 * b.z, 0.005 + 0.003 * b.z, -bp.z * 0.58, 9.0, 0.36 + 0.16 * b.z);
    col += mix(vec3(0.08, 0.88, 1.00), vec3(0.32, 1.00, 0.78), b.y) * chev * (0.22 + 1.05 * b.y);
    col += mix(vec3(1.00, 0.56, 0.12), vec3(1.00, 0.28, 0.66), b.z) * outer_arc * (0.18 + 1.10 * b.z);

    // Treble ignites crisp white-cyan star-streaks and sparkling horizon ticks.
    float stars = gate_star_streaks(p, tr, 3.4, b.w, 0.80);
    float ticks = gate_chevron_ring(p, 0.285 + 0.010 * b.w, 0.0035, bp.w * 0.85, 24.0, 0.26);
    col += vec3(0.88, 0.97, 1.00) * stars * (0.14 + 1.10 * b.w);
    col += vec3(0.92, 0.98, 1.00) * ticks * (0.08 + 0.85 * b.w);

    // Controlled sapphire-white portal eye breathing softly with bass.
    col += vec3(0.56, 0.86, 1.00) * fade_out(0.0, 0.072 + 0.018 * bass_pulse, r) * (0.26 + 0.48 * b.x);

    // 3D perspective receding 9-chevron portal rings and volumetric kawoosh depth.
    vec3 ro;
    vec3 rd;
    td_camera(p, 0.10 * sin(bp.y * 0.32), 0.05 * cos(bp.z * 0.28), 1.24, 1.70, ro, rd);
    vec3 eye = ro - TD_CENTER;
    for (int i = 0; i < 6; i++) {
        float h = fract(float(i) / 6.0 + tr * 0.26);
        float z_plane = mix(-0.48, 0.42, h);
        float hit = td_plane(eye, rd, vec3(0.0, 0.0, 1.0), z_plane);
        if (hit > 0.0) {
            vec2 plane = (eye + rd * hit).xy;
            float pr = length(plane);
            vec3 seg = td_fold(rot(bp.y * 0.42 - h * 1.2) * plane, 9.0);
            float chev_lock = 1.0 - smoothstep(0.016, 0.044, abs(seg.y));
            float ring_r = 0.27 + 0.04 * sin(h * PI) + 0.014 * b.x;
            float fade = sin(PI * h) * smoothstep(0.08, 0.45, abs(rd.z));
            float kawoosh = td_fbm3(vec3(plane * 5.2, z_plane * 3.5 - tr * 1.1));
            vec3 ring_col = mix(vec3(0.08, 0.86, 1.00), vec3(1.00, 0.62, 0.18), chev_lock * (0.45 + 0.55 * b.z));
            col += ring_col * td_glow(pr - ring_r, 0.0042) * (0.14 + 0.48 * chev_lock) * fade * (0.26 + 0.68 * b.y);
            col += vec3(0.14, 0.62, 1.00) * kawoosh * exp(-abs(pr - ring_r) * 14.0) * fade * (0.10 + 0.26 * bass_pulse);
        }
    }
    return mix(col, max(col, trail), keep(0.45));
}

vec3 comp() {
    return gate_radial_comp(v_uv, gate_comp_drive(), 0.0085, 0.44);
}
"#;

/// Twin helical star-rivers winding through a deep violet-indigo-gold astral nebula conduit.
pub(super) const ASTRAL_CONDUIT_BODY: &str = r#"
vec3 scene() {
    vec2 p = scene_pos();
    vec4 b = u_band_energy;
    vec4 bp = u_band_phase;
    vec3 trail = prev_at(
        gate_warp_pos(p, 0.004, 0.020, 0.022, -0.007 * cos(bp.y * 0.55)),
        0.82
    );

    vec3 tun = gate_tunnel(p, -bp.y * 0.26, 0.44 * cos(bp.z * 0.36), 0.44);
    float r = tun.z;
    float z = tun.y - u_travel * 1.65;

    // Low-mid weaves the orchid-magenta river; high-mid weaves the solar gold river.
    float braid_a = abs(sin((tun.x * TAU) + z * 1.85 + 0.65 * sin(z * 0.7 + bp.y * 0.9)));
    float braid_b = abs(cos((tun.x * TAU) - z * 1.55 - 0.55 * sin(z * 0.6 - bp.z * 1.1)));
    float filament_a = pow(clamp(1.0 - braid_a, 0.0, 1.0), 4.0);
    float filament_b = pow(clamp(1.0 - braid_b, 0.0, 1.0), 5.0);

    float nebula = gate_noise(vec2(tun.x * 12.0 + sin(z * 0.4 + bp.x * 0.5), z * 1.6), 12.0);
    float spec = sample_spec(0.05 + 0.88 * fract(z * 0.25));
    float depth_mask = smoothstep(0.025, 0.22, r);

    // Bass breathes deep violet nebula dust without overwhelming the twin rivers.
    vec3 col = vec3(0.24, 0.12, 0.82) * nebula * depth_mask * (0.18 + 0.68 * b.x);
    col += mix(vec3(0.68, 0.24, 1.00), vec3(1.00, 0.36, 0.88), b.y)
        * filament_a * depth_mask * (0.22 + 0.92 * b.y + 0.30 * spec);
    col += mix(vec3(1.00, 0.72, 0.24), vec3(1.00, 0.90, 0.46), b.z)
        * filament_b * depth_mask * (0.18 + 0.95 * b.z);

    // High-mid illuminates harmonic gate rings; treble spins crisp astral dust nodes.
    float ring_wave = abs(fract(z * 0.55 + bp.z * 0.08) - 0.5);
    float rings = fade_out(0.0, 0.052 + 0.015 * b.z, ring_wave) * depth_mask * (0.14 + 0.78 * b.z);
    col += vec3(0.98, 0.82, 0.42) * rings;

    float dust_ring = gate_chevron_ring(p, 0.31 + 0.018 * b.w, 0.005, bp.w * 0.72, 16.0, 0.28);
    col += vec3(0.92, 0.98, 1.00) * dust_ring * (0.10 + 0.85 * b.w);

    float stars = gate_star_streaks(p, u_travel, 2.9, b.w, 0.81);
    col += vec3(1.00, 0.92, 0.80) * stars * (0.14 + 1.05 * b.w);
    col += vec3(0.76, 0.58, 1.00) * fade_out(0.0, 0.065 + 0.015 * b.x, r) * (0.24 + 0.48 * b.x);

    // Twin 3D helical depth ribbons and star-nodes winding through the astral tunnel.
    vec3 ro;
    vec3 rd;
    td_camera(p, 0.11 * cos(bp.y * 0.28), 0.06 * sin(bp.z * 0.24), 1.24, 1.72, ro, rd);
    vec3 eye = ro - TD_CENTER;
    for (int strand = 0; strand < 2; strand++) {
        float offset_a = float(strand) * PI;
        vec3 rib_tint = (strand == 0) ? vec3(0.92, 0.36, 1.00) : vec3(1.00, 0.80, 0.34);
        float band_drive = (strand == 0) ? b.y : b.z;
        vec3 prev_pt = vec3(0.0);
        for (int s = 0; s <= 10; s++) {
            float u = float(s) / 10.0;
            float z_pos = mix(-0.46, 0.44, u);
            float ang = offset_a + u * 6.4 - u_travel * 1.35 + 0.35 * sin(bp.y * 0.5);
            float rad = 0.20 + 0.055 * sin(u * PI + bp.z * 0.35);
            vec3 pt = vec3(td_polar(ang) * rad, z_pos);
            if (s > 0) {
                vec3 seg = td_trail(eye, rd, prev_pt, pt);
                float env = sin(u * PI);
                col += rib_tint * td_glow(seg.x, 0.0032) * env * (0.18 + 0.58 * band_drive);
            }
            if (s == 3 || s == 7) {
                col += vec3(1.00, 0.94, 0.86) * td_star(pt - eye, rd, 0.0046) * (0.18 + 0.65 * b.w);
            }
            prev_pt = pt;
        }
    }

    return mix(col, max(col, trail), keep(0.46));
}

vec3 comp() {
    return gate_radial_comp(v_uv, gate_comp_drive(), 0.0065, 0.46);
}
"#;

/// Receding hexagonal hyperspace corridor whose frames split across the 4 frequency bands.
pub(super) const CHROMATIC_SLIPSTREAM_BODY: &str = r#"
float hex_tunnel_dist(vec2 p, float rot_a) {
    vec2 rp = rot(rot_a) * p;
    float a = polar_angle(rp);
    float seg = TAU / 6.0;
    return cos(floor(0.5 + a / seg) * seg - a) * length(rp);
}

vec3 scene() {
    vec2 p = scene_pos();
    float tr = u_travel;
    float spd = u_travel_speed;
    vec4 b = u_band_energy;
    vec4 bp = u_band_phase;

    vec2 q = warp_from(
        p,
        gate_warp_zoom(0.005, 0.026, 0.026),
        0.005 * (0.25 + 0.75 * spd) * sin(bp.y * 0.45)
    );
    vec3 trail = prev_at(q, 0.84);

    vec3 col = vec3(0.0);
    for (int i = 0; i < 6; i++) {
        float fi = float(i);
        float z = fract(fi / 6.0 - tr * 0.38);
        float band_v = (i < 2) ? b.x : ((i < 4) ? b.y : ((i == 4) ? b.z : b.w));
        float phase_v = (i < 2) ? bp.x * 0.36 : ((i < 4) ? -bp.y * 0.52 : ((i == 4) ? bp.z * 0.68 : -bp.w * 0.84));
        float rad = mix(0.025, 0.64, z * z) + 0.016 * band_v * z;
        float d = abs(hex_tunnel_dist(p, phase_v + fi * 0.22) - rad);
        float edge = fade_out(0.0, 0.0040 + (0.007 + 0.004 * band_v) * z, d) * smoothstep(0.04, 0.22, z);
        float spec = sample_spec(0.06 + fi * 0.15);
        vec3 hue = (i < 2)
            ? mix(vec3(0.62, 0.16, 0.96), vec3(1.00, 0.26, 0.44), 0.5 + 0.5 * sin(bp.x * 0.4 + fi))
            : ((i < 4)
                ? mix(vec3(0.08, 0.88, 0.66), vec3(0.16, 0.76, 1.00), 0.5 + 0.5 * sin(bp.y * 0.5 + fi))
                : ((i == 4)
                    ? vec3(1.00, 0.76, 0.20)
                    : vec3(0.88, 0.96, 1.00)));
        col += hue * edge * (0.22 + 0.95 * band_v + 0.32 * spec);
    }

    vec3 tun = gate_tunnel(p, bp.y * 0.20, 0.18 * sin(bp.z * 0.35), 0.34);
    float walls = gate_noise(vec2(tun.x * 24.0, tun.y * 3.0 - tr * 2.8), 24.0);
    vec3 wall_hue = mix(vec3(0.10, 0.52, 0.96), vec3(0.92, 0.42, 0.88), clamp(b.z * 0.85, 0.0, 1.0));
    col += wall_hue * pow(walls, 2.2) * smoothstep(0.04, 0.28, tun.z) * (0.14 + 0.42 * (b.y + b.z));

    float stars = gate_star_streaks(p, tr, 3.8, b.w, 0.79);
    col += vec3(0.95, 0.98, 1.00) * stars * (0.14 + 1.05 * b.w);

    // 3D perspective receding hexagonal frames and corner rail beams.
    vec3 ro;
    vec3 rd;
    td_camera(p, 0.09 * sin(bp.y * 0.36), 0.05 * sin(bp.z * 0.32), 1.22, 1.70, ro, rd);
    vec3 eye = ro - TD_CENTER;
    for (int i = 0; i < 5; i++) {
        float h = fract(float(i) / 5.0 + tr * 0.34);
        float z_plane = mix(-0.46, 0.44, h);
        float hit = td_plane(eye, rd, vec3(0.0, 0.0, 1.0), z_plane);
        if (hit > 0.0) {
            vec2 plane = (eye + rd * hit).xy;
            vec3 fold = td_fold(rot(bp.y * 0.32 + float(i) * 0.25) * plane, 6.0);
            float hex_edge = abs(fold.x - (0.24 + 0.03 * b.x));
            float fade = sin(PI * h) * smoothstep(0.08, 0.45, abs(rd.z));
            vec3 hex_hue = mix(vec3(0.12, 0.86, 1.00), vec3(1.00, 0.42, 0.76), h);
            col += hex_hue * td_glow(hex_edge, 0.0034) * fade * (0.16 + 0.52 * mix(b.y, b.z, h));
        }
    }
    for (int r_idx = 0; r_idx < 6; r_idx++) {
        float ang = float(r_idx) * (TAU / 6.0) + bp.y * 0.32;
        vec2 rail_xy = td_polar(ang) * 0.28;
        vec3 rail = td_trail(eye, rd, vec3(rail_xy, -0.44), vec3(rail_xy, 0.42));
        float pulse = fract(tr * 0.75 + float(r_idx) * 0.1667);
        float bead = td_glow(length(vec2(rail.x, (rail.y - pulse) * 0.28)), 0.0055);
        col += vec3(0.24, 0.92, 1.00) * td_glow(rail.x, 0.0020) * (0.10 + 0.30 * b.y)
            + vec3(1.00, 0.88, 0.52) * bead * (0.24 + 0.70 * b.w);
    }
    return mix(col, max(col, trail), keep(0.46));
}

vec3 comp() {
    return gate_radial_comp(v_uv, gate_comp_drive(), 0.0095, 0.46);
}
"#;

/// Layered counter-rotating glyph-aperture irises split cleanly across bass, mids, and treble.
pub(super) const QUANTUM_APERTURE_BODY: &str = r#"
vec3 scene() {
    vec2 p = scene_pos();
    vec4 b = u_band_energy;
    vec4 bp = u_band_phase;
    vec3 trail = prev_at(
        gate_warp_pos(p, 0.004, 0.022, 0.024, -0.005 * sin(bp.z * 0.5)),
        0.87
    );

    vec3 tun = gate_tunnel(p, bp.x * 0.28, -0.38 * sin(bp.y * 0.38), 0.36);
    float r = tun.z;
    float plasma = gate_noise(vec2(tun.x * 16.0, tun.y * 2.8 - u_travel * 2.3), 16.0);
    float spec_angle = 1.0 - abs(fract(tun.x * 2.0) * 2.0 - 1.0);
    float spec = sample_spec(0.08 + 0.84 * spec_angle);

    // Bass powers only the deep cobalt-indigo plasma backdrop and central eye.
    vec3 core_col = mix(vec3(0.06, 0.42, 0.96), vec3(0.38, 0.16, 0.92), smoothstep(0.18, 0.75, plasma));
    vec3 col = core_col * pow(plasma, 1.65) * smoothstep(0.02, 0.22, r) * (0.30 + 0.82 * b.x + 0.35 * spec);

    // Three counter-rotating iris rings: Low-Mid cyan, High-Mid magenta, Treble gold.
    float iris1 = gate_chevron_ring(p, 0.21 + 0.022 * b.y, 0.0085 + 0.003 * b.y, bp.y * 0.72, 12.0, 0.54 + 0.14 * b.y);
    float iris2 = gate_chevron_ring(p, 0.31 - 0.018 * b.z, 0.0080 + 0.003 * b.z, -bp.z * 0.66, 6.0, 0.44 + 0.16 * b.z);
    float iris3 = gate_chevron_ring(p, 0.41 + 0.016 * b.w, 0.0055 + 0.0025 * b.w, bp.w * 0.54, 18.0, 0.38 + 0.16 * b.w);

    col += vec3(0.16, 0.96, 1.00) * iris1 * (0.40 + 1.25 * b.y);
    col += vec3(1.00, 0.32, 0.82) * iris2 * (0.38 + 1.25 * b.z);
    col += vec3(1.00, 0.82, 0.26) * iris3 * (0.28 + 1.15 * b.w);

    // Treble & upper-mid transients spark crisp white-cyan lightning across aperture sectors.
    float arc_turn = polar_angle(p) / TAU + 0.5;
    float arc_a = gate_noise(vec2(arc_turn * 88.0, bp.w * 3.8), 88.0) - 0.5;
    float arc_ring = fade_out(0.0, 0.0052, abs(r - (0.26 + arc_a * (0.04 + 0.05 * b.w))));
    col += vec3(0.84, 0.98, 1.00) * arc_ring * (0.14 + 1.15 * b.w + 0.45 * u_punch.w + 0.35 * b.z);

    float stars = gate_star_streaks(p, u_travel, 3.3, b.w, 0.80);
    col += vec3(0.90, 0.96, 1.00) * stars * (0.16 + 1.05 * b.w);
    col += vec3(0.45, 0.88, 1.00) * fade_out(0.0, 0.055 + 0.018 * b.x, r) * (0.35 + 0.55 * b.x);

    // 3D quantum discharge arcs and glinting nodes leaping across receding aperture rings.
    vec3 ro;
    vec3 rd;
    td_camera(p, 0.08 * sin(bp.z * 0.34), 0.06 * cos(bp.y * 0.30), 1.24, 1.72, ro, rd);
    vec3 eye = ro - TD_CENTER;
    for (int a_idx = 0; a_idx < 4; a_idx++) {
        float fa = float(a_idx);
        float h = fract(fa * 0.25 + u_travel * 0.32);
        float z_arc = mix(-0.40, 0.38, h);
        float theta0 = fa * 1.570796 + bp.y * 0.65;
        float theta1 = theta0 + 0.95 + 0.35 * sin(bp.z * 0.7 + fa);
        vec3 p0 = vec3(td_polar(theta0) * 0.24, z_arc);
        vec3 p1 = vec3(td_polar(theta1) * 0.24, z_arc + 0.05 * sin(bp.w * 1.2 + fa));
        vec3 mid = mix(p0, p1, 0.5) + vec3(
            td_noise3(vec3(fa * 5.3, u_time * 1.8, z_arc * 6.0)) - 0.5,
            td_noise3(vec3(fa * 5.3 + 9.1, u_time * 1.8, z_arc * 6.0)) - 0.5,
            0.0
        ) * 0.10;
        float env = sin(PI * h);
        float d_arc = min(td_trail(eye, rd, p0, mid).x, td_trail(eye, rd, mid, p1).x);
        col += vec3(0.32, 0.96, 1.00) * td_glow(d_arc, 0.0028) * env * (0.24 + 0.85 * b.w + 0.40 * u_punch.w);
        col += vec3(1.00, 0.82, 0.38) * td_star(p0 - eye, rd, 0.0044) * env * (0.16 + 0.62 * b.z);
    }
    return mix(col, max(col, trail), keep(0.56));
}

vec3 comp() {
    return gate_radial_comp(v_uv, gate_comp_drive(), 0.008, 0.50);
}
"#;

/// Organic circular cosmic wormhole with band-mapped plasma veins, torus halos, astrolabe rings, and orbiting nodes.
pub(super) const CELESTIAL_VORTEX_BODY: &str = r#"
vec3 scene() {
    vec2 p = scene_pos();
    float tr = u_travel;
    float spd = u_travel_speed;
    vec4 b = u_band_energy;
    vec4 bp = u_band_phase;

    // Gentle orbital singularity banking with low-mid motion.
    vec2 sway = vec2(sin(bp.x * 0.45), cos(bp.y * 0.40)) * (0.018 + 0.018 * spd);
    vec2 pc = p - sway;
    float r = length(pc);
    float a = polar_angle(pc);

    vec2 q = warp_from(
        p,
        gate_warp_zoom(0.004, 0.023, 0.024),
        0.009 * (0.25 + 0.75 * spd) * sin(bp.y * 0.42)
    );
    vec3 trail = prev_at(q, 0.78);
    float vel = 0.30 + 0.70 * spd;

    vec3 tun = gate_tunnel(pc, bp.y * 0.30, 0.42 * sin(bp.z * 0.38) + 0.16, 0.40);
    float flow_z = tun.y - tr * 1.65;
    float warp1 = gate_noise(vec2(tun.x * 14.0 + sin(flow_z * 0.45), flow_z * 1.9), 14.0);
    float warp2 = gate_noise(vec2(tun.x * 28.0 - warp1 * 2.4, flow_z * 3.8 - bp.y * 0.45), 28.0);
    float warp3 = gate_noise(vec2(tun.x * 48.0 + warp2 * 2.0, flow_z * 6.4 + bp.z * 0.35), 48.0);
    float plasma = clamp(warp1 * 0.48 + warp2 * 0.36 + warp3 * 0.26, 0.0, 1.0);
    float filament = pow(1.0 - abs(plasma * 2.0 - 1.0), 10.0);
    float depth_mask = smoothstep(0.03, 0.24, r);

    vec3 deep_col = mix(vec3(0.06, 0.24, 0.88), vec3(0.46, 0.14, 0.92), smoothstep(0.18, 0.82, warp1));
    vec3 vein_col = mix(vec3(0.08, 0.86, 0.98), vec3(0.64, 0.28, 1.00), clamp(b.z * 0.85, 0.0, 1.0));
    vec3 col = deep_col * pow(plasma, 2.2) * depth_mask * (0.10 + 0.62 * b.x);
    col += vein_col * filament * depth_mask * (0.10 + 0.64 * b.y + 0.28 * b.z) * vel;

    // Seven receding torus halos: inner set responds to low-mid, outer set to high-mid.
    for (int i = 0; i < 7; i++) {
        float fi = float(i);
        float z = fract(fi / 7.0 - tr * 0.32);
        float band_h = (i < 3) ? b.y : b.z;
        float ph_h = (i < 3) ? bp.y * 1.15 : -bp.z * 1.35;
        float base_r = mix(0.032, 0.62, z * z);
        float ripple = sin(a * 5.0 + z * 5.0 - ph_h + fi * 1.1) * (0.008 + 0.010 * band_h) * z
            + cos(a * 3.0 - z * 3.5 + ph_h * 0.7) * 0.008 * z;
        float ring_d = abs(r - (base_r + ripple));
        float halo = fade_out(0.0, 0.005 + (0.006 + 0.006 * band_h) * z, ring_d) * smoothstep(0.04, 0.20, z);
        vec3 hue = (i < 3)
            ? mix(vec3(0.12, 0.88, 0.96), vec3(0.28, 1.00, 0.70), z)
            : mix(vec3(1.00, 0.42, 0.78), vec3(1.00, 0.78, 0.30), z);
        col += hue * halo * (0.08 + 0.58 * band_h) * vel;
    }

    // Counter-rotating circular astrolabe rings: turquoise low-mid & magenta high-mid.
    float astro_in = gate_chevron_ring(pc, 0.235 + 0.020 * b.y, 0.0085, bp.y * 0.62, 12.0, 0.50 + 0.14 * b.y);
    float astro_out = gate_chevron_ring(pc, 0.365 - 0.016 * b.z, 0.0065, -bp.z * 0.54, 18.0, 0.40 + 0.16 * b.z);
    col += vec3(0.20, 0.96, 1.00) * astro_in * (0.16 + 0.92 * b.y);
    col += vec3(1.00, 0.46, 0.84) * astro_out * (0.14 + 0.95 * b.z);

    // Six golden-white nodes orbiting on treble phase & intensity.
    for (int j = 0; j < 6; j++) {
        float fj = float(j);
        float oa = fj * (TAU / 6.0) + bp.w * 0.85;
        float orad = 0.295 + 0.024 * sin(bp.w * 1.1 + fj * 1.7) + 0.016 * b.w;
        vec2 node = vec2(cos(oa), sin(oa)) * orad;
        float glow = fade_out(0.0, 0.015 + 0.009 * b.w, length(pc - node));
        col += vec3(1.00, 0.90, 0.52) * glow * (0.20 + 0.95 * b.w);
    }

    float stars = gate_star_streaks(pc, tr, 3.4, b.w, 0.79);
    col += vec3(0.90, 0.96, 1.00) * stars * (0.14 + 1.00 * b.w);

    float corona = fade_out(0.0, 0.082 + 0.020 * b.x, r);
    col += mix(vec3(0.32, 0.78, 1.00), vec3(0.96, 0.98, 1.00), fade_out(0.0, 0.036, r))
        * corona * (0.22 + 0.48 * b.x);

    // 3D tilted astrolabe ring planes, volumetric plasma sheen, and diffraction star-nodes.
    vec3 ro;
    vec3 rd;
    td_camera(pc, 0.14 * sin(bp.y * 0.30), 0.09 * cos(bp.z * 0.26), 1.24, 1.72, ro, rd);
    vec3 eye = ro - TD_CENTER;
    for (int i = 0; i < 4; i++) {
        float fi = float(i);
        float h = fract(fi * 0.25 + tr * 0.28);
        vec3 n_plane = normalize(vec3(0.22 * sin(bp.y * 0.45 + fi), 0.18 * cos(bp.z * 0.40 - fi), 1.0));
        float z_off = mix(-0.38, 0.36, h);
        float hit = td_plane(eye - vec3(0.0, 0.0, z_off), rd, n_plane, 0.0);
        if (hit > 0.0) {
            vec3 hp = eye + rd * hit - vec3(0.0, 0.0, z_off);
            float hr = length(hp.xy);
            float ring_r = 0.22 + 0.06 * sin(h * PI);
            float fog = td_fbm3(vec3(hp.xy * 6.0, z_off * 4.0 - tr * 0.85));
            float fade = sin(PI * h) * smoothstep(0.08, 0.45, abs(dot(rd, n_plane)));
            vec3 tint = mix(vec3(0.14, 0.92, 1.00), vec3(1.00, 0.48, 0.84), h);
            col += tint * td_glow(hr - ring_r, 0.0036) * fade * (0.18 + 0.56 * mix(b.y, b.z, h)) * vel;
            col += vec3(0.46, 0.22, 0.96) * fog * exp(-abs(hr - ring_r) * 16.0) * fade * (0.10 + 0.24 * b.x);
        }
    }
    for (int j = 0; j < 4; j++) {
        float fj = float(j);
        float oa = fj * (TAU / 4.0) + bp.w * 0.72;
        vec3 orb = vec3(td_polar(oa) * 0.26, 0.18 * sin(oa * 2.0 - tr * 1.2));
        col += vec3(1.00, 0.92, 0.58) * td_star(orb - eye, rd, 0.0048) * (0.18 + 0.68 * b.w);
    }
    return mix(col, max(col, trail), keep(0.42));
}

vec3 comp() {
    return gate_radial_comp(v_uv, gate_comp_drive(), 0.0085, 0.40);
}
"#;
