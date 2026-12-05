//! Winter Visualizer scenes (`Aurora`, `Old Town`, `New Town`, `Zen Village`).
//!
//! Each scene pairs a `scene()` pass (dynamic emissive light, trails, sky
//! phenomena, and reflections in `RGBA16F`) with a `comp()` pass (still
//! procedural or painted landscape, dynamic illumination bounce, and crisp
//! parallax snowfall).

/// Snowy Lapland night forest and frozen glacial stream lit solely by live
/// 3D-arching Aurora Borealis curtains, with reflections and delicate snowfall.
pub(super) const AURORA_BODY: &str = r#"
float aurora_fbm(vec2 p) {
    float sum = 0.0;
    float amp = 0.5;
    for (int i = 0; i < 4; i++) {
        sum += amp * vnoise(p);
        p = rot(0.55) * p * 2.04 + vec2(13.7, 7.3);
        amp *= 0.5;
    }
    return sum;
}

float arctic_stars(vec2 p, float t, float hi) {
    float acc = 0.0;
    for (int layer = 0; layer < 2; layer++) {
        float fl = float(layer);
        vec2 g = p * (72.0 + 54.0 * fl) + vec2(17.3 * fl, 9.1 * fl);
        vec2 id = floor(g);
        vec2 f = fract(g) - 0.5;
        vec2 jitter = (hash22(id + fl * 31.0) - 0.5) * 0.74;
        float h = hash21(id + vec2(11.3, 47.9) + fl * 19.0);
        float exists = step(0.952 - 0.015 * fl, h);
        float tw = 0.60 + 0.40 * sin(t * (1.8 + 2.4 * h) + h * 62.0);
        float star = fade_out(0.0, 0.075 - 0.02 * fl, length(f - jitter)) * exists;
        acc += star * tw * (0.65 + 0.65 * hi) * (1.0 - 0.25 * fl);
    }
    return acc;
}

// Sculptural 3D-arching Aurora Borealis ribbon with dark starlit sky between folds.
vec3 aurora_ribbon(vec2 uv, vec2 p, float t, float idx, float e, float k) {
    float drift = t * (0.14 + 0.04 * idx) * (idx == 1.0 ? -1.0 : 1.0);
    float arch = -0.090 * p.x * p.x + 0.050 * sin(p.x * 1.55 + idx * 2.2);
    float spec_u = clamp(0.05 + 0.88 * fract(uv.x * 0.85 + idx * 0.27), 0.0, 1.0);
    float spec = sample_spec(spec_u);

    float fold = sin(p.x * (2.3 + 0.8 * idx) + drift * 1.45 + idx * 2.4) * 0.080
        + sin(p.x * 4.8 - drift * 1.05 + idx * 4.1) * 0.036
        + (aurora_fbm(vec2(p.x * 1.7 + drift * 0.65, idx * 4.1 + t * 0.08)) - 0.5) * 0.13
        + (spec - 0.25) * (0.04 + 0.065 * e);

    // Three sinuous curtains arcing high across the open polar sky above the mountains.
    float base_y = 0.50 + idx * 0.135 + arch + fold;
    float dy = uv.y - base_y;
    float height = 0.13 + 0.085 * e + 0.045 * spec + 0.04 * k;

    float lower = smoothstep(-0.024, 0.018, dy);
    float upper = exp(-max(dy, 0.0) / max(height, 0.05));
    float veil = smoothstep(0.16, 0.72, vnoise(vec2(p.x * 1.15 - drift * 0.4 + idx * 7.3, idx * 2.7)));
    float env = lower * upper * (0.34 + 0.66 * veil)
        * smoothstep(0.42, 0.52, uv.y) * fade_out(0.85, 0.99, uv.y);

    float rx = p.x * (16.0 + 6.0 * idx) + fold * 22.0 + drift * 2.4;
    float ray1 = vnoise(vec2(rx, dy * 1.8 - t * 0.18));
    float ray2 = vnoise(vec2(rx * 2.5 - drift * 1.5, dy * 2.8 + idx * 5.7));
    float rays = 0.30 + 0.70 * pow(clamp(ray1 * 0.62 + ray2 * 0.58, 0.0, 1.0), 1.55);
    float shimmer = 0.85 + 0.50 * pow(ray2, 3.0) * (0.35 + u_fast.w + k * 0.6);

    float h_norm = clamp(dy / max(height * 1.5, 0.08), 0.0, 1.0);
    vec3 emerald = vec3(0.06, 1.00, 0.50);
    vec3 cyan = vec3(0.05, 0.82, 0.98);
    vec3 violet = vec3(0.54, 0.18, 0.96);
    vec3 magenta = vec3(0.96, 0.20, 0.62);
    vec3 low_col = mix(emerald, cyan, smoothstep(0.12, 0.55, h_norm) * (0.45 + 0.55 * u_slow.y));
    vec3 tip_col = mix(violet, magenta, clamp(u_fast.z * 0.75 + u_fast.w * 0.65 + 0.20 * idx, 0.0, 1.0));
    vec3 col = mix(low_col, tip_col, smoothstep(0.36, 0.88, h_norm));

    float power = (0.56 + 0.95 * e + 0.68 * spec + 0.42 * k) * (1.0 - 0.16 * idx);
    return col * env * rays * shimmer * power;
}

vec3 aurora_meteor(vec2 p, float t, float e) {
    float period = 7.5;
    float slot = floor(t / period);
    float phase = fract(t / period);
    if (phase > 0.14) {
        return vec3(0.0);
    }
    float lp = phase / 0.14;
    float rx = (hash11(slot * 13.7 + 2.1) - 0.5) * aspect() * 0.82;
    float ry = 0.24 + hash11(slot * 29.3 + 5.7) * 0.20;
    vec2 dir = normalize(vec2(hash11(slot * 7.1) > 0.5 ? 0.85 : -0.85, -0.38));
    vec2 head = vec2(rx, ry) + dir * (lp * 0.42);
    vec2 tail = head - dir * 0.065;
    float d = sd_segment(p, tail, head);
    float env = sin(lp * PI) * fade_out(0.0, 0.0022, d);
    return vec3(0.80, 0.96, 1.0) * env * (0.55 + 0.95 * e);
}

vec3 scene() {
    vec2 p = scene_pos();
    float t = u_time;
    float e = energy();
    float k = kick();

    // Subtle upward solar-wind shimmer trail; never blurs the static forest in comp().
    vec3 trail = prev_at(p - vec2(0.0, 0.0014 * u_frame_scale), 0.76);

    vec3 aur = vec3(0.0);
    for (int i = 0; i < 3; i++) {
        aur += aurora_ribbon(v_uv, p, t, float(i), e, k);
    }

    float stars = arctic_stars(p, t, u_fast.w) * smoothstep(0.42, 0.58, v_uv.y);
    float star_mask = exp(-luma(aur) * 1.25);
    vec3 star_col = vec3(0.84, 0.92, 1.0) * stars * star_mask;

    vec3 fresh = aur + star_col + aurora_meteor(p, t, e);
    return mix(fresh, max(fresh, trail), keep(0.45));
}

