use super::*;

fn sources() -> impl Iterator<Item = (&'static str, String)> {
    (0..voyage::SLOT_COUNT).flat_map(|slot| {
        let name = voyage::preset(slot).name;
        let passes: &[Pass] = if voyage::has_detail(slot) {
            &[Pass::Scene, Pass::Detail, Pass::Comp]
        } else {
            &[Pass::Scene, Pass::Comp]
        };
        passes
            .iter()
            .map(move |&pass| (name, preset_fragment_source(slot, pass)))
    })
}

#[test]
fn expansion_feedback_uses_scene_coordinates_and_includes_realm_dependencies() {
    let mut count = 0;
    for (index, preset) in PRESETS.iter().enumerate() {
        if preset.helpers != expansion_shaders::HELPERS {
            continue;
        }
        count += 1;
        let name = preset.name;
        for pass in [Pass::Scene, Pass::Comp] {
            let source = preset_fragment_source(index, pass);
            let (before, body) = source.split_once(expansion_shaders::HELPERS).expect(name);
            assert!(before.ends_with(realm_shaders::REALM_HELPERS), "{name}");
            // prev_at converts centered scene coordinates to UV internally.
            assert!(body.contains("prev_at(c.p,"), "{name}");
            assert!(!body.contains("prev_at(c.uv,"), "{name}");
        }
    }
    assert_eq!(count, 36);
}

#[test]
fn wide_sweeps_fade_at_both_ends_of_the_cycle() {
    let sweep = expansion_shaders::HELPERS
        .split_once("float exp_sweep(")
        .unwrap()
        .1
        .split('}')
        .next()
        .unwrap();
    assert!(sweep.contains("min(cycle, 1.0 - cycle)"));
    assert!(sweep.contains("mask_w * envelope"));
}

#[test]
fn river_ripples_respect_both_banks_and_reflect_the_live_gate() {
    let helpers = expansion_shaders::HELPERS;
    let river = helpers.split_once("vec3 exp_river(").unwrap().1;
    assert!(river.contains("textureLod(u_scene_mask, uv, 0.0).g"));
    assert!(river.contains("wet * c.m.g"));
    assert!(river.contains("portal_water_reflection"));
    for name in ["Mossy Creek", "Stone Aqueduct", "Canyon Falls"] {
        assert!(PRESETS[preset_index(name)].body.contains("exp_river("));
    }
}

#[test]
fn smoothstep_literal_edges_are_in_ascending_order() {
    for (name, source) in sources() {
        for call in source.split("smoothstep(").skip(1) {
            let mut args = call.split(',');
            let mut number = || args.next()?.trim().parse::<f32>().ok();
            if let (Some(low), Some(high)) = (number(), number()) {
                assert!(low < high, "{name}: smoothstep({low}, {high}, ...)");
            }
        }
    }
}

#[test]
fn cyber_canyon_uses_a_defined_gaussian_on_both_sides_of_the_road() {
    let artery = realm_shaders::CYBER_CANYON_BODY
        .lines()
        .find(|line| line.trim_start().starts_with("float artery ="))
        .expect("Cyber Canyon traffic glow");
    // GLSL pow is undefined for negative bases, even with an exponent of 2.
    assert!(!artery.contains("pow("), "{artery}");
}

#[test]
fn tunnel_angles_use_periodic_noise() {
    for &id in &GATE_CYCLE {
        let preset = &PRESETS[id];
        assert!(
            !preset.body.contains("vnoise("),
            "{} must wrap angular noise around the tunnel",
            preset.name
        );
    }
}

#[test]
fn presets_keep_glsl_reserved_identifiers_available() {
    for (name, source) in sources() {
        for line in source.lines() {
            let code = line.split("//").next().unwrap();
            let words = code.split(|c: char| !c.is_ascii_alphanumeric() && c != '_');
            for word in words {
                assert!(
                    !matches!(
                        word,
                        "active"
                            | "common"
                            | "partition"
                            | "input"
                            | "output"
                            | "filter"
                            | "sample"
                    ),
                    "{name}: {word}"
                );
            }
        }
    }
}

