use super::*;

fn sources() -> impl Iterator<Item = (&'static str, String)> {
    PRESETS.iter().enumerate().flat_map(|(index, preset)| {
        [Pass::Scene, Pass::Comp].map(|pass| (preset.name, preset_fragment_source(index, pass)))
    })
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
fn presets_keep_glsl_reserved_identifiers_available() {
    for (name, source) in sources() {
        for line in source.lines() {
            let code = line.split("//").next().unwrap();
            let words = code.split(|c: char| !c.is_ascii_alphanumeric() && c != '_');
            for word in words {
                assert!(
                    !matches!(word, "active" | "common" | "partition"),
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
    for (name, source) in sources() {
        assert!(!source.contains("* u_time"), "{name}");
        assert!(!source.contains("u_time*"), "{name}");
        for after in source.split("u_time * ").skip(1) {
            let factor = match after.strip_prefix('(') {
                Some(group) => group.split(')').next().unwrap(),
                None => after.split([' ', ')', ',', ';']).next().unwrap(),
            };
            let sound = factor.contains("u_") || factor.contains("energy");
            assert!(!sound, "{name}: u_time * {factor}");
            let constant = factor.starts_with(|first: char| first.is_ascii_digit());
            assert!(constant, "{name}: u_time * {factor}");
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
    assert_eq!(PRESET_COUNT, 31);
    for (idx, name) in [
        (6, "Aurora"),
        (7, "Old Town"),
        (8, "New Town"),
        (9, "Zen Village"),
        (10, "Stargate Wormhole"),
        (13, "Quantum Aperture"),
        (14, "Citadel"),
        (30, "Shadow Ruins"),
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
    // A trip tunnel travels forward; a still ornament does not.
    for name in [
        "Mandala Engine",
        "Ink Flow",
        "Harmonograph",
        "Faceted Crystal",
    ] {
        assert!(!GATE_CYCLE.contains(&preset_index(name)), "{name}");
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
                assert!(
                    (0.01..=0.09).contains(&half_width)
                        && (half_width..=0.16).contains(&half_height),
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
fn all_twenty_one_landscapes_have_surface_maps_and_2d_living_effects() {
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
    assert!(PRESETS[24].body.contains("realm_lava_flow"));
    assert!(PRESETS[26].body.contains("realm_calm_water_pass"));
    assert!(realm_shaders::REALM_HELPERS.contains("relight_2d"));
    assert!(realm_shaders::REALM_HELPERS.contains("volumetric_god_rays"));
    assert!(realm_shaders::REALM_HELPERS.contains("depth_sliced_mist"));
    assert!(realm_shaders::REALM_HELPERS.contains("portal_water_reflection"));
}
