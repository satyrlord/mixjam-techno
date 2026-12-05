//! 17 legal 4K nature and architectural realm Visualizer shaders (`Citadel`,
//! `Emerald Falls`, `Glacier Peak`, `Aurora Canyon`, `Starlit Cove`,
//! `Misty Bayou`, `Red Mesa`, `Iron Gorge`, `Arctic Fjord`, `Crystal Cavern`,
//! `Volcanic Caldera`, `Moonlit Abbey`, `Harbor Keep`, `Sunlit Glade`,
//! `Azure Cliffs`, `Storm Crag`, `Shadow Ruins`).
//!
//! Static landscape artwork (`u_backdrop`) and semantic masks (`u_scene_mask`:
//! `R` = sky/vault, `G` = water/waterfalls/lava, `B` = light highlights,
//! `A` = atmospheric depth) stay razor sharp in `comp()`, while `scene()` draws
//! trailing dynamic phenomena into `RGBA16F` without feedback-blurring stone or
//! landscape detail.

/// Shared landscape, water, weather, and daylight-HDR helpers concatenated
/// before each realm shader body.
pub(super) const REALM_HELPERS: &str = r#"
struct RealmCtx {
    vec2 uv;
    vec2 b_uv;
    vec2 p;
    vec2 bp;
    vec4 m;
    float t;
    float e;
    float k;
};

float realm_fbm(vec2 p) {
    float sum = 0.0;
    float amp = 0.5;
    for (int i = 0; i < 4; i++) {
        sum += amp * vnoise(p);
        p = rot(0.52) * p * 2.03 + vec2(11.3, 5.7);
        amp *= 0.5;
    }
    return sum;
}

vec2 realm_bpos(vec2 b_uv) {
    return (b_uv - 0.5) * vec2(backdrop_aspect(), 1.0);
}

RealmCtx realm_ctx() {
    vec2 b_uv = backdrop_uv(v_uv);
    return RealmCtx(
        v_uv,
        b_uv,
        scene_pos(),
        realm_bpos(b_uv),
        textureLod(u_scene_mask, b_uv, 0.0),
        u_time,
        energy(),
        kick()
    );
}

vec3 realm_trail(vec3 fresh, vec3 trail, float mix_keep) {
    return mix(fresh, max(fresh, trail), keep(mix_keep));
}

// Daylight-preserving HDR compositing: keeps daytime photographs true-to-color
// while allowing bright emissives, lightning, and lava to shine without clipping.
vec3 backdrop_hdr(vec3 base_srgb, vec3 add_linear) {
    vec3 lin = pow(max(base_srgb, vec3(0.0)), vec3(2.2));
    vec3 add_rolled = add_linear / (vec3(1.0) + max(add_linear, vec3(0.0)) * 0.62);
    vec3 merged = lin + add_rolled;
    merged = merged / (vec3(1.0) + max(merged - 0.92, vec3(0.0)) * 0.42);
    return pow(clamp(merged, 0.0, 1.0), vec3(1.0 / 2.2));
}

vec3 realm_compose(vec2 uv, vec3 base_srgb, vec3 fx_linear, float bloom_gain, float vig_amt) {
    vec3 trail_em = img(uv) + bloom(uv) * bloom_gain;
    return backdrop_hdr(base_srgb, fx_linear + trail_em) * mix(1.0, vignette(uv), vig_amt);
}

vec3 realm_clouds(vec2 uv, float sky, float t, float e, float k, vec3 tint, float speed, float gain) {
    float n1 = realm_fbm(vec2(uv.x * 4.5 - t * speed, uv.y * 2.8 + t * (speed * 0.25)));
    float n2 = realm_fbm(vec2(uv.x * 9.0 + t * (speed * 0.45), uv.y * 5.5 - n1 * 1.4));
    float wisp = smoothstep(0.32, 0.80, n1 * 0.6 + n2 * 0.45);
    return tint * wisp * sky * gain * (0.28 + 0.72 * e + 0.35 * k);
}

float realm_sunbeams(vec2 uv, float t, float e, float origin_x, float angle_tilt) {
    vec2 d = uv - vec2(origin_x, 1.18);
    float ang = polar_angle(d) + angle_tilt;
    float rays = pow(0.5 + 0.5 * sin(ang * 14.0 + t * 0.55), 3.0)
        * (0.5 + 0.5 * sin(ang * 23.0 - t * 0.40));
    return rays * fade_out(0.25, 1.15, length(d)) * (0.25 + 0.85 * e);
}

