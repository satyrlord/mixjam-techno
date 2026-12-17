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
    float shimmer = 0.85 + 0.48 * pow(ray2, 3.0) * (0.35 + 0.55 * u_slow.z + 0.65 * u_slow.w + 0.18 * u_fast.w + 0.16 * k);

    float h_norm = clamp(dy / max(height * 1.5, 0.08), 0.0, 1.0);
    vec3 emerald = vec3(0.06, 1.00, 0.50);
    vec3 cyan = vec3(0.05, 0.82, 0.98);
    vec3 violet = vec3(0.54, 0.18, 0.96);
    vec3 magenta = vec3(0.96, 0.20, 0.62);
    vec3 low_col = mix(emerald, cyan, smoothstep(0.12, 0.55, h_norm) * (0.45 + 0.55 * u_slow.y));
    vec3 tip_col = mix(violet, magenta, clamp(u_slow.z * 0.65 + u_slow.w * 0.55 + u_fast.w * 0.20 + 0.20 * idx, 0.0, 1.0));
    vec3 col = mix(low_col, tip_col, smoothstep(0.36, 0.88, h_norm));

    float power = (0.56 + 0.90 * e + 0.62 * spec + 0.22 * u_slow.z + 0.18 * k) * (1.0 - 0.16 * idx);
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
    vec2 p_sky = depth_plane_pos(p, -0.92);
    vec2 uv_sky = to_uv(p_sky);
    float t = u_time;
    float e = energy();
    float k = kick();

    // Subtle upward solar-wind shimmer trail; never blurs the static forest in comp().
    vec3 trail = prev_at(p - vec2(0.0, 0.0014 * u_frame_scale), 0.76);

    vec3 aur = vec3(0.0);
    for (int i = 0; i < 3; i++) {
        aur += aurora_ribbon(uv_sky, p_sky, t, float(i), e, k);
    }

    float stars = arctic_stars(p_sky, t, 0.55 * u_slow.w + 0.45 * u_fast.w) * smoothstep(0.42, 0.58, v_uv.y);
    float star_mask = exp(-luma(aur) * 1.25);
    vec3 star_col = vec3(0.84, 0.92, 1.0) * stars * star_mask;

    vec3 fresh = aur + star_col + aurora_meteor(p_sky, t, e);
    return mix(fresh, max(fresh, trail), keep(0.45));
}