#[test]
fn shared_shader_constants_use_glsl_declarations() {
    for (name, source) in sources() {
        for constant in ["PI", "TAU"] {
            let declaration = format!("const float {constant} = ");
            assert!(
                source.lines().any(|line| line.starts_with(&declaration)),
                "{name}: {constant}"
            );
        }
    }
}

/// The clock already runs faster with the sound. A factor that follows the
/// sound moves all the time that has passed, so the picture jumps.
#[test]
fn nothing_that_follows_the_sound_scales_the_clock() {
    let is_ident_cont = |s: &str| {
        s.chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_')
    };
    let clocks = [
        "u_time",
        "u_travel",
        "u_band_phase.x",
        "u_band_phase.y",
        "u_band_phase.z",
        "u_band_phase.w",
    ];
    for (name, source) in sources() {
        for clock in clocks {
            let tight = format!("{clock}*");
            assert!(!source.contains(&tight), "{name}: {tight}");
            let left_mul = format!("* {clock}");
            let parts: Vec<&str> = source.split(&left_mul).collect();
            for pair in parts.windows(2) {
                if is_ident_cont(pair[1]) {
                    continue;
                }
                let factor = pair[0]
                    .trim_end()
                    .rsplit([' ', '(', ',', '+', '-', '=', '/'])
                    .next()
                    .unwrap();
                assert!(factor.parse::<f32>().is_ok(), "{name}: {factor} * {clock}");
            }
            for after in source.split(&format!("{clock} * ")).skip(1) {
                let factor = match after.strip_prefix('(') {
                    Some(group) => group.split(')').next().unwrap(),
                    None => after.split([' ', ')', ',', ';']).next().unwrap(),
                };
                let sound = factor.contains("u_") || factor.contains("energy");
                assert!(!sound, "{name}: {clock} * {factor}");
                let constant = factor.starts_with(|first: char| first.is_ascii_digit());
                assert!(constant, "{name}: {clock} * {factor}");
            }
        }
    }
}

/// Each preset reads its last frame only through the helpers, which
/// fade it for the frame's length: at 30 FPS a frame keeps what two
/// 60 FPS frames keep, so trails do not grow at a lower rate.
#[test]
fn every_feedback_steps_with_the_frame_length() {
    assert!(SCENE_HEADER.contains("uniform float u_frame_scale;"));
    assert!(SCENE_HEADER.contains("* keep(decay)"));
    for preset in &PRESETS {
        assert!(preset.body.contains("vec3 scene()"), "{}", preset.name);
        assert!(preset.body.contains("vec3 comp()"), "{}", preset.name);
        assert!(
            preset.body.contains("prev_at("),
            "{}: no feedback",
            preset.name
        );
        assert!(!preset.body.contains("u_prev"), "{}", preset.name);
        assert!(
            !preset.body.contains("atan("),
            "{}: use polar_angle(p) so (0, 0) cannot produce NaN",
            preset.name
        );
    }
    for (name, source) in sources() {
        let (_, body) = source.split_once(SCENE_HELPERS).expect(name);
        assert!(!body.contains("u_prev"), "{name}: direct u_prev read");
        assert!(
            !body.contains("atan("),
            "{name}: use polar_angle(p) so (0, 0) cannot produce NaN"
        );
    }
}

/// No pass lights the whole screen at once: the flash is gone, and the
/// kick moves things instead.
#[test]
fn nothing_flashes_and_grain_is_only_on_the_screen() {
    let present = present_fragment_source();
    assert!(present.contains("u_grain"));
    assert!(present.contains("u_fade"));
    assert!(!COMPOSE_FRAG.contains("u_fade"));
    assert!(present.contains("uint hash_u(uint x)"));
    assert!(!present.contains("flash"));
    assert!(!COMPOSE_FRAG.contains("u_grain"));
    assert!(!SCENE_HEADER.contains("u_grain"));
    assert!(!SCENE_HELPERS.contains("u_grain"));
    for (name, source) in sources() {
        assert!(!source.contains("u_flash"), "{name}");
    }
    // Black stays black under the grain.
    assert!(present.contains("smoothstep(0.0, 0.12, luma)"));
}