float realm_water_height(vec2 b_uv, vec2 wave_ctr, float t, float e, float k, float rip_scale) {
    float s = max(rip_scale, 0.5);
    float persp = mix(1.0, 2.4, clamp(b_uv.y * 1.4, 0.0, 1.0));
    vec2 wp = vec2((b_uv.x - 0.5) * backdrop_aspect(), b_uv.y * 1.35) * persp * s;
    float w1 = sin(wp.x * 13.0 + wp.y * 8.0 - t * 1.35) * 0.42;
    float w2 = sin(wp.x * 19.0 - wp.y * 14.0 + t * 0.98) * 0.28;
    float w3 = (vnoise(wp * 4.6 + vec2(t * 0.26, -t * 0.18)) - 0.5) * 0.52;
    float wave = (w1 + w2 + w3) * (0.48 + 0.72 * e);

    vec2 rd = vec2((b_uv.x - wave_ctr.x) * backdrop_aspect(), (b_uv.y - wave_ctr.y) * 2.2);
    float dist = length(rd);
    float rip = sin(dist * 26.0 * s - t * 3.8) * exp(-dist * 3.2);
    return wave + rip * (0.18 + 0.32 * e + 0.35 * k);
}

vec3 realm_water_pass(
    vec2 b_uv,
    float water_mask,
    vec2 wave_ctr,
    float t,
    float e,
    float k,
    vec3 glint_col,
    float rip_scale,
    float shimmer,
    inout vec3 base_srgb
) {
    if (water_mask < 0.01) {
        return vec3(0.0);
    }
    float eps = 0.0055;
    float h0 = realm_water_height(b_uv, wave_ctr, t, e, k, rip_scale);
    float hx = realm_water_height(b_uv + vec2(eps, 0.0), wave_ctr, t, e, k, rip_scale);
    float hy = realm_water_height(b_uv + vec2(0.0, eps), wave_ctr, t, e, k, rip_scale);
    vec2 wn = vec2(h0 - hx, h0 - hy);

    float amp = (0.0085 + 0.0110 * e + 0.0095 * k) * water_mask;
    vec2 w_uv = clamp(b_uv + wn * amp, vec2(0.002), vec2(0.998));
    float dst_mask = textureLod(u_scene_mask, w_uv, 0.0).g;
    vec2 safe_uv = mix(b_uv, w_uv, smoothstep(0.12, 0.58, dst_mask));
    vec3 water_srgb = textureLod(u_backdrop, safe_uv, 0.0).rgb;
    base_srgb = mix(base_srgb, water_srgb, water_mask);

    float crest = pow(clamp(wn.y * 1.9 + h0 * 0.14, 0.0, 1.0), 3.0);
    float sparkle = pow(clamp(wn.y * 2.4 + wn.x * 1.2, 0.0, 1.0), 4.5);
    float warm_ref = clamp((water_srgb.r - water_srgb.b * 1.25) * 2.2, 0.0, 1.0);
    float drive = shimmer * (0.42 + 0.90 * e + 0.72 * k);

    vec3 crest_glow = glint_col * (crest * 0.28 + sparkle * 0.52) * drive;
    vec3 warm_glow = vec3(1.0, 0.56, 0.18) * warm_ref * (0.10 + 0.36 * crest) * drive;
    return (crest_glow + warm_glow) * water_mask;
}

vec3 realm_waterfall(vec2 b_uv, float liq_mask, float t, float e, float k, vec3 foam_col, float speed) {
    float flow = realm_fbm(vec2(b_uv.x * 48.0, b_uv.y * 22.0 + t * speed));
    return foam_col * pow(clamp(flow, 0.0, 1.0), 1.8) * liq_mask * (0.40 + 0.90 * e + 0.55 * k);
}

float realm_embers(vec2 p, float t, float e, float k, float speed, vec2 salt) {
    float acc = 0.0;
    for (int layer = 0; layer < 3; layer++) {
        float fl = float(layer);
        float scale = mix(18.0, 38.0, fl * 0.5);
        float drift_x = sin(t * 0.65 + p.y * 3.8 + fl * 2.1) * (0.35 + 0.45 * u_slow.z);
        vec2 gp = p * scale - vec2(drift_x, t * (speed + 0.65 * fl));
        vec2 id = floor(gp);
        vec2 f = fract(gp) - 0.5;
        vec2 rnd = hash22(id + fl * salt);
        float exists = step(0.84 - 0.14 * e, rnd.x);
        vec2 pos = (rnd - 0.5) * 0.68 + 0.10 * vec2(cos(t * 2.1 + rnd.y * TAU), sin(t * 1.7 + rnd.x * TAU));
        float rad = mix(0.048, 0.032, fl * 0.5);
        acc += fade_out(0.0, rad * (0.8 + 0.4 * k), length(f - pos)) * exists * (0.55 + 0.85 * e + 0.35 * k);
    }
    return clamp(acc, 0.0, 1.4);
}

