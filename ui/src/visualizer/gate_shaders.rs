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

// Crisp segmented chevron / iris ring SDF mask at radius `rad`.
float gate_chevron_ring(vec2 p, float rad, float width, float rot_a, float count, float duty) {
    float r = length(p);
    float a = fract((polar_angle(p) + rot_a) / TAU);
    float cell = abs(fract(a * count) - 0.5) * 2.0;
    float arc = fade_out(duty - 0.12, duty, cell);
    float ring = fade_out(0.0, width, abs(r - rad));
    return arc * ring;
}

// Relativistic hyperspace star-streaks rushing outward along radial sectors.
float gate_star_streaks(vec2 p, float t, float speed, float e, float density) {
    float r = length(p);
    float a = polar_angle(p);
    float sectors = 96.0;
    float si = floor(fract(a / TAU) * sectors);
    float h = hash11(si * 17.3 + 3.1);
    float h2 = hash11(si * 43.7 + 9.7);
    float cell_z = 0.08 / max(r, 0.025) - t * speed * (0.7 + 0.6 * h);
    float zi = floor(cell_z);
    float zf = fract(cell_z);
    float active_streak = step(density - 0.14 * e, hash21(vec2(si, zi)));
    float center_a = (si + 0.5) / sectors * TAU - PI;
    vec2 dir = vec2(cos(center_a), sin(center_a));
    float perp = abs(dot(p, vec2(-dir.y, dir.x)));
    float streak_w = 0.0022 + 0.0035 * r;
    float z_env = smoothstep(0.05, 0.25, zf) * fade_out(0.65, 0.98, zf);
    return active_streak * z_env * fade_out(0.0, streak_w, perp) * smoothstep(0.03, 0.14, r) * (0.4 + 0.8 * h2);
}

// Radial chromatic aberration + bloom + filmic vignette shared across gates.
vec3 gate_radial_comp(vec2 uv, float k, float aberration, float bloom_gain) {
    vec2 d = uv - 0.5;
    vec2 shift = d * (aberration * (0.45 + 0.95 * k));
    vec3 c = vec3(
        img(clamp(uv + shift, 0.0, 1.0)).r,
        img(uv).g,
        img(clamp(uv - shift, 0.0, 1.0)).b
    );
    c += bloom(uv) * bloom_gain;
    return tonemap(c * 1.12) * mix(1.0, vignette(uv), 0.52);
}
"#;