#[test]
fn each_preset_has_its_own_name_and_shader() {
    assert_eq!(PRESETS.len(), PRESET_COUNT);
    for (index, preset) in PRESETS.iter().enumerate() {
        let scene = preset_fragment_source(index, Pass::Scene);
        let comp = preset_fragment_source(index, Pass::Comp);
        assert!(scene.contains("vec3 c = scene();"));
        assert!(comp.contains("vec3 c = comp();"));
        assert!(
            PRESETS[..index]
                .iter()
                .all(|other| other.name != preset.name && other.body != preset.body)
        );
    }
}

fn preset_index(name: &str) -> usize {
    PRESETS
        .iter()
        .position(|preset| preset.name == name)
        .unwrap_or_else(|| panic!("Missing preset {name}"))
}

#[test]
fn faceted_crystal_uses_the_tribal_mask_without_a_hexagon_emblem() {
    let source = preset_fragment_source(preset_index("Faceted Crystal"), Pass::Scene);
    assert!(source.contains("uniform sampler2D u_mask;"));
    assert!(source.contains("sample_tribal_mask"));
    assert!(!source.contains("sd_round_hex"));
    assert!(!source.contains("sd_capsule"));
}

/// A branch around a mipmapped `texture` call leaves its level undefined,
/// and a straight-alpha mask bleeds its black transparent texels.
#[test]
fn the_tribal_mask_is_sampled_without_a_branch_and_composited_premultiplied() {
    let source = preset_fragment_source(preset_index("Faceted Crystal"), Pass::Scene);
    let sampler = source
        .split("vec4 sample_tribal_mask(")
        .nth(1)
        .and_then(|rest| rest.split("\n}\n").next())
        .unwrap();
    assert!(sampler.contains("texture(u_mask"));
    assert!(!sampler.contains("if"), "{sampler}");
    assert!(!sampler.contains("return vec4(0.0)"), "{sampler}");
    assert!(source.contains("col * (1.0 - mask.a) + min(lift, vec3(mask.a))"));
    assert!(!source.contains("mix(col, clamp(mask_col"));
}

#[test]
fn winter_scenes_and_morph_transition_are_wired() {
    assert_eq!(PRESET_COUNT, 105);
    for (idx, name) in [
        (6, "Aurora"),
        (7, "Old Town"),
        (8, "New Town"),
        (9, "Zen Village"),
        (10, "Stargate Wormhole"),
        (13, "Quantum Aperture"),
        (14, "Citadel"),
        (19, "Cloud Citadel"),
        (21, "Crescent Fjord"),
        (23, "Neon Grove"),
        (27, "Prism Bridge"),
        (30, "Shadow Ruins"),
        (31, "Hyperway"),
        (32, "Cyber Canyon"),
        (33, "Spire Horizon"),
        (91, "Silver Current"),
        (92, "Tidal Silk"),
        (93, "Orbital Dial"),
        (94, "Blue Shoal"),
        (95, "Violet Smoke"),
        (96, "Iris Reflex"),
        (97, "Solar Arc"),
        (98, "Afterglow"),
        (99, "Countercurrent"),
        (100, "Ember Passage"),
        (101, "Rose Window"),
        (102, "Water Dragon"),
        (103, "Sun Flock"),
        (104, "Jade Cyclone"),
    ] {
        assert_eq!(PRESETS[idx].name, name);
    }
    for preset in &PRESETS {
        match preset.kind {
            PresetKind::Landscape => assert!(preset.backdrop.is_some(), "{}", preset.name),
            PresetKind::Gate => assert!(preset.backdrop.is_none(), "{}", preset.name),
        }
    }
    assert!(COMPOSE_FRAG.contains("morph_flow"));
    assert!(!COMPOSE_FRAG.contains("exp(-pow("));
    assert!(COMPOSE_FRAG.contains("inside * smoothstep(0.0, 0.82, lit)"));
    assert!(COMPOSE_FRAG.contains("uniform float u_time;"));
}

