//! 20 legal 4K nature, ancient, arctic, and neon-future realm Visualizer shaders
//! (`Citadel`, `Emerald Falls`, `Glacier Peak`, `Aurora Canyon`, `Starlit Cove`,
//! `Cloud Citadel`, `Red Mesa`, `Crescent Fjord`, `Arctic Fjord`, `Neon Grove`,
//! `Sunset Drive`, `Moonlit Abbey`, `Harbor Keep`, `Prism Bridge`,
//! `Azure Cliffs`, `Storm Crag`, `Shadow Ruins`, `Hyperway`, `Cyber Canyon`,
//! `Spire Horizon`).
//!
//! Static 4K landscape artwork (`u_backdrop`), semantic masks (`u_scene_mask`:
//! `R` = sky/vault, `G` = water/headlights, `B` = highlights/taillights,
//! `A` = atmospheric mist/depth), and 1080p RGBA8 surface maps (`u_depth_map`:
//! `R` = depth, `GB` = normal XY, `A` = AO) stay pixel-rigid in `comp()`
//! while driving normal-mapped 2D lighting, depth-occluded god rays, rolling
//! mist slices, and Z-occluded particles alongside `scene()` feedback trails.

/// Shared 2D relit landscape, liquid flow, weather, and daylight-HDR helpers
/// concatenated before each realm shader body.
pub(super) const REALM_HELPERS: &str = r#"
struct RealmCtx {
    vec2 uv;
    vec2 b_uv;
    vec2 p;
    vec2 bp;
    vec4 m;
    vec4 surf;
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
    vec4 surf = surface_map(b_uv);
    return RealmCtx(
        v_uv,
        b_uv,
        scene_pos(),
        realm_bpos(b_uv),
        textureLod(u_scene_mask, b_uv, 0.0),
        surf,
        surf.r,
        u_time,
        energy(),
        kick()
    );
}

vec3 realm_trail(vec3 fresh, vec3 trail, float mix_keep) {
    return mix(fresh, max(fresh, trail), keep(mix_keep));
}

// Daylight-preserving HDR compositing from linear albedo: keeps photographs
// crisp while rolling bright emissives and lightning off smoothly.
vec3 backdrop_hdr_lin(vec3 lin, vec3 add_linear) {
    vec3 add_rolled = add_linear / (vec3(1.0) + max(add_linear, vec3(0.0)) * 0.62);
    vec3 merged = lin + add_rolled;
    merged = merged / (vec3(1.0) + max(merged - 0.92, vec3(0.0)) * 0.42);
    return pow(clamp(merged, 0.0, 1.0), vec3(1.0 / 2.2));
}

vec3 realm_compose(
    RealmCtx c,
    vec3 base_srgb,
    vec3 fx_linear,
    vec3 sky_bounce,
    float sky_amp,
    float cloud_shadow,
    float bloom_gain,
    float vig_amt
) {
    vec3 base_lin = relight_2d(
        c.b_uv,
        pow(max(base_srgb, vec3(0.0)), vec3(2.2)),
        c.surf,
        c.m.r,
        c.t,
        c.e,
        c.k,
        sky_bounce,
        sky_amp,
        cloud_shadow
    );
    vec3 trail_em = img(c.uv) + bloom(c.uv) * bloom_gain;
    return backdrop_hdr_lin(base_lin, fx_linear + trail_em) * mix(1.0, vignette(c.uv), vig_amt);
}

float realm_sunbeams(vec2 b_uv, float t, float e, float origin_x, float angle_tilt) {
    return volumetric_god_rays(
        b_uv,
        vec2(clamp(origin_x + angle_tilt * 0.18, 0.05, 0.95), 0.94),
        t,
        e,
        0.64
    );
}

float realm_calm_height(vec2 b_uv, float t, float e) {
    float persp = mix(1.0, 2.5, clamp(b_uv.y * 1.45, 0.0, 1.0));
    vec2 wp = vec2((b_uv.x - 0.5) * backdrop_aspect(), b_uv.y * 1.35) * persp;
    float w1 = sin(wp.x * 10.5 + wp.y * 6.5 - t * 1.55) * 0.44;
    float w2 = sin(wp.x * 16.5 - wp.y * 11.5 + t * 1.22) * 0.28;
    float w3 = (vnoise(wp * 4.0 + vec2(t * 0.44, -t * 0.32)) - 0.5) * 0.48;
    return (w1 + w2 + w3) * (0.52 + 0.48 * e);
}

// Serene low-frequency water ripples preserving crisp reflections with zero kick jitter.
vec3 realm_surface_pass(
    vec2 b_uv,
    float water_mask,
    float rain_mask,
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

    float amp = (0.0068 + 0.0064 * e) * water_mask;
    vec2 w_uv = clamp(b_uv + wn * amp, vec2(0.002), vec2(0.998));
    float dst_mask = textureLod(u_scene_mask, w_uv, 0.0).g;
    vec2 safe_uv = mix(b_uv, w_uv, smoothstep(0.12, 0.58, dst_mask));
    vec3 rain = rain_mirror(b_uv, rain_mask, 1, safe_uv);
    vec3 water_srgb = textureLod(u_backdrop, safe_uv, 0.0).rgb;
    base_srgb = mix(base_srgb, water_srgb, water_mask);

    float crest = pow(clamp(wn.y * 1.85 + h0 * 0.12, 0.0, 1.0), 3.0);
    float sparkle = pow(clamp(wn.y * 2.3 + wn.x * 1.1, 0.0, 1.0), 4.5);
    float drive = shimmer * (0.36 + 0.54 * e + 0.28 * u_slow.z + 0.26 * u_slow.w);
    return rain + glint_col * (crest * 0.24 + sparkle * 0.42) * drive * water_mask
        + portal_water_reflection(b_uv, water_mask, wn, t, e);
}