vec3 comp() {
    vec2 uv = v_uv;
    vec2 p = scene_pos();
    vec2 buv = backdrop_uv(uv);
    float t = u_time;
    float e = energy();
    float k = kick();

    vec3 bg_srgb = texture(u_backdrop, buv).rgb;
    vec4 mask = texture(u_scene_mask, buv);
    float sky_m = mask.r;
    float stream_m = mask.g;
    float dist_m = mask.b;
    float rim_m = mask.a;

    vec3 sky_img = img(uv);
    vec3 sky_bloom = bloom(uv);
    vec3 sky_col = vec3(0.002, 0.005, 0.011) + sky_img * 0.96 + sky_bloom * 0.55;

    // Live overhead Aurora Borealis irradiance shining down on this column of the still forest.
    vec3 aur_local = soft(vec2(uv.x, 0.58), 5.0) * 0.75
        + soft(vec2(uv.x, 0.74), 6.0) * 0.65
        + soft(vec2(uv.x, 0.88), 6.0) * 0.45
        + soft(vec2(0.5, 0.68), 7.0) * 0.45;
    // Strip the static forest photograph to neutral physical snow/pine albedo so the
    // landscape is illuminated EXCLUSIVELY by the live moving Aurora Borealis overhead!
    float albedo = luma(pow(max(bg_srgb, 0.0), vec3(2.2)));
    vec3 aurora_light = vec3(0.010, 0.018, 0.026) + aur_local * 1.95;
    vec3 forest_col = aurora_light * (albedo * 1.55);

    // Distant Arctic peaks & valley haze pick up soft translucent aurora scatter.
    forest_col += aur_local * dist_m * (0.04 + 0.14 * albedo);
    // Delicate aurora atmospheric light-wrap rimming the snow-laden upper spruce tips.
    forest_col += sky_bloom * rim_m * (0.14 + 0.24 * albedo);

    // Static microscopic diamond-dust ice crystals glinting on snowbanks under the aurora.
    vec2 sc = floor(uv * u_resolution * 0.5);
    float sid = hash21(sc);
    float sparkle = step(0.9965, sid) * pow(0.5 + 0.5 * sin(t * 2.2 + sid * 90.0), 4.0);
    forest_col += (aur_local + vec3(0.03)) * sparkle * smoothstep(0.08, 0.35, albedo) * (0.45 + 0.90 * u_fast.w);

    // Still frozen glacial stream reflecting the live dancing Aurora curtains upside down!
    if (stream_m > 0.002) {
        vec2 ref_uv = vec2(clamp(uv.x + (0.5 - uv.x) * 0.08, 0.0, 1.0), clamp(0.50 + (0.28 - buv.y) * 1.65, 0.46, 0.97));
        vec3 ref_aur = img(ref_uv) * 0.58 + bloom(ref_uv) * 0.56;
        float fresnel = mix(0.62, 0.96, clamp(buv.y / 0.27, 0.0, 1.0));
        vec3 ice_col = forest_col * 0.55 + ref_aur * fresnel * (0.55 + 0.65 * (1.0 - albedo));
        forest_col = mix(forest_col, ice_col, stream_m);
    }

    vec3 col = mix(forest_col, sky_col, sky_m);

    // Delicate 4-layer musical snowfall tinted ONLY by the live Aurora Borealis light.
    float snow = winter_snowfall(p, t, e, k, 0.24, 0.26, vec2(37.0, 71.0));
    vec3 flake_tint = mix(vec3(0.38, 0.58, 0.66), normalize(aur_local + vec3(0.06, 0.14, 0.14)), 0.75);
    float flake_lum = 0.24 + 0.95 * clamp(luma(aur_local) * 1.6, 0.0, 1.2);
    col += flake_tint * snow * flake_lum;

    return soft_hdr(col * 1.15) * mix(1.0, vignette(uv), 0.38);
}
"#;

/// Empty East European medieval winter market square with a giant winter tree,
/// secular winter decorations, musical fairy lights, festoons, stars, and snow.
pub(super) const OLD_TOWN_BODY: &str = r#"
// Crisp 8-point crystalline frost snowflake finial aura over the tree apex (zero cutoff ring).
vec3 snowflake_topper(vec2 d, float t, float e, float k) {
    float r = length(d);
    float a = polar_angle(d) + t * 0.16;
    float rays = pow(abs(cos(a * 4.0)), 22.0);
    float sub_rays = pow(abs(cos(a * 4.0 + PI * 0.25)), 26.0) * 0.55;
    float core = exp(-r * 85.0) * (0.35 + 0.70 * e + 0.55 * k);
    float star = (rays + sub_rays) * exp(-r * 42.0) * (0.25 + 0.68 * e + 0.52 * k);
    vec3 ice_gold = mix(vec3(0.76, 0.92, 1.0), vec3(1.0, 0.92, 0.72), 0.45 + 0.3 * sin(t * 0.7));
    return ice_gold * (core + star);
}