vec3 realm_fireflies(vec2 p, float t, float e, vec3 col_a, vec3 col_b, float count_scale) {
    vec3 acc = vec3(0.0);
    for (int i = 0; i < 12; i++) {
        float fi = float(i);
        float s1 = hash11(fi * 17.3 + count_scale);
        float s2 = hash11(fi * 43.1 + count_scale * 2.0);
        vec2 pos = vec2(
            (s1 - 0.5) * 1.60 + 0.14 * sin(t * (0.38 + 0.25 * s2) + fi * 1.7),
            (s2 - 0.5) * 0.72 + 0.10 * cos(t * (0.45 + 0.22 * s1) + fi * 2.3)
        );
        float blink = 0.45 + 0.55 * sin(t * (1.8 + 2.4 * s1) + fi * 3.1);
        float spec = sample_spec(0.06 + fi * 0.07);
        acc += mix(col_a, col_b, s2) * fade_out(0.0, 0.011 + 0.008 * spec, length(p - pos))
            * blink * (0.40 + 0.95 * e + 0.60 * spec);
    }
    return acc;
}

vec3 realm_lightning(vec2 p, float sky, float t, float k, vec3 bolt_col, float seed) {
    float slot = floor(t * 0.52 + seed);
    float phase = fract(t * 0.52 + seed);
    float pulse = exp(-phase * 14.0) * smoothstep(0.08, 0.65, k + u_punch.w * 0.6);
    if (pulse < 0.01 || sky < 0.02) {
        return vec3(0.0);
    }
    float bx = (hash11(slot * 31.7 + seed) - 0.5) * 1.30;
    float jig = (vnoise(vec2(p.y * 16.0, slot * 7.3)) - 0.5) * 0.11;
    float bolt = fade_out(0.0, 0.006, abs(p.x - (bx + jig))) * smoothstep(0.04, 0.34, p.y + 0.12);
    float sky_flash = fade_out(0.0, 0.48, length(p - vec2(bx, 0.28))) * 0.42;
    return bolt_col * (bolt + sky_flash) * sky * pulse * 2.2;
}

float realm_birds(vec2 p, float sky, float t, float dir, vec2 anchor, float speed) {
    if (sky < 0.1) {
        return 0.0;
    }
    float acc = 0.0;
    for (int i = 0; i < 4; i++) {
        float fi = float(i);
        float px = fract(anchor.x + dir * t * (speed + 0.015 * fi) + fi * 0.19) * 1.8 - 0.9;
        float py = anchor.y + 0.03 * sin(t * 1.1 + fi * 2.1) + fi * 0.024;
        vec2 dp = (p - vec2(px, py)) * vec2(1.0, 1.35);
        float flap = sin(t * (6.2 + fi * 1.1) + fi * 1.7) * 0.45;
        float wing_y = abs(dp.x) * (0.28 + flap) - 0.002;
        acc += fade_out(0.0, 0.0024, length(vec2(max(abs(dp.x) - 0.016, 0.0), dp.y - wing_y)));
    }
    return clamp(acc * sky, 0.0, 1.0);
}

float realm_mist(vec2 uv, float atmo, float t, float e, float speed) {
    float n = realm_fbm(vec2(uv.x * 5.2 - t * speed, uv.y * 7.5 + sin(uv.x * 4.0) * 0.4));
    return smoothstep(0.36, 0.82, n) * atmo * (0.20 + 0.45 * e);
}

float realm_sky_stars(vec2 p, float sky, float t, float hi, vec2 salt) {
    vec2 g = p * 76.0 + salt;
    vec2 id = floor(g);
    vec2 f = fract(g) - 0.5;
    vec2 jit = (hash22(id + salt) - 0.5) * 0.72;
    float h = hash21(id + vec2(17.1, 59.3));
    float tw = 0.55 + 0.45 * sin(t * (2.0 + 2.8 * h) + h * 50.0);
    return step(0.952, h) * fade_out(0.0, 0.072, length(f - jit)) * tw * sky * (0.45 + 0.75 * hi);
}

vec3 realm_lava(vec2 b_uv, float lava_mask, float t, float e, float k) {
    float flow = realm_fbm(vec2(b_uv.x * 22.0 + sin(b_uv.y * 12.0) * 0.8, b_uv.y * 18.0 + t * 0.75));
    float vein = pow(clamp(flow, 0.0, 1.0), 1.45);
    return mix(vec3(1.0, 0.22, 0.02), vec3(1.0, 0.85, 0.18), vein)
        * (0.35 + 0.95 * e + 0.65 * k + 0.55 * vein) * lava_mask;
}