vec3 comp() {
    vec2 uv = v_uv;
    vec2 p = scene_pos();
    vec2 buv = backdrop_uv(uv);
    vec4 surf = surface_map(buv);
    float scene_d = surf.r;
    vec3 nrm = surface_normal(surf);
    float t = u_time;
    float e = energy();

    vec3 bg_srgb = textureLod(u_backdrop, buv, 0.0).rgb;
    vec4 mask = texture(u_scene_mask, buv);
    float sky_m = mask.r;
    float stream_m = mask.g;
    float dist_m = mask.b;
    float rim_m = mask.a;

    vec3 sky_img = img(uv);
    vec3 sky_bloom = bloom(uv);
    vec3 sky_col = vec3(0.002, 0.005, 0.011) + sky_img * 0.96 + sky_bloom * 0.55;

    // Live overhead Aurora Borealis irradiance + normal-mapped snow/spruce relief.
    vec3 aur_local = soft(vec2(uv.x, 0.58), 5.0) * 0.75
        + soft(vec2(uv.x, 0.74), 6.0) * 0.65
        + soft(vec2(uv.x, 0.88), 6.0) * 0.45
        + soft(vec2(0.5, 0.68), 7.0) * 0.45;
    float albedo = luma(pow(max(bg_srgb, 0.0), vec3(2.2)));
    vec3 aur_dir_v = normalize(vec3(0.18 * sin(t * 0.25), 0.72, 0.67));
    float dir_shade = clamp(dot(nrm, aur_dir_v) * 0.58 + 0.42, 0.35, 1.12) * mix(0.65, 1.0, surf.a);
    vec3 aurora_light = vec3(0.010, 0.018, 0.026) + aur_local * (1.95 * dir_shade);
    if (u_gate_light.a > 0.002) {
        vec3 gate_v = vec3((u_cam_gate - buv) * vec2(backdrop_aspect(), 1.0), 0.24);
        float g_dist = length(gate_v);
        float g_diff = clamp(dot(nrm, gate_v / max(g_dist, 1e-4)) * 0.65 + 0.35, 0.0, 1.0);
        aurora_light += u_gate_light.rgb * (u_gate_light.a * g_diff * exp(-g_dist * 4.2) * 0.85 * surf.a);
    }
    vec3 forest_col = aurora_light * (albedo * 1.55);

    // Distant Arctic peaks & valley haze pick up soft translucent aurora scatter.
    forest_col += aur_local * dist_m * (0.04 + 0.14 * albedo);
    // Delicate aurora atmospheric light-wrap rimming the snow-laden upper spruce tips.
    forest_col += sky_bloom * rim_m * (0.14 + 0.24 * albedo);

    // 3-slice depth-occluded polar mist drifting behind trees and along snowy banks.
    forest_col += depth_sliced_mist(
        p,
        buv,
        scene_d,
        dist_m,
        t,
        e,
        aur_local * 0.85 + vec3(0.02, 0.05, 0.08),
        aur_local * 0.75 + vec3(0.03, 0.06, 0.10),
        0.18,
        0.10,
        0.14
    );

    // Static microscopic diamond-dust ice crystals glinting on snowbanks under the aurora.
    vec2 sc = floor(buv * u_backdrop_size * 0.25);
    float sid = hash21(sc);
    float sparkle = step(0.9965, sid) * pow(0.5 + 0.5 * sin(t * 2.0 + sid * 90.0), 4.0);
    forest_col += (aur_local + vec3(0.03)) * sparkle * smoothstep(0.08, 0.35, albedo)
        * (0.42 + 0.55 * u_slow.w + 0.35 * u_fast.w);

    // Calm nocturnal mountain lake gently rippling the reflected mountains and live Aurora curtains.
    if (stream_m > 0.002) {
        float lake_p = mix(1.0, 2.8, clamp(buv.y / 0.26, 0.0, 1.0));
        vec2 wp = vec2((buv.x - 0.5) * backdrop_aspect(), buv.y * 1.45) * lake_p;
        float w1 = sin(wp.x * 9.5 + wp.y * 18.0 - t * 1.48) * 0.45;
        float w2 = sin(wp.x * 15.0 - wp.y * 13.0 + t * 1.15) * 0.30;
        float w3 = (vnoise(wp * 4.2 + vec2(t * 0.40, -t * 0.28)) - 0.5) * 0.50;
        vec2 rip = vec2(
            cos(wp.x * 9.5 + wp.y * 18.0 - t * 1.48) * 0.5 + (w2 + w3) * 0.5,
            sin(wp.y * 24.0 - t * 1.75 + w1 * 1.4) * 0.6 + w3 * 0.4
        ) * (0.0044 + 0.0040 * e) * stream_m;
        vec2 lake_uv = clamp(buv + rip * vec2(1.4, 0.85), vec2(0.002), vec2(0.998));
        float safe_m = smoothstep(0.10, 0.55, textureLod(u_scene_mask, lake_uv, 0.0).g);
        vec2 safe_lake_uv = mix(buv, lake_uv, safe_m);
        float lake_albedo = luma(pow(max(textureLod(u_backdrop, safe_lake_uv, 0.0).rgb, 0.0), vec3(2.2)));
        vec3 lake_base = aurora_light * (lake_albedo * 1.50);

        vec2 ref_uv = vec2(
            clamp(uv.x + (0.5 - uv.x) * 0.08 + rip.x * 3.8, 0.01, 0.99),
            clamp(0.50 + (0.28 - buv.y) * 1.65 + rip.y * 2.4, 0.46, 0.97)
        );
        vec3 ref_aur = img(ref_uv) * 0.58 + bloom(ref_uv) * 0.56;
        float fresnel = mix(0.60, 0.95, clamp(buv.y / 0.27, 0.0, 1.0));
        float glint = pow(clamp(rip.y * 260.0 + 0.15, 0.0, 1.0), 3.2) * (0.08 + 0.14 * u_slow.w);
        vec3 portal_ref = portal_water_reflection(buv, stream_m, vec2(w1 + w2, w3 + w1) * 0.4, t, e);
        vec3 ice_col = lake_base * 0.56
            + ref_aur * fresnel * (0.54 + 0.64 * (1.0 - lake_albedo))
            + (aur_local + vec3(0.04, 0.10, 0.12)) * glint
            + portal_ref * 0.75;
        forest_col = mix(forest_col, ice_col, stream_m);
    }

    vec3 col = mix(forest_col, sky_col, sky_m);

    // 3-tier Z-depth snowfall: Far occluded behind treeline, Mid at portal, Near soft bokeh.
    vec3 snow_tiers = depth_snow_layers(p, scene_d, t, e, u_parallax.w, 0.26, 0.22, vec2(37.0, 71.0));
    vec3 aur_dir = normalize(aur_local + vec3(0.06, 0.14, 0.14));
    vec3 far_tint = mix(vec3(0.32, 0.48, 0.62), aur_dir, 0.55);
    vec3 mid_tint = mix(vec3(0.42, 0.62, 0.70), aur_dir, 0.78);
    vec3 near_tint = mix(vec3(0.56, 0.78, 0.86), aur_dir, 0.72);
    float flake_lum = 0.24 + 0.92 * clamp(luma(aur_local) * 1.6, 0.0, 1.2);
    col += (far_tint * snow_tiers.x * 0.75 + mid_tint * snow_tiers.y + near_tint * snow_tiers.z * 0.85)
        * flake_lum;

    return soft_hdr(col * 1.15) * mix(1.0, vignette(uv), 0.38);
}
"#;