// Crisp pinpoint spiraling fairy-light garlands + sparkling winter micro-lights on the tree.
vec3 tree_lights(vec2 buv, float img_a, float tree_mask, float t, float e, float k) {
    if (tree_mask < 0.01) {
        return vec3(0.0);
    }
    vec3 acc = vec3(0.0);
    float apex_y = 0.842;
    float base_y = 0.155;
    float h_norm = clamp((buv.y - base_y) / (apex_y - base_y), 0.0, 1.0);
    float half_w = mix(0.108, 0.007, pow(h_norm, 0.92));
    float rel_x = (buv.x - 0.500) / max(half_w, 0.007);

    // 1. Isotropic pinpoint fairy lights along 9 draped spiral garlands.
    float bands = 9.0;
    float sag = 0.22 * (1.0 - rel_x * rel_x);
    float garland_y = h_norm * bands + rel_x * 0.45 + sag;
    float row = floor(garland_y);
    float row_f = fract(garland_y) - 0.5;
    float row_h = (apex_y - base_y) / bands;
    float bulb_count = max(floor(mix(19.0, 3.0, h_norm)), 3.0);
    float bx = (rel_x * 0.5 + 0.5) * bulb_count;
    float bi = floor(bx);
    float bf = fract(bx) - 0.5;
    float jitter = (hash21(vec2(bi, row)) - 0.5) * 0.14;
    // Compute true isotropic screen-space distance so every fairy bulb is a crisp circle!
    float dx_iso = (bf * (2.0 * half_w / bulb_count)) * img_a;
    float dy_iso = (row_f + jitter) * row_h;
    float d_iso = length(vec2(dx_iso, dy_iso));

    float spec = sample_spec(clamp(0.05 + 0.82 * h_norm, 0.0, 1.0));
    float chase = 0.5 + 0.5 * sin(t * 2.2 - row * 0.85 - bi * 0.42 + u_bar_phase * TAU);
    float pulse = 0.20 + 0.88 * spec + 0.58 * chase * e + 0.35 * k * (1.0 - 0.45 * h_norm);
    float bulb_core = exp(-d_iso * d_iso / (0.0036 * 0.0036));
    float bulb_halo = exp(-d_iso * 110.0) * 0.34;

    float c_pick = hash21(vec2(bi * 3.1, row * 7.3));
    vec3 warm_gold = vec3(1.0, 0.74, 0.28);
    vec3 champagne = vec3(1.0, 0.93, 0.74);
    vec3 ruby = vec3(1.0, 0.26, 0.24);
    vec3 frost_blue = vec3(0.46, 0.84, 1.0);
    vec3 b_col = (c_pick < 0.58) ? warm_gold
        : (c_pick < 0.78) ? champagne
        : (c_pick < 0.91) ? ruby
        : frost_blue;
    acc += b_col * (bulb_core * 1.25 + bulb_halo) * pulse * step(abs(rel_x), 1.04);

    // 2. High-frequency twinkling micro fairy-dust glints across the snowy boughs.
    vec2 fg = vec2((buv.x - 0.5) * img_a, buv.y) * 74.0;
    vec2 fid = floor(fg);
    vec2 ff = fract(fg) - 0.5 - (hash22(fid + 9.2) - 0.5) * 0.68;
    float fh = hash21(fid + 41.7);
    float twinkle = pow(0.5 + 0.5 * sin(t * (3.2 + 3.0 * fh) + fh * 50.0), 5.0);
    float spark = step(0.84, fh) * fade_out(0.0, 0.11, length(ff)) * twinkle;
    acc += vec3(1.0, 0.92, 0.76) * spark * (0.24 + 1.65 * u_fast.w + 0.65 * e);

    return acc * tree_mask;
}

// Warm glowing village lights driven by the scene's light emitter mask (`c.m.b`).
vec3 market_lights(vec2 buv, float img_a, float light_mask, float t, float e, float k) {
    vec3 acc = vec3(0.0);

    if (light_mask > 0.02) {
        float side_dist = abs(buv.x - 0.50) * img_a;
        float gx = side_dist * 34.0;
        float gi = floor(gx);
        float gf = fract(gx) - 0.5;
        float wave = 0.5 + 0.5 * sin(u_bar_phase * TAU * 2.0 - gi * 0.65 + t * 1.4);
        float spec = sample_spec(clamp(0.10 + 0.75 * fract(gi * 0.13), 0.0, 1.0));
        float bulb = exp(-gf * gf * 18.0);
        float glow = 0.22 + 0.72 * wave * e + 0.65 * spec + 0.25 * k;
        vec3 edison = mix(vec3(1.0, 0.62, 0.18), vec3(1.0, 0.90, 0.58), wave * 0.65);
        acc += edison * light_mask * (0.24 + 0.95 * bulb) * glow;
    }
    return acc;
}

vec3 old_town_stars(vec2 buv, float img_a, float sky_mask, float t, float e) {
    if (sky_mask < 0.01) {
        return vec3(0.0);
    }
    vec2 sp = vec2(buv.x * img_a, buv.y);
    vec3 acc = vec3(0.0);
    for (int l = 0; l < 3; l++) {
        float fl = float(l);
        vec2 g = sp * (52.0 + 38.0 * fl) + vec2(fl * 13.7, fl * 29.1);
        vec2 id = floor(g);
        vec2 f = fract(g) - 0.5;
        vec2 j = (hash22(id + fl * 19.0) - 0.5) * 0.72;
        float h = hash21(id + vec2(31.4, 17.9) + fl * 41.0);
        float exists = step(0.946 - 0.014 * fl, h);
        float spec = sample_spec(clamp(0.15 + 0.80 * h, 0.0, 1.0));
        float tw = 0.50 + 0.50 * sin(t * (2.2 + 2.8 * h) + h * 70.0);
        float core = fade_out(0.0, 0.085 - 0.02 * fl, length(f - j)) * exists;
        vec3 tint = mix(vec3(0.76, 0.88, 1.0), vec3(1.0, 0.92, 0.74), fract(h * 11.7));
        acc += tint * core * tw * (0.65 + 1.10 * spec + 0.65 * u_fast.w);
    }
    // Delicate winter shooting star arcing across the upper midnight sky.
    float slot = floor(t / 8.5);
    float ph = fract(t / 8.5);
    if (ph < 0.12) {
        float lp = ph / 0.12;
        vec2 start = vec2((0.18 + 0.64 * hash11(slot * 19.3)) * img_a, 0.78 + 0.16 * hash11(slot * 7.1));
        vec2 dir = normalize(vec2(hash11(slot * 3.7) > 0.5 ? 0.9 : -0.9, -0.32));
        vec2 head = start + dir * (lp * 0.34);
        vec2 tail = head - dir * 0.055;
        float d = sd_segment(sp, tail, head);
        acc += vec3(0.88, 0.95, 1.0) * sin(lp * PI) * fade_out(0.0, 0.0022, d) * (0.6 + 0.9 * e);
    }
    return acc * sky_mask;
}

vec3 scene() {
    vec2 buv = backdrop_uv(v_uv);
    float img_a = backdrop_aspect();
    vec4 mask = texture(u_scene_mask, buv);
    vec3 trail = prev_at(scene_pos(), 0.68);

    vec3 stars = old_town_stars(buv, img_a, mask.r, u_time, energy());
    vec3 tree = tree_lights(buv, img_a, mask.g, u_time, energy(), kick());
    vec2 top_d = vec2((buv.x - 0.500) * img_a, buv.y - 0.865);
    vec3 topper = snowflake_topper(top_d, u_time, energy(), kick());
    vec3 market = market_lights(buv, img_a, mask.b, u_time, energy(), kick());

    vec3 fresh = stars + tree + topper + market;
    return mix(fresh, max(fresh, trail), keep(0.42));
}

