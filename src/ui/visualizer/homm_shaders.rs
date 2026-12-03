//! 17 Heroes of Might and Magic II & III Visualizer shaders (`Castle`, `Rampart`,
//! `Tower`, `Conflux`, `Cove`, `Fortress`, `Stronghold`, `Factory`, `Bulwark`,
//! `Dungeon`, `Inferno`, `Necropolis`, `Knight`, `Sorceress`, `Wizard`,
//! `Warlock`, `Necromancer`).
//!
//! Static landscape artwork (`u_backdrop`) and semantic masks (`u_scene_mask`:
//! `R` = sky/vault, `G` = water/waterfalls/lava/steam, `B` = light emitters,
//! `A` = atmospheric depth) stay razor sharp in `comp()`, while `scene()` draws
//! trailing dynamic phenomena into `RGBA16F` without feedback-blurring stone or
//! architecture.

/// Shared landscape, water, fire, weather, magic, and daylight-HDR helpers
/// concatenated before each HoMM town shader body.
pub(super) const HOMM_HELPERS: &str = r#"
struct HommCtx {
    vec2 uv;
    vec2 b_uv;
    vec2 p;
    vec2 bp;
    vec4 m;
    float t;
    float e;
    float k;
};

float homm_fbm(vec2 p) {
    float sum = 0.0;
    float amp = 0.5;
    for (int i = 0; i < 4; i++) {
        sum += amp * vnoise(p);
        p = rot(0.52) * p * 2.03 + vec2(11.3, 5.7);
        amp *= 0.5;
    }
    return sum;
}

vec2 homm_bpos(vec2 b_uv) {
    return (b_uv - 0.5) * vec2(backdrop_aspect(), 1.0);
}

HommCtx homm_ctx() {
    vec2 b_uv = backdrop_uv(v_uv);
    return HommCtx(
        v_uv,
        b_uv,
        scene_pos(),
        homm_bpos(b_uv),
        textureLod(u_scene_mask, b_uv, 0.0),
        u_time,
        energy(),
        kick()
    );
}

vec3 homm_trail(vec3 fresh, vec3 trail, float mix_keep) {
    return mix(fresh, max(fresh, trail), keep(mix_keep));
}

// Daylight-preserving HDR compositing: keeps daytime paintings true-to-color
// while allowing bright emissives, fire, and magic to shine without clipping.
vec3 backdrop_hdr(vec3 base_srgb, vec3 add_linear) {
    vec3 lin = pow(max(base_srgb, vec3(0.0)), vec3(2.2));
    vec3 add_rolled = add_linear / (vec3(1.0) + max(add_linear, vec3(0.0)) * 0.62);
    vec3 merged = lin + add_rolled;
    merged = merged / (vec3(1.0) + max(merged - 0.92, vec3(0.0)) * 0.42);
    return pow(clamp(merged, 0.0, 1.0), vec3(1.0 / 2.2));
}

vec3 homm_compose(vec2 uv, vec3 base_srgb, vec3 fx_linear, float bloom_gain, float vig_amt) {
    vec3 trail_em = img(uv) + bloom(uv) * bloom_gain;
    return backdrop_hdr(base_srgb, fx_linear + trail_em) * mix(1.0, vignette(uv), vig_amt);
}

vec3 homm_clouds(vec2 uv, float sky, float t, float e, float k, vec3 tint, float speed, float gain) {
    float n1 = homm_fbm(vec2(uv.x * 4.5 - t * speed, uv.y * 2.8 + t * (speed * 0.25)));
    float n2 = homm_fbm(vec2(uv.x * 9.0 + t * (speed * 0.45), uv.y * 5.5 - n1 * 1.4));
    float wisp = smoothstep(0.32, 0.80, n1 * 0.6 + n2 * 0.45);
    return tint * wisp * sky * gain * (0.28 + 0.72 * e + 0.35 * k);
}

float homm_sunbeams(vec2 uv, float t, float e, float origin_x, float angle_tilt) {
    vec2 d = uv - vec2(origin_x, 1.18);
    float ang = polar_angle(d) + angle_tilt;
    float rays = pow(0.5 + 0.5 * sin(ang * 14.0 + t * 0.55), 3.0)
        * (0.5 + 0.5 * sin(ang * 23.0 - t * 0.40));
    return rays * fade_out(0.25, 1.15, length(d)) * (0.25 + 0.85 * e);
}

vec3 homm_fire_plume(
    vec2 b_uv,
    vec2 center,
    vec2 size,
    float t,
    float e,
    float k,
    vec3 core_col,
    vec3 tip_col
) {
    vec2 d = (b_uv - center) / max(size, vec2(0.004));
    float bound_r = length(vec2(d.x * 0.50, (d.y - 0.55) * 0.42));
    if (bound_r >= 1.0) {
        return vec3(0.0);
    }
    float rad_win = fade_out(0.55, 1.0, bound_r);
    float flame_h = 1.0 + 0.38 * e + 0.48 * k + 0.22 * u_punch.x;
    float sway = sin(t * 5.2 + d.y * 3.8 + center.x * 37.0)
        * 0.16 * (0.65 + 0.65 * e + 0.45 * u_fast.y) * smoothstep(-0.35, 1.35, d.y);
    float x = (d.x - sway) / mix(1.0, 0.34, clamp((d.y + 0.45) / (1.55 * flame_h), 0.0, 1.0));
    float h_n = (d.y + 0.45) / max(1.65 * flame_h, 0.2);
    float turb1 = homm_fbm(vec2(d.x * 3.4 - t * 0.4, d.y * 2.8 - t * 3.2 + center.x * 19.0));
    float turb2 = vnoise(vec2(d.x * 6.8 + t * 0.7, d.y * 5.2 - t * 5.1));
    float tongue = smoothstep(0.32, 0.86, turb1 * 0.65 + turb2 * 0.55);

    float body = smoothstep(-0.18, 0.18, h_n) * exp(-max(h_n, 0.0) * 1.45) * exp(-x * x * 2.2);
    float wisp = body * (0.35 + 1.05 * tongue);
    float core = exp(-(x * x * 4.8 + max(h_n - 0.12, 0.0) * max(h_n - 0.12, 0.0) * 7.5))
        * smoothstep(-0.15, 0.12, h_n);
    float glow = exp(-dot(d * vec2(1.15, 1.35), d * vec2(1.15, 1.35))) * 0.24 * (0.35 + 0.65 * e + 0.45 * k);

    vec3 outer = mix(tip_col, core_col, clamp(0.45 * turb1 + 0.55 * (1.0 - clamp(h_n, 0.0, 1.0)), 0.0, 1.0));
    float amp = 0.42 + 0.92 * e + 0.68 * k + 0.25 * u_fast.y;
    return ((outer * wisp * 1.35 + core_col * core * 1.15) * amp + tip_col * glow) * rad_win;
}