/// Snowy Alpine lakeside village (Hallstatt-style) with drifting mountain mist,
/// calm rippling lakeside water, warm breathing village windows, and 3-tier snowfall.
pub(super) const OLD_TOWN_BODY: &str = r#"
float old_town_fbm(vec2 p) {
    float sum = 0.0;
    float amp = 0.5;
    for (int i = 0; i < 4; i++) {
        sum += amp * vnoise(p);
        p = rot(0.54) * p * 2.02 + vec2(11.7, 6.3);
        amp *= 0.5;
    }
    return sum;
}

float old_town_lake_h(vec2 buv, float img_a, float t, float e) {
    float persp = mix(1.0, 2.6, clamp(buv.y * 2.4, 0.0, 1.0));
    vec2 wp = vec2((buv.x - 0.35) * img_a, buv.y * 1.55) * persp;
    float w1 = sin(wp.x * 10.0 + wp.y * 16.0 - t * 1.48) * 0.44;
    float w2 = sin(wp.x * 16.0 - wp.y * 12.0 + t * 1.15) * 0.28;
    float w3 = (vnoise(wp * 4.2 + vec2(t * 0.42, -t * 0.30)) - 0.5) * 0.46;
    return (w1 + w2 + w3) * (0.50 + 0.46 * e);
}

vec3 scene() {
    vec2 p = scene_pos();
    vec2 buv = backdrop_uv(v_uv);
    vec4 mask = texture(u_scene_mask, buv);
    float scene_d = scene_depth(buv);
    float t = u_time;
    float e = energy();
    float k = kick();

    // Independent per-window hearth flicker across alpine village windows (mask.b).
    float glow_w = window_hearth_glow(buv, mask.b, vec2(58.0, 34.0), t, e, k);
    vec3 warm_win = mix(vec3(1.0, 0.68, 0.26), vec3(1.0, 0.88, 0.58), 0.45 + 0.35 * sin(t * 1.2 + buv.x * 16.0))
        * glow_w * 0.95;

    // Subtle alpine snow-dust motes drifting across the village and mountain valley.
    vec3 motes = depth_motes_far_mid(
        p,
        scene_d,
        t,
        e,
        vec3(0.86, 0.92, 1.0),
        vec3(1.0, 0.86, 0.58),
        29.4
    ) * 0.22;

    vec3 fresh = warm_win + motes;
    return mix(fresh, max(fresh, prev_at(p, 0.72)), keep(0.40));
}

