//! 17 legal 4K nature and architectural realm Visualizer shaders (`Citadel`,
//! `Emerald Falls`, `Glacier Peak`, `Aurora Canyon`, `Starlit Cove`,
//! `Misty Bayou`, `Red Mesa`, `Iron Gorge`, `Arctic Fjord`, `Crystal Cavern`,
//! `Volcanic Caldera`, `Moonlit Abbey`, `Harbor Keep`, `Sunlit Glade`,
//! `Azure Cliffs`, `Storm Crag`, `Shadow Ruins`).
//!
//! Static landscape artwork (`u_backdrop`), semantic masks (`u_scene_mask`:
//! `R` = sky/vault, `G` = water/waterfalls/lava, `B` = highlights/portal rim,
//! `A` = atmospheric mist/depth), and monocular depth maps (`u_depth_map`)
//! stay sharp in `comp()` with 2.5D POM parallax and soft foreground bokeh,
//! while `scene()` draws trailing dynamic phenomena into `RGBA16F`.

/// Shared 2.5D landscape, liquid flow, weather, and daylight-HDR helpers
/// concatenated before each realm shader body.
pub(super) const REALM_HELPERS: &str = r#"
struct RealmCtx {
    vec2 uv;
    vec2 b_uv;
    vec2 p;
    vec2 bp;
    vec4 m;
    float d;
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
        scene_depth(b_uv),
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

float realm_sunbeams(vec2 uv, float t, float e, float origin_x, float angle_tilt) {
    vec2 d = uv - vec2(origin_x, 1.18);
    float ang = polar_angle(d) + angle_tilt;
    float rays = pow(0.5 + 0.5 * sin(ang * 14.0 + t * 0.42), 3.0)
        * (0.5 + 0.5 * sin(ang * 23.0 - t * 0.30));
    return rays * fade_out(0.25, 1.15, length(d)) * (0.26 + 0.58 * e + 0.22 * u_slow.z);
}

float realm_calm_height(vec2 b_uv, float t, float e) {
    float persp = mix(1.0, 2.5, clamp(b_uv.y * 1.45, 0.0, 1.0));
    vec2 wp = vec2((b_uv.x - 0.5) * backdrop_aspect(), b_uv.y * 1.35) * persp;
    float w1 = sin(wp.x * 10.5 + wp.y * 6.5 - t * 0.68) * 0.44;
    float w2 = sin(wp.x * 16.5 - wp.y * 11.5 + t * 0.52) * 0.28;
    float w3 = (vnoise(wp * 4.0 + vec2(t * 0.16, -t * 0.11)) - 0.5) * 0.48;
    return (w1 + w2 + w3) * (0.48 + 0.44 * e);
}

// Serene low-frequency water ripples preserving crisp reflections with zero kick jitter.
vec3 realm_calm_water_pass(
    vec2 b_uv,
    float water_mask,
    float t,
    float e,
    vec3 glint_col,
    float shimmer,
    inout vec3 base_srgb
) {
    if (water_mask < 0.01) {
        return vec3(0.0);
    }
    float eps = 0.0055;
    float h0 = realm_calm_height(b_uv, t, e);
    float hx = realm_calm_height(b_uv + vec2(eps, 0.0), t, e);
    float hy = realm_calm_height(b_uv + vec2(0.0, eps), t, e);
    vec2 wn = vec2(h0 - hx, h0 - hy);

    float amp = (0.0048 + 0.0046 * e) * water_mask;
    vec2 w_uv = clamp(b_uv + wn * amp, vec2(0.002), vec2(0.998));
    float dst_mask = textureLod(u_scene_mask, w_uv, 0.0).g;
    vec2 safe_uv = mix(b_uv, w_uv, smoothstep(0.12, 0.58, dst_mask));
    vec3 water_srgb = textureLod(u_backdrop, safe_uv, 0.0).rgb;
    base_srgb = mix(base_srgb, water_srgb, water_mask);

    float crest = pow(clamp(wn.y * 1.85 + h0 * 0.12, 0.0, 1.0), 3.0);
    float sparkle = pow(clamp(wn.y * 2.3 + wn.x * 1.1, 0.0, 1.0), 4.5);
    float drive = shimmer * (0.36 + 0.54 * e + 0.28 * u_slow.z + 0.26 * u_slow.w);
    return glint_col * (crest * 0.24 + sparkle * 0.42) * drive * water_mask;
}

// Shared dual-phase downward UV advection on liquid channels (`m.g`),
// safely masked so cliff edges never bleed into flowing water or magma.
void realm_advect_liquid(
    vec2 b_uv,
    float liq_mask,
    float t,
    float rate,
    float travel,
    float sway_freq,
    float sway_rate,
    float mix_k,
    inout vec3 base_srgb
) {
    float ph0 = fract(t * rate);
    float ph1 = fract(t * rate + 0.5);
    float blend = abs(2.0 * ph0 - 1.0);
    float sw0 = sin(b_uv.y * sway_freq + t * sway_rate) * 0.0021 * ph0;
    float sw1 = sin(b_uv.y * sway_freq + t * sway_rate + PI) * 0.0021 * ph1;
    vec2 uv0 = clamp(b_uv + vec2(sw0, ph0 * travel), vec2(0.002), vec2(0.998));
    vec2 uv1 = clamp(b_uv + vec2(sw1, ph1 * travel), vec2(0.002), vec2(0.998));
    float safe0 = smoothstep(0.15, 0.62, textureLod(u_scene_mask, uv0, 0.0).g);
    float safe1 = smoothstep(0.15, 0.62, textureLod(u_scene_mask, uv1, 0.0).g);
    vec3 s0 = textureLod(u_backdrop, mix(b_uv, uv0, safe0), 0.0).rgb;
    vec3 s1 = textureLod(u_backdrop, mix(b_uv, uv1, safe1), 0.0).rgb;
    base_srgb = mix(base_srgb, mix(s0, s1, blend), liq_mask * mix_k);
}

// Dual-phase downward UV advection directly on photographed waterfall whitewater,
// layered with fine falling foam streaks and soft rising plunge-pool spray.
vec3 realm_waterfall_flow(
    vec2 b_uv,
    float liq_mask,
    float t,
    float e,
    vec3 foam_col,
    float speed,
    inout vec3 base_srgb
) {
    if (liq_mask < 0.01) {
        return vec3(0.0);
    }
    realm_advect_liquid(b_uv, liq_mask, t, 0.26, 0.044, 28.0, 1.8, 0.88, base_srgb);
    float streaks = realm_fbm(vec2(b_uv.x * 52.0, b_uv.y * 24.0 + t * speed));
    float spray = realm_fbm(vec2(b_uv.x * 11.0 - t * 0.14, b_uv.y * 12.0 - t * 0.42))
        * fade_out(0.06, 0.36, b_uv.y);
    float drive = 0.36 + 0.58 * e + 0.24 * u_slow.z + 0.22 * u_slow.w;
    return foam_col * (pow(clamp(streaks, 0.0, 1.0), 1.9) * 0.62 + smoothstep(0.32, 0.78, spray) * 0.32)
        * liq_mask * drive;
}

// Slow viscous dual-phase UV advection for molten lava rivers plus pulsing magma veins.
vec3 realm_lava_flow(vec2 b_uv, float lava_mask, float t, float e, inout vec3 base_srgb) {
    if (lava_mask < 0.01) {
        return vec3(0.0);
    }
    realm_advect_liquid(b_uv, lava_mask, t, 0.085, 0.022, 18.0, 0.6, 0.85, base_srgb);
    float flow = realm_fbm(vec2(b_uv.x * 22.0 + sin(b_uv.y * 12.0) * 0.7, b_uv.y * 18.0 + t * 0.42));
    float vein = pow(clamp(flow, 0.0, 1.0), 1.45);
    return mix(vec3(1.0, 0.24, 0.03), vec3(1.0, 0.84, 0.22), vein)
        * (0.34 + 0.62 * e + 0.36 * u_slow.x + 0.24 * u_slow.z + 0.45 * vein) * lava_mask;
}

// Two depth-separated drifting cloud and valley mist sheets moving across distinct Z planes.
vec3 realm_depth_clouds_mist(
    vec2 p,
    vec2 b_uv,
    float sky_m,
    float atmo_m,
    float t,
    float e,
    vec3 cloud_col,
    vec3 mist_col,
    float cloud_gain,
    float mist_gain
) {
    vec2 p_sky = depth_plane_pos(p, -0.82);
    float c1 = realm_fbm(vec2(p_sky.x * 2.6 - t * 0.026, p_sky.y * 2.2 + t * 0.007));
    float c2 = realm_fbm(vec2(p_sky.x * 5.2 + t * 0.012, p_sky.y * 4.4 - c1 * 1.2));
    float clouds = smoothstep(0.34, 0.80, c1 * 0.60 + c2 * 0.44) * sky_m * cloud_gain
        * (0.34 + 0.48 * e + 0.18 * u_slow.z);

    vec2 p_far_m = depth_plane_pos(p, -0.30);
    vec2 p_near_m = depth_plane_pos(p, 0.22);
    float mf = smoothstep(0.36, 0.82, realm_fbm(vec2(p_far_m.x * 3.2 - t * 0.022, p_far_m.y * 5.4 + 1.7)));
    float mn = smoothstep(0.40, 0.84, realm_fbm(vec2(p_near_m.x * 4.4 + t * 0.032, p_near_m.y * 6.2 + b_uv.x * 1.5)));
    float mist = (mf * 0.62 + mn * 0.42) * atmo_m * mist_gain * (0.34 + 0.46 * e);
    return cloud_col * clouds + mist_col * mist;
}

vec3 realm_lightning(vec2 p, float sky, float t, float k, vec3 bolt_col, float seed) {
    float slot = floor(t * 0.46 + seed);
    float phase = fract(t * 0.46 + seed);
    float pulse = exp(-phase * 14.0) * smoothstep(0.10, 0.68, k * 0.8 + u_punch.w * 0.5);
    if (pulse < 0.01 || sky < 0.02) {
        return vec3(0.0);
    }
    float bx = (hash11(slot * 31.7 + seed) - 0.5) * 1.30;
    float jig = (vnoise(vec2(p.y * 16.0, slot * 7.3)) - 0.5) * 0.11;
    float bolt = fade_out(0.0, 0.006, abs(p.x - (bx + jig))) * smoothstep(0.04, 0.34, p.y + 0.12);
    float sky_flash = fade_out(0.0, 0.48, length(p - vec2(bx, 0.28))) * 0.38;
    return bolt_col * (bolt + sky_flash) * sky * pulse * 1.9;
}

float realm_birds(vec2 p, float sky, float t, float dir, vec2 anchor, float speed) {
    if (sky < 0.1) {
        return 0.0;
    }
    float acc = 0.0;
    for (int i = 0; i < 4; i++) {
        float fi = float(i);
        float px = fract(anchor.x + dir * t * (speed + 0.014 * fi) + fi * 0.19) * 1.8 - 0.9;
        float py = anchor.y + 0.03 * sin(t * 1.0 + fi * 2.1) + fi * 0.024;
        vec2 dp = (p - vec2(px, py)) * vec2(1.0, 1.35);
        float flap = sin(t * (5.6 + fi * 1.0) + fi * 1.7) * 0.44;
        float wing_y = abs(dp.x) * (0.28 + flap) - 0.002;
        acc += fade_out(0.0, 0.0024, length(vec2(max(abs(dp.x) - 0.016, 0.0), dp.y - wing_y)));
    }
    return clamp(acc * sky, 0.0, 1.0);
}

float realm_sky_stars(vec2 p, float sky, float t, float hi, vec2 salt) {
    vec2 g = p * 76.0 + salt;
    vec2 id = floor(g);
    vec2 f = fract(g) - 0.5;
    vec2 jit = (hash22(id + salt) - 0.5) * 0.72;
    float h = hash21(id + vec2(17.1, 59.3));
    float tw = 0.58 + 0.42 * sin(t * (1.8 + 2.4 * h) + h * 50.0);
    return step(0.952, h) * fade_out(0.0, 0.072, length(f - jit)) * tw * sky * (0.45 + 0.65 * hi);
}

float realm_rim_shimmer(RealmCtx c, float rate, float freq) {
    float wave = 0.56 + 0.44 * sin(c.t * rate + c.b_uv.x * freq);
    return wave * c.m.b * (0.30 + 0.46 * c.e + 0.30 * u_slow.z + 0.24 * u_slow.w);
}

// Unified 2.5D compositor for landscape realms (`liq_mode`: 0=calm_water, 1=waterfall_flow, 2=none, 3=lava_flow).
vec3 realm_comp_25d(
    RealmCtx c,
    vec3 cloud_col,
    float cloud_gain,
    vec3 mist_col,
    float mist_gain,
    vec3 liq_col,
    float liq_mode,
    float liq_arg,
    vec3 emit_col,
    float emit_gain,
    vec3 bokeh_a,
    vec3 bokeh_b,
    float bokeh_gain,
    float bokeh_seed,
    float bloom_gain,
    float vig
) {
    vec3 base = textureLod(u_backdrop, c.b_uv, 0.0).rgb;
    vec3 liq = vec3(0.0);
    if (liq_mode < 0.5) {
        liq = realm_calm_water_pass(c.b_uv, c.m.g, c.t, c.e, liq_col, liq_arg, base);
    } else if (liq_mode < 1.5) {
        liq = realm_waterfall_flow(c.b_uv, c.m.g, c.t, c.e, liq_col, liq_arg, base);
    } else if (liq_mode > 2.5) {
        liq = realm_lava_flow(c.b_uv, c.m.g, c.t, c.e, base);
    }
    vec3 atmo = realm_depth_clouds_mist(c.p, c.b_uv, c.m.r, c.m.a, c.t, c.e, cloud_col, mist_col, cloud_gain, mist_gain);
    vec3 emit_fx = emit_col * (c.m.b * emit_gain * (0.28 + 0.44 * c.e + 0.28 * u_slow.z));
    vec3 bokeh = (bokeh_gain > 0.0)
        ? depth_motes_near_bokeh(c.p, c.t, c.e, u_parallax.w, bokeh_a, bokeh_b, bokeh_seed) * bokeh_gain
        : vec3(0.0);
    return realm_compose(c.uv, base, liq + atmo + emit_fx + bokeh, bloom_gain, vig);
}
"#;

/// Citadel: hilltop medieval fortress, depth clouds, sky-locked sunbeams, birds, and 3-tier golden dust.
pub(super) const CITADEL_BODY: &str = r#"
vec3 scene() {
    RealmCtx c = realm_ctx();
    vec2 p_sky = depth_plane_pos(c.p, -0.74);
    float rays = realm_sunbeams(to_uv(p_sky), c.t, c.e, 0.68, 0.28) * c.m.r;
    float birds = realm_birds(p_sky, c.m.r, c.t, 1.0, vec2(0.32, 0.30), 0.036);
    float gleam = realm_rim_shimmer(c, 1.8, 14.0);
    vec3 dust = depth_motes_far_mid(c.p, c.d, c.t, c.e, vec3(1.0, 0.90, 0.62), vec3(0.95, 0.78, 0.44), 17.1)
        * (0.36 + 0.34 * c.m.a);
    vec3 fresh = vec3(1.00, 0.88, 0.56) * (rays * 0.40 + gleam * 0.52) + dust
        + vec3(0.18, 0.20, 0.24) * birds * 0.48;
    return realm_trail(fresh, prev_at(c.p - vec2(0.0005, -0.0003) * u_frame_scale, 0.78), 0.40);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    return realm_comp_25d(
        c, vec3(0.95, 0.98, 1.0), 0.22, vec3(0.84, 0.89, 0.94), 0.18,
        vec3(0.0), 2.0, 0.0, vec3(1.0, 0.82, 0.36), 0.48,
        vec3(1.0, 0.90, 0.64), vec3(0.96, 0.82, 0.52), 0.28, 31.3, 0.40, 0.14
    );
}
"#;

/// Emerald Falls: mossy forest canyon, flowing waterfall UV advection, depth mist, and 3-tier fireflies.
pub(super) const EMERALD_FALLS_BODY: &str = r#"
vec3 scene() {
    RealmCtx c = realm_ctx();
    vec3 fairies = depth_motes_far_mid(
        c.p, c.d, c.t, c.e, vec3(0.78, 1.0, 0.42), vec3(1.0, 0.80, 0.34), 7.3
    ) * (1.0 - c.m.r * 0.65);
    float beams = realm_sunbeams(to_uv(depth_plane_pos(c.p, -0.40)), c.t, c.e, 0.64, 0.18)
        * (c.m.r * 0.70 + c.m.a * 0.35);
    float lantern = realm_rim_shimmer(c, 2.2, 18.0);
    return realm_trail(
        fairies * 0.76 + vec3(1.0, 0.92, 0.62) * (beams * 0.34 + lantern * 0.42),
        prev_at(c.p + vec2(0.0004, -0.0004) * u_frame_scale, 0.80),
        0.42
    );
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    return realm_comp_25d(
        c, vec3(0.92, 0.98, 1.0), 0.18, vec3(0.78, 0.90, 0.94), 0.30,
        vec3(0.84, 0.96, 1.0), 1.0, 2.2, vec3(0.0), 0.0,
        vec3(0.86, 1.0, 0.50), vec3(1.0, 0.84, 0.40), 0.52, 19.7, 0.42, 0.14
    );
}
"#;

/// Glacier Peak: snowy alpine peaks, serene glacial lake ripples, frost shimmer, and 3-tier snowfall.
pub(super) const GLACIER_PEAK_BODY: &str = r#"
vec3 scene() {
    RealmCtx c = realm_ctx();
    float frost = realm_rim_shimmer(c, 2.0, 18.0);
    vec3 motes = depth_motes_far_mid(c.p, c.d, c.t, c.e, vec3(0.78, 0.92, 1.0), vec3(0.92, 0.97, 1.0), 23.7) * 0.24;
    return realm_trail(vec3(0.58, 0.86, 1.0) * frost * 0.48 + motes, prev_at(c.p - vec2(0.0, 0.0006) * u_frame_scale, 0.78), 0.42);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    vec3 base = textureLod(u_backdrop, c.b_uv, 0.0).rgb;
    vec3 lake = realm_calm_water_pass(c.b_uv, c.m.g, c.t, c.e, vec3(0.78, 0.94, 1.0), 0.42, base);
    vec3 atmo = realm_depth_clouds_mist(c.p, c.b_uv, c.m.r, c.m.a, c.t, c.e, vec3(0.88, 0.95, 1.0), vec3(0.80, 0.88, 0.96), 0.22, 0.16);
    vec3 snow_t = depth_snow_layers(c.p, c.d, c.t, c.e * 0.75, u_parallax.w, 0.24, 0.18, vec2(23.7, 81.1));
    vec3 snow = vec3(0.84, 0.93, 1.0) * (snow_t.x * 0.28 + snow_t.y * 0.44 + snow_t.z * 0.42);
    vec3 emit_fx = vec3(0.56, 0.86, 1.0) * (c.m.b * 0.42 * (0.30 + 0.45 * c.e + 0.25 * u_slow.w));
    return realm_compose(c.uv, base, lake + atmo + snow + emit_fx, 0.40, 0.14);
}
"#;

/// Aurora Canyon: Icelandic highland waterfall with UV flow, twilight aurora ribbons, and 3-tier fireflies.
pub(super) const AURORA_CANYON_BODY: &str = r#"
vec3 scene() {
    RealmCtx c = realm_ctx();
    vec2 uv_sky = to_uv(depth_plane_pos(c.p, -0.82));
    float wave = sin(uv_sky.x * 16.0 - c.t * 0.85) + 0.6 * cos(uv_sky.x * 29.0 + c.t * 0.62);
    float aur_band = smoothstep(0.58, 0.94, uv_sky.y) * (0.35 + 0.65 * pow(0.5 + 0.5 * wave, 2.0));
    vec3 aur_col = mix(vec3(0.66, 0.24, 0.96), vec3(0.14, 0.92, 0.96), 0.5 + 0.5 * sin(c.t * 0.42 + uv_sky.x * 4.0));
    vec3 fresh = aur_col * aur_band * c.m.r * (0.30 + 0.58 * c.e + 0.34 * u_slow.z + 0.22 * u_slow.w)
        + depth_motes_far_mid(c.p, c.d, c.t, c.e, vec3(0.42, 0.94, 1.0), vec3(1.0, 0.66, 0.32), 11.9) * 0.62;
    return realm_trail(fresh, prev_at(c.p - vec2(0.0, 0.0009) * u_frame_scale, 0.80), 0.44);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    return realm_comp_25d(
        c, vec3(0.0), 0.0, vec3(0.80, 0.92, 0.98), 0.20,
        vec3(0.84, 0.96, 1.0), 1.0, 2.1, vec3(0.48, 0.88, 1.0), 0.52,
        vec3(0.46, 0.94, 1.0), vec3(1.0, 0.72, 0.38), 0.42, 43.9, 0.44, 0.14
    );
}
"#;

/// Starlit Cove: twilight rocky bay, sky-locked stars, serene coastal waves, and 3-tier twilight motes.
pub(super) const STARLIT_COVE_BODY: &str = r#"
vec3 scene() {
    RealmCtx c = realm_ctx();
    vec2 p_sky = depth_plane_pos(c.p, -0.88);
    float stars = realm_sky_stars(p_sky, c.m.r, c.t, 0.6 * u_slow.w + 0.4 * u_fast.w, vec2(41.3, 19.7));
    float lamps = realm_rim_shimmer(c, 2.2, 20.0);
    vec3 motes = depth_motes_far_mid(c.p, c.d, c.t, c.e, vec3(0.76, 0.86, 1.0), vec3(0.92, 0.68, 1.0), 47.1) * 0.42;
    vec3 fresh = vec3(0.84, 0.92, 1.0) * stars * 0.62 + vec3(0.88, 0.64, 1.0) * lamps * 0.48 + motes;
    return realm_trail(fresh, prev_at(c.p + vec2(0.0003, -0.0002) * u_frame_scale, 0.78), 0.40);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    return realm_comp_25d(
        c, vec3(0.82, 0.68, 0.96), 0.20, vec3(0.68, 0.56, 0.86), 0.18,
        vec3(0.86, 0.80, 1.0), 0.0, 0.44, vec3(0.35, 0.90, 0.84), 0.44,
        vec3(0.76, 0.86, 1.0), vec3(0.92, 0.70, 1.0), 0.30, 59.3, 0.42, 0.16
    );
}
"#;

/// Misty Bayou: cypress wetland lagoon, canopy shafts, calm ripples, 2-layer mist, and 3-tier fireflies.
pub(super) const MISTY_BAYOU_BODY: &str = r#"
vec3 scene() {
    RealmCtx c = realm_ctx();
    float shafts = realm_sunbeams(to_uv(depth_plane_pos(c.p, -0.42)), c.t, c.e, 0.66, -0.18)
        * (c.m.r * 0.75 + c.m.a * 0.35);
    vec3 fireflies = depth_motes_far_mid(
        c.p, c.d, c.t, c.e, vec3(0.58, 1.0, 0.42), vec3(1.0, 0.82, 0.34), 29.1
    ) * (1.0 - c.m.r * 0.75);
    float glint = realm_rim_shimmer(c, 2.4, 20.0);
    vec3 fresh = fireflies * 0.78 + vec3(0.78, 0.95, 0.72) * shafts * 0.36 + vec3(0.70, 0.95, 0.42) * glint * 0.38;
    return realm_trail(fresh, prev_at(c.p - vec2(0.0004, -0.0003) * u_frame_scale, 0.80), 0.42);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    return realm_comp_25d(
        c, vec3(0.88, 0.94, 0.86), 0.14, vec3(0.46, 0.60, 0.48), 0.34,
        vec3(0.68, 0.94, 0.78), 0.0, 0.38, vec3(0.0), 0.0,
        vec3(0.68, 1.0, 0.48), vec3(1.0, 0.84, 0.38), 0.48, 67.1, 0.44, 0.18
    );
}
"#;

/// Red Mesa: sunset red-rock canyon buttes, warm beams, depth sunset clouds, and 3-tier desert dust.
pub(super) const RED_MESA_BODY: &str = r#"
vec3 scene() {
    RealmCtx c = realm_ctx();
    float beams = realm_sunbeams(to_uv(depth_plane_pos(c.p, -0.75)), c.t, c.e, 0.52, 0.16) * c.m.r;
    vec3 dust = depth_motes_far_mid(c.p, c.d, c.t, c.e, vec3(1.0, 0.66, 0.28), vec3(1.0, 0.86, 0.48), 53.7)
        * (0.36 + 0.54 * c.m.a);
    float rim = realm_rim_shimmer(c, 2.0, 16.0);
    vec3 fresh = vec3(1.0, 0.78, 0.42) * beams * 0.34 + dust + vec3(1.0, 0.50, 0.18) * rim * 0.46;
    return realm_trail(fresh, prev_at(c.p - vec2(0.0009, 0.0003) * u_frame_scale, 0.76), 0.38);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    return realm_comp_25d(
        c, vec3(1.0, 0.86, 0.62), 0.20, vec3(0.82, 0.52, 0.30), 0.24,
        vec3(0.0), 2.0, 0.0, vec3(1.0, 0.68, 0.28), 0.40,
        vec3(1.0, 0.74, 0.34), vec3(1.0, 0.54, 0.22), 0.36, 73.7, 0.42, 0.14
    );
}
"#;

/// Iron Gorge: misty coastal arch bridge and cliffs, calm ocean surf, 2-layer fog, and 3-tier sea-spray motes.
pub(super) const IRON_GORGE_BODY: &str = r#"
vec3 scene() {
    RealmCtx c = realm_ctx();
    vec3 spray = depth_motes_far_mid(c.p, c.d, c.t, c.e, vec3(0.92, 0.88, 0.78), vec3(1.0, 0.74, 0.42), 61.1)
        * (0.35 + 0.45 * c.m.a);
    float glint = realm_rim_shimmer(c, 2.1, 16.0);
    vec3 fresh = spray * 0.52 + vec3(1.0, 0.68, 0.32) * glint * 0.46;
    return realm_trail(fresh, prev_at(c.p - vec2(0.0, 0.0007) * u_frame_scale, 0.76), 0.38);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    return realm_comp_25d(
        c, vec3(0.92, 0.95, 0.98), 0.22, vec3(0.80, 0.86, 0.92), 0.28,
        vec3(0.86, 0.94, 1.0), 0.0, 0.40, vec3(1.0, 0.62, 0.20), 0.36,
        vec3(0.94, 0.92, 0.86), vec3(1.0, 0.76, 0.46), 0.26, 79.3, 0.42, 0.14
    );
}
"#;

/// Arctic Fjord: snowy mountain fjord, sky-locked stars and aurora, calm fjord ripples, and 3-tier snowfall.
pub(super) const ARCTIC_FJORD_BODY: &str = r#"
vec3 scene() {
    RealmCtx c = realm_ctx();
    vec2 p_sky = depth_plane_pos(c.p, -0.88);
    vec2 uv_sky = to_uv(p_sky);
    float stars = realm_sky_stars(p_sky, c.m.r, c.t, 0.6 * u_slow.w + 0.4 * u_fast.w, vec2(71.3, 13.7));
    float aur_band = sin(uv_sky.x * 11.0 - c.t * 0.55) * 0.5 + 0.5;
    vec3 borealis = vec3(0.18, 0.68, 0.92) * smoothstep(0.66, 0.95, uv_sky.y) * aur_band * c.m.r
        * (0.12 + 0.28 * c.e + 0.16 * u_slow.z);
    float glint = realm_rim_shimmer(c, 2.2, 18.0);
    vec3 fresh = borealis + vec3(0.86, 0.94, 1.0) * (stars * 0.44 + glint * 0.42);
    return realm_trail(fresh, prev_at(c.p - vec2(0.0, 0.0008) * u_frame_scale, 0.78), 0.42);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    vec3 base = textureLod(u_backdrop, c.b_uv, 0.0).rgb;
    vec3 fjord = realm_calm_water_pass(c.b_uv, c.m.g, c.t, c.e, vec3(0.72, 0.88, 1.0), 0.40, base);
    vec3 atmo = realm_depth_clouds_mist(c.p, c.b_uv, c.m.r, c.m.a, c.t, c.e, vec3(0.86, 0.92, 0.98), vec3(0.78, 0.86, 0.94), 0.16, 0.16);
    vec3 snow_t = depth_snow_layers(c.p, c.d, c.t, c.e * 0.75, u_parallax.w, 0.24, 0.18, vec2(91.3, 47.7));
    vec3 snow = vec3(0.82, 0.90, 0.98) * (snow_t.x * 0.30 + snow_t.y * 0.48 + snow_t.z * 0.44);
    return realm_compose(c.uv, base, fjord + atmo + snow, 0.44, 0.16);
}
"#;

/// Crystal Cavern: illuminated stalactite grotto, 3-tier glowing mineral spores, and depth cavern haze.
pub(super) const CRYSTAL_CAVERN_BODY: &str = r#"
vec3 scene() {
    RealmCtx c = realm_ctx();
    vec3 spores = depth_motes_far_mid(c.p, c.d, c.t, c.e, vec3(1.0, 0.58, 0.26), vec3(0.98, 0.32, 0.60), 37.3) * 0.68;
    float mineral = realm_rim_shimmer(c, 2.2, 22.0);
    vec3 fresh = spores + vec3(1.0, 0.54, 0.36) * mineral * 0.48;
    return realm_trail(fresh, prev_at(c.p - vec2(0.0, 0.0007) * u_frame_scale, 0.80), 0.44);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    return realm_comp_25d(
        c, vec3(0.52, 0.34, 0.58), 0.14, vec3(0.48, 0.30, 0.52), 0.24,
        vec3(0.0), 2.0, 0.0, vec3(0.0), 0.0,
        vec3(1.0, 0.64, 0.34), vec3(0.98, 0.38, 0.64), 0.46, 89.1, 0.44, 0.18
    );
}
"#;

/// Volcanic Caldera: flowing molten lava river, sky-locked storm lightning, and 3-tier rising embers.
pub(super) const VOLCANIC_CALDERA_BODY: &str = r#"
vec3 scene() {
    RealmCtx c = realm_ctx();
    vec3 bolt = realm_lightning(depth_plane_pos(c.p, -0.78), c.m.r, c.t, c.k, vec3(1.0, 0.38, 0.16), 5.3);
    vec3 embers = depth_rising_embers(c.p, c.d, c.t, c.e, u_parallax.w, 0.56, vec2(41.9, 67.3));
    float glow = realm_rim_shimmer(c, 2.4, 18.0);
    vec3 fresh = bolt + vec3(1.0, 0.46, 0.14) * ((embers.x * 0.55 + embers.y * 0.85) + glow * 0.46);
    return realm_trail(fresh, prev_at(c.p - vec2(0.0004, 0.0010) * u_frame_scale, 0.78), 0.42);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    vec3 base = textureLod(u_backdrop, c.b_uv, 0.0).rgb;
    vec3 lava = realm_lava_flow(c.b_uv, c.m.g, c.t, c.e, base);
    vec3 atmo = realm_depth_clouds_mist(c.p, c.b_uv, c.m.r, c.m.a, c.t, c.e, vec3(0.92, 0.34, 0.14), vec3(0.74, 0.32, 0.14), 0.22, 0.18);
    vec3 emb = depth_rising_embers(c.p, c.d, c.t, c.e, u_parallax.w, 0.56, vec2(41.9, 67.3));
    vec3 near_bokeh = vec3(1.0, 0.52, 0.18) * emb.z * 0.72;
    vec3 emit_fx = vec3(1.0, 0.44, 0.14) * (c.m.b * 0.38 * (0.30 + 0.45 * c.e + 0.25 * u_slow.x));
    return realm_compose(c.uv, base, lava + atmo + near_bokeh + emit_fx, 0.48, 0.18);
}
"#;

/// Moonlit Abbey: moody gothic castle ruins, depth storm clouds, lightning, ravens, and 3-tier wisps.
pub(super) const MOONLIT_ABBEY_BODY: &str = r#"
vec3 scene() {
    RealmCtx c = realm_ctx();
    vec2 p_sky = depth_plane_pos(c.p, -0.78);
    vec3 bolt = realm_lightning(p_sky, c.m.r, c.t, c.k, vec3(0.74, 0.86, 1.0), 11.7);
    vec3 souls = depth_motes_far_mid(c.p, c.d, c.t, c.e, vec3(0.55, 0.92, 0.88), vec3(0.78, 0.95, 0.40), 47.3) * 0.64;
    float ravens = realm_birds(p_sky, c.m.r, c.t, -1.0, vec2(0.52, 0.28), 0.032);
    float rim = realm_rim_shimmer(c, 1.9, 14.0);
    vec3 fresh = (bolt + souls + vec3(0.75, 0.92, 0.42) * rim * 0.46) * (1.0 - ravens * 0.45);
    return realm_trail(fresh, prev_at(c.p - vec2(0.0, 0.0007) * u_frame_scale, 0.80), 0.42);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    return realm_comp_25d(
        c, vec3(0.46, 0.56, 0.70), 0.24, vec3(0.38, 0.46, 0.54), 0.32,
        vec3(0.0), 2.0, 0.0, vec3(0.0), 0.0,
        vec3(0.62, 0.94, 0.90), vec3(0.80, 0.96, 0.46), 0.36, 97.3, 0.44, 0.20
    );
}
"#;

/// Harbor Keep: Highland stone fortress on a calm loch, depth-layered mist, serene ripples, and 3-tier motes.
pub(super) const HARBOR_KEEP_BODY: &str = r#"
vec3 scene() {
    RealmCtx c = realm_ctx();
    vec2 p_sky = depth_plane_pos(c.p, -0.70);
    float beams = realm_sunbeams(to_uv(p_sky), c.t, c.e, 0.76, 0.32) * c.m.r;
    float birds = realm_birds(p_sky, c.m.r, c.t, 1.0, vec2(0.28, 0.29), 0.032);
    float glint = realm_rim_shimmer(c, 1.9, 12.0);
    vec3 motes = depth_motes_far_mid(c.p, c.d, c.t, c.e, vec3(0.96, 0.93, 0.82), vec3(0.76, 0.88, 0.96), 41.3) * 0.44;
    vec3 fresh = vec3(1.0, 0.92, 0.74) * beams * 0.36
        + vec3(0.64, 0.86, 1.0) * glint * 0.48
        + motes
        + vec3(0.16, 0.18, 0.22) * birds * 0.48;
    return realm_trail(fresh, prev_at(c.p + vec2(0.0005, 0.0003) * u_frame_scale, 0.76), 0.38);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    vec3 base = textureLod(u_backdrop, c.b_uv, 0.0).rgb;
    vec3 loch = realm_calm_water_pass(c.b_uv, c.m.g, c.t, c.e, vec3(0.86, 0.94, 1.0), 0.42, base);
    float loch_mist = clamp(
        c.m.a + smoothstep(0.24, 0.40, c.b_uv.y) * fade_out(0.44, 0.64, c.b_uv.y) * 0.55,
        0.0,
        1.0
    );
    vec3 atmo = realm_depth_clouds_mist(c.p, c.b_uv, c.m.r, loch_mist, c.t, c.e, vec3(0.95, 0.97, 1.0), vec3(0.78, 0.85, 0.92), 0.22, 0.22);
    vec3 bokeh = depth_motes_near_bokeh(c.p, c.t, c.e, u_parallax.w, vec3(0.98, 0.94, 0.84), vec3(0.80, 0.90, 0.98), 53.1) * 0.26;
    return realm_compose(c.uv, base, loch + atmo + bokeh, 0.40, 0.14);
}
"#;

/// Sunlit Glade: emerald woodland clearing, dappled sunbeams, 2-layer forest mist, and 3-tier fairy motes.
pub(super) const SUNLIT_GLADE_BODY: &str = r#"
vec3 scene() {
    RealmCtx c = realm_ctx();
    vec3 fairies = depth_motes_far_mid(
        c.p, c.d, c.t, c.e, vec3(0.44, 1.0, 0.76), vec3(1.0, 0.86, 0.44), 61.3
    ) * (1.0 - c.m.r * 0.70);
    float sun = realm_sunbeams(to_uv(depth_plane_pos(c.p, -0.45)), c.t, c.e, 0.34, -0.26)
        * (c.m.r + c.m.a * 0.48);
    float glint = realm_rim_shimmer(c, 2.0, 18.0);
    vec3 fresh = fairies * 0.82 + vec3(0.95, 0.98, 0.78) * sun * 0.38 + vec3(0.48, 0.96, 0.74) * glint * 0.46;
    return realm_trail(fresh, prev_at(c.p + vec2(0.0003, -0.0005) * u_frame_scale, 0.80), 0.44);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    return realm_comp_25d(
        c, vec3(0.94, 0.98, 1.0), 0.14, vec3(0.56, 0.76, 0.62), 0.26,
        vec3(0.0), 2.0, 0.0, vec3(0.0), 0.0,
        vec3(0.54, 1.0, 0.78), vec3(1.0, 0.88, 0.48), 0.48, 103.7, 0.44, 0.14
    );
}
"#;

/// Azure Cliffs: Mediterranean white limestone arch, serene turquoise bay ripples, and 3-tier sunlit sparkles.
pub(super) const AZURE_CLIFFS_BODY: &str = r#"
vec3 scene() {
    RealmCtx c = realm_ctx();
    float rays = realm_sunbeams(to_uv(depth_plane_pos(c.p, -0.78)), c.t, c.e, 0.56, 0.22) * c.m.r;
    vec3 stardust = depth_motes_far_mid(c.p, c.d, c.t, c.e, vec3(0.52, 0.94, 1.0), vec3(1.0, 0.86, 0.46), 77.7) * 0.46;
    float glint = realm_rim_shimmer(c, 1.9, 16.0);
    return realm_trail(stardust + vec3(0.92, 0.96, 1.0) * (rays * 0.34 + glint * 0.42), prev_at(c.p + vec2(0.0003, 0.0002) * u_frame_scale, 0.78), 0.40);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    return realm_comp_25d(
        c, vec3(0.94, 0.97, 1.0), 0.20, vec3(0.84, 0.94, 0.98), 0.10,
        vec3(0.68, 0.96, 1.0), 0.0, 0.42, vec3(0.95, 0.90, 0.72), 0.36,
        vec3(0.62, 0.96, 1.0), vec3(1.0, 0.90, 0.56), 0.30, 109.1, 0.40, 0.14
    );
}
"#;

/// Storm Crag: dark alpine peak under brooding clouds, sky-locked lightning, birds, and 3-tier wind embers.
pub(super) const STORM_CRAG_BODY: &str = r#"
vec3 scene() {
    RealmCtx c = realm_ctx();
    vec2 p_sky = depth_plane_pos(c.p, -0.78);
    vec3 bolt = realm_lightning(p_sky, c.m.r, c.t, c.k, vec3(0.82, 0.88, 1.0), 19.3);
    vec3 embers = depth_rising_embers(c.p, c.d, c.t, c.e, u_parallax.w, 0.38, vec2(31.7, 73.1));
    float birds = realm_birds(p_sky, c.m.r, c.t, -1.0, vec2(0.42, 0.29), 0.036);
    float rim = realm_rim_shimmer(c, 2.2, 20.0);
    vec3 fresh = (bolt + vec3(1.0, 0.62, 0.30) * ((embers.x * 0.42 + embers.y * 0.56) * (0.35 + 0.65 * c.m.a) + rim * 0.44))
        * (1.0 - birds * 0.40);
    return realm_trail(fresh, prev_at(c.p - vec2(0.0, 0.0007) * u_frame_scale, 0.78), 0.40);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    vec3 base = textureLod(u_backdrop, c.b_uv, 0.0).rgb;
    vec3 atmo = realm_depth_clouds_mist(c.p, c.b_uv, c.m.r, c.m.a, c.t, c.e, vec3(0.64, 0.68, 0.74), vec3(0.46, 0.52, 0.58), 0.24, 0.28);
    vec3 emb = depth_rising_embers(c.p, c.d, c.t, c.e, u_parallax.w, 0.38, vec2(31.7, 73.1));
    vec3 near_bokeh = vec3(0.96, 0.68, 0.40) * emb.z * 0.46;
    return realm_compose(c.uv, base, atmo + near_bokeh, 0.44, 0.18);
}
"#;

/// Shadow Ruins: fog-shrouded highland stone ruins, emerald lightning, 2-layer fog, and 3-tier wisps.
pub(super) const SHADOW_RUINS_BODY: &str = r#"
vec3 scene() {
    RealmCtx c = realm_ctx();
    vec3 bolt = realm_lightning(depth_plane_pos(c.p, -0.78), c.m.r, c.t, c.k, vec3(0.32, 0.98, 0.68), 27.1);
    vec3 wisps = depth_motes_far_mid(c.p, c.d, c.t, c.e, vec3(0.26, 0.98, 0.58), vec3(0.76, 0.94, 0.62), 89.3) * 0.72;
    float lamps = realm_rim_shimmer(c, 2.1, 20.0);
    vec3 fresh = bolt + wisps + vec3(0.34, 0.92, 0.58) * lamps * 0.44;
    return realm_trail(fresh, prev_at(c.p - vec2(0.0, 0.0007) * u_frame_scale, 0.80), 0.42);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    return realm_comp_25d(
        c, vec3(0.38, 0.56, 0.48), 0.22, vec3(0.36, 0.50, 0.42), 0.34,
        vec3(0.0), 2.0, 0.0, vec3(0.0), 0.0,
        vec3(0.32, 0.98, 0.62), vec3(0.78, 0.96, 0.66), 0.42, 113.9, 0.46, 0.20
    );
}
"#;