vec2 homm_fire_warp(vec2 b_uv, vec2 center, vec2 size, float t, float e, float k) {
    vec2 d = (b_uv - (center + vec2(0.0, size.y * 0.25))) / max(size * vec2(1.15, 1.35), vec2(0.004));
    float r = length(d);
    if (r >= 1.15) {
        return vec2(0.0);
    }
    float env = pow(clamp(1.0 - r / 1.15, 0.0, 1.0), 1.6) * smoothstep(-0.75, 0.20, d.y);
    float wx = sin(t * 7.5 + b_uv.y * 95.0 + center.x * 23.0 + vnoise(b_uv * 40.0 - vec2(0.0, t * 4.0)) * 3.0);
    float wy = 0.45 + 0.55 * cos(t * 6.2 + b_uv.x * 80.0 - t * 3.5);
    float amp = (0.0024 + 0.0028 * e + 0.0024 * k) * env;
    return vec2(wx * 0.85, -abs(wy)) * amp;
}

float homm_fire_sparks(vec2 b_uv, vec2 center, vec2 size, float t, float e, float k) {
    vec2 d = (b_uv - (center + vec2(0.0, size.y * 0.9))) / max(size * vec2(1.4, 2.2), vec2(0.005));
    float r = length(d);
    if (r >= 1.15) {
        return 0.0;
    }
    float env = fade_out(0.25, 1.15, r);
    float drift = sin(t * 2.4 + d.y * 4.5 + center.x * 17.0) * 0.35;
    vec2 gp = vec2(d.x * 5.0 - drift, d.y * 6.0 - t * (1.8 + 0.9 * e));
    vec2 id = floor(gp);
    vec2 f = fract(gp) - 0.5;
    vec2 rnd = hash22(id + center * 41.0);
    float exists = step(0.68 - 0.18 * e - 0.14 * k, rnd.x);
    vec2 pos = (rnd - 0.5) * 0.65;
    float spark = fade_out(0.0, 0.14 + 0.06 * k, length(f - pos)) * exists;
    return spark * env * (0.45 + 0.95 * e + 0.55 * k);
}

vec3 homm_hearth(HommCtx c, vec2 ctr, vec2 sz, vec3 core_col, vec3 tip_col) {
    vec3 plume = homm_fire_plume(c.b_uv, ctr, sz, c.t, c.e, c.k, core_col, tip_col);
    float sparks = homm_fire_sparks(c.b_uv, ctr, sz, c.t, c.e, c.k);
    return plume + mix(tip_col, vec3(1.0, 0.90, 0.60), 0.65) * (sparks * 0.95);
}

vec2 homm_warp2(HommCtx c, vec2 c1, vec2 s1, vec2 c2, vec2 s2) {
    return homm_fire_warp(c.b_uv, c1, s1, c.t, c.e, c.k)
        + homm_fire_warp(c.b_uv, c2, s2, c.t, c.e, c.k);
}