vec3 comp() {
    vec2 buv = backdrop_uv(v_uv);
    float img_a = backdrop_aspect();
    vec3 bg_srgb = texture(u_backdrop, buv).rgb;
    vec4 mask = texture(u_scene_mask, buv);
    vec3 bg_lin = pow(max(bg_srgb, 0.0), vec3(2.2)) * 0.86;
    float e = energy();
    float k = kick();

    // Gentle warmth pulse on the tree's existing painted ornaments with bass/mids.
    float warm_px = clamp((bg_srgb.r - bg_srgb.b * 1.25) * 2.2, 0.0, 1.0);
    bg_lin += vec3(1.0, 0.62, 0.22) * warm_px * mask.g * (0.14 + 0.68 * u_slow.x + 0.38 * k);

    vec3 glow = bloom(v_uv);
    vec3 col = bg_lin + img(v_uv) * 0.95 + glow * 0.68;

    // Warm light from the giant winter tree & lanterns bounces onto the still cobblestones.
    vec2 ground_d = vec2((buv.x - 0.500) * img_a, (buv.y - 0.165) * 2.1);
    float tree_reach = exp(-length(ground_d) * 2.35);
    float cobble_tex = clamp(luma(bg_srgb) * 1.6, 0.18, 1.0);
    vec3 bounce_col = mix(vec3(1.0, 0.64, 0.24), vec3(1.0, 0.84, 0.50), u_slow.y);
    col += bounce_col * mask.a * tree_reach * cobble_tex * (0.05 + 0.30 * e + 0.12 * k);

    // Delicate 4-layer winter snowfall: warm amber near the tree & lanterns, cool silver in sky.
    float snow = winter_snowfall(scene_pos(), u_time, e, k, 0.20, 0.22, vec2(43.0, 67.0));
    float near_tree = exp(-length(vec2((buv.x - 0.500) * img_a, buv.y - 0.48)) * 2.6);
    vec3 flake_col = mix(vec3(0.72, 0.84, 0.98), vec3(1.0, 0.84, 0.54), clamp(near_tree * 0.85 + luma(glow) * 0.9, 0.0, 1.0));
    col += flake_col * snow * 0.52;

    return soft_hdr(col) * mix(1.0, vignette(v_uv), 0.36);
}
"#;

/// Neon waterfront metropolis at night with festival fireworks bursting behind
/// the skyline, a crisp 3D-projected luminous drone swarm, subtle building
/// window shimmer, and real-time rippling harbor water reflecting both sky shows.
pub(super) const NEW_TOWN_BODY: &str = r#"
// Festival fireworks palette cycling across vivid gold, cyan, magenta, emerald, and coral.
vec3 fw_palette(float id) {
    return cosine_palette(
        id,
        vec3(0.58, 0.52, 0.58),
        vec3(0.42, 0.45, 0.42),
        vec3(1.0, 1.0, 1.0),
        vec3(0.02, 0.28, 0.62)
    );
}

// Continuous streak physics firework (smooth comet launch -> peony/willow/ring/crackle/crossette).
vec3 firework_slot(vec2 sp, float img_a, float t, float slot_id, float e, float k) {
    float period = 2.65 + 0.65 * hash11(slot_id * 11.3 + 1.9);
    float local_t = t * 0.64 + slot_id * 1.93;
    float seq = floor(local_t / period);
    float ph = fract(local_t / period);
    float seed = seq * 19.7 + slot_id * 7.31;

    float launch_prob = 0.66 + 0.34 * smoothstep(0.02, 0.28, e);
    if (hash11(seed + 4.1) > launch_prob) {
        return vec3(0.0);
    }

    float bx = (0.08 + 0.84 * hash11(seed + 0.7)) * img_a;
    float by = 0.62 + 0.30 * hash11(seed + 2.3);
    float launch_y = 0.42;
    float curve_x = (hash11(seed + 3.3) - 0.5) * 0.045;
    vec3 col_a = fw_palette(hash11(seed + 6.1));
    vec3 col_b = fw_palette(hash11(seed + 9.4) + 0.38);
    float shell_type = floor(hash11(seed + 13.2) * 5.0);

    vec3 acc = vec3(0.0);
    // Stage 1: Fiery ascending comet rocket launching cleanly from behind the skyline.
    if (ph < 0.20) {
        float u1 = ph / 0.20;
        float u0 = max(u1 - 0.16, 0.0);
        float e1 = 1.0 - pow(1.0 - u1, 1.85);
        float e0 = 1.0 - pow(1.0 - u0, 1.85);
        vec2 head = vec2(bx + sin(u1 * PI) * curve_x, mix(launch_y, by, e1));
        vec2 tail = vec2(bx + sin(u0 * PI) * curve_x, mix(launch_y, by, e0));
        float d_seg = sd_segment(sp, tail, head);
        float d_tip = length(sp - head);
        acc += vec3(1.0, 0.82, 0.44) * fade_out(0.0, 0.0028, d_seg) * 1.15;
        acc += vec3(1.0, 0.95, 0.80) * exp(-d_tip * 200.0) * 1.45;
        return acc;
    }

    // Stage 2: Ballistic explosion with velocity-aligned incandescent spark streaks.
    float bt = (ph - 0.20) / 0.80;
    float bt0 = max(bt - 0.062, 0.0);
    float burst_r = (0.135 + 0.095 * hash11(seed + 17.5)) * (0.82 + 0.42 * e + 0.20 * k);
    float ex1 = 1.0 - exp(-bt * 4.4);
    float ex0 = 1.0 - exp(-bt0 * 4.4);
    float droop1 = 0.105 * bt * bt;
    float droop0 = 0.105 * bt0 * bt0;
    float fade = fade_out(0.16, 1.0, bt) * smoothstep(0.0, 0.030, bt);

    // Crisp hot ignition flash at the burst center.
    vec2 center = vec2(bx, by - droop1 * 0.35);
    float dc = length(sp - center);
    acc += mix(vec3(1.0, 0.96, 0.88), col_a, 0.50) * exp(-dc * 56.0) * exp(-bt * 13.0) * 1.15;

    if (dc > burst_r * 1.55) {
        return acc;
    }

    const int RAYS = 36;
    for (int i = 0; i < RAYS; i++) {
        float fi = float(i);
        float h1 = hash11(seed * 3.1 + fi * 13.7);
        float h2 = hash11(seed * 5.7 + fi * 29.3);
        float ang = (fi + (h1 - 0.5) * 0.32) / float(RAYS) * TAU;
        float rad_scale = (shell_type < 1.0)
            ? (0.44 + 0.64 * h2)
            : (shell_type < 2.0)
            ? (0.58 + 0.48 * h2)
            : (shell_type < 3.0)
            ? (mod(fi, 2.0) < 0.5 ? 1.0 : 0.52)
            : (shell_type < 4.0)
            ? (0.36 + 0.74 * h2)
            : (mod(fi, 3.0) < 0.5 ? 1.05 : 0.64);
        vec2 vel = vec2(cos(ang), sin(ang)) * (burst_r * rad_scale);
        float g_mul = (shell_type > 0.5 && shell_type < 1.5) ? 1.65 : 1.0;
        vec2 p_now = vec2(bx, by) + vel * ex1 - vec2(0.0, droop1 * g_mul);
        vec2 d_quick = sp - p_now;
        if (dot(d_quick, d_quick) > 0.0012) {
            continue;
        }
        vec2 p_prev = vec2(bx, by) + vel * ex0 - vec2(0.0, droop0 * g_mul);
        float d_streak = sd_segment(sp, p_prev, p_now);
        float d_head = length(d_quick);
        float streak = fade_out(0.0, mix(0.0038, 0.0017, bt), d_streak);
        float tip = fade_out(0.0, mix(0.0052, 0.0022, bt), d_head);
        float crackle = (shell_type > 2.5 && shell_type < 3.5)
            ? (0.35 + 0.65 * step(0.40, fract(sin(fi * 73.1 + bt * 38.0) * 43758.5)))
            : (0.82 + 0.18 * sin(bt * 24.0 + fi * 5.0));
        vec3 sc = (shell_type > 0.5 && shell_type < 1.5)
            ? mix(vec3(1.0, 0.86, 0.46), vec3(1.0, 0.50, 0.16), bt)
            : mix(col_a, col_b, step(0.5, mod(fi, 2.0)) * 0.80 + bt * 0.20);
        acc += sc * (streak * 1.05 + tip * 0.95) * fade * crackle * (1.42 + 0.85 * u_fast.w);
    }
    return acc;
}