vec3 realm_calm_water_pass(
    vec2 b_uv, float water_mask, float t, float e, vec3 tint, float shimmer, inout vec3 base
) {
    return realm_surface_pass(b_uv, water_mask, water_mask, t, e, tint, shimmer, base);
}

// The fjord scenes share a reflected gate and wave-displaced photograph.
vec3 fjord_water(RealmCtx c, vec3 tint, float shimmer, out vec3 base) {
    base = textureLod(u_backdrop, c.b_uv, 0.0).rgb;
    return realm_calm_water_pass(c.b_uv, c.m.g, c.t, c.e, tint, shimmer, base);
}

// Shared dual-phase downward UV advection on liquid channels (`m.g`),
// safely masked so cliff edges never bleed into flowing water.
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
    realm_advect_liquid(b_uv, liq_mask, t, 0.34, 0.044, 28.0, 2.2, 0.88, base_srgb);
    float streaks = realm_fbm(vec2(b_uv.x * 52.0, b_uv.y * 24.0 + t * speed));
    float spray = realm_fbm(vec2(b_uv.x * 11.0 - t * 0.36, b_uv.y * 12.0 - t * 0.88))
        * fade_out(0.06, 0.36, b_uv.y);
    float drive = 0.36 + 0.58 * e + 0.24 * u_slow.z + 0.22 * u_slow.w;
    return foam_col * (pow(clamp(streaks, 0.0, 1.0), 1.9) * 0.62 + smoothstep(0.32, 0.78, spray) * 0.32)
        * liq_mask * drive;
}