// Unified static+dynamic compositor for landscape realms (`liq_mode`: 0=water, 1=waterfall, 2=none, 3=lava).
vec3 realm_comp_std(
    RealmCtx c,
    vec2 wave_ctr,
    vec3 sky_col,
    float sky_spd,
    float sky_gain,
    vec3 liq_col,
    float liq_mode,
    float liq_arg,
    vec3 mist_col,
    float mist_gain,
    vec3 emit_col,
    float emit_gain,
    float bloom_gain,
    float vig
) {
    vec3 base = textureLod(u_backdrop, c.b_uv, 0.0).rgb;
    vec3 sky = (sky_gain > 0.0) ? realm_clouds(c.b_uv, c.m.r, c.t, c.e, c.k, sky_col, sky_spd, sky_gain) : vec3(0.0);
    vec3 liq = vec3(0.0);
    if (liq_mode < 0.5) {
        liq = realm_water_pass(c.b_uv, c.m.g, wave_ctr, c.t, c.e, c.k, liq_col, 1.05, liq_arg, base);
    } else if (liq_mode < 1.5) {
        liq = realm_waterfall(c.b_uv, c.m.g, c.t, c.e, c.k, liq_col, liq_arg);
    } else if (liq_mode > 2.5) {
        liq = realm_lava(c.b_uv, c.m.g, c.t, c.e, c.k);
    }
    vec3 mist = mist_col * (realm_mist(c.b_uv, c.m.a, c.t, c.e, 0.034) * mist_gain);
    vec3 emit_fx = emit_col * (c.m.b * emit_gain * (0.28 + 0.65 * c.e + 0.35 * c.k));
    return realm_compose(c.uv, base, sky + liq + mist + emit_fx, bloom_gain, vig);
}
"#;

/// Citadel: hilltop medieval fortress, drifting clouds, golden sunbeams, warm highlights, and birds.
pub(super) const CITADEL_BODY: &str = r#"
vec3 scene() {
    RealmCtx c = realm_ctx();
    float rays = realm_sunbeams(c.uv, c.t, c.e, 0.68, 0.28) * c.m.r;
    float dust = realm_embers(vec2(c.p.x, -c.p.y), c.t, c.e * 0.45, c.k, 0.35, vec2(17.1, 41.3)) * (0.35 + 0.65 * c.m.a);
    float birds = realm_birds(c.p, c.m.r, c.t, 1.0, vec2(0.32, 0.30), 0.042);
    float gleam = pow(0.5 + 0.5 * sin(c.t * 2.4 + c.uv.x * 16.0), 3.0) * c.m.b * (0.45 + 0.85 * c.e + 0.50 * c.k);
    vec3 fresh = vec3(1.00, 0.88, 0.55) * (rays * 0.48 + dust * 0.28 + gleam * 0.65) + vec3(0.18, 0.20, 0.24) * birds * 0.55;
    return realm_trail(fresh, prev_at(c.p - vec2(0.0008, -0.0004) * u_frame_scale, 0.80), 0.42);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    return realm_comp_std(c, vec2(0.50, 0.20), vec3(0.95, 0.98, 1.0), 0.055, 0.24, vec3(0.88, 0.96, 1.0), 2.0, 0.0, vec3(0.85, 0.90, 0.94), 0.16, vec3(1.0, 0.82, 0.34), 0.70, 0.40, 0.14);
}
"#;

/// Emerald Falls: mossy forest canyon, cascading waterfall foam, ravine mist, and woodland fireflies.
pub(super) const EMERALD_FALLS_BODY: &str = r#"
vec3 scene() {
    RealmCtx c = realm_ctx();
    vec3 fairies = realm_fireflies(c.p, c.t, c.e, vec3(0.85, 1.0, 0.45), vec3(1.0, 0.78, 0.30), 7.3) * (1.0 - c.m.r * 0.7);
    float beams = realm_sunbeams(c.uv, c.t, c.e, 0.64, 0.18) * (c.m.r * 0.7 + c.m.a * 0.35);
    float lantern = (0.55 + 0.45 * sin(c.t * 4.2 + c.b_uv.x * 24.0)) * c.m.b * (0.35 + 0.75 * c.e + 0.40 * c.k);
    return realm_trail(fairies * 0.75 + vec3(1.0, 0.92, 0.62) * (beams * 0.38 + lantern * 0.48), prev_at(c.p + vec2(0.0006, -0.0005) * u_frame_scale, 0.82), 0.45);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    return realm_comp_std(c, vec2(0.50, 0.20), vec3(0.92, 0.98, 1.0), 0.048, 0.20, vec3(0.82, 0.96, 1.0), 1.0, 2.6, vec3(0.80, 0.90, 0.96), 0.28, vec3(0.0), 0.0, 0.44, 0.14);
}
"#;

/// Glacier Peak: snowy alpine peaks, icy glacial lake waves, frost shimmer, and gentle snowfall.
pub(super) const GLACIER_PEAK_BODY: &str = r#"
vec3 scene() {
    RealmCtx c = realm_ctx();
    float snow_wisp = winter_snowfall(c.p * 1.15, c.t, c.e * 0.55, c.k * 0.5, 0.42, 0.16, vec2(23.7, 81.1)) * 0.26;
    float frost = (0.55 + 0.45 * sin(c.t * 3.4 + c.b_uv.x * 22.0)) * c.m.b * (0.30 + 0.70 * c.e + 0.40 * c.k);
    return realm_trail(vec3(0.82, 0.94, 1.0) * snow_wisp + vec3(0.55, 0.86, 1.0) * frost * 0.55, prev_at(warp_from(c.p, 1.001, 0.0012), 0.83), 0.46);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    return realm_comp_std(c, vec2(0.38, 0.22), vec3(0.88, 0.95, 1.0), 0.052, 0.22, vec3(0.75, 0.94, 1.0), 0.0, 0.46, vec3(0.82, 0.90, 0.98), 0.14, vec3(0.55, 0.85, 1.0), 0.65, 0.42, 0.14);
}
"#;