// 3D-projected luminous drone swarm morphing smoothly across four iconic aerial formations.
vec3 drone_pos_3d(float idx, float total, float form, float t, float e, float k) {
    float u = idx / total;
    float ang = u * TAU;
    if (form < 0.5) {
        // Formation 0: Triple tilted orbital Saturn rings / gyroscope.
        float ring = floor(mod(idx, 3.0));
        float major_r = 0.52 + 0.16 * ring + 0.055 * k;
        float minor_a = ang * 4.0 + t * 0.95 + ring * 2.1;
        float minor_r = 0.11 + 0.05 * e;
        return vec3(
            (major_r + minor_r * cos(minor_a)) * cos(ang),
            minor_r * sin(minor_a) * 1.45,
            (major_r + minor_r * cos(minor_a)) * sin(ang)
        );
    } else if (form < 1.5) {
        // Formation 1: Wide undulating 3D Cyber-Dragon ribbon sculpted by the live spectrum.
        float x = (u - 0.5) * 1.72;
        float spec = textureLod(u_spectrum, vec2(clamp(0.05 + 0.88 * u, 0.0, 1.0), 0.5), 0.0).r;
        float lane = (mod(idx, 2.0) - 0.5) * 0.12;
        float y = 0.24 * sin(u * TAU * 1.5 - t * 1.35) + (spec - 0.28) * 0.28 + lane;
        float z = 0.34 * cos(u * TAU * 1.5 - t * 1.35);
        return vec3(x, y, z);
    } else if (form < 2.5) {
        // Formation 2: Rotating 3D double-helix / faceted crystal spire.
        float strand = mod(idx, 2.0) * PI;
        float h = (u - 0.5) * 0.82;
        float r = (0.58 - abs(h) * 0.65) * (1.0 + 0.12 * k);
        float ha = u * TAU * 2.5 + strand + t * 0.75;
        return vec3(cos(ha) * r, h, sin(ha) * r);
    }
    // Formation 3: Radiant blooming 3D cyber-lotus starburst.
    float petals = 6.0;
    float r = (0.22 + 0.48 * abs(sin(ang * petals * 0.5 + t * 0.45))) * (0.92 + 0.24 * e + 0.10 * k);
    float z = 0.24 * cos(ang * petals - t * 0.75);
    return vec3(cos(ang) * r, sin(ang) * r * 0.74, z);
}

// Rendered crisp in comp() so drones hover cleanly above the skyline with zero blur trails.
vec3 drone_swarm(vec2 sp, float img_a, float sky_mask, float t, float e, float k) {
    if (sky_mask < 0.01) {
        return vec3(0.0);
    }
    vec2 arena = vec2(0.50 * img_a, 0.785);
    vec2 rel = sp - arena;
    // Generous smooth-margin bounding ellipse spans wide between the towers.
    vec2 bound = rel * vec2(1.18, 2.55);
    if (dot(bound, bound) > 1.0) {
        return vec3(0.0);
    }
    float morph_clock = u_beat_index / 24.0 + t * 0.022;
    float f0 = mod(floor(morph_clock), 4.0);
    float f1 = mod(f0 + 1.0, 4.0);
    float mf = smoothstep(0.72, 1.0, fract(morph_clock));

    float yaw = t * 0.38;
    float pitch = 0.30 + 0.15 * sin(t * 0.26);
    mat2 ry = rot(yaw);
    mat2 rx = rot(pitch);

    vec3 acc = vec3(0.0);
    const int DRONES = 80;
    for (int i = 0; i < DRONES; i++) {
        float fi = float(i);
        vec3 dp = drone_pos_3d(fi, float(DRONES), f0, t, e, k);
        if (mf > 0.001) {
            dp = mix(dp, drone_pos_3d(fi, float(DRONES), f1, t, e, k), mf);
        }
        dp.xz = ry * dp.xz;
        dp.yz = rx * dp.yz;
        dp.xy += 0.005 * vec2(sin(t * 2.6 + fi * 4.1), cos(t * 2.2 + fi * 3.7));
        float persp = 1.0 / (2.40 - dp.z);
        vec2 proj = dp.xy * vec2(0.84, 0.56) * persp;
        vec2 dd = rel - proj;
        float d2 = dot(dd, dd);
        if (d2 > 0.0024) {
            continue;
        }
        float d = sqrt(d2);
        float core = exp(-d2 / (0.0036 * 0.0036));
        float halo = exp(-d * 145.0) * 0.46;
        float u_spec = clamp(0.06 + 0.86 * (fi / float(DRONES)), 0.0, 1.0);
        float spec = textureLod(u_spectrum, vec2(u_spec, 0.5), 0.0).r;
        vec3 dcol = cosine_palette(
            fi / float(DRONES) + t * 0.09 + u_bar_phase * 0.25,
            vec3(0.48, 0.54, 0.64),
            vec3(0.50, 0.44, 0.38),
            vec3(1.0, 1.0, 1.0),
            vec3(0.04, 0.36, 0.66)
        );
        float lum = (0.62 + 0.85 * e + 0.78 * spec + 0.34 * k) * clamp(persp * 2.15, 0.50, 1.30);
        acc += mix(dcol, vec3(1.0), core * 0.58) * (core + halo) * lum;
    }
    return acc * sky_mask;
}

// Perspective harbor river wave heightfield: flowing current swells, wind chop,
// and subtle concentric beat ripples radiating from the circular portal pier.
float harbor_wave_height(vec2 buv, float img_a, float t, float e, float k) {
    float persp = mix(1.0, 3.2, clamp(buv.y / 0.42, 0.0, 1.0));
    vec2 wp = vec2((buv.x - 0.5) * img_a, buv.y * 1.45) * persp;
    float w1 = sin(wp.x * 9.5 + wp.y * 22.0 - t * 1.55) * 0.42;
    float w2 = sin(wp.x * 16.5 - wp.y * 18.0 + t * 1.15) * 0.28;
    float w3 = sin(wp.y * 36.0 - t * 2.35 + sin(wp.x * 7.5 + t * 0.45) * 1.5) * 0.22;
    float chop = (vnoise(wp * 5.2 + vec2(t * 0.38, -t * 0.22)) - 0.5) * 0.48;
    float flow = (w1 + w2 + w3 + chop) * (0.45 + 0.75 * e);

    // Concentric beat ripples spreading gently outward from the river pier.
    vec2 rd = vec2((buv.x - 0.5005) * img_a, (buv.y - 0.365) * 2.5);
    float dist = length(rd);
    float ring = sin(dist * 34.0 - t * 4.4) * exp(-dist * 3.4) * (0.20 + 0.35 * e + 0.42 * k);
    return flow + ring;
}