vec3 comp() {
    vec2 uv = v_uv;
    vec2 p = scene_pos();
    vec2 buv = backdrop_uv(uv);
    float img_a = backdrop_aspect();
    vec4 surf = surface_map(buv);
    float scene_d = surf.r;
    vec3 bg_srgb = textureLod(u_backdrop, buv, 0.0).rgb;
    vec4 mask = texture(u_scene_mask, buv);
    float t = u_time;
    float e = energy();
    float k = kick();

    // Calm rippling alpine lake water on the left shoreline and harbor front (mask.g).
    float water = mask.g;
    vec3 lake_glint = vec3(0.0);
    if (water > 0.005) {
        float eps = 0.0055;
        float h0 = old_town_lake_h(buv, img_a, t, e);
        float hx = old_town_lake_h(buv + vec2(eps, 0.0), img_a, t, e);
        float hy = old_town_lake_h(buv + vec2(0.0, eps), img_a, t, e);
        vec2 wn = vec2(h0 - hx, h0 - hy);
        float amp = (0.0066 + 0.0058 * e) * water;
        vec2 w_uv = clamp(buv + wn * amp, vec2(0.002), vec2(0.998));
        float dst_w = textureLod(u_scene_mask, w_uv, 0.0).g;
        vec2 safe_uv = mix(buv, w_uv, smoothstep(0.12, 0.58, dst_w));
        // The green channel extends above the far bank on the left.
        vec3 rain = rain_mirror(buv, water * fade_out(0.17, 0.19, buv.y), 1, safe_uv);
        vec3 water_srgb = textureLod(u_backdrop, safe_uv, 0.0).rgb;
        bg_srgb = mix(bg_srgb, water_srgb, water);
        float crest = pow(clamp(wn.y * 1.85 + h0 * 0.14, 0.0, 1.0), 3.0);
        lake_glint = rain + vec3(0.76, 0.86, 0.96) * crest * water * (0.14 + 0.24 * e + 0.16 * u_slow.w)
            + portal_water_reflection(buv, water, wn, t, e);
    }

    vec3 bg_lin = pow(max(bg_srgb, 0.0), vec3(2.2));
    float upper_sky = fade_out(0.03, 0.10, scene_d);
    bg_lin = relight_2d(buv, bg_lin, surf, upper_sky, t, e, k, vec3(0.78, 0.88, 1.0), 0.12, 0.18);
    vec3 glow = bloom(uv);

    // 3-slice depth-occluded alpine winter mist gliding behind spire/houses and over the harbor.
    vec3 mist_col = depth_sliced_mist(
        p,
        buv,
        scene_d,
        mask.r,
        t,
        e,
        vec3(0.76, 0.84, 0.94),
        vec3(0.84, 0.88, 0.95),
        0.20,
        0.12,
        0.16
    );

    // Depth-occluded crepuscular shafts breaking past the Alpine spire & rooftops.
    float rays = volumetric_god_rays(buv, vec2(0.76, 0.94), t, e, 0.58);
    vec3 ray_col = vec3(0.90, 0.95, 1.0) * (rays * 0.34);

    // Smooth hearth lift across village facades (mask.b).
    float warm_w = window_hearth_glow(buv, mask.b, vec2(58.0, 34.0), t, e, k);
    vec3 village_warm = vec3(1.0, 0.72, 0.32) * (warm_w * 0.72);

    vec3 add_lin = img(uv) * 0.65 + glow * 0.44 + lake_glint + mist_col + ray_col + village_warm;

    // 3-tier Z-depth Alpine snowfall: Far occluded behind spire/houses, Mid around archway, Near bokeh.
    vec3 snow_tiers = depth_snow_layers(p, scene_d, t, e, u_parallax.w, 0.28, 0.24, vec2(43.0, 67.0));
    vec3 cool_flake = vec3(0.84, 0.90, 0.98);
    vec3 warm_flake = mix(cool_flake, vec3(1.0, 0.90, 0.70), clamp(mask.a * 0.45 + luma(glow) * 0.7, 0.0, 0.65));
    add_lin += cool_flake * snow_tiers.x * 0.34
        + warm_flake * snow_tiers.y * 0.52
        + warm_flake * snow_tiers.z * 0.44;

    vec3 add_rolled = add_lin / (vec3(1.0) + max(add_lin, vec3(0.0)) * 0.60);
    vec3 merged = bg_lin + add_rolled;
    merged = merged / (vec3(1.0) + max(merged - 0.92, vec3(0.0)) * 0.42);
    return pow(clamp(merged, 0.0, 1.0), vec3(1.0 / 2.2)) * mix(1.0, vignette(uv), 0.24);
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
    vec2 rd = vec2((buv.x - u_cam_gate.x) * img_a, (buv.y - 0.352) * 2.5);
    float dist = length(rd);
    float ring = sin(dist * 32.0 - t * 3.4) * exp(-dist * 3.4) * (0.18 + 0.28 * e + 0.18 * k);
    return flow + ring;
}