/// Aurora Canyon: Icelandic highland waterfall beneath shimmering twilight aurora ribbons and motes.
pub(super) const AURORA_CANYON_BODY: &str = r#"
vec3 scene() {
    RealmCtx c = realm_ctx();
    float wave = sin(c.uv.x * 16.0 - c.t * 1.1) + 0.6 * cos(c.uv.x * 29.0 + c.t * 0.8);
    float aur_band = smoothstep(0.58, 0.94, c.uv.y) * (0.35 + 0.65 * pow(0.5 + 0.5 * wave, 2.0));
    vec3 aur_col = mix(vec3(0.68, 0.22, 0.98), vec3(0.14, 0.92, 0.96), 0.5 + 0.5 * sin(c.t * 0.5 + c.uv.x * 4.0));
    vec3 fresh = aur_col * aur_band * c.m.r * (0.32 + 0.80 * c.e + 0.40 * u_fast.z)
        + realm_fireflies(c.p, c.t, c.e, vec3(0.40, 0.94, 1.0), vec3(1.0, 0.60, 0.25), 11.9) * 0.55;
    return realm_trail(fresh, prev_at(c.p - vec2(0.0, 0.0012) * u_frame_scale, 0.82), 0.46);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    return realm_comp_std(c, vec2(0.80, 0.22), vec3(0.0), 0.0, 0.0, vec3(0.84, 0.96, 1.0), 1.0, 2.4, vec3(0.80, 0.92, 0.98), 0.18, vec3(0.48, 0.88, 1.0), 0.72, 0.46, 0.14);
}
"#;

/// Starlit Cove: twilight rocky bay, shimmering stars, and silky coastal waves.
pub(super) const STARLIT_COVE_BODY: &str = r#"
vec3 scene() {
    RealmCtx c = realm_ctx();
    float stars = realm_sky_stars(c.p, c.m.r, c.t, u_fast.w, vec2(41.3, 19.7));
    float lamps = (0.55 + 0.45 * sin(c.t * 4.6 + c.b_uv.x * 26.0)) * c.m.b * (0.35 + 0.75 * c.e + 0.40 * c.k);
    vec3 fresh = vec3(0.84, 0.92, 1.0) * stars * 0.65 + vec3(0.88, 0.62, 1.0) * lamps * 0.55;
    return realm_trail(fresh, prev_at(warp_from(c.p, 1.0015, 0.0), 0.78), 0.42);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    return realm_comp_std(c, vec2(0.48, 0.25), vec3(0.82, 0.68, 0.96), 0.042, 0.20, vec3(0.86, 0.80, 1.0), 0.0, 0.48, vec3(0.68, 0.56, 0.86), 0.18, vec3(0.35, 0.90, 0.84), 0.55, 0.44, 0.16);
}
"#;

/// Misty Bayou: cypress wetland lagoon, sunlit canopy shafts, emerald ripples, mist, and fireflies.
pub(super) const MISTY_BAYOU_BODY: &str = r#"
vec3 scene() {
    RealmCtx c = realm_ctx();
    float shafts = realm_sunbeams(c.uv, c.t, c.e, 0.66, -0.18) * (c.m.r * 0.75 + c.m.a * 0.35);
    vec3 fireflies = realm_fireflies(c.p, c.t, c.e, vec3(0.58, 1.0, 0.42), vec3(1.0, 0.82, 0.32), 29.1) * (1.0 - c.m.r * 0.8);
    float glint = (0.55 + 0.45 * sin(c.t * 5.2 + c.b_uv.x * 24.0)) * c.m.b * (0.35 + 0.75 * c.e + 0.40 * c.k);
    vec3 fresh = fireflies * 0.82 + vec3(0.78, 0.95, 0.72) * shafts * 0.40 + vec3(0.70, 0.95, 0.42) * glint * 0.45;
    return realm_trail(fresh, prev_at(c.p - vec2(0.0005, -0.0004) * u_frame_scale, 0.82), 0.44);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    return realm_comp_std(c, vec2(0.50, 0.24), vec3(0.88, 0.94, 0.86), 0.036, 0.14, vec3(0.68, 0.94, 0.78), 0.0, 0.42, vec3(0.42, 0.56, 0.44), 0.34, vec3(0.0), 0.0, 0.46, 0.18);
}
"#;