#[test]
fn stargate_trip_cycles_cover_all_presets_without_duplicates() {
    let mut seen = [false; PRESET_COUNT];
    for &idx in &GATE_CYCLE {
        assert_eq!(PRESETS[idx].kind, PresetKind::Gate, "{idx}");
        assert!(!seen[idx], "duplicate gate preset {idx}");
        seen[idx] = true;
    }
    for &idx in &LANDSCAPE_CYCLE {
        assert_eq!(PRESETS[idx].kind, PresetKind::Landscape, "{idx}");
        assert!(!seen[idx], "duplicate landscape preset {idx}");
        seen[idx] = true;
    }
    for (idx, preset) in PRESETS.iter().enumerate() {
        let toured = preset.kind == PresetKind::Landscape || GATE_CYCLE.contains(&idx);
        assert_eq!(seen[idx], toured, "{}", preset.name);
    }
    // A trip tunnel travels forward; a still ornament is toured in Abstract & 3D
    // or picked by hand.
    for name in [
        "Mandala Engine",
        "Ink Flow",
        "Harmonograph",
        "Faceted Crystal",
        "Cymatic Seal",
        "Pulsar",
        "Chronoshatter",
        "Flux Gyroscope",
        "Mercurial Knot",
        "Solar Eclipse",
        "Kilonova",
        "Fire Prism",
        "Vital Helix",
        "Chladni Plate",
        "Mercury Singularity",
        "Tidal Silk",
        "Orbital Dial",
        "Blue Shoal",
        "Violet Smoke",
        "Iris Reflex",
        "Solar Arc",
        "Afterglow",
        "Countercurrent",
        "Ember Passage",
        "Rose Window",
        "Sun Flock",
    ] {
        assert!(!GATE_CYCLE.contains(&preset_index(name)), "{name}");
    }
    let mut abstract_seen = [false; PRESET_COUNT];
    for &id in &ABSTRACT_3D_CYCLE {
        assert_eq!(PRESETS[id].kind, PresetKind::Gate, "{id}");
        assert!(!abstract_seen[id], "duplicate abstract preset {id}");
        abstract_seen[id] = true;
    }
    for (idx, preset) in PRESETS.iter().enumerate() {
        assert_eq!(
            abstract_seen[idx],
            preset.kind == PresetKind::Gate,
            "ABSTRACT_3D_CYCLE mismatch for {}",
            preset.name
        );
    }

    // Each landscape belongs to one voyage, in narrative order.
    let mut voyage_seen = [false; PRESET_COUNT];
    for voyage_slice in [
        WILD_EARTH_CYCLE.as_slice(),
        ANCIENT_REALMS_CYCLE.as_slice(),
        ARCTIC_CYCLE.as_slice(),
        NEON_FUTURE_CYCLE.as_slice(),
    ] {
        assert_eq!(
            voyage_slice.len(),
            15,
            "each voyage must hold 15 landscapes"
        );
        let mut prev_pos = None;
        for &id in voyage_slice {
            assert!(!voyage_seen[id], "duplicate preset {id} across voyages");
            voyage_seen[id] = true;
            let pos = LANDSCAPE_CYCLE
                .iter()
                .position(|&entry| entry == id)
                .expect("voyage preset must be in LANDSCAPE_CYCLE");
            if let Some(prev) = prev_pos {
                assert!(pos > prev, "voyage {voyage_slice:?} broke narrative order");
            }
            prev_pos = Some(pos);
        }
    }
    for &id in &LANDSCAPE_CYCLE {
        assert!(voyage_seen[id], "missing landscape {id} from voyages");
    }
}

#[test]
fn voyage_masks_include_high_ids_only_in_their_own_voyage() {
    for (voyage, expected_high) in [
        (
            mixjam_techno::application::options::PartyVoyage::WildEarth,
            79_usize,
        ),
        (
            mixjam_techno::application::options::PartyVoyage::AncientRealms,
            83_usize,
        ),
        (
            mixjam_techno::application::options::PartyVoyage::Arctic,
            87_usize,
        ),
        (
            mixjam_techno::application::options::PartyVoyage::NeonFuture,
            91_usize,
        ),
    ] {
        let mask = voyage_excluded_mask(voyage);
        assert_eq!(
            mask & (1_u128 << expected_high),
            0,
            "{voyage:?} must include high ID {expected_high}"
        );
        for other_high in [79, 83, 87, 91] {
            if other_high != expected_high {
                assert_ne!(
                    mask & (1_u128 << other_high),
                    0,
                    "{voyage:?} must exclude other voyage's high ID {other_high}"
                );
            }
        }
    }
}