vec3 scene() {
    vec2 buv = backdrop_uv(v_uv);
    float sky = texture(u_scene_mask, buv).r;
    float img_a = backdrop_aspect();
    vec2 sp = vec2(buv.x * img_a, buv.y);

    // Gravity-drooping incandescent trails strictly for the fireworks buffer in sky.
    vec3 trail = prev_at(scene_pos() + vec2(0.0, 0.0012 * u_frame_scale), 0.87) * sky;
    vec3 fw = vec3(0.0);
    for (int i = 0; i < 8; i++) {
        fw += firework_slot(sp, img_a, u_time, float(i), energy(), kick());
    }
    return trail + fw * sky;
}

vec3 comp() {
    vec2 buv = backdrop_uv(v_uv);
    float img_a = backdrop_aspect();
    vec3 bg_srgb = texture(u_backdrop, buv).rgb;
    vec4 mask = texture(u_scene_mask, buv);
    float t = u_time;
    float e = energy();
    float k = kick();

    // Crisp 3D-projected luminous drone swarm hovering in the night sky (mask.r).
    vec3 drones = drone_swarm(vec2(buv.x * img_a, buv.y), img_a, mask.r, t, e, k);

    // Subtle organic sparkle strictly on illuminated building windows & crowns (mask.b).
    float win_pulse = 0.65 + 0.35 * sin(t * 2.8 + buv.x * 32.0 + buv.y * 18.0);
    vec3 win_twinkle = bg_srgb * mask.b * win_pulse * (0.10 + 0.28 * e + 0.16 * k);

    // Clean 4K skyline + vivid fireworks + 3D drone swarm + tight sky bloom.
    vec3 col = pow(max(bg_srgb, 0.0), vec3(2.2))
        + win_twinkle
        + (img(v_uv) + drones) * mask.r
        + bloom(v_uv) * (0.48 * mask.r);

    // Real-time animated harbor water ripples + mirrored fireworks & drone reflections (mask.a).
    float water = mask.a;
    if (water > 0.002) {
        float eps = 0.0055;
        float h0 = harbor_wave_height(buv, img_a, t, e, k);
        float hx = harbor_wave_height(buv + vec2(eps, 0.0), img_a, t, e, k);
        float hy = harbor_wave_height(buv + vec2(0.0, eps), img_a, t, e, k);
        vec2 wave_n = vec2(h0 - hx, h0 - hy);

        float persp_amp = mix(1.0, 0.36, clamp(buv.y / 0.41, 0.0, 1.0));
        float amp = (0.011 + 0.013 * e + 0.008 * k) * persp_amp;
        vec2 water_uv = clamp(buv + wave_n * vec2(amp * 1.15, amp * 0.72), vec2(0.002), vec2(0.998));
        float sample_w = textureLod(u_scene_mask, water_uv, 0.0).a;
        vec2 safe_uv = mix(buv, water_uv, smoothstep(0.12, 0.62, sample_w));

        vec3 water_srgb = textureLod(u_backdrop, safe_uv, 0.0).rgb;
        vec3 water_lin = pow(max(water_srgb, 0.0), vec3(2.2));

        // Mirror-reflect the live fireworks and 3D drone swarm across the rippling river.
        const float HORIZON_Y = 0.406;
        float depth = max(HORIZON_Y - buv.y, 0.0);
        vec2 ref_buv = vec2(
            clamp(buv.x + wave_n.x * 0.022 * persp_amp, 0.01, 0.99),
            clamp(HORIZON_Y + depth * 1.25 + wave_n.y * 0.014 * persp_amp, 0.42, 0.98)
        );
        vec2 ref_screen_uv = (ref_buv - u_cam.xy) * max(u_cam.z, 1.0)
            / max(backdrop_cover(), vec2(1e-4)) + 0.5;
        vec3 fw_ref = vec3(0.0);
        if (ref_screen_uv.x > 0.005 && ref_screen_uv.x < 0.995
            && ref_screen_uv.y > 0.005 && ref_screen_uv.y < 0.995) {
            fw_ref = soft(ref_screen_uv, 2.5) * 0.55 + soft(ref_screen_uv, 4.5) * 0.45;
        }
        vec3 drone_ref = drone_swarm(vec2(ref_buv.x * img_a, ref_buv.y), img_a, 1.0, t, e, k) * 0.58;

        float shimmer = 0.66 + 0.34 * sin(buv.y * 210.0 - t * 3.1 + wave_n.x * 26.0);
        float dist_fade = exp(-depth * 2.4);
        water_lin += (fw_ref + drone_ref) * shimmer * dist_fade * 0.78;

        // Silky wave-crest highlights picking up the harbor neon glow.
        float crest = pow(clamp(wave_n.y * 3.4 + 0.12, 0.0, 1.0), 3.2);
        vec3 glint_col = mix(vec3(0.32, 0.62, 0.95), vec3(1.0, 0.72, 0.36), smoothstep(0.15, 0.85, water_srgb.r - water_srgb.b + 0.5));
        water_lin += glint_col * crest * (0.06 + 0.18 * e + 0.10 * k);

        col = mix(col, water_lin, water);
    }

    return soft_hdr(col) * mix(1.0, vignette(v_uv), 0.28);
}
"#;

/// Quiet traditional Japanese mountain village with a calm mid-winter pond:
/// breathing paper lamplight, animated pond water waves & beat ripples,
/// natural drifting translucent 3D water ice blocks, and delicate snowfall.
pub(super) const ZEN_VILLAGE_BODY: &str = r#"
// Organic breathing brightness for paper shoji doors, chochin lanterns, and stone lanterns.
float paper_lamp_breath(vec2 buv, float t, float e, float k) {
    vec2 zone = floor(buv * vec2(11.0, 7.0));
    float h = hash21(zone + vec2(3.7, 19.1));
    float spec = sample_spec(clamp(0.08 + 0.72 * h, 0.0, 1.0));
    float sway = 0.5 + 0.5 * sin(t * (1.35 + 0.9 * h) + h * TAU);
    float flame = 0.90 + 0.10 * sin(t * 4.6 + h * 31.0) * cos(t * 3.1 - h * 17.0);
    return (0.28 + 0.62 * u_slow.x + 0.45 * u_slow.y + 0.45 * spec + 0.22 * sway * e + 0.20 * k) * flame;
}