/// Red Mesa: sunset red-rock canyon buttes, warm sunbeams, clouds, and drifting desert dust.
pub(super) const RED_MESA_BODY: &str = r#"
vec3 scene() {
    RealmCtx c = realm_ctx();
    float beams = realm_sunbeams(c.uv, c.t, c.e, 0.52, 0.16) * c.m.r;
    float embers = realm_embers(c.p, c.t, c.e, c.k, 0.55, vec2(53.7, 19.3)) * (0.35 + 0.65 * c.m.a);
    float rim = (0.55 + 0.45 * sin(c.t * 3.8 + c.b_uv.y * 18.0)) * c.m.b * (0.35 + 0.75 * c.e + 0.45 * c.k);
    vec3 fresh = vec3(1.0, 0.78, 0.42) * (beams * 0.36) + vec3(1.0, 0.46, 0.16) * (embers * 0.42 + rim * 0.55);
    return realm_trail(fresh, prev_at(c.p - vec2(0.0014, 0.0005) * u_frame_scale, 0.76), 0.40);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    return realm_comp_std(c, vec2(0.50, 0.20), vec3(1.0, 0.86, 0.62), 0.058, 0.22, vec3(0.0), 2.0, 0.0, vec3(0.82, 0.52, 0.30), 0.24, vec3(1.0, 0.68, 0.28), 0.50, 0.42, 0.14);
}
"#;

/// Iron Gorge: misty coastal arch bridge and cliffs, ocean surf waves, fog, and wind sparks.
pub(super) const IRON_GORGE_BODY: &str = r#"
vec3 scene() {
    RealmCtx c = realm_ctx();
    float sparks = realm_embers(c.p, c.t, c.e, c.k, 0.62, vec2(61.1, 29.7)) * c.m.a * 0.42;
    float glint = (0.50 + 0.50 * sin(c.t * 4.4 + c.k * 2.0)) * c.m.b * (0.35 + 0.70 * c.e + 0.45 * c.k);
    vec3 fresh = vec3(1.0, 0.66, 0.28) * (glint * 0.55 + sparks * 0.45);
    return realm_trail(fresh, prev_at(c.p - vec2(0.0, 0.0010) * u_frame_scale, 0.76), 0.40);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    return realm_comp_std(c, vec2(0.75, 0.22), vec3(0.92, 0.95, 0.98), 0.055, 0.24, vec3(0.86, 0.94, 1.0), 0.0, 0.44, vec3(0.80, 0.86, 0.92), 0.28, vec3(1.0, 0.62, 0.18), 0.45, 0.44, 0.14);
}
"#;

/// Arctic Fjord: snowy mountain fjord, arctic sky shimmer, fjord waves, and winter snowfall.
pub(super) const ARCTIC_FJORD_BODY: &str = r#"
vec3 scene() {
    RealmCtx c = realm_ctx();
    float stars = realm_sky_stars(c.p, c.m.r, c.t, u_fast.w, vec2(71.3, 13.7));
    float aur_band = sin(c.uv.x * 11.0 - c.t * 0.7) * 0.5 + 0.5;
    vec3 borealis = vec3(0.18, 0.68, 0.92) * smoothstep(0.66, 0.95, c.uv.y) * aur_band * c.m.r * (0.12 + 0.30 * c.e);
    float glint = (0.58 + 0.42 * sin(c.t * 5.2 + c.p.x * 24.0)) * c.m.b * (0.30 + 0.60 * c.e + 0.35 * c.k);
    vec3 fresh = borealis + vec3(0.86, 0.94, 1.0) * (stars * 0.45 + glint * 0.48);
    return realm_trail(fresh, prev_at(c.p - vec2(0.0, 0.0012) * u_frame_scale, 0.80), 0.45);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    vec3 base = textureLod(u_backdrop, c.b_uv, 0.0).rgb;
    vec3 fjord = realm_water_pass(c.b_uv, c.m.g, vec2(0.38, 0.28), c.t, c.e, c.k, vec3(0.70, 0.88, 1.0), 1.0, 0.42, base);
    float snow = winter_snowfall(c.p, c.t, c.e * 0.75, c.k * 0.65, 0.46, 0.16, vec2(91.3, 47.7)) * 0.34;
    return realm_compose(c.uv, base, fjord + vec3(0.80, 0.88, 0.98) * snow, 0.46, 0.16);
}
"#;

/// Crystal Cavern: illuminated stalactite limestone grotto, drifting mineral spores, and cavern haze.
pub(super) const CRYSTAL_CAVERN_BODY: &str = r#"
vec3 scene() {
    RealmCtx c = realm_ctx();
    vec3 spores = realm_fireflies(c.p, c.t, c.e, vec3(1.0, 0.56, 0.22), vec3(0.98, 0.28, 0.56), 37.3) * 0.65;
    float mineral = (0.58 + 0.42 * sin(c.t * 5.4 + c.b_uv.x * 26.0)) * c.m.b * (0.34 + 0.75 * c.e + 0.45 * c.k);
    vec3 fresh = spores + vec3(1.0, 0.52, 0.34) * mineral * 0.55;
    return realm_trail(fresh, prev_at(c.p - vec2(0.0, 0.0010) * u_frame_scale, 0.83), 0.46);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    vec3 base = textureLod(u_backdrop, c.b_uv, 0.0).rgb;
    float haze = realm_mist(c.b_uv, c.m.r * 0.55 + c.m.a * 0.55, c.t, c.e, 0.025);
    return realm_compose(c.uv, base, vec3(0.48, 0.30, 0.52) * haze * 0.24, 0.46, 0.18);
}
"#;