/// Classic electric-blue Stargate wormhole with liquid kawoosh ripples and 9 rotating chevrons.
pub(super) const STARGATE_WORMHOLE_BODY: &str = r#"
vec3 scene() {
    vec2 p = scene_pos();
    float t = u_time;
    float e = energy();
    float k = kick();

    vec2 q = warp_from(p, 1.028 + 0.042 * k, 0.008 * sin(t * 0.25));
    vec3 trail = prev_at(q, 0.86);

    vec3 tun = gate_tunnel(p, t * 0.22, 0.32 * sin(t * 0.35), 0.38);
    float r = tun.z;
    float flow_z = tun.y - t * 2.15;

    float rib1 = vnoise(vec2(tun.x * 18.0, flow_z * 2.4));
    float rib2 = vnoise(vec2(tun.x * 36.0 + rib1 * 2.0, flow_z * 5.2 - t * 0.8));
    float spec = sample_spec(0.04 + 0.90 * abs(tun.x * 2.0 - 1.0));
    float walls = pow(clamp(rib1 * 0.62 + rib2 * 0.55, 0.0, 1.0), 1.65)
        * smoothstep(0.03, 0.24, r);

    // Liquid kawoosh shockwaves pulsing outward from the horizon core.
    float wave = 0.5 + 0.5 * sin(r * 28.0 - t * 7.2 + rib1 * 3.0);
    float puddle = fade_out(0.04, 0.38, r) * (0.30 + 0.70 * pow(wave, 2.2)) * (0.45 + 0.95 * k + 0.45 * e);

    vec3 sapphire = vec3(0.05, 0.40, 0.98);
    vec3 electric = vec3(0.16, 0.86, 1.00);
    vec3 col = mix(sapphire, electric, clamp(rib2 * 0.8 + 0.4 * spec, 0.0, 1.0))
        * walls * (0.48 + 1.25 * e + 0.85 * spec);
    col += vec3(0.45, 0.92, 1.00) * puddle;

    // Nine rotating event-horizon chevrons locking on the beat.
    float chev = gate_chevron_ring(p, 0.355 + 0.018 * k, 0.011, t * 0.18, 9.0, 0.56);
    float outer_arc = gate_chevron_ring(p, 0.405 - 0.012 * k, 0.0045, -t * 0.14, 9.0, 0.38);
    vec3 chev_col = mix(vec3(1.0, 0.48, 0.12), vec3(0.35, 0.92, 1.0), 0.35 + 0.65 * u_slow.y);
    col += chev_col * chev * (0.75 + 1.35 * u_fast.x + 0.75 * k);
    col += vec3(0.28, 0.76, 1.00) * outer_arc * (0.40 + 0.75 * u_fast.z);

    float stars = gate_star_streaks(p, t, 3.8, e, 0.78);
    col += vec3(0.84, 0.96, 1.00) * stars * (0.65 + 0.95 * u_fast.w);

    // Bright singular portal eye.
    col += vec3(0.85, 0.97, 1.00) * fade_out(0.0, 0.075 + 0.025 * k, r) * (0.55 + 0.70 * e);
    return mix(col, max(col, trail), keep(0.55));
}

vec3 comp() {
    return gate_radial_comp(v_uv, kick(), 0.0085, 0.68);
}
"#;

/// Twin helical star-rivers winding through a deep violet-indigo-gold astral nebula conduit.
pub(super) const ASTRAL_CONDUIT_BODY: &str = r#"
vec3 scene() {
    vec2 p = scene_pos();
    float t = u_time;
    float e = energy();
    float k = kick();

    vec2 q = warp_from(p, 1.022 + 0.034 * k, -0.009 * cos(t * 0.30));
    vec3 trail = prev_at(q, 0.89);

    vec3 tun = gate_tunnel(p, -t * 0.19, 0.52 * cos(t * 0.27), 0.44);
    float r = tun.z;
    float z = tun.y - t * 1.75;

    // Braided twin helical star-rivers running down the tunnel walls.
    float braid_a = abs(sin((tun.x * TAU) + z * 1.85 + 0.6 * sin(z * 0.7)));
    float braid_b = abs(cos((tun.x * TAU) - z * 1.55));
    float filament_a = pow(clamp(1.0 - braid_a, 0.0, 1.0), 4.0);
    float filament_b = pow(clamp(1.0 - braid_b, 0.0, 1.0), 5.0);

    float nebula = vnoise(vec2(tun.x * 12.0 + sin(z * 0.4), z * 1.6));
    float spec = sample_spec(0.05 + 0.88 * fract(z * 0.25));
    float depth_mask = smoothstep(0.025, 0.22, r);

    vec3 col = vec3(0.32, 0.14, 0.88) * nebula * depth_mask * (0.42 + 0.80 * e);
    col += vec3(0.72, 0.34, 1.00) * filament_a * depth_mask * (0.75 + 1.25 * e + 0.60 * spec);
    col += vec3(1.00, 0.76, 0.28) * filament_b * depth_mask * (0.55 + 1.15 * u_fast.z + 0.65 * k);

    // Receding harmonic gold-violet gate rings.
    float ring_wave = abs(fract(z * 0.55) - 0.5);
    float rings = fade_out(0.0, 0.055, ring_wave) * depth_mask * (0.45 + 0.90 * k + 0.55 * u_slow.z);
    col += vec3(0.96, 0.80, 0.44) * rings;

    float stars = gate_star_streaks(p, t, 3.1, e, 0.81);
    col += vec3(1.00, 0.90, 0.76) * stars * (0.55 + 0.95 * u_fast.w);
    col += vec3(0.88, 0.76, 1.00) * fade_out(0.0, 0.065, r) * (0.45 + 0.65 * u_slow.x);

    return mix(col, max(col, trail), keep(0.58));
}