#[test]
fn all_landscapes_have_bounded_realm_gates_and_compose_has_portal_uniforms() {
    for preset in &PRESETS {
        match preset.kind {
            PresetKind::Landscape => {
                let gate = preset.gate.expect(preset.name);
                assert!(
                    (0.05..=0.95).contains(&gate.uv[0]) && (0.05..=0.95).contains(&gate.uv[1]),
                    "{}: uv out of range {:?}",
                    preset.name,
                    gate.uv
                );
                let [half_width, half_height] = gate.half;
                // Natural rock and ice openings can span more than a doorway.
                let (max_width, max_height) = match preset.name {
                    "Corona Arch" => (0.165, 0.195),
                    "Glacial Vault" => (0.105, 0.16),
                    _ => (0.09, 0.16),
                };
                assert!(
                    (0.01..=max_width).contains(&half_width)
                        && (half_width..=max_height).contains(&half_height),
                    "{}: opening out of range {:?}",
                    preset.name,
                    gate.half
                );
                assert!(
                    gate.round.iter().all(|share| (0.0..=1.0).contains(share)),
                    "{}: rounding out of range {:?}",
                    preset.name,
                    gate.round
                );
                assert!(
                    gate.tilt.is_finite() && gate.tilt.abs() <= std::f32::consts::FRAC_PI_2,
                    "{}: tilt out of range {}",
                    preset.name,
                    gate.tilt
                );
                assert!(
                    gate.color.iter().any(|&c| c > 0.2),
                    "{}: dim gate color {:?}",
                    preset.name,
                    gate.color
                );
            }
            PresetKind::Gate => {
                assert!(preset.gate.is_none(), "{}: unexpected gate", preset.name);
            }
        }
    }
    for sym in [
        "u_gate_a",
        "u_gate_b",
        "u_gate_a_col",
        "u_gate_b_col",
        "u_gate_a_half",
        "u_gate_b_half",
        "u_passage",
        "u_aspect",
        "gate_local",
        "gate_portal_glow",
    ] {
        assert!(COMPOSE_FRAG.contains(sym), "missing {sym}");
    }
    for line in COMPOSE_FRAG.lines() {
        let code = line.split("//").next().unwrap();
        for word in code.split(|c: char| !c.is_ascii_alphanumeric() && c != '_') {
            assert!(
                !matches!(word, "active" | "common" | "partition"),
                "COMPOSE_FRAG reserved word {word}"
            );
        }
    }
}