float homm_water_height(vec2 b_uv, vec2 wave_ctr, float t, float e, float k, float rip_scale) {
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

vec3 homm_water_pass(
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
    float h0 = homm_water_height(b_uv, wave_ctr, t, e, k, rip_scale);
    float hx = homm_water_height(b_uv + vec2(eps, 0.0), wave_ctr, t, e, k, rip_scale);
    float hy = homm_water_height(b_uv + vec2(0.0, eps), wave_ctr, t, e, k, rip_scale);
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
    vec3 fire_ref = vec3(1.0, 0.56, 0.18) * warm_ref * (0.10 + 0.36 * crest) * drive;
    return (crest_glow + fire_ref) * water_mask;
}

vec3 homm_waterfall(vec2 b_uv, float liq_mask, float t, float e, float k, vec3 foam_col, float speed) {
    float flow = homm_fbm(vec2(b_uv.x * 48.0, b_uv.y * 22.0 + t * speed));
    return foam_col * pow(clamp(flow, 0.0, 1.0), 1.8) * liq_mask * (0.40 + 0.90 * e + 0.55 * k);
}

float homm_embers(vec2 p, float t, float e, float k, float speed, vec2 salt) {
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

vec3 homm_fireflies(vec2 p, float t, float e, vec3 col_a, vec3 col_b, float count_scale) {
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

vec3 homm_lightning(vec2 p, float sky, float t, float k, vec3 bolt_col, float seed) {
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

float homm_birds(vec2 p, float sky, float t, float dir, vec2 anchor, float speed) {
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

vec3 homm_magic_runes(vec2 bp, vec2 center, float rad, float t, float e, float k, vec3 col) {
    vec2 dp = bp - center;
    float r = length(dp);
    float a = polar_angle(dp) + t * 0.55;
    float ring = fade_out(0.0, 0.0055, abs(r - rad));
    float outer = fade_out(0.0, 0.004, abs(r - (rad * 1.24 + 0.008 * k))) * step(0.42, fract(a * 6.0 / TAU));
    float orb = fade_out(0.0, rad * 0.65, r) * (0.22 + 0.45 * e + 0.35 * k);
    return col * (ring * (0.55 + 0.95 * u_fast.z) + outer * (0.45 + 0.90 * u_fast.w) + orb);
}

float homm_mist(vec2 uv, float atmo, float t, float e, float speed) {
    float n = homm_fbm(vec2(uv.x * 5.2 - t * speed, uv.y * 7.5 + sin(uv.x * 4.0) * 0.4));
    return smoothstep(0.36, 0.82, n) * atmo * (0.20 + 0.45 * e);
}

float homm_sky_stars(vec2 p, float sky, float t, float hi, vec2 salt) {
    vec2 g = p * 76.0 + salt;
    vec2 id = floor(g);
    vec2 f = fract(g) - 0.5;
    vec2 jit = (hash22(id + salt) - 0.5) * 0.72;
    float h = hash21(id + vec2(17.1, 59.3));
    float tw = 0.55 + 0.45 * sin(t * (2.0 + 2.8 * h) + h * 50.0);
    return step(0.952, h) * fade_out(0.0, 0.072, length(f - jit)) * tw * sky * (0.45 + 0.75 * hi);
}

vec3 homm_whirlpool(vec2 bp, float water_mask, vec2 center, float aspect_y, float t, float e, float k, vec3 col) {
    vec2 dp = (bp - center) * vec2(1.0, aspect_y);
    float r = length(dp);
    float a = polar_angle(dp) - t * 1.65 - 0.28 / max(r, 0.04);
    float spiral = pow(clamp(0.5 + 0.5 * sin(a * 4.0 + r * 38.0 - t * 3.4), 0.0, 1.0), 2.5);
    float band = smoothstep(0.015, 0.13, r) * fade_out(0.14, 0.28, r);
    return col * spiral * band * water_mask * (0.50 + 1.05 * e + 0.65 * k);
}

vec3 homm_tesla_arc(vec2 bp, vec2 anchor, float rad, float t, float e, float k, vec3 col) {
    vec2 dp = bp - anchor;
    float r = length(dp);
    float noise_arc = (vnoise(vec2(polar_angle(dp) * 9.0, t * 7.5)) - 0.5) * 0.045;
    float bolt = fade_out(0.0, 0.005, abs(r - (rad + noise_arc)));
    float burst = fade_out(0.0, rad * 1.4, r) * (0.35 + 0.95 * u_punch.w + 0.55 * k);
    return col * (bolt * (0.45 + 1.15 * u_fast.w + 0.55 * e) + burst * 0.45);
}

vec3 homm_steam(vec2 b_uv, float plume_mask, float t, float e, float k, vec3 col) {
    float puff = homm_fbm(vec2(b_uv.x * 18.0 - t * 0.18, b_uv.y * 12.0 - t * 0.95));
    return col * smoothstep(0.32, 0.78, puff) * plume_mask * (0.32 + 0.75 * e + 0.35 * k);
}

vec3 homm_lava(vec2 b_uv, float lava_mask, float t, float e, float k) {
    float flow = homm_fbm(vec2(b_uv.x * 22.0 + sin(b_uv.y * 12.0) * 0.8, b_uv.y * 18.0 + t * 0.75));
    float vein = pow(clamp(flow, 0.0, 1.0), 1.45);
    return mix(vec3(1.0, 0.22, 0.02), vec3(1.0, 0.85, 0.18), vein)
        * (0.35 + 0.95 * e + 0.65 * k + 0.55 * vein) * lava_mask;
}

// Unified static+dynamic compositor for HoMM towns (`liq_mode`: 0=water, 1=waterfall, 2=steam, 3=lava).
vec3 homm_comp_std(
    HommCtx c,
    vec2 base_warp,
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
    vec2 b_uv = clamp(c.b_uv + base_warp, vec2(0.001), vec2(0.999));
    vec3 base = textureLod(u_backdrop, b_uv, 0.0).rgb;
    vec3 sky = (sky_gain > 0.0) ? homm_clouds(c.b_uv, c.m.r, c.t, c.e, c.k, sky_col, sky_spd, sky_gain) : vec3(0.0);
    vec3 liq = vec3(0.0);
    if (liq_mode < 0.5) {
        liq = homm_water_pass(c.b_uv, c.m.g, wave_ctr, c.t, c.e, c.k, liq_col, 1.05, liq_arg, base);
    } else if (liq_mode < 1.5) {
        liq = homm_waterfall(c.b_uv, c.m.g, c.t, c.e, c.k, liq_col, liq_arg);
    } else if (liq_mode < 2.5) {
        liq = homm_steam(c.b_uv, c.m.g, c.t, c.e, c.k, liq_col);
    } else {
        liq = homm_lava(c.b_uv, c.m.g, c.t, c.e, c.k);
    }
    vec3 mist = mist_col * (homm_mist(c.b_uv, c.m.a, c.t, c.e, 0.034) * mist_gain);
    vec3 emit_fx = emit_col * (c.m.b * emit_gain * (0.28 + 0.65 * c.e + 0.35 * c.k));
    return homm_compose(c.uv, base, sky + liq + mist + emit_fx, bloom_gain, vig);
}
"#;

/// HoMM3 Castle: sunlit citadel, drifting clouds, golden beams, angel glint, water waves & flying birds.
pub(super) const CASTLE_BODY: &str = r#"
vec3 scene() {
    HommCtx c = homm_ctx();
    float rays = homm_sunbeams(c.uv, c.t, c.e, 0.68, 0.28) * c.m.r;
    float dust = homm_embers(vec2(c.p.x, -c.p.y), c.t, c.e * 0.45, c.k, 0.35, vec2(17.1, 41.3)) * (0.35 + 0.65 * c.m.a);
    float birds = homm_birds(c.p, c.m.r, c.t, 1.0, vec2(0.32, 0.30), 0.042);
    float gleam = pow(0.5 + 0.5 * sin(c.t * 2.4 + c.uv.x * 16.0), 3.0) * c.m.b * (0.45 + 0.85 * c.e + 0.50 * c.k);
    vec3 fresh = vec3(1.00, 0.88, 0.55) * (rays * 0.48 + dust * 0.28 + gleam * 0.75) + vec3(0.18, 0.20, 0.24) * birds * 0.55;
    return homm_trail(fresh, prev_at(c.p - vec2(0.0008, -0.0004) * u_frame_scale, 0.80), 0.42);
}

vec3 comp() {
    HommCtx c = homm_ctx();
    return homm_comp_std(c, vec2(0.0), vec2(0.72, 0.08), vec3(0.95, 0.98, 1.0), 0.055, 0.26, vec3(0.88, 0.96, 1.0), 0.0, 0.44, vec3(0.0), 0.0, vec3(1.0, 0.82, 0.34), 1.0, 0.42, 0.14);
}
"#;

/// HoMM3 Rampart: alpine sky, 4 cascading waterfalls, warm woodland lanterns & fireflies.
pub(super) const RAMPART_BODY: &str = r#"
vec3 scene() {
    HommCtx c = homm_ctx();
    vec3 fairies = homm_fireflies(c.p, c.t, c.e, vec3(0.85, 1.0, 0.45), vec3(1.0, 0.78, 0.30), 7.3) * (1.0 - c.m.r * 0.7);
    float beams = homm_sunbeams(c.uv, c.t, c.e, 0.64, 0.18) * (c.m.r * 0.7 + c.m.a * 0.35);
    float lantern = (0.55 + 0.45 * sin(c.t * 4.2 + c.b_uv.x * 24.0)) * c.m.b * (0.35 + 0.85 * c.e + 0.45 * c.k);
    return homm_trail(fairies * 0.75 + vec3(1.0, 0.92, 0.62) * (beams * 0.40 + lantern * 0.62), prev_at(c.p + vec2(0.0006, -0.0005) * u_frame_scale, 0.82), 0.45);
}

vec3 comp() {
    HommCtx c = homm_ctx();
    return homm_comp_std(c, vec2(0.0), vec2(0.50, 0.20), vec3(0.92, 0.98, 1.0), 0.048, 0.24, vec3(0.82, 0.96, 1.0), 1.0, 2.6, vec3(0.80, 0.90, 0.96), 0.30, vec3(0.0), 0.0, 0.46, 0.14);
}
"#;

/// HoMM3 Tower: snow-peaked alpine spires, icy reflecting canal waves, orbiting arcane rings & frost dust.
pub(super) const TOWER_BODY: &str = r#"
vec3 scene() {
    HommCtx c = homm_ctx();
    vec3 dome_aura = homm_magic_runes(c.bp, homm_bpos(vec2(0.365, 0.759)), 0.085, c.t, c.e, c.k, vec3(0.42, 0.86, 1.0))
        + homm_magic_runes(c.bp, homm_bpos(vec2(0.535, 0.765)), 0.056, -c.t * 0.8, c.e, c.k, vec3(0.65, 0.88, 1.0));
    float snow_wisp = winter_snowfall(c.p * 1.15, c.t, c.e * 0.5, c.k * 0.5, 0.42, 0.16, vec2(23.7, 81.1)) * 0.22;
    return homm_trail(dome_aura * 0.65 + vec3(0.82, 0.94, 1.0) * snow_wisp, prev_at(warp_from(c.p, 1.001, 0.0012), 0.83), 0.48);
}

vec3 comp() {
    HommCtx c = homm_ctx();
    return homm_comp_std(c, vec2(0.0), vec2(0.38, 0.18), vec3(0.88, 0.95, 1.0), 0.052, 0.24, vec3(0.75, 0.94, 1.0), 0.0, 0.48, vec3(0.0), 0.0, vec3(0.55, 0.85, 1.0), 1.0, 0.44, 0.14);
}
"#;

/// HoMM3 Conflux: aurora ribbons across the alpine sky, fiery vortex & chalice flames, falls & glowing portal.
pub(super) const CONFLUX_BODY: &str = r#"
vec3 scene() {
    HommCtx c = homm_ctx();
    float wave = sin(c.uv.x * 16.0 - c.t * 1.1) + 0.6 * cos(c.uv.x * 29.0 + c.t * 0.8);
    float aur_band = smoothstep(0.58, 0.94, c.uv.y) * (0.35 + 0.65 * pow(0.5 + 0.5 * wave, 2.0));
    vec3 aur_col = mix(vec3(0.68, 0.22, 0.98), vec3(0.14, 0.92, 0.96), 0.5 + 0.5 * sin(c.t * 0.5 + c.uv.x * 4.0));
    vec3 fire_fx = homm_hearth(c, vec2(0.229, 0.606), vec2(0.040, 0.044), vec3(1.0, 0.90, 0.46), vec3(1.0, 0.36, 0.06))
        + homm_hearth(c, vec2(0.179, 0.769), vec2(0.042, 0.105), vec3(1.0, 0.74, 0.28), vec3(0.98, 0.26, 0.08));
    vec3 fresh = aur_col * aur_band * c.m.r * (0.35 + 0.85 * c.e + 0.45 * u_fast.z)
        + homm_magic_runes(c.bp, homm_bpos(vec2(0.551, 0.280)), 0.068, c.t * 1.4, c.e, c.k, vec3(0.28, 0.88, 1.0)) * 0.92
        + fire_fx * 0.90
        + homm_fireflies(c.p, c.t, c.e, vec3(0.40, 0.94, 1.0), vec3(1.0, 0.60, 0.25), 11.9) * 0.55;
    return homm_trail(fresh, prev_at(c.p - vec2(0.0, 0.0012) * u_frame_scale, 0.82), 0.46);
}

vec3 comp() {
    HommCtx c = homm_ctx();
    vec2 warp = homm_warp2(c, vec2(0.229, 0.606), vec2(0.040, 0.044), vec2(0.179, 0.769), vec2(0.042, 0.105));
    return homm_comp_std(c, warp, vec2(0.84, 0.18), vec3(0.0), 0.0, 0.0, vec3(0.84, 0.96, 1.0), 1.0, 2.4, vec3(0.0), 0.0, vec3(0.48, 0.88, 1.0), 1.15, 0.48, 0.14);
}
"#;

/// HoMM3 Cove: twilight starry harbor, undulating central whirlpool pond waves & sweeping lighthouse beacon.
pub(super) const COVE_BODY: &str = r#"
vec3 scene() {
    HommCtx c = homm_ctx();
    vec2 ld = c.bp - homm_bpos(vec2(0.521, 0.742));
    float cone = fade_out(0.04, 0.28, abs(sin(polar_angle(ld) - sin(c.t * 0.58) * 1.15))) * smoothstep(0.01, 0.08, length(ld));
    vec3 beacon = vec3(0.65, 0.92, 1.0) * cone * fade_out(0.06, 0.68, length(ld)) * c.m.r * (0.28 + 0.72 * c.e + 0.40 * c.k) * 0.62;
    float stars = homm_sky_stars(c.p, c.m.r, c.t, u_fast.w, vec2(41.3, 19.7));
    vec3 orb = homm_magic_runes(c.bp, homm_bpos(vec2(0.890, 0.780)), 0.055, c.t, c.e, c.k, vec3(0.50, 0.88, 1.0));
    float lamps = (0.55 + 0.45 * sin(c.t * 5.2 + c.b_uv.x * 32.0)) * c.m.b * (0.35 + 0.80 * c.e + 0.45 * c.k);
    vec3 fresh = beacon + vec3(0.84, 0.92, 1.0) * stars * 0.65 + orb * 0.75 + vec3(1.0, 0.65, 0.22) * lamps * 0.85;
    return homm_trail(fresh, prev_at(warp_from(c.p, 1.002, 0.0), 0.78), 0.42);
}

vec3 comp() {
    HommCtx c = homm_ctx();
    vec2 wd = (c.b_uv - vec2(0.515, 0.305)) * vec2(backdrop_aspect(), 2.45);
    float wr = length(wd);
    vec2 tang = vec2(-wd.y, wd.x) / max(wr, 0.02);
    vec2 swirl_uv = clamp(
        c.b_uv + tang * (0.0065 + 0.008 * c.e + 0.006 * c.k)
            * smoothstep(0.02, 0.11, wr) * fade_out(0.14, 0.26, wr) * c.m.g,
        vec2(0.001),
        vec2(0.999)
    );
    vec3 base = textureLod(u_backdrop, swirl_uv, 0.0).rgb;
    vec3 harbor = homm_water_pass(swirl_uv, c.m.g, vec2(0.515, 0.305), c.t, c.e, c.k, vec3(0.75, 0.90, 1.0), 1.25, 0.52, base);
    vec3 whirl = homm_whirlpool(c.bp, c.m.g, homm_bpos(vec2(0.515, 0.305)), 2.45, c.t, c.e, c.k, vec3(0.68, 0.84, 0.94)) * 0.62;
    return homm_compose(c.uv, base, harbor + whirl, 0.46, 0.16);
}
"#;

/// HoMM3 Fortress: misty jungle canopy shafts, undulating central swamp lagoon waves, communal hut fire & torches.
pub(super) const FORTRESS_BODY: &str = r#"
vec3 scene() {
    HommCtx c = homm_ctx();
    float shafts = homm_sunbeams(c.uv, c.t, c.e, 0.66, -0.18) * (c.m.r * 0.8 + c.m.a * 0.35);
    vec3 fireflies = homm_fireflies(c.p, c.t, c.e, vec3(0.58, 1.0, 0.42), vec3(1.0, 0.82, 0.32), 29.1) * (1.0 - c.m.r * 0.8);
    vec3 hearths = homm_hearth(c, vec2(0.903, 0.298), vec2(0.022, 0.026), vec3(1.0, 0.88, 0.44), vec3(1.0, 0.38, 0.06))
        + homm_hearth(c, vec2(0.665, 0.731), vec2(0.018, 0.026), vec3(1.0, 0.84, 0.38), vec3(1.0, 0.34, 0.05))
        + homm_hearth(c, vec2(0.076, 0.425), vec2(0.011, 0.015), vec3(1.0, 0.84, 0.40), vec3(1.0, 0.36, 0.06))
        + homm_hearth(c, vec2(0.130, 0.369), vec2(0.011, 0.015), vec3(1.0, 0.84, 0.40), vec3(1.0, 0.36, 0.06));
    float torch = (0.55 + 0.45 * sin(c.t * 6.5 + c.b_uv.x * 28.0)) * c.m.b * (0.40 + 0.85 * c.e + 0.50 * c.k);
    vec3 fresh = fireflies * 0.85 + vec3(0.78, 0.95, 0.72) * shafts * 0.42 + hearths * 0.95 + vec3(1.0, 0.58, 0.16) * torch * 0.55;
    return homm_trail(fresh, prev_at(c.p - vec2(0.0005, -0.0004) * u_frame_scale, 0.82), 0.44);
}

vec3 comp() {
    HommCtx c = homm_ctx();
    vec2 warp = homm_warp2(c, vec2(0.903, 0.298), vec2(0.022, 0.026), vec2(0.665, 0.731), vec2(0.018, 0.026))
        + homm_warp2(c, vec2(0.076, 0.425), vec2(0.011, 0.015), vec2(0.130, 0.369), vec2(0.011, 0.015));
    vec3 base = textureLod(u_backdrop, clamp(c.b_uv + warp, vec2(0.001), vec2(0.999)), 0.0).rgb;
    vec3 lagoon = homm_water_pass(c.b_uv, c.m.g, vec2(0.55, 0.22), c.t, c.e, c.k, vec3(0.68, 0.94, 0.78), 1.15, 0.56, base);
    float mist = homm_mist(c.b_uv, c.m.a, c.t, c.e, 0.034) * 0.35;
    return homm_compose(c.uv, base, lagoon + vec3(0.42, 0.56, 0.44) * mist, 0.48, 0.18);
}
"#;

/// HoMM3 Stronghold: sunlit red canyon clouds, pulsing stone fountains, billowing red banners & canyon embers.
pub(super) const STRONGHOLD_BODY: &str = r#"
vec3 scene() {
    HommCtx c = homm_ctx();
    float beams = homm_sunbeams(c.uv, c.t, c.e, 0.72, 0.22) * c.m.r;
    float embers = homm_embers(c.p, c.t, c.e, c.k, 0.62, vec2(53.7, 19.3)) * (0.35 + 0.65 * c.m.a);
    float banners = (0.55 + 0.45 * sin(c.t * 3.8 + c.b_uv.y * 18.0)) * c.m.b * (0.35 + 0.80 * c.e + 0.55 * c.k);
    vec3 fresh = vec3(1.0, 0.80, 0.48) * (beams * 0.38) + vec3(1.0, 0.42, 0.12) * (embers * 0.45 + banners * 0.75);
    return homm_trail(fresh, prev_at(c.p - vec2(0.0014, 0.0005) * u_frame_scale, 0.76), 0.40);
}

vec3 comp() {
    HommCtx c = homm_ctx();
    vec2 banner_warp = vec2(sin(c.b_uv.y * 28.0 - c.t * 4.5) * (0.0025 + 0.003 * c.e + 0.002 * c.k), 0.0) * c.m.b;
    return homm_comp_std(c, banner_warp, vec2(0.12, 0.35), vec3(1.0, 0.96, 0.90), 0.062, 0.25, vec3(0.84, 0.96, 1.0), 1.0, 3.1, vec3(0.82, 0.56, 0.34), 0.24, vec3(0.0), 0.0, 0.44, 0.14);
}
"#;

/// HoMM3 Factory: canyon clouds, rising steam plumes, crackling cyan Tesla coil arcs & roaring foundry furnace.
pub(super) const FACTORY_BODY: &str = r#"
vec3 scene() {
    HommCtx c = homm_ctx();
    vec3 arc = homm_tesla_arc(c.bp, homm_bpos(vec2(0.811, 0.786)), 0.048, c.t, c.e, c.k, vec3(0.32, 0.90, 1.0));
    vec3 foundry = homm_hearth(c, vec2(0.627, 0.344), vec2(0.032, 0.050), vec3(1.0, 0.90, 0.48), vec3(1.0, 0.38, 0.06));
    float furnace = (0.50 + 0.50 * sin(c.t * 5.0 + c.k * 2.0)) * c.m.b * (0.35 + 0.75 * c.e + 0.50 * c.k);
    float sparks = homm_embers(c.p, c.t, c.e, c.k, 0.75, vec2(61.1, 29.7)) * c.m.a * 0.55;
    vec3 fresh = arc * 0.95 + foundry + vec3(1.0, 0.58, 0.18) * (furnace * 0.65 + sparks * 0.55);
    return homm_trail(fresh, prev_at(c.p - vec2(0.0, 0.0010) * u_frame_scale, 0.76), 0.40);
}

vec3 comp() {
    HommCtx c = homm_ctx();
    vec2 warp = homm_fire_warp(c.b_uv, vec2(0.627, 0.344), vec2(0.032, 0.050), c.t, c.e, c.k);
    return homm_comp_std(c, warp, vec2(0.62, 0.34), vec3(0.95, 0.98, 1.0), 0.058, 0.24, vec3(0.92, 0.94, 0.98), 2.0, 1.0, vec3(0.0), 0.0, vec3(0.0), 0.0, 0.48, 0.14);
}
"#;

/// HoMM3 Bulwark: starry arctic night, moon glow, fjord waves, roaring communal bonfire & smithy hearth, snowfall.
pub(super) const BULWARK_BODY: &str = r#"
vec3 scene() {
    HommCtx c = homm_ctx();
    float stars = homm_sky_stars(c.p, c.m.r, c.t, u_fast.w, vec2(71.3, 13.7));
    float aur_band = sin(c.uv.x * 11.0 - c.t * 0.7) * 0.5 + 0.5;
    vec3 borealis = vec3(0.18, 0.68, 0.92) * smoothstep(0.66, 0.95, c.uv.y) * aur_band * c.m.r * (0.14 + 0.35 * c.e);
    vec3 communal = homm_hearth(c, vec2(0.638, 0.186), vec2(0.036, 0.056), vec3(1.0, 0.90, 0.44), vec3(1.0, 0.36, 0.06))
        + homm_hearth(c, vec2(0.744, 0.254), vec2(0.020, 0.028), vec3(1.0, 0.88, 0.42), vec3(1.0, 0.38, 0.06));
    float moon = fade_out(0.0, 0.085, length(c.bp - homm_bpos(vec2(0.881, 0.765)))) * (0.20 + 0.36 * u_slow.z);
    float hearths = (0.58 + 0.42 * sin(c.t * 6.4 + c.p.x * 28.0)) * c.m.b * (0.32 + 0.65 * c.e + 0.40 * c.k);
    vec3 fresh = borealis + vec3(0.86, 0.94, 1.0) * (stars * 0.68 + moon)
        + communal * 1.10 + vec3(1.0, 0.52, 0.14) * hearths * 0.48;
    return homm_trail(fresh, prev_at(c.p - vec2(0.0, 0.0012) * u_frame_scale, 0.80), 0.45);
}

vec3 comp() {
    HommCtx c = homm_ctx();
    vec2 warp = homm_warp2(c, vec2(0.638, 0.186), vec2(0.036, 0.056), vec2(0.744, 0.254), vec2(0.020, 0.028));
    vec3 base = textureLod(u_backdrop, clamp(c.b_uv + warp, vec2(0.001), vec2(0.999)), 0.0).rgb;
    vec3 fjord = homm_water_pass(c.b_uv, c.m.g, vec2(0.34, 0.18), c.t, c.e, c.k, vec3(0.70, 0.88, 1.0), 1.0, 0.42, base);
    float snow = winter_snowfall(c.p, c.t, c.e * 0.75, c.k * 0.65, 0.46, 0.16, vec2(91.3, 47.7)) * 0.34;
    return homm_compose(c.uv, base, fjord + vec3(0.80, 0.88, 0.98) * snow, 0.50, 0.18);
}
"#;

/// HoMM3 Dungeon: shadowed subterranean vault, glowing crimson portal, magma shrine & plaza braziers, waterfall.
pub(super) const DUNGEON_BODY: &str = r#"
vec3 scene() {
    HommCtx c = homm_ctx();
    vec3 portal = homm_magic_runes(c.bp, homm_bpos(vec2(0.909, 0.420)), 0.058, c.t * 1.4, c.e, c.k, vec3(1.0, 0.24, 0.42));
    vec3 spores = homm_fireflies(c.p, c.t, c.e, vec3(1.0, 0.56, 0.18), vec3(0.98, 0.24, 0.46), 37.3) * 0.62;
    vec3 braziers = homm_hearth(c, vec2(0.784, 0.189), vec2(0.032, 0.036), vec3(1.0, 0.88, 0.42), vec3(1.0, 0.34, 0.06))
        + homm_hearth(c, vec2(0.448, 0.198), vec2(0.028, 0.032), vec3(1.0, 0.84, 0.38), vec3(1.0, 0.32, 0.05))
        + homm_hearth(c, vec2(0.441, 0.703), vec2(0.042, 0.048), vec3(1.0, 0.80, 0.34), vec3(1.0, 0.26, 0.04));
    float torch = (0.58 + 0.42 * sin(c.t * 6.0 + c.b_uv.x * 26.0)) * c.m.b * (0.34 + 0.75 * c.e + 0.45 * c.k);
    vec3 fresh = portal * 0.85 + spores + braziers * 0.95 + vec3(1.0, 0.46, 0.14) * torch * 0.55;
    return homm_trail(fresh, prev_at(c.p - vec2(0.0, 0.0010) * u_frame_scale, 0.83), 0.46);
}

vec3 comp() {
    HommCtx c = homm_ctx();
    vec2 warp = homm_warp2(c, vec2(0.784, 0.189), vec2(0.032, 0.036), vec2(0.448, 0.198), vec2(0.028, 0.032))
        + homm_fire_warp(c.b_uv, vec2(0.441, 0.703), vec2(0.042, 0.048), c.t, c.e, c.k);
    vec3 base = textureLod(u_backdrop, clamp(c.b_uv + warp, vec2(0.001), vec2(0.999)), 0.0).rgb;
    vec3 wf = homm_waterfall(c.b_uv, c.m.g, c.t, c.e, c.k, vec3(0.75, 0.82, 0.95), 2.8);
    float haze = homm_mist(c.b_uv, c.m.r * 0.65 + c.m.a * 0.45, c.t, c.e, 0.025);
    return homm_compose(c.uv, base, wf + vec3(0.45, 0.28, 0.52) * haze * 0.24, 0.50, 0.18);
}
"#;

/// HoMM3 Inferno: volcanic storm sky, roaring fire domes & flame spire, surging lava rivers & dense embers.
pub(super) const INFERNO_BODY: &str = r#"
vec3 scene() {
    HommCtx c = homm_ctx();
    vec3 bolt = homm_lightning(c.p, c.m.r, c.t, c.k, vec3(1.0, 0.36, 0.14), 5.3);
    vec3 inferno_fx = homm_hearth(c, vec2(0.453, 0.255), vec2(0.048, 0.068), vec3(1.0, 0.88, 0.42), vec3(1.0, 0.28, 0.04))
        + homm_hearth(c, vec2(0.900, 0.634), vec2(0.030, 0.080), vec3(1.0, 0.84, 0.36), vec3(1.0, 0.24, 0.04));
    float embers = homm_embers(c.p, c.t, c.e, c.k, 0.88, vec2(41.9, 67.3));
    float runes = (0.52 + 0.48 * sin(c.t * 5.6 + c.k * 2.2)) * c.m.b * (0.35 + 0.85 * c.e + 0.55 * c.k);
    vec3 fresh = bolt + inferno_fx * 0.95 + vec3(1.0, 0.45, 0.12) * (embers * 0.80 + runes * 0.65);
    return homm_trail(fresh, prev_at(c.p - vec2(0.0005, 0.0014) * u_frame_scale, 0.80), 0.44);
}

vec3 comp() {
    HommCtx c = homm_ctx();
    vec2 warp = homm_warp2(c, vec2(0.453, 0.255), vec2(0.048, 0.068), vec2(0.900, 0.634), vec2(0.030, 0.080));
    return homm_comp_std(c, warp, vec2(0.32, 0.30), vec3(0.95, 0.26, 0.08), 0.075, 0.32, vec3(1.0, 0.45, 0.10), 3.0, 1.0, vec3(0.0), 0.0, vec3(0.0), 0.0, 0.52, 0.18);
}
"#;

/// HoMM3 Necropolis: gothic storm clouds, violet lightning, crimson fire pit, golden obelisk & soul wisps.
pub(super) const NECROPOLIS_BODY: &str = r#"
vec3 scene() {
    HommCtx c = homm_ctx();
    vec3 bolt = homm_lightning(c.p, c.m.r, c.t, c.k, vec3(0.72, 0.84, 1.0), 11.7);
    vec3 obelisk = homm_magic_runes(c.bp, homm_bpos(vec2(0.598, 0.663)), 0.048, -c.t, c.e, c.k, vec3(1.0, 0.78, 0.24));
    vec3 fire_pit = homm_hearth(c, vec2(0.511, 0.339), vec2(0.028, 0.024), vec3(1.0, 0.68, 0.26), vec3(0.95, 0.16, 0.08))
        + homm_hearth(c, vec2(0.452, 0.649), vec2(0.014, 0.026), vec3(1.0, 0.62, 0.22), vec3(0.96, 0.18, 0.08));
    vec3 souls = homm_fireflies(c.p, c.t, c.e, vec3(0.55, 0.92, 0.88), vec3(0.95, 0.32, 0.24), 47.3) * 0.65;
    float ravens = homm_birds(c.p, c.m.r, c.t, -1.0, vec2(0.52, 0.28), 0.036);
    vec3 fresh = (bolt + obelisk * 0.88 + fire_pit + souls + vec3(1.0, 0.42, 0.18) * c.m.b * (0.35 + 0.75 * c.e + 0.45 * c.k)) * (1.0 - ravens * 0.45);
    return homm_trail(fresh, prev_at(c.p - vec2(0.0, 0.0009) * u_frame_scale, 0.82), 0.45);
}

vec3 comp() {
    HommCtx c = homm_ctx();
    vec2 warp = homm_warp2(c, vec2(0.511, 0.339), vec2(0.028, 0.024), vec2(0.452, 0.649), vec2(0.014, 0.026));
    return homm_comp_std(c, warp, vec2(0.88, 0.14), vec3(0.45, 0.54, 0.68), 0.068, 0.25, vec3(0.65, 0.78, 0.92), 0.0, 0.38, vec3(0.36, 0.44, 0.52), 0.34, vec3(0.0), 0.0, 0.48, 0.20);
}
"#;

/// HoMM2 Knight: sunlit medieval harbor castle & cathedral, cumulus clouds, bay waves, rose-window gleam & birds.
pub(super) const KNIGHT_BODY: &str = r#"
vec3 scene() {
    HommCtx c = homm_ctx();
    float beams = homm_sunbeams(c.uv, c.t, c.e, 0.76, 0.32) * c.m.r;
    float birds = homm_birds(c.p, c.m.r, c.t, 1.0, vec2(0.28, 0.29), 0.038);
    float glint = (0.52 + 0.48 * sin(c.t * 2.8 + c.b_uv.x * 14.0)) * c.m.b * (0.40 + 0.85 * c.e + 0.55 * c.k);
    vec3 fresh = vec3(1.0, 0.92, 0.68) * beams * 0.44 + vec3(0.45, 0.78, 1.0) * glint * 0.82 + vec3(0.16, 0.18, 0.22) * birds * 0.50;
    return homm_trail(fresh, prev_at(c.p + vec2(0.0007, 0.0004) * u_frame_scale, 0.78), 0.40);
}

vec3 comp() {
    HommCtx c = homm_ctx();
    return homm_comp_std(c, vec2(0.0), vec2(0.82, 0.10), vec3(0.96, 0.98, 1.0), 0.052, 0.25, vec3(0.86, 0.96, 1.0), 0.0, 0.46, vec3(0.0), 0.0, vec3(0.0), 0.0, 0.42, 0.14);
}
"#;

/// HoMM2 Sorceress: sunny emerald glade spires, sparkling pond ripples & iridescent fairy motes.
pub(super) const SORCERESS_BODY: &str = r#"
vec3 scene() {
    HommCtx c = homm_ctx();
    vec3 fairies = homm_fireflies(c.p, c.t, c.e, vec3(0.42, 1.0, 0.76), vec3(1.0, 0.84, 0.44), 61.3) * (1.0 - c.m.r * 0.75);
    float sun = homm_sunbeams(c.uv, c.t, c.e, 0.34, -0.26) * c.m.r;
    float spire_glint = (0.55 + 0.45 * sin(c.t * 3.2 + c.b_uv.x * 20.0)) * c.m.b * (0.35 + 0.80 * c.e + 0.45 * c.k);
    vec3 fresh = fairies * 0.85 + vec3(0.95, 0.98, 0.78) * sun * 0.40 + vec3(0.48, 0.96, 0.74) * spire_glint * 0.65;
    return homm_trail(fresh, prev_at(c.p + vec2(0.0004, -0.0006) * u_frame_scale, 0.83), 0.46);
}

vec3 comp() {
    HommCtx c = homm_ctx();
    return homm_comp_std(c, vec2(0.0), vec2(0.12, 0.18), vec3(0.94, 0.98, 1.0), 0.048, 0.23, vec3(0.76, 0.98, 0.90), 0.0, 0.45, vec3(0.0), 0.0, vec3(0.0), 0.0, 0.44, 0.14);
}
"#;

/// HoMM2 Wizard: dramatic coastal cliffs, turquoise bay waves, orbiting arcane runes around ivory spire & observatory.
pub(super) const WIZARD_BODY: &str = r#"
vec3 scene() {
    HommCtx c = homm_ctx();
    vec3 spire = homm_magic_runes(c.bp, homm_bpos(vec2(0.662, 0.563)), 0.056, c.t * 1.1, c.e, c.k, vec3(0.32, 0.88, 1.0));
    vec3 obs = homm_magic_runes(c.bp, homm_bpos(vec2(0.925, 0.577)), 0.052, -c.t * 0.9, c.e, c.k, vec3(1.0, 0.80, 0.36));
    float rays = homm_sunbeams(c.uv, c.t, c.e, 0.56, 0.22) * c.m.r;
    vec3 stardust = homm_fireflies(c.p, c.t, c.e, vec3(0.45, 0.92, 1.0), vec3(1.0, 0.84, 0.42), 77.7) * 0.48;
    return homm_trail(spire * 0.82 + obs * 0.65 + stardust + vec3(0.92, 0.95, 1.0) * rays * 0.42, prev_at(warp_from(c.p, 1.001, -0.001), 0.83), 0.45);
}

vec3 comp() {
    HommCtx c = homm_ctx();
    return homm_comp_std(c, vec2(0.0), vec2(0.18, 0.16), vec3(0.94, 0.96, 1.0), 0.060, 0.26, vec3(0.66, 0.96, 1.0), 0.0, 0.48, vec3(0.0), 0.0, vec3(1.0, 0.82, 0.42), 1.0, 0.45, 0.14);
}
"#;

/// HoMM2 Warlock: gothic mountain citadel, cliff waterfall, distant lightning, courtyard gazebo hearth & cauldron.
pub(super) const WARLOCK_BODY: &str = r#"
vec3 scene() {
    HommCtx c = homm_ctx();
    vec3 bolt = homm_lightning(c.p, c.m.r, c.t, c.k, vec3(0.76, 0.86, 1.0), 19.3);
    vec3 braziers = homm_hearth(c, vec2(0.464, 0.191), vec2(0.018, 0.022), vec3(1.0, 0.86, 0.40), vec3(1.0, 0.36, 0.06))
        + homm_hearth(c, vec2(0.804, 0.605), vec2(0.020, 0.024), vec3(1.0, 0.84, 0.38), vec3(1.0, 0.34, 0.06));
    float embers = homm_embers(c.p, c.t, c.e, c.k, 0.58, vec2(31.7, 73.1)) * (0.30 + 0.70 * c.m.a);
    float bats = homm_birds(c.p, c.m.r, c.t, -1.0, vec2(0.42, 0.29), 0.044);
    float torches = (0.55 + 0.45 * sin(c.t * 5.8 + c.b_uv.x * 26.0)) * c.m.b * (0.35 + 0.80 * c.e + 0.50 * c.k);
    vec3 fresh = (bolt + braziers * 0.95 + vec3(1.0, 0.52, 0.16) * (embers * 0.45 + torches * 0.62)) * (1.0 - bats * 0.40);
    return homm_trail(fresh, prev_at(c.p - vec2(0.0, 0.0010) * u_frame_scale, 0.80), 0.43);
}

vec3 comp() {
    HommCtx c = homm_ctx();
    vec2 warp = homm_warp2(c, vec2(0.464, 0.191), vec2(0.018, 0.022), vec2(0.804, 0.605), vec2(0.020, 0.024));
    return homm_comp_std(c, warp, vec2(0.88, 0.12), vec3(0.58, 0.64, 0.72), 0.064, 0.24, vec3(0.78, 0.88, 0.96), 1.0, 2.5, vec3(0.45, 0.52, 0.58), 0.28, vec3(0.0), 0.0, 0.46, 0.18);
}
"#;

/// HoMM2 Necromancer: midnight skull citadel harbor, emerald lightning, pavilion ritual pyre & braziers, skull maw.
pub(super) const NECROMANCER_BODY: &str = r#"
vec3 scene() {
    HommCtx c = homm_ctx();
    vec3 bolt = homm_lightning(c.p, c.m.r, c.t, c.k, vec3(0.32, 0.98, 0.68), 27.1);
    vec3 wisps = homm_fireflies(c.p, c.t, c.e, vec3(0.24, 0.98, 0.56), vec3(1.0, 0.52, 0.14), 89.3) * 0.75;
    vec3 skull = homm_magic_runes(c.bp, homm_bpos(vec2(0.564, 0.731)), 0.044, c.t, c.e, c.k, vec3(0.28, 0.98, 0.52));
    vec3 pyres = homm_hearth(c, vec2(0.757, 0.424), vec2(0.036, 0.044), vec3(1.0, 0.86, 0.42), vec3(1.0, 0.34, 0.06))
        + homm_hearth(c, vec2(0.772, 0.682), vec2(0.014, 0.024), vec3(1.0, 0.84, 0.40), vec3(1.0, 0.36, 0.06))
        + homm_hearth(c, vec2(0.626, 0.341), vec2(0.012, 0.018), vec3(1.0, 0.84, 0.40), vec3(1.0, 0.36, 0.06));
    float lamps = (0.55 + 0.45 * sin(c.t * 6.2 + c.b_uv.x * 24.0)) * c.m.b * (0.36 + 0.82 * c.e + 0.50 * c.k);
    vec3 fresh = bolt + wisps + skull * 0.72 + pyres * 1.05 + vec3(1.0, 0.55, 0.16) * lamps * 0.55;
    return homm_trail(fresh, prev_at(c.p - vec2(0.0, 0.0010) * u_frame_scale, 0.82), 0.45);
}

vec3 comp() {
    HommCtx c = homm_ctx();
    vec2 warp = homm_warp2(c, vec2(0.757, 0.424), vec2(0.036, 0.044), vec2(0.772, 0.682), vec2(0.014, 0.024))
        + homm_fire_warp(c.b_uv, vec2(0.626, 0.341), vec2(0.012, 0.018), c.t, c.e, c.k);
    return homm_comp_std(c, warp, vec2(0.84, 0.12), vec3(0.24, 0.52, 0.44), 0.064, 0.25, vec3(0.45, 0.94, 0.74), 0.0, 0.44, vec3(0.28, 0.46, 0.38), 0.32, vec3(0.0), 0.0, 0.50, 0.20);
}
"#;