vec3 comp() {
    return gate_radial_comp(v_uv, kick(), 0.0065, 0.72);
}
"#;

/// Receding polygonal hyperspace corridor with spectral cosine walls and crystal speed-lines.
pub(super) const CHROMATIC_SLIPSTREAM_BODY: &str = r#"
float hex_tunnel_dist(vec2 p, float rot_a) {
    vec2 rp = rot(rot_a) * p;
    float a = polar_angle(rp);
    float seg = TAU / 6.0;
    return cos(floor(0.5 + a / seg) * seg - a) * length(rp);
}

vec3 scene() {
    vec2 p = scene_pos();
    float t = u_time;
    float e = energy();
    float k = kick();

    vec2 q = warp_from(p, 1.032 + 0.045 * k, 0.006 * u_slow.y);
    vec3 trail = prev_at(q, 0.84);

    vec3 col = vec3(0.0);
    for (int i = 0; i < 6; i++) {
        float fi = float(i);
        float z = fract(fi / 6.0 - t * 0.42);
        float rad = mix(0.025, 0.64, z * z);
        float d = abs(hex_tunnel_dist(p, t * 0.22 + fi * 0.16 + u_bar_phase * 0.35) - rad);
        float edge = fade_out(0.0, 0.0045 + 0.008 * z, d) * smoothstep(0.04, 0.22, z);
        float spec = sample_spec(0.05 + fi * 0.15);
        vec3 hue = cosine_palette(
            fi * 0.14 + z * 0.55 + t * 0.06,
            vec3(0.50), vec3(0.50), vec3(1.0), vec3(0.00, 0.33, 0.67)
        );
        col += hue * edge * (0.45 + 1.15 * e + 0.85 * spec + 0.55 * k);
    }

    vec3 tun = gate_tunnel(p, t * 0.15, 0.18 * sin(t * 0.22), 0.34);
    float walls = vnoise(vec2(tun.x * 24.0, tun.y * 3.0 - t * 3.2));
    vec3 wall_hue = cosine_palette(
        tun.x + tun.y * 0.15 - t * 0.08,
        vec3(0.50), vec3(0.50), vec3(1.0), vec3(0.10, 0.42, 0.78)
    );
    col += wall_hue * pow(walls, 2.2) * smoothstep(0.04, 0.28, tun.z) * (0.28 + 0.65 * e);

    float stars = gate_star_streaks(p, t, 4.4, e, 0.79);
    col += vec3(0.95, 0.98, 1.00) * stars * (0.60 + 0.95 * u_fast.w);
    return mix(col, max(col, trail), keep(0.50));
}

vec3 comp() {
    return gate_radial_comp(v_uv, kick(), 0.0095, 0.62);
}
"#;