/// Volcanic Caldera: glowing molten lava river, volcanic storm lightning, and dense rising embers.
pub(super) const VOLCANIC_CALDERA_BODY: &str = r#"
vec3 scene() {
    RealmCtx c = realm_ctx();
    vec3 bolt = realm_lightning(c.p, c.m.r, c.t, c.k, vec3(1.0, 0.36, 0.14), 5.3);
    float embers = realm_embers(c.p, c.t, c.e, c.k, 0.88, vec2(41.9, 67.3));
    float glow = (0.52 + 0.48 * sin(c.t * 5.6 + c.k * 2.2)) * c.m.b * (0.35 + 0.80 * c.e + 0.50 * c.k);
    vec3 fresh = bolt + vec3(1.0, 0.45, 0.12) * (embers * 0.78 + glow * 0.55);
    return realm_trail(fresh, prev_at(c.p - vec2(0.0005, 0.0014) * u_frame_scale, 0.80), 0.44);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    return realm_comp_std(c, vec2(0.50, 0.30), vec3(0.95, 0.32, 0.12), 0.068, 0.24, vec3(1.0, 0.45, 0.10), 3.0, 1.0, vec3(0.75, 0.32, 0.14), 0.16, vec3(1.0, 0.42, 0.12), 0.45, 0.52, 0.18);
}
"#;

/// Moonlit Abbey: moody gothic castle ruins, storm clouds, silver lightning, mist, wisps, and ravens.
pub(super) const MOONLIT_ABBEY_BODY: &str = r#"
vec3 scene() {
    RealmCtx c = realm_ctx();
    vec3 bolt = realm_lightning(c.p, c.m.r, c.t, c.k, vec3(0.72, 0.84, 1.0), 11.7);
    vec3 souls = realm_fireflies(c.p, c.t, c.e, vec3(0.55, 0.92, 0.88), vec3(0.78, 0.95, 0.38), 47.3) * 0.62;
    float ravens = realm_birds(c.p, c.m.r, c.t, -1.0, vec2(0.52, 0.28), 0.036);
    vec3 fresh = (bolt + souls + vec3(0.75, 0.92, 0.40) * c.m.b * (0.30 + 0.65 * c.e + 0.40 * c.k)) * (1.0 - ravens * 0.45);
    return realm_trail(fresh, prev_at(c.p - vec2(0.0, 0.0009) * u_frame_scale, 0.82), 0.45);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    return realm_comp_std(c, vec2(0.50, 0.20), vec3(0.45, 0.54, 0.68), 0.064, 0.24, vec3(0.0), 2.0, 0.0, vec3(0.36, 0.44, 0.52), 0.32, vec3(0.0), 0.0, 0.46, 0.20);
}
"#;

/// Harbor Keep: Highland stone fortress on a reflective loch, clouds, sunbeams, water waves, and birds.
pub(super) const HARBOR_KEEP_BODY: &str = r#"
vec3 scene() {
    RealmCtx c = realm_ctx();
    float beams = realm_sunbeams(c.uv, c.t, c.e, 0.76, 0.32) * c.m.r;
    float birds = realm_birds(c.p, c.m.r, c.t, 1.0, vec2(0.28, 0.29), 0.038);
    float glint = (0.52 + 0.48 * sin(c.t * 2.8 + c.b_uv.x * 14.0)) * c.m.b * (0.35 + 0.75 * c.e + 0.45 * c.k);
    vec3 fresh = vec3(1.0, 0.92, 0.72) * beams * 0.40 + vec3(0.55, 0.82, 1.0) * glint * 0.60 + vec3(0.16, 0.18, 0.22) * birds * 0.50;
    return realm_trail(fresh, prev_at(c.p + vec2(0.0007, 0.0004) * u_frame_scale, 0.78), 0.40);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    return realm_comp_std(c, vec2(0.52, 0.20), vec3(0.96, 0.98, 1.0), 0.052, 0.24, vec3(0.86, 0.96, 1.0), 0.0, 0.46, vec3(0.78, 0.84, 0.90), 0.14, vec3(0.0), 0.0, 0.42, 0.14);
}
"#;