// Smooth perspective pond wave heightfield: flowing ripples + beat-triggered concentric rings.
float pond_wave_height(vec2 buv, float img_a, float t, float e, float k) {
    float persp = mix(1.0, 3.0, clamp(buv.y / 0.46, 0.0, 1.0));
    vec2 wp = vec2((buv.x - 0.5) * img_a, buv.y * 1.45) * persp;
    float w1 = sin(wp.x * 11.0 + wp.y * 7.0 - t * 1.05) * 0.42;
    float w2 = sin(wp.x * 17.0 - wp.y * 12.5 + t * 0.78) * 0.26;
    float w3 = (vnoise(wp * 4.2 + vec2(t * 0.20, -t * 0.14)) - 0.5) * 0.52;
    float wave = (w1 + w2 + w3) * (0.50 + 0.70 * e);

    // 4 staggered concentric ripples radiating softly across the winter pond.
    for (int i = 0; i < 4; i++) {
        float fi = float(i);
        float r_clock = fract(u_beat_index * 0.25 + u_beat_phase * 0.25 + fi * 0.25 + t * 0.045);
        float cycle = floor(u_beat_index * 0.25 + fi * 0.25 + t * 0.045);
        float cx = 0.28 + 0.44 * hash11(cycle * 13.7 + fi * 5.3);
        float cy = 0.10 + 0.23 * hash11(cycle * 29.1 + fi * 11.7);
        vec2 rd = vec2((buv.x - cx) * img_a, (buv.y - cy) * 2.45);
        float dist = length(rd);
        float radius = r_clock * 0.30;
        float ring = sin((dist - radius) * 78.0) * exp(-abs(dist - radius) * 26.0);
        float env = (1.0 - r_clock) * smoothstep(0.0, 0.08, r_clock);
        wave += ring * env * (0.42 + 0.85 * k + 0.42 * u_fast.y);
    }
    return wave;
}

// Irregular faceted crystalline ice floe SDF.
float ice_slab_sdf(vec2 q, float seed, float radius) {
    float a = polar_angle(q);
    float sides = 5.0 + floor(hash11(seed * 7.3) * 3.0);
    float seg = TAU / sides;
    float poly = cos(floor(0.5 + a / seg) * seg - a) * length(q);
    float facet = 0.88 + 0.12 * sin(a * 3.0 + seed * 9.1) + 0.06 * cos(a * 5.0 - seed * 4.7);
    return poly - radius * facet;
}

// Natural 3D-extruded drifting translucent winter ice blocks floating inside the pond.
void eval_ice_blocks(
    vec2 buv,
    float img_a,
    float pond_mask,
    float t,
    float e,
    float k,
    out float ice_top,
    out float ice_side,
    out float ice_rim,
    out float ice_shadow,
    out vec2 ice_uv
) {
    ice_top = 0.0;
    ice_side = 0.0;
    ice_rim = 0.0;
    ice_shadow = 0.0;
    ice_uv = vec2(0.0);
    if (pond_mask < 0.05) {
        return;
    }
    const vec4 FLOES[7] = vec4[7](
        vec4(0.32, 0.14, 0.044, 1.1),
        vec4(0.54, 0.10, 0.050, 2.3),
        vec4(0.67, 0.21, 0.036, 3.7),
        vec4(0.41, 0.25, 0.032, 5.1),
        vec4(0.24, 0.22, 0.030, 6.4),
        vec4(0.58, 0.30, 0.024, 7.9),
        vec4(0.77, 0.16, 0.034, 10.6)
    );
    for (int i = 0; i < 7; i++) {
        vec4 fl = FLOES[i];
        float seed = fl.w;
        float bob = sin(t * (0.95 + 0.25 * hash11(seed)) + seed * 3.1)
            * (0.003 + 0.004 * u_slow.x + 0.003 * k);
        float drift_x = sin(t * (0.13 + 0.035 * hash11(seed + 1.0)) + seed * 2.0) * 0.040;
        float drift_y = cos(t * (0.10 + 0.03 * hash11(seed + 2.0)) + seed * 1.4) * 0.015 + bob;
        vec2 center = fl.xy + vec2(drift_x, drift_y);

        // Top face and slightly lowered underside face create a realistic 3D ice-slab thickness!
        vec2 d_top = vec2((buv.x - center.x) * img_a, (buv.y - center.y) * 2.65);
        float thick = mix(0.0055, 0.0022, clamp(center.y / 0.35, 0.0, 1.0));
        vec2 d_bot = vec2((buv.x - center.x) * img_a, (buv.y - (center.y - thick)) * 2.65);

        float ang = sin(t * 0.16 + seed * 4.3) * 0.32 + seed;
        mat2 rm = rot(ang);
        float rad = fl.z * (1.0 + 0.035 * k);
        float sdf_top = ice_slab_sdf(rm * d_top, seed, rad);
        float sdf_bot = ice_slab_sdf(rm * d_bot, seed, rad * 1.02);

        float top_c = fade_out(-0.0032, 0.0032, sdf_top);
        float bot_c = fade_out(-0.0030, 0.0035, sdf_bot);
        float side_c = clamp(bot_c - top_c, 0.0, 1.0);
        float bevel = fade_out(0.0, 0.0085, abs(sdf_top + 0.0025)) * top_c;
        float sh = fade_out(0.0, 0.014, sdf_bot) * (1.0 - max(top_c, side_c));
        ice_shadow = max(ice_shadow, sh);
        if (max(top_c, side_c) > max(ice_top, ice_side)) {
            ice_top = top_c;
            ice_side = side_c;
            ice_rim = bevel;
            ice_uv = (rm * d_top) / max(rad, 0.005);
        }
    }
    float open_water = smoothstep(0.28, 0.74, pond_mask);
    ice_top *= open_water;
    ice_side *= open_water;
    ice_rim *= open_water;
    ice_shadow *= open_water;
}

vec3 scene() {
    vec2 buv = backdrop_uv(v_uv);
    float img_a = backdrop_aspect();
    vec4 zmask = texture(u_scene_mask, buv);
    float t = u_time;

    // 1. Breathing warm paper lamplight emitters (shoji doors, chochin & stone lanterns).
    float lamp_power = paper_lamp_breath(buv, t, energy(), kick());
    vec3 lamp_col = mix(vec3(1.0, 0.48, 0.12), vec3(1.0, 0.76, 0.34), clamp(lamp_power * 0.45, 0.0, 1.0));
    vec3 lamps = lamp_col * zmask.g * lamp_power * 1.10;

    // 2. Quiet twinkling winter stars & subtle crescent-moon atmospheric halo in sky (zmask.a).
    vec3 sky_glow = vec3(0.0);
    if (zmask.a > 0.01) {
        vec2 sp = vec2(buv.x * img_a, buv.y);
        vec2 g = sp * 58.0;
        vec2 id = floor(g);
        vec2 f = fract(g) - 0.5 - (hash22(id + 7.1) - 0.5) * 0.7;
        float h = hash21(id + vec2(19.3, 41.7));
        float tw = 0.55 + 0.45 * sin(t * (1.8 + 2.2 * h) + h * 60.0);
        float star = step(0.956, h) * fade_out(0.0, 0.075, length(f)) * tw;
        vec2 moon_d = vec2((buv.x - 0.543) * img_a, buv.y - 0.778);
        float moon_halo = exp(-length(moon_d) * 11.5) * (0.14 + 0.16 * u_slow.z);
        sky_glow = (vec3(0.80, 0.90, 1.0) * star * (0.50 + 0.80 * u_fast.w)
            + vec3(0.52, 0.68, 0.92) * moon_halo) * zmask.a;
    }

    vec3 fresh = lamps + sky_glow;
    return mix(fresh, max(fresh, prev_at(scene_pos(), 0.74)), keep(0.42));
}