// Sweeping 2D skyline searchlights anchored behind silhouettes in the night sky.
vec3 skyline_searchlights(vec2 sp, float img_a, float sky_m, float t, float e, float k) {
    if (sky_m < 0.01) {
        return vec3(0.0);
    }
    vec3 acc = vec3(0.0);
    for (int i = 0; i < 3; i++) {
        float fi = float(i);
        vec2 org = vec2((0.20 + 0.30 * fi) * img_a, 0.43);
        vec2 dv = sp - org;
        if (dv.y <= 0.0) {
            continue;
        }
        float tilt = 0.34 * sin(t * (0.85 + 0.28 * fi) + fi * 2.1) + (fi - 1.0) * 0.18;
        vec2 dir = normalize(vec2(tilt, 1.0));
        float along = max(dot(dv, dir), 0.0);
        float perp = abs(dv.x * dir.y - dv.y * dir.x);
        float width = 0.012 + along * 0.085;
        float cone = exp(-(perp * perp) / (2.0 * width * width)) * exp(-along * 1.85);
        vec3 col = (i == 1) ? vec3(0.32, 0.92, 1.0) : vec3(1.0, 0.76, 0.42);
        acc += col * cone * (0.22 + 0.36 * e + 0.22 * k);
    }
    return acc * sky_m;
}

vec3 scene() {
    vec2 buv = backdrop_uv(v_uv);
    float sky = texture(u_scene_mask, buv).r;
    float img_a = backdrop_aspect();
    vec2 sp = vec2(buv.x * img_a, buv.y);
    float t = u_time;
    float e = energy();
    float k = kick();

    // Gravity-drooping incandescent trails strictly for the fireworks buffer in sky.
    vec3 trail = prev_at(scene_pos() + vec2(0.0, 0.0012 * u_frame_scale), 0.87) * sky;
    vec3 fw = skyline_searchlights(sp, img_a, sky, t, e, k) * 0.48;
    for (int i = 0; i < 8; i++) {
        fw += firework_slot(sp, img_a, t, float(i), e, k);
    }
    return trail + fw * sky;
}

vec3 comp() {
    vec2 buv = backdrop_uv(v_uv);
    float img_a = backdrop_aspect();
    vec3 bg_srgb = textureLod(u_backdrop, buv, 0.0).rgb;
    vec4 surf = surface_map(buv);
    vec4 mask = texture(u_scene_mask, buv);
    float t = u_time;
    float e = energy();
    float k = kick();

    // Crisp 3D-projected luminous drone swarm hovering in the night sky (mask.r).
    vec3 drones = drone_swarm(vec2(buv.x * img_a, buv.y), img_a, mask.r, t, e, k);

    // Dynamic 2D normal-mapped bounce from overhead fireworks, drones, and cyan Realm Gate.
    vec3 sky_bounce = soft(vec2(v_uv.x, 0.72), 6.0) * 1.15 + vec3(0.05, 0.11, 0.22);
    vec3 city_lin = relight_2d(
        buv,
        pow(max(bg_srgb, 0.0), vec3(2.2)),
        surf,
        mask.r,
        t,
        e,
        k,
        sky_bounce,
        0.36,
        0.0
    );

    // Smooth skyscraper window & crown shimmer (mask.b).
    float win_tw = window_hearth_glow(buv, mask.b, vec2(74.0, 42.0), t, e, k);
    vec3 win_twinkle = bg_srgb * win_tw * 0.68;

    // Clean 4K skyline + vivid fireworks + 3D drone swarm + tight sky bloom.
    vec3 col = city_lin
        + win_twinkle
        + (img(v_uv) + drones) * mask.r
        + bloom(v_uv) * (0.48 * mask.r);

    // Real-time animated harbor water ripples + mirrored fireworks, drone & portal reflections (mask.a).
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
        vec3 rain = rain_mirror(buv, water, 3, safe_uv);

        vec3 water_srgb = textureLod(u_backdrop, safe_uv, 0.0).rgb;
        vec3 water_lin = rain + pow(max(water_srgb, 0.0), vec3(2.2));

        // Mirror-reflect the live fireworks, searchlights, and 3D drone swarm across the river.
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
        water_lin += (fw_ref + drone_ref) * shimmer * dist_fade * 0.78
            + portal_water_reflection(buv, water, wave_n, t, e) * 0.85;

        // Silky wave-crest highlights picking up the harbor neon glow.
        float crest = pow(clamp(wave_n.y * 3.4 + 0.12, 0.0, 1.0), 3.2);
        vec3 glint_col = mix(vec3(0.32, 0.62, 0.95), vec3(1.0, 0.72, 0.36), smoothstep(0.15, 0.85, water_srgb.r - water_srgb.b + 0.5));
        water_lin += glint_col * crest * (0.06 + 0.18 * e + 0.10 * k);

        col = mix(col, water_lin, water);
    }

    // Sparse foreground neon-gold and cyan bokeh drifting softly over the waterfront.
    vec3 city_bokeh = depth_motes_near_bokeh(
        scene_pos(),
        t,
        e,
        u_parallax.w,
        vec3(1.0, 0.76, 0.36),
        vec3(0.36, 0.84, 1.0),
        83.7
    ) * 0.26;
    col += city_bokeh;

    return soft_hdr(col) * mix(1.0, vignette(v_uv), 0.28);
}
"#;