#[test]
fn all_twenty_four_landscapes_have_surface_maps_and_2d_living_effects() {
    for sym in [
        "u_depth_map",
        "u_parallax",
        "u_gate_light",
        "u_has_depth",
        "surface_map",
        "surface_normal",
        "relight_2d",
        "volumetric_god_rays",
        "depth_sliced_mist",
        "portal_water_reflection",
        "window_hearth_glow",
        "depth_near_bokeh_grid",
    ] {
        assert!(
            SCENE_HEADER.contains(sym) || SCENE_HELPERS.contains(sym),
            "missing {sym} in SCENE_HEADER/SCENE_HELPERS"
        );
    }
    for forbidden in [
        "u_far_layer",
        "u_near_layer",
        "u_has_layers",
        "parallax_uv_stage",
        "stage_depth_raw",
        "parallax_uv_pom",
        "u_far_mask",
    ] {
        assert!(
            !SCENE_HEADER.contains(forbidden) && !SCENE_HELPERS.contains(forbidden),
            "unexpected leftover symbol {forbidden}"
        );
    }
    // Without a surface map the god rays stay unoccluded, as the particle tiers do.
    let rays = SCENE_HELPERS
        .split("float volumetric_god_rays(")
        .nth(1)
        .and_then(|rest| rest.split("\n}\n").next())
        .expect("volumetric_god_rays body");
    assert!(rays.contains("u_has_depth > 0.5"), "{rays}");
    assert!(!rays.contains("textureLod(u_depth_map"), "{rays}");
    for preset in &PRESETS {
        if preset.kind == PresetKind::Landscape {
            let files = preset.backdrop.expect("landscape backdrop");
            assert!(files.depth.is_some(), "{} missing surface map", preset.name);
        }
    }
    assert!(PRESETS[6].body.contains("depth_snow_layers"));
    assert!(PRESETS[6].body.contains("portal_water_reflection"));
    assert!(PRESETS[7].body.contains("depth_snow_layers"));
    assert!(PRESETS[7].body.contains("volumetric_god_rays"));
    assert!(PRESETS[7].body.contains("relight_2d"));
    assert!(!PRESETS[7].body.contains("snowflake_topper"));
    assert!(!PRESETS[7].body.contains("tree_lights"));
    assert!(PRESETS[8].body.contains("skyline_searchlights"));
    assert!(!PRESETS[9].body.contains("eval_ice_blocks"));
    assert!(!PRESETS[9].body.contains("winter_snowfall"));
    assert!(PRESETS[9].body.contains("depth_motes_far_mid"));
    assert!(PRESETS[15].body.contains("realm_comp_2d"));
    assert!(PRESETS[17].body.contains("realm_comp_2d"));
    assert_eq!(PRESETS[24].name, "Sunset Drive");
    assert!(PRESETS[24].body.contains("sunset_traffic"));
    assert!(PRESETS[26].body.contains("realm_calm_water_pass"));
    assert!(realm_shaders::REALM_HELPERS.contains("relight_2d"));
    assert!(realm_shaders::REALM_HELPERS.contains("volumetric_god_rays"));
    assert!(realm_shaders::REALM_HELPERS.contains("depth_sliced_mist"));
    assert!(realm_shaders::REALM_HELPERS.contains("portal_water_reflection"));
    for helper_name in ["depth_rising_embers(", "depth_snow_layers("] {
        let body = SCENE_HELPERS
            .split(helper_name)
            .nth(1)
            .and_then(|rest| rest.split("\n}\n").next())
            .expect(helper_name);
        assert!(
            body.contains("depth_near_bokeh_grid("),
            "{helper_name} missing 3x3 near-bokeh helper"
        );
    }
}

#[test]
fn gate_cycle_tunnels_use_energy_scaled_travel_and_split_bands() {
    for sym in [
        "u_travel",
        "u_travel_speed",
        "u_band_energy",
        "u_band_phase",
    ] {
        assert!(SCENE_HEADER.contains(sym), "missing {sym} in SCENE_HEADER");
    }
    assert!(gate_shaders::GATE_HELPERS.contains("gate_warp_zoom"));
    assert!(gate_shaders::GATE_HELPERS.contains("gate_warp_pos"));
    assert!(gate_shaders::GATE_HELPERS.contains("gate_comp_drive"));
    for &idx in &GATE_CYCLE {
        let preset = &PRESETS[idx];
        assert!(preset.helpers.contains("gate_warp_zoom"), "{}", preset.name);
        assert!(
            preset.body.contains("gate_warp_zoom") || preset.body.contains("gate_warp_pos"),
            "{} missing energy-scaled warp helper",
            preset.name
        );
        let combined = format!("{}{}", preset.helpers, preset.body);
        for required in [
            "u_travel",
            "u_travel_speed",
            "u_band_energy",
            "u_band_phase",
            "gate_comp_drive",
        ] {
            assert!(
                preset.body.contains(required) || combined.contains(required),
                "{} missing {required}",
                preset.name
            );
        }
        for direct in [
            "u_travel",
            "u_band_energy",
            "u_band_phase",
            "gate_comp_drive",
        ] {
            assert!(
                preset.body.contains(direct),
                "{} missing direct {direct}",
                preset.name
            );
        }
    }
}

#[test]
fn three_d_exposure_does_not_pulse_on_every_kick() {
    for preset in &PRESETS[54..=75] {
        let (_, comp) = preset.body.split_once("vec3 comp()").unwrap();
        assert!(!comp.contains("kick()"), "{}", preset.name);
    }
}

#[test]
fn laser_haze_squares_signed_distances_without_glsl_pow() {
    let body = PRESETS[preset_index("Crossed Volumetric Lasers")].body;
    let optics = body.split_once("ClMedium cl_optics(").unwrap().1;
    assert!(!optics.split_once('}').unwrap().0.contains("pow("));
}