/// Layered counter-rotating glyph-aperture irises framing an energized cyan-magenta plasma core.
pub(super) const QUANTUM_APERTURE_BODY: &str = r#"
vec3 scene() {
    vec2 p = scene_pos();
    float t = u_time;
    float e = energy();
    float k = kick();

    vec2 q = warp_from(p, 1.024 + 0.036 * k, -0.005 * sin(t * 0.4));
    vec3 trail = prev_at(q, 0.87);

    vec3 tun = gate_tunnel(p, t * 0.28, -0.44 * sin(t * 0.31), 0.36);
    float r = tun.z;
    float plasma = vnoise(vec2(tun.x * 16.0, tun.y * 2.8 - t * 2.5));
    float spec = sample_spec(0.08 + 0.84 * fract(tun.x * 2.0));

    vec3 core_col = mix(vec3(0.08, 0.86, 0.96), vec3(0.96, 0.22, 0.68), smoothstep(0.18, 0.75, plasma));
    vec3 col = core_col * pow(plasma, 1.55) * smoothstep(0.02, 0.22, r) * (0.48 + 1.10 * e + 0.65 * spec);

    // Three counter-rotating quantum iris aperture rings + electric arc jumps.
    float iris1 = gate_chevron_ring(p, 0.21 + 0.022 * k, 0.009, t * 0.42, 12.0, 0.62);
    float iris2 = gate_chevron_ring(p, 0.31 - 0.015 * k, 0.008, -t * 0.31, 6.0, 0.50);
    float iris3 = gate_chevron_ring(p, 0.41 + 0.012 * u_slow.z, 0.006, t * 0.19, 18.0, 0.44);

    col += vec3(0.24, 0.96, 1.00) * iris1 * (0.70 + 1.25 * u_fast.y + 0.60 * k);
    col += vec3(1.00, 0.45, 0.88) * iris2 * (0.65 + 1.15 * u_fast.z + 0.55 * k);
    col += vec3(1.00, 0.82, 0.34) * iris3 * (0.45 + 0.95 * u_fast.w);

    // High-energy lightning arcs leaping across aperture sectors.
    float arc_a = vnoise(vec2(polar_angle(p) * 14.0, t * 5.5)) - 0.5;
    float arc_ring = fade_out(0.0, 0.0055, abs(r - (0.26 + arc_a * 0.075)));
    col += vec3(0.86, 0.98, 1.00) * arc_ring * (0.25 + 1.45 * u_punch.w + 0.75 * k);

    float stars = gate_star_streaks(p, t, 3.6, e, 0.80);
    col += vec3(0.90, 0.96, 1.00) * stars * (0.50 + 0.85 * u_fast.w);
    col += vec3(0.82, 0.98, 1.00) * fade_out(0.0, 0.055 + 0.02 * k, r) * (0.55 + 0.65 * e);
    return mix(col, max(col, trail), keep(0.56));
}

vec3 comp() {
    return gate_radial_comp(v_uv, kick(), 0.008, 0.70);
}
"#;