/// Daylight Japanese moss garden with a tranquil koi reflection pond, carved
/// stone toro lantern, dappled maple sunbeams, morning mist, and 3-tier fireflies.
pub(super) const ZEN_VILLAGE_BODY: &str = r#"
float zen_fbm(vec2 p) {
    float sum = 0.0;
    float amp = 0.5;
    for (int i = 0; i < 4; i++) {
        sum += amp * vnoise(p);
        p = rot(0.50) * p * 2.04 + vec2(9.3, 14.1);
        amp *= 0.5;
    }
    return sum;
}

// Serene garden pond ripples with gentle, unhurried concentric water-drop rings.
float zen_pond_height(vec2 buv, float img_a, float t, float e) {
    float persp = mix(1.0, 2.6, clamp(buv.y * 2.5, 0.0, 1.0));
    vec2 wp = vec2((buv.x - 0.5) * img_a, buv.y * 1.45) * persp;
    float w1 = sin(wp.x * 9.5 + wp.y * 6.5 - t * 1.35) * 0.42;
    float w2 = sin(wp.x * 15.0 - wp.y * 11.0 + t * 1.05) * 0.26;
    float w3 = (vnoise(wp * 4.0 + vec2(t * 0.36, -t * 0.26)) - 0.5) * 0.46;
    float wave = (w1 + w2 + w3) * (0.48 + 0.44 * e);

    for (int i = 0; i < 3; i++) {
        float fi = float(i);
        float clk = fract(t * 0.26 + fi * 0.333);
        float cyc = floor(t * 0.26 + fi * 0.333);
        float cx = 0.32 + 0.36 * hash11(cyc * 13.7 + fi * 5.3);
        float cy = 0.06 + 0.20 * hash11(cyc * 29.1 + fi * 11.7);
        vec2 rd = vec2((buv.x - cx) * img_a, (buv.y - cy) * 2.4);
        float dist = length(rd);
        float radius = clk * 0.24;
        float ring = sin((dist - radius) * 62.0) * exp(-abs(dist - radius) * 24.0);
        float env = (1.0 - clk) * smoothstep(0.0, 0.10, clk);
        wave += ring * env * (0.28 + 0.32 * u_slow.z);
    }
    return wave;
}

float zen_sunbeams(vec2 buv, float t, float e) {
    return volumetric_god_rays(buv, vec2(0.46, 0.96), t, e, 0.62);
}

vec3 scene() {
    vec2 p = scene_pos();
    vec2 buv = backdrop_uv(v_uv);
    vec4 zmask = texture(u_scene_mask, buv);
    float scene_d = scene_depth(buv);
    float t = u_time;
    float e = energy();

    // 1. Depth-occluded golden sunbeams filtering through the Japanese maple canopy.
    float shafts = zen_sunbeams(buv, t, e) * (zmask.a * 0.85 + zmask.b * 0.25);

    // 2. Warm candle breath inside the stone toro lantern & sparkling brook highlight (zmask.g).
    float lantern_flicker = 0.72 + 0.28 * sin(t * 2.1 + buv.x * 16.0) * cos(t * 1.4 - buv.y * 12.0);
    vec3 lantern = vec3(1.0, 0.78, 0.36) * zmask.g * lantern_flicker * (0.40 + 0.52 * e + 0.28 * u_slow.z);

    // 3. 3-tier Far + Mid sunlit garden fireflies & drifting golden pollen.
    vec3 motes = depth_motes_far_mid(
        p,
        scene_d,
        t,
        e,
        vec3(0.92, 1.0, 0.48),
        vec3(1.0, 0.80, 0.36),
        53.7
    ) * (0.68 - 0.32 * zmask.a);

    vec3 fresh = vec3(1.0, 0.94, 0.68) * shafts * 0.52 + lantern + motes;
    return mix(fresh, max(fresh, prev_at(p + vec2(0.0004, -0.0003) * u_frame_scale, 0.78)), keep(0.42));
}