vec3 comp() {
    vec2 buv = backdrop_uv(v_uv);
    float img_a = backdrop_aspect();
    vec4 zmask = texture(u_scene_mask, buv);
    float pond = zmask.r;
    float t = u_time;
    float e = energy();
    float k = kick();

    vec3 land_srgb = texture(u_backdrop, buv).rgb;
    vec3 col = pow(max(land_srgb, 0.0), vec3(2.2)) * 0.90;

    // Warm paper lamplight breathing on shoji doors, paper lanterns, and nearby snow eaves.
    float breath = paper_lamp_breath(buv, t, e, k);
    vec3 lamp_tint = mix(vec3(1.0, 0.46, 0.12), vec3(1.0, 0.78, 0.36), clamp(breath * 0.42, 0.0, 1.0));
    col += lamp_tint * zmask.g * (0.20 + 0.62 * breath);
    col += vec3(1.0, 0.56, 0.18) * zmask.b * (0.04 + 0.24 * breath) * (0.35 + 0.65 * luma(land_srgb));

    // Real-time animated pond water waves, beat ripples, reflections, and 3D ice blocks.
    if (pond > 0.002) {
        float eps = 0.0055;
        float h0 = pond_wave_height(buv, img_a, t, e, k);
        float hx = pond_wave_height(buv + vec2(eps, 0.0), img_a, t, e, k);
        float hy = pond_wave_height(buv + vec2(0.0, eps), img_a, t, e, k);
        vec2 wave_n = vec2(h0 - hx, h0 - hy);

        float wave_amp = (0.011 + 0.012 * e + 0.007 * k) * mix(1.0, 0.42, clamp(buv.y / 0.46, 0.0, 1.0));
        vec2 water_uv = clamp(buv + wave_n * wave_amp, vec2(0.002), vec2(0.998));
        float sample_pond = textureLod(u_scene_mask, water_uv, 0.0).r;
        vec2 safe_uv = mix(buv, water_uv, smoothstep(0.15, 0.65, sample_pond));

        vec3 water_srgb = textureLod(u_backdrop, safe_uv, 0.0).rgb;
        vec3 water_lin = pow(max(water_srgb, 0.0), vec3(2.2)) * 0.92;

        // Warm lantern reflections undulating across moving wave crests.
        float warm_ref = clamp((water_srgb.r - water_srgb.b * 1.30) * 2.4, 0.0, 1.0);
        float crest = clamp(wave_n.y * 5.0 + h0 * 0.28, 0.0, 1.0);
        water_lin += vec3(1.0, 0.54, 0.16) * warm_ref * (0.14 + 0.54 * e + 0.24 * k) * (0.70 + 0.65 * crest);
        // Silky moonlit wave-crest sheen (smooth and understated, no blotchy specular squares).
        float ripple_sheen = pow(clamp(wave_n.y * 2.2 + 0.15, 0.0, 1.0), 4.0);
        water_lin += vec3(0.42, 0.60, 0.82) * ripple_sheen * (0.08 + 0.18 * u_slow.z + 0.12 * e);

        // Drifting, gently bobbing 3D translucent snow-dusted winter ice blocks!
        float ice_top;
        float ice_side;
        float ice_rim;
        float ice_shadow;
        vec2 ice_uv;
        eval_ice_blocks(buv, img_a, pond, t, e, k, ice_top, ice_side, ice_rim, ice_shadow, ice_uv);

        water_lin *= 1.0 - ice_shadow * 0.42;
        if (ice_top > 0.001 || ice_side > 0.001) {
            float frost = vnoise(ice_uv * 5.5 + vec2(3.1, 7.4));
            float crack = fade_out(0.0, 0.06, abs(vnoise(ice_uv * 11.0 + vec2(9.2, 1.7)) - 0.5));
            // Translucent frosted pale-blue/snowy top face picking up warm lantern & moonlight.
            float warm_near = smoothstep(0.10, 0.42, abs(buv.x - 0.50));
            vec3 top_snow = mix(vec3(0.18, 0.28, 0.40), vec3(0.46, 0.58, 0.72), 0.35 + 0.55 * frost);
            top_snow = mix(top_snow, top_snow + vec3(0.24, 0.14, 0.05) * (0.4 + 0.6 * e), warm_near * 0.65);
            vec3 top_col = mix(water_lin * 0.52 + vec3(0.04, 0.10, 0.16), top_snow, 0.62)
                + vec3(0.32, 0.46, 0.62) * (ice_rim * 0.32 + crack * 0.18);
            // Darker glassy ice vertical edge wall giving tangible 3D block thickness.
            vec3 side_col = vec3(0.05, 0.13, 0.21) + vec3(0.14, 0.26, 0.38) * (0.3 + 0.4 * frost);
            water_lin = mix(water_lin, side_col, ice_side * 0.90);
            water_lin = mix(water_lin, top_col, ice_top * 0.84);
        }

        // Delicate low-lying winter pond mist breathing slowly with ambient pads.
        float mist_n = vnoise(vec2(buv.x * 5.2 + t * 0.04, buv.y * 14.0 - t * 0.02));
        float mist = smoothstep(0.38, 0.88, mist_n) * smoothstep(0.05, 0.38, buv.y) * (0.03 + 0.09 * u_slow.z);
        water_lin += vec3(0.36, 0.48, 0.64) * mist;

        col = mix(col, water_lin, pond);
    }

    vec3 glow = bloom(v_uv);
    col += img(v_uv) * 0.40 + glow * 0.56;

    // Delicate 4-layer tranquil mid-winter snowfall, tinted warm amber near paper lanterns.
    float snow = winter_snowfall(scene_pos(), t, e, k, 0.16, 0.20, vec2(53.0, 29.0));
    vec3 flake_col = mix(
        vec3(0.76, 0.86, 0.98),
        vec3(1.0, 0.80, 0.46),
        clamp(zmask.b * 0.95 + luma(glow) * 1.2, 0.0, 1.0)
    );
    col += flake_col * snow * 0.50;

    return soft_hdr(col) * mix(1.0, vignette(v_uv), 0.34);
}
"#;