/// Sunlit Glade: emerald woodland clearing, dappled sunbeams, forest mist, and fairy motes.
pub(super) const SUNLIT_GLADE_BODY: &str = r#"
vec3 scene() {
    RealmCtx c = realm_ctx();
    vec3 fairies = realm_fireflies(c.p, c.t, c.e, vec3(0.42, 1.0, 0.76), vec3(1.0, 0.84, 0.44), 61.3) * (1.0 - c.m.r * 0.75);
    float sun = realm_sunbeams(c.uv, c.t, c.e, 0.34, -0.26) * (c.m.r + c.m.a * 0.45);
    float glint = (0.55 + 0.45 * sin(c.t * 3.2 + c.b_uv.x * 20.0)) * c.m.b * (0.35 + 0.75 * c.e + 0.40 * c.k);
    vec3 fresh = fairies * 0.85 + vec3(0.95, 0.98, 0.78) * sun * 0.42 + vec3(0.48, 0.96, 0.74) * glint * 0.55;
    return realm_trail(fresh, prev_at(c.p + vec2(0.0004, -0.0006) * u_frame_scale, 0.83), 0.46);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    return realm_comp_std(c, vec2(0.50, 0.20), vec3(0.94, 0.98, 1.0), 0.044, 0.16, vec3(0.0), 2.0, 0.0, vec3(0.55, 0.76, 0.62), 0.24, vec3(0.0), 0.0, 0.44, 0.14);
}
"#;

/// Azure Cliffs: sunlit Mediterranean white limestone cliffs, turquoise bay waves, and coastal sparkles.
pub(super) const AZURE_CLIFFS_BODY: &str = r#"
vec3 scene() {
    RealmCtx c = realm_ctx();
    float rays = realm_sunbeams(c.uv, c.t, c.e, 0.56, 0.22) * c.m.r;
    vec3 stardust = realm_fireflies(c.p, c.t, c.e, vec3(0.45, 0.92, 1.0), vec3(1.0, 0.84, 0.42), 77.7) * 0.45;
    float glint = (0.55 + 0.45 * sin(c.t * 3.0 + c.b_uv.x * 18.0)) * c.m.b * (0.30 + 0.70 * c.e + 0.40 * c.k);
    return realm_trail(stardust + vec3(0.92, 0.96, 1.0) * (rays * 0.38 + glint * 0.48), prev_at(warp_from(c.p, 1.001, -0.001), 0.83), 0.44);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    return realm_comp_std(c, vec2(0.28, 0.18), vec3(0.94, 0.97, 1.0), 0.056, 0.22, vec3(0.66, 0.96, 1.0), 0.0, 0.48, vec3(0.0), 0.0, vec3(0.95, 0.90, 0.72), 0.45, 0.42, 0.14);
}
"#;

/// Storm Crag: dark alpine peak under brooding clouds, distant lightning, embers, and mountain mist.
pub(super) const STORM_CRAG_BODY: &str = r#"
vec3 scene() {
    RealmCtx c = realm_ctx();
    vec3 bolt = realm_lightning(c.p, c.m.r, c.t, c.k, vec3(0.82, 0.88, 1.0), 19.3);
    float embers = realm_embers(c.p, c.t, c.e, c.k, 0.56, vec2(31.7, 73.1)) * (0.30 + 0.70 * c.m.a);
    float birds = realm_birds(c.p, c.m.r, c.t, -1.0, vec2(0.42, 0.29), 0.044);
    float rim = (0.55 + 0.45 * sin(c.t * 5.2 + c.b_uv.x * 24.0)) * c.m.b * (0.35 + 0.75 * c.e + 0.45 * c.k);
    vec3 fresh = (bolt + vec3(1.0, 0.56, 0.22) * (embers * 0.44 + rim * 0.52)) * (1.0 - birds * 0.40);
    return realm_trail(fresh, prev_at(c.p - vec2(0.0, 0.0010) * u_frame_scale, 0.80), 0.43);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    return realm_comp_std(c, vec2(0.50, 0.20), vec3(0.64, 0.68, 0.74), 0.064, 0.24, vec3(0.0), 2.0, 0.0, vec3(0.45, 0.52, 0.58), 0.28, vec3(0.0), 0.0, 0.46, 0.18);
}
"#;

/// Shadow Ruins: fog-shrouded highland stone ruins, emerald lightning, spectral wisps, and valley mist.
pub(super) const SHADOW_RUINS_BODY: &str = r#"
vec3 scene() {
    RealmCtx c = realm_ctx();
    vec3 bolt = realm_lightning(c.p, c.m.r, c.t, c.k, vec3(0.32, 0.98, 0.68), 27.1);
    vec3 wisps = realm_fireflies(c.p, c.t, c.e, vec3(0.24, 0.98, 0.56), vec3(0.75, 0.92, 0.62), 89.3) * 0.72;
    float lamps = (0.55 + 0.45 * sin(c.t * 5.8 + c.b_uv.x * 24.0)) * c.m.b * (0.34 + 0.75 * c.e + 0.45 * c.k);
    vec3 fresh = bolt + wisps + vec3(0.32, 0.92, 0.58) * lamps * 0.50;
    return realm_trail(fresh, prev_at(c.p - vec2(0.0, 0.0010) * u_frame_scale, 0.82), 0.45);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    return realm_comp_std(c, vec2(0.50, 0.20), vec3(0.36, 0.56, 0.48), 0.056, 0.22, vec3(0.0), 2.0, 0.0, vec3(0.36, 0.50, 0.42), 0.34, vec3(0.0), 0.0, 0.48, 0.20);
}
"#;