vec3 comp() {
    vec2 p = scene_pos();
    vec2 buv = backdrop_uv(v_uv);
    float img_a = backdrop_aspect();
    vec4 surf = surface_map(buv);
    vec4 zmask = texture(u_scene_mask, buv);
    float pond = zmask.r;
    float t = u_time;
    float e = energy();
    float k = kick();

    vec3 bg_srgb = textureLod(u_backdrop, buv, 0.0).rgb;
    vec3 pond_glint = vec3(0.0);

    // Serene garden reflection pond ripples preserving the stone lantern and mossy boulders.
    if (pond > 0.005) {
        float eps = 0.0055;
        float h0 = zen_pond_height(buv, img_a, t, e);
        float hx = zen_pond_height(buv + vec2(eps, 0.0), img_a, t, e);
        float hy = zen_pond_height(buv + vec2(0.0, eps), img_a, t, e);
        vec2 wn = vec2(h0 - hx, h0 - hy);
        float amp = (0.0064 + 0.0058 * e) * pond;
        vec2 w_uv = clamp(buv + wn * amp, vec2(0.002), vec2(0.998));
        float dst_p = textureLod(u_scene_mask, w_uv, 0.0).r;
        vec2 safe_uv = mix(buv, w_uv, smoothstep(0.14, 0.60, dst_p));
        vec3 rain = rain_mirror(buv, pond, 0, safe_uv);
        vec3 water_srgb = textureLod(u_backdrop, safe_uv, 0.0).rgb;
        bg_srgb = mix(bg_srgb, water_srgb, pond);
        float crest = pow(clamp(wn.y * 1.9 + h0 * 0.14, 0.0, 1.0), 3.2);
        pond_glint = rain + vec3(0.88, 0.94, 0.76) * crest * pond * (0.14 + 0.26 * e + 0.20 * u_slow.w)
            + portal_water_reflection(buv, pond, wn, t, e);
    }

    vec3 bg_lin = relight_2d(
        buv,
        pow(max(bg_srgb, 0.0), vec3(2.2)),
        surf,
        0.0,
        t,
        e,
        k,
        vec3(1.0, 0.94, 0.72),
        0.18,
        0.22
    );

    // 3-slice depth-occluded garden mist drifting lazily over the pond and stone lantern.
    float mist_band = smoothstep(0.04, 0.24, buv.y) * fade_out(0.46, 0.78, buv.y);
    vec3 mist = depth_sliced_mist(
        p,
        buv,
        surf.r,
        mist_band,
        t,
        e,
        vec3(0.80, 0.90, 0.76),
        vec3(0.86, 0.94, 0.82),
        0.14,
        0.12,
        0.16
    );

    // Subtle sunlit warmth lifting the autumn maple leaves (zmask.b).
    vec3 foliage_glow = vec3(0.95, 0.86, 0.46) * zmask.b * (0.04 + 0.12 * u_slow.z + 0.08 * e);

    // Soft near-lens golden pollen and firefly bokeh passing lazily across the foreground.
    vec3 bokeh = depth_motes_near_bokeh(
        p,
        t,
        e,
        u_parallax.w,
        vec3(0.94, 1.0, 0.56),
        vec3(1.0, 0.82, 0.40),
        71.3
    ) * 0.44;

    vec3 add_lin = img(v_uv) * 0.85 + bloom(v_uv) * 0.42 + pond_glint + mist + foliage_glow + bokeh;
    vec3 add_rolled = add_lin / (vec3(1.0) + max(add_lin, vec3(0.0)) * 0.62);
    vec3 merged = bg_lin + add_rolled;
    merged = merged / (vec3(1.0) + max(merged - 0.92, vec3(0.0)) * 0.42);
    return pow(clamp(merged, 0.0, 1.0), vec3(1.0 / 2.2)) * mix(1.0, vignette(v_uv), 0.18);
}
"#;