/// Organic multi-layered circular cosmic wormhole with curved singularity,
/// domain-warped spiral plasma currents, rippled torus halos, and orbiting astrolabe rings.
pub(super) const CELESTIAL_VORTEX_BODY: &str = r#"
vec3 scene() {
    vec2 p = scene_pos();
    float t = u_time;
    float e = energy();
    float k = kick();

    // Gently banking orbital singularity so the wormhole curves organically.
    vec2 sway = vec2(sin(t * 0.21), cos(t * 0.17)) * 0.032;
    vec2 pc = p - sway;
    float r = length(pc);
    float a = polar_angle(pc);

    vec2 q = warp_from(p, 1.026 + 0.038 * k, 0.011 * sin(t * 0.29));
    vec3 trail = prev_at(q, 0.87);

    // Dual counter-twisting domain-warped spiral plasma currents.
    vec3 tun = gate_tunnel(pc, t * 0.24, 0.46 * sin(t * 0.31) + 0.16, 0.40);
    float flow_z = tun.y - t * 2.05;
    float warp1 = vnoise(vec2(tun.x * 14.0 + sin(flow_z * 0.45), flow_z * 1.9));
    float warp2 = vnoise(vec2(tun.x * 28.0 - warp1 * 2.4, flow_z * 3.8 - t * 0.65));
    float warp3 = vnoise(vec2(tun.x * 48.0 + warp2 * 2.0, flow_z * 6.4 + t * 0.4));
    float plasma = clamp(warp1 * 0.48 + warp2 * 0.36 + warp3 * 0.26, 0.0, 1.0);
    float filament = pow(1.0 - abs(plasma * 2.0 - 1.0), 5.0);
    float spec = sample_spec(0.05 + 0.88 * abs(tun.x * 2.0 - 1.0));
    float depth_mask = smoothstep(0.03, 0.24, r);

    vec3 deep_col = mix(
        vec3(0.07, 0.28, 0.86),
        vec3(0.58, 0.16, 0.92),
        smoothstep(0.18, 0.82, warp1)
    );
    vec3 vein_col = mix(
        vec3(0.14, 0.94, 0.88),
        vec3(1.00, 0.72, 0.32),
        smoothstep(0.18, 0.82, plasma)
    );
    vec3 col = deep_col * pow(plasma, 1.6) * depth_mask * (0.45 + 1.05 * e + 0.65 * spec);
    col += vein_col * filament * depth_mask * (0.65 + 1.20 * e + 0.70 * spec);

    // Seven receding organically rippled circular torus halos.
    for (int i = 0; i < 7; i++) {
        float fi = float(i);
        float z = fract(fi / 7.0 - t * 0.34);
        float base_r = mix(0.032, 0.62, z * z);
        float ripple = sin(a * 5.0 + z * 5.0 - t * 2.4 + fi * 1.1) * 0.014 * z
            + cos(a * 3.0 - z * 3.5 + t * 1.7) * 0.010 * z;
        float ring_d = abs(r - (base_r + ripple));
        float halo = fade_out(0.0, 0.0055 + 0.010 * z, ring_d) * smoothstep(0.04, 0.20, z);
        float band = sample_spec(0.04 + fi * 0.12);
        vec3 hue = cosine_palette(
            fi * 0.13 + z * 0.45 + t * 0.05,
            vec3(0.52), vec3(0.48), vec3(1.0), vec3(0.05, 0.36, 0.70)
        );
        col += hue * halo * (0.38 + 0.95 * e + 0.75 * band + 0.45 * k);
    }

    // Counter-rotating circular astrolabe rings and orbiting plasma nodes.
    float astro_in = gate_chevron_ring(pc, 0.235 + 0.018 * k, 0.0085, t * 0.34, 12.0, 0.54);
    float astro_out = gate_chevron_ring(pc, 0.365 - 0.014 * k, 0.0065, -t * 0.23, 18.0, 0.42);
    col += vec3(0.26, 0.96, 1.00) * astro_in * (0.62 + 1.15 * u_fast.y + 0.55 * k);
    col += vec3(1.00, 0.62, 0.88) * astro_out * (0.48 + 0.95 * u_fast.z);

    for (int j = 0; j < 6; j++) {
        float fj = float(j);
        float oa = fj * (TAU / 6.0) + t * 0.48 + u_bar_phase * 0.65;
        float orad = 0.295 + 0.028 * sin(t * 0.9 + fj * 1.7) + 0.018 * k;
        vec2 node = vec2(cos(oa), sin(oa)) * orad;
        float glow = fade_out(0.0, 0.018 + 0.008 * u_fast.w, length(pc - node));
        col += vec3(1.00, 0.88, 0.58) * glow * (0.55 + 1.05 * u_fast.w);
    }

    float stars = gate_star_streaks(pc, t, 3.7, e, 0.79);
    col += vec3(0.90, 0.96, 1.00) * stars * (0.55 + 0.95 * u_fast.w);

    // Luminous circular corona singularity eye.
    float corona = fade_out(0.0, 0.085 + 0.025 * k, r);
    col += mix(vec3(0.42, 0.94, 1.00), vec3(1.00, 0.96, 0.92), fade_out(0.0, 0.038, r))
        * corona * (0.55 + 0.70 * e);
    return mix(col, max(col, trail), keep(0.56));
}

vec3 comp() {
    return gate_radial_comp(v_uv, kick(), 0.0085, 0.72);
}
"#;