// Drifting sky clouds paired with 3-slice depth-occluded rolling mist.
vec3 realm_depth_clouds_mist(
    vec2 p,
    vec2 b_uv,
    float scene_d,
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
    float c1 = realm_fbm(vec2(p_sky.x * 2.6 - t * 0.19, p_sky.y * 2.2 + t * 0.05));
    float c2 = realm_fbm(vec2(p_sky.x * 5.2 + t * 0.11, p_sky.y * 4.4 - c1 * 1.35));
    float clouds = smoothstep(0.32, 0.78, c1 * 0.60 + c2 * 0.44) * sky_m * cloud_gain
        * (0.42 + 0.58 * e + 0.22 * u_slow.z);

    vec3 mist = depth_sliced_mist(
        p,
        b_uv,
        scene_d,
        atmo_m,
        t,
        e,
        mist_col,
        mist_col,
        mist_gain * 0.62,
        mist_gain * 0.42,
        mist_gain * 0.52
    );
    return cloud_col * clouds + mist;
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

// Unified 2D living-painting compositor for landscape realms (`liq_mode`: 0=calm_water, 1=waterfall_flow, 2=none).
vec3 realm_comp_2d(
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
    float vig,
    float sky_amp,
    float cloud_shadow
) {
    vec3 base = textureLod(u_backdrop, c.b_uv, 0.0).rgb;
    vec3 liq = vec3(0.0);
    if (liq_mode < 0.5) {
        liq = realm_calm_water_pass(c.b_uv, c.m.g, c.t, c.e, liq_col, liq_arg, base);
    } else if (liq_mode < 1.5) {
        liq = realm_waterfall_flow(c.b_uv, c.m.g, c.t, c.e, liq_col, liq_arg, base);
    }
    vec3 atmo = realm_depth_clouds_mist(
        c.p, c.b_uv, c.d, c.m.r, c.m.a, c.t, c.e, cloud_col, mist_col, cloud_gain, mist_gain
    );
    vec3 emit_fx = emit_col * (c.m.b * emit_gain * (0.28 + 0.44 * c.e + 0.28 * u_slow.z));
    vec3 bokeh = (bokeh_gain > 0.0)
        ? depth_motes_near_bokeh(c.p, c.t, c.e, u_parallax.w, bokeh_a, bokeh_b, bokeh_seed) * bokeh_gain
        : vec3(0.0);
    vec3 sky_bounce = cloud_col * 0.45 + soft(vec2(c.uv.x, 0.78), 6.0) * 0.90;
    return realm_compose(c, base, liq + atmo + emit_fx + bokeh, sky_bounce, sky_amp, cloud_shadow, bloom_gain, vig);
}
"#;

/// Citadel: hilltop medieval fortress, depth clouds, depth-occluded sunbeams, birds, and 3-tier golden dust.
pub(super) const CITADEL_BODY: &str = r#"
vec3 scene() {
    RealmCtx c = realm_ctx();
    vec2 p_sky = depth_plane_pos(c.p, -0.74);
    float rays = realm_sunbeams(c.b_uv, c.t, c.e, 0.68, 0.28);
    float birds = realm_birds(p_sky, c.m.r, c.t, 1.0, vec2(0.32, 0.30), 0.036);
    float gleam = realm_rim_shimmer(c, 1.8, 14.0);
    vec3 dust = depth_motes_far_mid(c.p, c.d, c.t, c.e, vec3(1.0, 0.90, 0.62), vec3(0.95, 0.78, 0.44), 17.1)
        * (0.36 + 0.34 * c.m.a);
    vec3 fresh = vec3(1.00, 0.88, 0.56) * (rays * 0.56 + gleam * 0.52) + dust
        + vec3(0.18, 0.20, 0.24) * birds * 0.48;
    return realm_trail(fresh, prev_at(c.p - vec2(0.0005, -0.0003) * u_frame_scale, 0.78), 0.40);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    return realm_comp_2d(
        c, vec3(0.95, 0.98, 1.0), 0.22, vec3(0.84, 0.89, 0.94), 0.18,
        vec3(0.0), 2.0, 0.0, vec3(1.0, 0.82, 0.36), 0.48,
        vec3(1.0, 0.90, 0.64), vec3(0.96, 0.82, 0.52), 0.28, 31.3, 0.40, 0.14, 0.18, 0.26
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
    float beams = realm_sunbeams(c.b_uv, c.t, c.e, 0.64, 0.18) * (0.55 + 0.45 * c.m.a);
    float lantern = realm_rim_shimmer(c, 2.2, 18.0);
    return realm_trail(
        fairies * 0.76 + vec3(1.0, 0.92, 0.62) * (beams * 0.52 + lantern * 0.42),
        prev_at(c.p + vec2(0.0004, -0.0004) * u_frame_scale, 0.80),
        0.42
    );
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    return realm_comp_2d(
        c, vec3(0.92, 0.98, 1.0), 0.18, vec3(0.78, 0.90, 0.94), 0.30,
        vec3(0.84, 0.96, 1.0), 1.0, 2.2, vec3(0.0), 0.0,
        vec3(0.86, 1.0, 0.50), vec3(1.0, 0.84, 0.40), 0.52, 19.7, 0.42, 0.14, 0.16, 0.22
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
    vec3 atmo = realm_depth_clouds_mist(c.p, c.b_uv, c.d, c.m.r, c.m.a, c.t, c.e, vec3(0.88, 0.95, 1.0), vec3(0.80, 0.88, 0.96), 0.22, 0.16);
    vec3 snow_t = depth_snow_layers(c.p, c.d, c.t, c.e * 0.75, u_parallax.w, 0.24, 0.18, vec2(23.7, 81.1));
    vec3 snow = vec3(0.84, 0.93, 1.0) * (snow_t.x * 0.28 + snow_t.y * 0.44 + snow_t.z * 0.42);
    vec3 emit_fx = vec3(0.56, 0.86, 1.0) * (c.m.b * 0.42 * (0.30 + 0.45 * c.e + 0.25 * u_slow.w));
    return realm_compose(c, base, lake + atmo + snow + emit_fx, vec3(0.86, 0.94, 1.0), 0.14, 0.22, 0.40, 0.14);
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
    return realm_comp_2d(
        c, vec3(0.24, 0.68, 0.96), 0.0, vec3(0.80, 0.92, 0.98), 0.20,
        vec3(0.84, 0.96, 1.0), 1.0, 2.1, vec3(0.48, 0.88, 1.0), 0.52,
        vec3(0.46, 0.94, 1.0), vec3(1.0, 0.72, 0.38), 0.42, 43.9, 0.44, 0.14, 0.20, 0.0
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
    return realm_comp_2d(
        c, vec3(0.82, 0.68, 0.96), 0.20, vec3(0.68, 0.56, 0.86), 0.18,
        vec3(0.86, 0.80, 1.0), 0.0, 0.44, vec3(0.35, 0.90, 0.84), 0.44,
        vec3(0.76, 0.86, 1.0), vec3(0.92, 0.70, 1.0), 0.30, 59.3, 0.42, 0.16, 0.18, 0.0
    );
}
"#;

/// Cloud Citadel: mist-shrouded Andean stone ruins, depth-occluded sunbeams, soaring condors, and 3-tier golden motes.
pub(super) const CLOUD_CITADEL_BODY: &str = r#"
vec3 scene() {
    RealmCtx c = realm_ctx();
    vec2 p_sky = depth_plane_pos(c.p, -0.76);
    float beams = realm_sunbeams(c.b_uv, c.t, c.e, 0.54, -0.22) * (0.50 + 0.50 * c.m.a);
    float birds = realm_birds(p_sky, c.m.r, c.t, 1.0, vec2(0.24, 0.30), 0.030);
    vec3 motes = depth_motes_far_mid(
        c.p, c.d, c.t, c.e, vec3(0.68, 0.96, 0.78), vec3(1.0, 0.90, 0.62), 29.1
    ) * (0.38 + 0.42 * c.m.a);
    float gleam = realm_rim_shimmer(c, 1.9, 15.0);
    vec3 fresh = vec3(0.96, 0.98, 0.88) * beams * 0.48
        + vec3(0.64, 0.96, 0.74) * gleam * 0.46
        + motes
        + vec3(0.16, 0.19, 0.22) * birds * 0.44;
    return realm_trail(fresh, prev_at(c.p - vec2(0.0005, -0.0003) * u_frame_scale, 0.78), 0.40);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    return realm_comp_2d(
        c, vec3(0.92, 0.95, 0.98), 0.24, vec3(0.80, 0.86, 0.90), 0.34,
        vec3(0.0), 2.0, 0.0, vec3(0.62, 0.96, 0.74), 0.34,
        vec3(0.74, 0.98, 0.82), vec3(1.0, 0.92, 0.68), 0.32, 67.1, 0.42, 0.15, 0.18, 0.20
    );
}
"#;

/// Red Mesa: sunset red-rock canyon buttes, warm occluded beams, sunset clouds, and 3-tier desert dust.
pub(super) const RED_MESA_BODY: &str = r#"
vec3 scene() {
    RealmCtx c = realm_ctx();
    float beams = realm_sunbeams(c.b_uv, c.t, c.e, 0.52, 0.16);
    vec3 dust = depth_motes_far_mid(c.p, c.d, c.t, c.e, vec3(1.0, 0.66, 0.28), vec3(1.0, 0.86, 0.48), 53.7)
        * (0.36 + 0.54 * c.m.a);
    float rim = realm_rim_shimmer(c, 2.0, 16.0);
    vec3 fresh = vec3(1.0, 0.78, 0.42) * beams * 0.52 + dust + vec3(1.0, 0.50, 0.18) * rim * 0.46;
    return realm_trail(fresh, prev_at(c.p - vec2(0.0009, 0.0003) * u_frame_scale, 0.76), 0.38);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    return realm_comp_2d(
        c, vec3(1.0, 0.86, 0.62), 0.20, vec3(0.82, 0.52, 0.30), 0.24,
        vec3(0.0), 2.0, 0.0, vec3(1.0, 0.68, 0.28), 0.40,
        vec3(1.0, 0.74, 0.34), vec3(1.0, 0.54, 0.22), 0.36, 73.7, 0.42, 0.14, 0.20, 0.22
    );
}
"#;

/// Crescent Fjord: starry polar twilight bay, glowing amber horizon, silky fjord ripples, coastal mist, and snowfall.
pub(super) const CRESCENT_FJORD_BODY: &str = r#"
vec3 scene() {
    RealmCtx c = realm_ctx();
    vec2 p_sky = depth_plane_pos(c.p, -0.88);
    float stars = realm_sky_stars(p_sky, c.m.r, c.t, 0.55 * u_slow.w + 0.45 * u_fast.w, vec2(59.3, 27.1));
    float horizon = c.m.b * (0.24 + 0.46 * clamp(u_slow.y + u_punch.y * 0.35, 0.0, 1.0));
    float glint = realm_rim_shimmer(c, 1.9, 16.0);
    vec3 fresh = vec3(0.84, 0.92, 1.0) * (stars * 0.56 + glint * 0.34)
        + vec3(1.0, 0.66, 0.28) * (horizon * 0.34);
    return realm_trail(fresh, prev_at(c.p - vec2(0.0, 0.0006) * u_frame_scale, 0.80), 0.44);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    vec3 base;
    vec3 fjord = fjord_water(c, vec3(0.92, 0.78, 0.62), 0.56, base);
    vec3 mist = depth_sliced_mist(
        c.p, c.b_uv, c.d, c.m.a, c.t, c.e,
        vec3(0.32, 0.54, 0.82), vec3(0.74, 0.62, 0.52), 0.14, 0.14, 0.16
    );
    vec3 snow_t = depth_snow_layers(c.p, c.d, c.t, c.e * 0.60, u_parallax.w, 0.20, 0.14, vec2(61.9, 29.3));
    vec3 snow = vec3(0.78, 0.90, 1.0) * (snow_t.x * 0.22 + snow_t.y * 0.36 + snow_t.z * 0.28);
    vec3 glow = vec3(1.0, 0.64, 0.28) * (c.m.b * (0.14 + 0.22 * c.e + 0.12 * u_slow.z));
    return realm_compose(c, base, fjord + mist + snow + glow, vec3(0.34, 0.56, 0.84), 0.18, 0.0, 0.40, 0.22);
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
    vec3 base;
    vec3 fjord = fjord_water(c, vec3(0.72, 0.88, 1.0), 0.40, base);
    vec3 atmo = realm_depth_clouds_mist(c.p, c.b_uv, c.d, c.m.r, c.m.a, c.t, c.e, vec3(0.86, 0.92, 0.98), vec3(0.78, 0.86, 0.94), 0.16, 0.16);
    vec3 snow_t = depth_snow_layers(c.p, c.d, c.t, c.e * 0.75, u_parallax.w, 0.24, 0.18, vec2(91.3, 47.7));
    vec3 snow = vec3(0.82, 0.90, 0.98) * (snow_t.x * 0.30 + snow_t.y * 0.48 + snow_t.z * 0.44);
    return realm_compose(c, base, fjord + atmo + snow, vec3(0.32, 0.72, 0.96), 0.14, 0.0, 0.44, 0.16);
}
"#;

/// Neon Grove: bioluminescent futuristic Supertrees, starry midnight sky, violet-cyan canopy pulse, and 3-tier cyber spores.
pub(super) const NEON_GROVE_BODY: &str = r#"
vec3 scene() {
    RealmCtx c = realm_ctx();
    vec2 p_sky = depth_plane_pos(c.p, -0.88);
    float stars = realm_sky_stars(p_sky, c.m.r, c.t, 0.55 * u_slow.w + 0.45 * u_fast.w, vec2(37.3, 83.1));
    vec3 spores = depth_motes_far_mid(c.p, c.d, c.t, c.e, vec3(0.86, 0.32, 1.0), vec3(0.18, 0.92, 1.0), 37.3) * 0.72;
    float pulse = window_hearth_glow(c.b_uv, c.m.b, vec2(68.0, 44.0), c.t, c.e, c.k);
    vec3 neon = mix(vec3(0.86, 0.26, 1.0), vec3(0.18, 0.94, 1.0), 0.5 + 0.5 * sin(c.t * 0.55 + c.b_uv.x * 7.0));
    vec3 fresh = vec3(0.84, 0.88, 1.0) * stars * 0.54 + neon * pulse * 0.64 + spores;
    return realm_trail(fresh, prev_at(c.p - vec2(0.0, 0.0008) * u_frame_scale, 0.80), 0.44);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    return realm_comp_2d(
        c, vec3(0.32, 0.16, 0.54), 0.06, vec3(0.38, 0.18, 0.64), 0.20,
        vec3(0.0), 2.0, 0.0, vec3(0.84, 0.32, 1.0), 0.42,
        vec3(0.88, 0.36, 1.0), vec3(0.22, 0.94, 1.0), 0.46, 89.1, 0.46, 0.18, 0.20, 0.0
    );
}
"#;

/// Sunset Drive: light trails follow the two lanes of a winding desert road.
pub(super) const SUNSET_DRIVE_BODY: &str = r#"
// A shallow perspective curve accelerates headlights as they approach.
// The two clocks advance continuously with bass and treble activity.
vec3 sunset_traffic(RealmCtx c) {
    float road = fade_out(0.255, 0.284, c.b_uv.y);
    float distance_down = max(0.284 - c.b_uv.y, 0.0);
    float travel = log(1.0 + distance_down * 15.0);
    float toward = 0.5 + 0.5 * cos(travel * 5.2 - u_band_phase.w * 1.4);
    float away = 0.5 + 0.5 * cos(travel * 6.4 + u_band_phase.x * 2.0);
    vec3 head = vec3(0.40, 0.78, 1.0) * c.m.g * (0.18 + 1.30 * toward * toward);
    vec3 tail = vec3(1.0, 0.066, 0.13) * c.m.b * (0.28 + 1.54 * away * away);
    return (head + tail) * road * (0.56 + 0.56 * c.e);
}

vec3 scene() {
    RealmCtx c = realm_ctx();
    vec3 dust = depth_motes_far_mid(c.p, c.d, c.t, c.e,
        vec3(1.0, 0.54, 0.22), vec3(1.0, 0.76, 0.42), 41.9);
    vec3 lit = sunset_traffic(c) + dust * (0.10 + 0.38 * c.m.a);
    return realm_trail(lit, prev_at(c.p, 0.75), 0.38);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    vec3 base = textureLod(u_backdrop, c.b_uv, 0.0).rgb;
    // Keep cloud detail in the sky and retain the mountain silhouettes.
    vec2 sun = (c.b_uv - vec2(0.298, 0.552)) * vec2(backdrop_aspect(), 1.0);
    float radius = length(sun);
    float altitude = smoothstep(0.52, 0.98, c.b_uv.y);
    vec3 sunset = mix(vec3(1.0, 0.43, 0.19), vec3(0.75, 0.22, 0.43),
        smoothstep(0.0, 0.48, altitude));
    sunset = mix(sunset, vec3(0.13, 0.14, 0.40), smoothstep(0.32, 1.0, altitude));
    float cloud = luma(base) * 1.65 - 0.93;
    float halo = exp(-radius * 6.2);
    vec3 sky = sunset * (0.82 + cloud) + vec3(1.0, 0.60, 0.23) * halo * 0.38;
    vec3 land = base * vec3(0.84, 0.67, 0.94) + vec3(0.025, 0.0, 0.045);
    base = mix(land, sky, c.m.r);
    float disc = fade_out(0.058, 0.060, radius);
    vec3 sunlight = vec3(1.0, 0.81, 0.38) * c.m.r * (disc + halo * halo * 0.28);
    vec3 haze = depth_sliced_mist(c.p, c.b_uv, c.d, c.m.a, c.t, c.e,
        vec3(1.0, 0.32, 0.17), vec3(0.62, 0.26, 0.39), 0.22, 0.13, 0.04);
    float glint = realm_rim_shimmer(c, 1.5, 16.0) * smoothstep(0.284, 0.31, c.b_uv.y);
    vec3 light = sunlight + haze + vec3(1.0, 0.48, 0.18) * glint * 0.42;
    return realm_compose(c, base, light, vec3(1.0, 0.45, 0.22), 0.14, 0.12, 0.62, 0.16);
}
"#;

/// Moonlit Abbey: moody gothic castle ruins, depth storm clouds, lightning bounce, ravens, and 3-tier wisps.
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
    return realm_comp_2d(
        c, vec3(0.46, 0.56, 0.70), 0.24, vec3(0.38, 0.46, 0.54), 0.32,
        vec3(0.0), 2.0, 0.0, vec3(0.0), 0.0,
        vec3(0.62, 0.94, 0.90), vec3(0.80, 0.96, 0.46), 0.36, 97.3, 0.44, 0.20, 0.24, 0.0
    );
}
"#;

/// Harbor Keep: Highland stone fortress on a calm loch, 3-slice mist, serene ripples, and 3-tier motes.
pub(super) const HARBOR_KEEP_BODY: &str = r#"
vec3 scene() {
    RealmCtx c = realm_ctx();
    vec2 p_sky = depth_plane_pos(c.p, -0.70);
    float beams = realm_sunbeams(c.b_uv, c.t, c.e, 0.76, 0.32);
    float birds = realm_birds(p_sky, c.m.r, c.t, 1.0, vec2(0.28, 0.29), 0.032);
    float glint = realm_rim_shimmer(c, 1.9, 12.0);
    vec3 motes = depth_motes_far_mid(c.p, c.d, c.t, c.e, vec3(0.96, 0.93, 0.82), vec3(0.76, 0.88, 0.96), 41.3) * 0.44;
    vec3 fresh = vec3(1.0, 0.92, 0.74) * beams * 0.52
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
    vec3 atmo = realm_depth_clouds_mist(c.p, c.b_uv, c.d, c.m.r, loch_mist, c.t, c.e, vec3(0.95, 0.97, 1.0), vec3(0.78, 0.85, 0.92), 0.22, 0.24);
    vec3 bokeh = depth_motes_near_bokeh(c.p, c.t, c.e, u_parallax.w, vec3(0.98, 0.94, 0.84), vec3(0.80, 0.90, 0.98), 53.1) * 0.26;
    return realm_compose(c, base, loch + atmo + bokeh, vec3(0.95, 0.96, 1.0), 0.16, 0.24, 0.40, 0.14);
}
"#;

/// Prism Bridge: twisted cyan neon truss bridge, rhythmic LED rib pulse, twilight haze, and 3-tier frost flurries.
pub(super) const PRISM_BRIDGE_BODY: &str = r#"
vec3 scene() {
    RealmCtx c = realm_ctx();
    vec2 p_sky = depth_plane_pos(c.p, -0.86);
    float stars = realm_sky_stars(p_sky, c.m.r, c.t, 0.6 * u_slow.w + 0.4 * u_fast.w, vec2(61.3, 47.9));
    float rib_wave = 0.52 + 0.48 * sin(length(c.bp - vec2(0.0, -0.26)) * 22.0 - c.t * 3.4);
    float leds = c.m.b * (0.45 + 0.55 * rib_wave) * (0.42 + 0.54 * c.e + 0.34 * u_slow.z + 0.30 * u_fast.w);
    vec3 sparks = depth_motes_far_mid(c.p, c.d, c.t, c.e, vec3(0.18, 0.94, 1.0), vec3(0.76, 0.96, 1.0), 61.3) * 0.46;
    vec3 fresh = vec3(0.72, 0.95, 1.0) * stars * 0.38 + vec3(0.14, 0.94, 1.0) * leds * 0.72 + sparks;
    return realm_trail(fresh, prev_at(c.p + vec2(0.0, -0.0005) * u_frame_scale, 0.78), 0.42);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    vec3 snow_t = depth_snow_layers(c.p, c.d, c.t, c.e * 0.72, u_parallax.w, 0.22, 0.16, vec2(103.7, 31.9));
    vec3 snow = vec3(0.66, 0.95, 1.0) * (snow_t.x * 0.24 + snow_t.y * 0.40 + snow_t.z * 0.38);
    vec3 led_fx = vec3(0.16, 0.94, 1.0) * (c.m.b * 0.46 * (0.30 + 0.52 * c.e + 0.30 * u_slow.w));
    vec3 base = textureLod(u_backdrop, c.b_uv, 0.0).rgb;
    vec3 haze = depth_sliced_mist(
        c.p, c.b_uv, c.d, c.m.a, c.t, c.e,
        vec3(0.14, 0.56, 0.68), vec3(0.20, 0.72, 0.84), 0.18, 0.15, 0.16
    );
    return realm_compose(c, base, haze + snow + led_fx, vec3(0.14, 0.62, 0.78), 0.20, 0.0, 0.46, 0.16);
}
"#;

/// Azure Cliffs: Mediterranean white limestone arch, serene turquoise bay ripples, and 3-tier sunlit sparkles.
pub(super) const AZURE_CLIFFS_BODY: &str = r#"
vec3 scene() {
    RealmCtx c = realm_ctx();
    float rays = realm_sunbeams(c.b_uv, c.t, c.e, 0.56, 0.22);
    vec3 stardust = depth_motes_far_mid(c.p, c.d, c.t, c.e, vec3(0.52, 0.94, 1.0), vec3(1.0, 0.86, 0.46), 77.7) * 0.46;
    float glint = realm_rim_shimmer(c, 1.9, 16.0);
    return realm_trail(stardust + vec3(0.92, 0.96, 1.0) * (rays * 0.50 + glint * 0.42), prev_at(c.p + vec2(0.0003, 0.0002) * u_frame_scale, 0.78), 0.40);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    return realm_comp_2d(
        c, vec3(0.94, 0.97, 1.0), 0.20, vec3(0.84, 0.94, 0.98), 0.10,
        vec3(0.68, 0.96, 1.0), 0.0, 0.42, vec3(0.95, 0.90, 0.72), 0.36,
        vec3(0.62, 0.96, 1.0), vec3(1.0, 0.90, 0.56), 0.30, 109.1, 0.40, 0.14, 0.14, 0.22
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
    vec3 atmo = realm_depth_clouds_mist(c.p, c.b_uv, c.d, c.m.r, c.m.a, c.t, c.e, vec3(0.64, 0.68, 0.74), vec3(0.46, 0.52, 0.58), 0.24, 0.28);
    vec3 emb = depth_rising_embers(c.p, c.d, c.t, c.e, u_parallax.w, 0.38, vec2(31.7, 73.1));
    vec3 near_bokeh = vec3(0.96, 0.68, 0.40) * emb.z * 0.46;
    vec3 flash = vec3(0.34, 0.40, 0.50) + soft(vec2(c.uv.x, 0.78), 6.0) * 1.1;
    return realm_compose(c, base, atmo + near_bokeh, flash, 0.24, 0.16, 0.44, 0.18);
}
"#;

/// Shadow Ruins: fog-shrouded highland stone ruins, emerald lightning, 3-slice fog, and 3-tier wisps.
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
    return realm_comp_2d(
        c, vec3(0.38, 0.56, 0.48), 0.22, vec3(0.36, 0.50, 0.42), 0.34,
        vec3(0.0), 2.0, 0.0, vec3(0.0), 0.0,
        vec3(0.32, 0.98, 0.62), vec3(0.78, 0.96, 0.66), 0.42, 113.9, 0.46, 0.20, 0.24, 0.0
    );
}
"#;

/// Hyperway: illuminated monolith expressway, starry midnight sky, laser-trail shimmer, and 3-tier cyber sparks.
pub(super) const HYPERWAY_BODY: &str = r#"
vec3 scene() {
    RealmCtx c = realm_ctx();
    vec2 p_sky = depth_plane_pos(c.p, -0.88);
    float stars = realm_sky_stars(p_sky, c.m.r, c.t, 0.55 * u_slow.w + 0.45 * u_fast.w, vec2(83.7, 29.1));
    float lamps = window_hearth_glow(c.b_uv, c.m.b, vec2(82.0, 46.0), c.t, c.e, c.k);
    vec3 sparks = depth_motes_far_mid(c.p, c.d, c.t, c.e, vec3(0.78, 0.44, 1.0), vec3(1.0, 0.74, 0.36), 127.1) * 0.56;
    vec3 trail_col = mix(vec3(0.82, 0.48, 1.0), vec3(1.0, 0.80, 0.46), fade_out(0.06, 0.40, c.b_uv.y));
    vec3 fresh = vec3(0.86, 0.90, 1.0) * stars * 0.52 + trail_col * lamps * 0.62 + sparks;
    return realm_trail(fresh, prev_at(c.p - vec2(0.0, 0.0006) * u_frame_scale, 0.78), 0.42);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    return realm_comp_2d(
        c, vec3(0.30, 0.20, 0.48), 0.05, vec3(0.38, 0.28, 0.58), 0.18,
        vec3(0.0), 2.0, 0.0, vec3(0.80, 0.50, 1.0), 0.36,
        vec3(0.82, 0.46, 1.0), vec3(1.0, 0.76, 0.40), 0.36, 131.3, 0.46, 0.16, 0.18, 0.0
    );
}
"#;

/// Cyber Canyon: dark nocturnal megacity towers, flickering window grids, crimson traffic pulse, 3-slice neon smog, and 3-tier embers.
pub(super) const CYBER_CANYON_BODY: &str = r#"
vec3 scene() {
    RealmCtx c = realm_ctx();
    float win_tw = window_hearth_glow(c.b_uv, c.m.b, vec2(96.0, 60.0), c.t, c.e, c.k);
    float lateral = (c.b_uv.x - 0.50) / 0.16;
    float artery = exp(-lateral * lateral) * fade_out(0.08, 0.68, c.b_uv.y);
    vec3 glow_col = mix(vec3(0.32, 0.88, 1.0), vec3(1.0, 0.30, 0.24), artery * 0.78);
    vec3 embers = depth_rising_embers(c.p, c.d, c.t, c.e, u_parallax.w, 0.40, vec2(137.9, 53.3));
    vec3 motes = mix(vec3(0.28, 0.90, 1.0), vec3(1.0, 0.34, 0.30), artery) * (embers.x * 0.46 + embers.y * 0.72);
    vec3 fresh = glow_col * win_tw * 0.66 + motes;
    return realm_trail(fresh, prev_at(c.p - vec2(0.0002, 0.0008) * u_frame_scale, 0.80), 0.42);
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    vec3 base = textureLod(u_backdrop, c.b_uv, 0.0).rgb;
    vec3 smog = depth_sliced_mist(
        c.p, c.b_uv, c.d, c.m.a, c.t, c.e,
        vec3(0.14, 0.42, 0.52), vec3(0.64, 0.22, 0.34), 0.22, 0.18, 0.20
    );
    vec3 emb = depth_rising_embers(c.p, c.d, c.t, c.e, u_parallax.w, 0.40, vec2(137.9, 53.3));
    vec3 near_bokeh = vec3(1.0, 0.36, 0.38) * emb.z * 0.48;
    vec3 emit_fx = vec3(0.34, 0.86, 1.0) * (c.m.b * 0.30 * (0.28 + 0.44 * c.e + 0.28 * u_slow.z));
    return realm_compose(c, base, smog + near_bokeh + emit_fx, vec3(0.16, 0.46, 0.58), 0.22, 0.0, 0.46, 0.18);
}
"#;

/// Spire Horizon: futuristic cobalt skyline and spire, mirror harbor ripples, portal water reflection, stars, and 3-tier bokeh.
pub(super) const SPIRE_HORIZON_BODY: &str = r#"
// The still has a reflected ring below the platform at (1339, 1480) in 4K.
// Break the reflection into short glints along the same ripples as the skyline.
vec3 spire_water(RealmCtx c, inout vec3 base) {
    float water = c.m.g;
    if (water < 0.01) {
        return vec3(0.0);
    }
    float swell = vnoise(c.bp * vec2(23.0, 172.0) + vec2(c.t * 0.35, -c.t * 0.62)) - 0.5;
    float chop = vnoise(c.bp * vec2(65.0, 412.0) + vec2(-c.t * 0.52, c.t * 0.84)) - 0.5;
    vec2 shift = vec2(swell + 0.3 * chop, chop - 0.4 * swell) * (0.0014 + c.e * 0.0011);
    vec2 sample_uv = clamp(c.b_uv + shift, vec2(0.0), vec2(1.0));
    vec3 rain = rain_mirror(c.b_uv, water, 1, sample_uv);
    float wet = smoothstep(0.12, 0.58, textureLod(u_scene_mask, sample_uv, 0.0).g);
    base = mix(base, textureLod(u_backdrop, sample_uv, 0.0).rgb, wet * water);

    vec2 offset = (c.b_uv - u_cam_gate) * vec2(backdrop_aspect(), 1.0);
    offset.y += 296.0 / 2160.0;
    float radius = length(offset + shift * 4.0);
    float inside = fade_out(0.034, 0.054, radius);
    base *= 1.0 - 0.68 * inside * water;
    float rim = fade_out(0.001, 0.019, abs(radius - 0.050));
    float flecks = smoothstep(-0.15, 0.49, swell + 0.68 * chop);
    float lit = smoothstep(0.40, 1.0, u_gate_light.a);
    return rain + u_gate_light.rgb * water * (0.006 + 0.14 * lit)
        * (rim + 0.20 * inside) * flecks * (0.56 + 0.44 * c.e);
}

vec3 scene() {
    RealmCtx c = realm_ctx();
    vec2 p_sky = depth_plane_pos(c.p, -0.88);
    float stars = realm_sky_stars(p_sky, c.m.r, c.t, 0.6 * u_slow.w + 0.4 * u_fast.w, vec2(149.1, 67.3));
    float win_tw = window_hearth_glow(c.b_uv, c.m.b, vec2(88.0, 52.0), c.t, c.e, c.k);
    vec3 motes = depth_motes_far_mid(c.p, c.d, c.t, c.e, vec3(0.30, 0.78, 1.0), vec3(1.0, 0.84, 0.48), 151.7) * 0.44;
    return realm_trail(
        vec3(0.84, 0.92, 1.0) * stars * 0.58 + vec3(0.66, 0.86, 1.0) * win_tw * 0.64 + motes,
        prev_at(c.p + vec2(0.0002, -0.0003) * u_frame_scale, 0.78),
        0.40
    );
}

vec3 comp() {
    RealmCtx c = realm_ctx();
    vec3 base = textureLod(u_backdrop, c.b_uv, 0.0).rgb;
    vec3 harbor = spire_water(c, base);
    vec3 mist = depth_sliced_mist(
        c.p, c.b_uv, c.d, c.m.a, c.t, c.e,
        vec3(0.24, 0.52, 0.82), vec3(0.34, 0.66, 0.94), 0.14, 0.10, 0.12
    );
    vec3 bokeh = depth_motes_near_bokeh(c.p, c.t, c.e, u_parallax.w, vec3(0.34, 0.80, 1.0), vec3(1.0, 0.84, 0.46), 157.3) * 0.30;
    vec3 spire = vec3(0.36, 0.80, 1.0) * (c.m.b * 0.36 * (0.28 + 0.44 * c.e + 0.28 * u_slow.z));
    return realm_compose(c, base, harbor + mist + bokeh + spire, vec3(0.24, 0.54, 0.86), 0.18, 0.0, 0.44, 0.16);
}
"#;