#[test]
fn three_d_presets_use_glsl_helpers_and_volume_noise_without_wgsl_leftovers() {
    assert!(SCENE_HEADER.contains("uniform sampler3D u_volume_noise;"));
    for name in [
        "Starlight Rush",
        "Tesseract",
        "Kaleidoscope",
        "Singularity",
        "Ball Lightning",
        "Night Rift",
        "Reverberation",
        "Starbirth Nebula",
        "Volumetric Thunderclouds",
        "Crossed Volumetric Lasers",
        "Supernova Light Echo",
        "Water Dragon",
        "Jade Cyclone",
    ] {
        assert!(GATE_CYCLE.contains(&preset_index(name)), "{name}");
    }
    for (idx, preset) in PRESETS.iter().enumerate().take(76).skip(54) {
        assert_eq!(preset.kind, PresetKind::Gate, "{}", preset.name);
        assert!(preset.backdrop.is_none(), "{}", preset.name);
        let scene = preset_fragment_source(idx, Pass::Scene);
        assert!(scene.contains("td_"), "{}", preset.name);
        if idx <= 70 {
            assert!(scene.contains("td_camera("), "{}", preset.name);
        }
        for wgsl in ["vec2f", "vec3f", "vec4f", "mat2x2f", "atan2(", "select("] {
            assert!(!scene.contains(wgsl), "{}: leftover {wgsl}", preset.name);
        }
    }
    // Every older gate and classic abstract receives td_* helpers.
    for name in [
        "Event Horizon",
        "Mandala Engine",
        "Ink Flow",
        "Celestial Vortex",
        "Harmonograph",
        "Faceted Crystal",
        "Stargate Wormhole",
        "Astral Conduit",
        "Chromatic Slipstream",
        "Quantum Aperture",
    ] {
        let scene = preset_fragment_source(preset_index(name), Pass::Scene);
        assert!(scene.contains("td_fbm3("), "{name} missing 3D helpers");
    }
    assert!(COMPOSE_FRAG.contains("gate_portal_depth"));
}

#[test]
fn unavailable_landscape_mask_marks_missing_backdrops_and_preserves_procedural_scenes() {
    use mixjam_techno::application::options::PartyVoyage;

    let all_missing = unavailable_landscape_mask_with(|_| false);
    assert_eq!(all_missing, LANDSCAPE_MASK);
    let fallback = first_available_scene(all_missing);
    assert_eq!(PRESETS[fallback].kind, PresetKind::Gate);
    assert_eq!(
        available_or_fallback(LANDSCAPE_CYCLE[0], all_missing),
        fallback
    );
    assert_eq!(available_or_fallback(fallback, all_missing), fallback);
    assert!(voyage_has_available_scenes(PartyVoyage::All, all_missing));
    assert!(voyage_has_available_scenes(
        PartyVoyage::Semantic,
        all_missing
    ));
    assert!(voyage_has_available_scenes(
        PartyVoyage::Abstract3d,
        all_missing
    ));
    for landscape_only in [
        PartyVoyage::WildEarth,
        PartyVoyage::AncientRealms,
        PartyVoyage::Arctic,
        PartyVoyage::NeonFuture,
    ] {
        assert!(
            !voyage_has_available_scenes(landscape_only, all_missing),
            "{landscape_only:?}"
        );
    }

    // One Arctic landscape with all three files unlocks only that scene and Arctic.
    let one = ARCTIC_CYCLE[0];
    let files = PRESETS[one].backdrop.unwrap();
    let partial = unavailable_landscape_mask_with(|name| {
        name == files.color || name == files.mask || files.depth == Some(name)
    });
    assert_eq!(partial, LANDSCAPE_MASK & !(1_u128 << one));
    assert!(voyage_has_available_scenes(PartyVoyage::Arctic, partial));
    assert!(!voyage_has_available_scenes(
        PartyVoyage::WildEarth,
        partial
    ));

    // Missing the surface depth map still marks the landscape unavailable.
    let missing_depth =
        unavailable_landscape_mask_with(|name| name == files.color || name == files.mask);
    assert!(is_scene_unavailable(missing_depth, one));
}
