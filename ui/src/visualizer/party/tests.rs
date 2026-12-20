use super::gl_objects::{mask_texels, premultiply_alpha};
use super::render::*;
use super::*;
use mixjam_techno::application::options::{PartyCadence, PartyVoyage};

#[cfg(windows)]
#[path = "gpu_tests.rs"]
mod gpu_tests;

#[test]
fn preset_menus_group_all_presets_into_five_thematic_groups() {
    use crate::visualizer::shaders::NEON_FUTURE_CYCLE;
    let groups: Vec<_> = preset_groups().collect();
    assert_eq!(groups.len(), 5);
    assert_eq!(
        groups[0].1,
        &[
            0, 1, 2, 3, 4, 5, 10, 11, 12, 13, 54, 55, 56, 57, 58, 59, 60, 61, 62, 63, 64, 65, 66,
            67, 68, 69, 70, 71, 72, 73, 74, 75, 92, 93, 94, 95, 96, 97, 98, 99, 100, 101, 102, 103,
            104
        ]
    );
    for (heading, ids) in &groups[1..] {
        let voyage = PartyVoyage::ALL
            .into_iter()
            .find(|voyage| voyage.label() == *heading)
            .unwrap();
        assert_eq!(*ids, crate::visualizer::shaders::voyage_landscapes(voyage));
    }
    let per_voyage = crate::visualizer::shaders::LANDSCAPE_CYCLE.len() / 4;
    assert_eq!(groups[0].0, "Tunnels & Abstract");
    assert_eq!(
        groups[0].1.len(),
        crate::visualizer::shaders::ABSTRACT_3D_CYCLE.len()
    );
    assert_eq!(groups[1].0, "Wild Earth");
    assert_eq!(groups[1].1.len(), per_voyage);
    assert_eq!(groups[2].0, "Ancient Realms");
    assert_eq!(groups[2].1.len(), per_voyage);
    assert_eq!(groups[3].0, "Arctic");
    assert_eq!(groups[3].1.len(), per_voyage);
    assert_eq!(groups[4].0, "Neon Future");
    assert_eq!(groups[4].1, NEON_FUTURE_CYCLE);
    let mut covered = [false; PRESET_COUNT];
    for (_, indices) in groups {
        for &id in indices {
            assert!(!covered[id], "duplicate preset {id} in preset_groups");
            covered[id] = true;
        }
    }
    assert!(covered.into_iter().all(|seen| seen));
}

#[test]
fn the_next_and_previous_scenes_follow_the_list() {
    let order: Vec<usize> = preset_groups()
        .flat_map(|(_, scenes)| scenes)
        .copied()
        .collect();
    assert_eq!(order.len(), PRESET_COUNT);
    for (place, &scene) in order.iter().enumerate() {
        let next = order[(place + 1) % order.len()];
        assert_eq!(step_scene(scene, 1), next);
        assert_eq!(step_scene(next, -1), scene);
    }
}

#[test]
fn voyage_combo_exposes_its_name_and_selected_value() {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let mut opts = VisualizerOptions {
        party_auto_advance: true,
        party_voyage: PartyVoyage::Arctic,
        ..VisualizerOptions::default()
    };
    let output = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            draw_auto_advance_controls(ui, &mut opts, 0, &mut false);
        });
    });
    let tree = output.platform_output.accesskit_update.unwrap();
    assert!(tree.nodes.iter().any(|(_, node)| {
        node.role() == egui::accesskit::Role::ComboBox
            && node.label() == Some("Voyage")
            && node.value() == Some("Arctic")
    }));
}

/// What the shaders get for one window frame.
fn frame(host: &Arc<Mutex<PartyGlHost>>, playing_mix: bool) -> Arc<PartyUniformFrame> {
    let bands = BandFeatures {
        fast: [0.9; 4],
        slow: [0.8; 4],
        punch: [0.7; 4],
        level: 0.9,
        flux: 0.5,
        spectrum_64: vec![0.6; 64],
        ..Default::default()
    };
    let stage = PartyStageState {
        bands: &bands,
        beat: &BeatClock::default(),
        sample_map: None,
        sections: &[],
        audio_bars: None,
        generation: 1,
        playing_mix,
        fullscreen: false,
        video_export_active: Some(false),
        unavailable_scenes: 0,
    };
    let auto = AutoAdvanceConfig {
        enabled: false,
        cadence: PartyCadence::Fixed(16),
        excluded_mask: 0,
        semantic: false,
    };
    let picture = Picture::default();
    prepare_frame_data(host, &stage, &mut 0, auto, picture, &mut false)
}

#[test]
fn a_stopped_song_lights_nothing_and_the_clock_slows() {
    let host = Arc::new(Mutex::new(PartyGlHost::default()));
    let playing = frame(&host, true);
    assert_eq!(playing.drivers.level, 0.9);
    assert_eq!(playing.slow, [0.8; 4]);
    assert!(playing.spectrum_bytes.starts_with(&[153, 153, 153, 255]));
    let stopped = frame(&host, false);
    assert_eq!(stopped.drivers, Drivers::default());
    assert_eq!(stopped.slow, [0.0; 4]);
    assert!(
        stopped
            .spectrum_bytes
            .chunks(4)
            .all(|bin| bin == [0, 0, 0, 255])
    );

    let start = Instant::now();
    let step = |drivers, playing_mix| {
        let mut sequencer = PartySequencer::default();
        let beat = BeatClock {
            bar_index: 8,
            ..Default::default()
        };
        let mut advance =
            |at| FrameTiming::Live(at).advance(&mut sequencer, drivers, &beat, playing_mix);
        let first = advance(start);
        advance(start + std::time::Duration::from_millis(50)) - first
    };
    let idle = step(stopped.drivers, false);
    assert!((idle - 0.01).abs() < 1e-9, "{idle}");
    assert!(step(playing.drivers, true) > idle);
}

/// The feedback's step follows the frame's length.
#[test]
fn feedback_steps_with_the_frame_length() {
    let host = Arc::new(Mutex::new(PartyGlHost::default()));
    let first = frame(&host, true);
    assert!(
        (first.frame_scale - 0.96).abs() < 1e-6,
        "{}",
        first.frame_scale
    );
    assert_eq!(frame(&host, false).grain, 0.0);
}

#[test]
fn offline_feedback_keeps_low_frame_rate_step() {
    let bands = BandFeatures::default();
    let beat = BeatClock::default();
    let stage = PartyStageState {
        bands: &bands,
        beat: &beat,
        sample_map: None,
        sections: &[],
        audio_bars: None,
        generation: 1,
        playing_mix: true,
        fullscreen: true,
        video_export_active: Some(true),
        unavailable_scenes: 0,
    };
    let mut host = PartyGlHost::default();
    let frame = host.prepare_offline_frame(
        &stage,
        &mut 0,
        AutoAdvanceConfig {
            enabled: false,
            cadence: PartyCadence::Fixed(16),
            excluded_mask: 0,
            semantic: false,
        },
        Picture::default(),
        0.1,
    );

    assert!((frame.frame_scale - 6.0).abs() < 1e-6);
}

#[test]
fn the_mask_texture_is_premultiplied() {
    let mut texels = [200, 100, 50, 128, 255, 255, 255, 255, 90, 90, 90, 0];
    premultiply_alpha(&mut texels);
    assert_eq!(texels, [100, 50, 25, 128, 255, 255, 255, 255, 0, 0, 0, 0]);

    let (_, _, straight) = crate::ui_icons::load_tribal_mask_rgba().unwrap();
    let (width, height, mask) = mask_texels().unwrap();
    assert_eq!(mask.len(), (width * height * 4) as usize);
    assert!(
        mask.as_chunks::<4>()
            .0
            .iter()
            .all(|texel| texel[..3].iter().all(|&c| c <= texel[3]))
    );
    let edge = straight
        .as_chunks::<4>()
        .0
        .iter()
        .position(|texel| (1..255).contains(&texel[3]) && texel[..3].iter().any(|&c| c > 8))
        .unwrap();
    assert!(mask[edge * 4..edge * 4 + 3] != straight[edge * 4..edge * 4 + 3]);
}

#[test]
fn a_backdrop_that_failed_is_tried_again_in_the_next_window() {
    let host = PartyGlHost {
        failed: Some((3, "no memory".into())),
        ..PartyGlHost::default()
    };
    assert_eq!(host.failure(3), Some("no memory"));
    assert_eq!(host.failure(4), None);
}

#[test]
fn failed_shaders_do_not_use_the_backdrop_decoder() {
    let mut slots = PresetSlot::unloaded_all();
    let slot = &mut slots[14];
    assert!(slot.wanted_backdrop().is_some());
    slot.compile_error = Some("compile failure".into());
    assert_eq!(slot.wanted_backdrop(), None);
    assert_eq!(slot.failure_message().as_deref(), Some("compile failure"));
}

#[test]
fn backdrop_cache_makes_room_before_upload_and_keeps_protected_slots() {
    let mut slots = PresetSlot::unloaded_all();
    let tex = glow::NativeTexture(NonZeroU32::new(1).unwrap());
    for (idx, slot) in slots.iter_mut().take(MAX_RESIDENT_BACKDROPS).enumerate() {
        slot.backdrop = Some(BackdropTextures {
            color: tex,
            mask: tex,
            depth: None,
            size: BACKDROP_SIZE,
        });
        slot.last_used = idx as u64;
    }
    let keep = [Some(0), Some(1), Some(MAX_RESIDENT_BACKDROPS)];
    assert_eq!(
        PartyGlResources::oldest_evictable_backdrop(&slots, &keep),
        Some(2)
    );
    slots[2].backdrop = None;
    assert_eq!(
        PartyGlResources::oldest_evictable_backdrop(&slots, &keep),
        None
    );
}

#[test]
fn an_unloaded_active_backdrop_keeps_its_decoder_during_a_transition() {
    let host = Arc::new(Mutex::new(PartyGlHost::default()));
    let mut frame = frame(&host, true);
    let frame = Arc::get_mut(&mut frame).unwrap();
    frame.active_preset = 6;
    frame.outgoing_preset = Some(7);
    frame.upcoming = Some(8);
    let mut slots = PresetSlot::unloaded_all();
    assert_eq!(secondary_preset_to_load(&slots, frame), None);
    frame.outgoing_preset = None;
    assert_eq!(secondary_preset_to_load(&slots, frame), None);

    let tex = glow::NativeTexture(NonZeroU32::new(1).unwrap());
    slots[6].backdrop = Some(BackdropTextures {
        color: tex,
        mask: tex,
        depth: None,
        size: BACKDROP_SIZE,
    });
    frame.outgoing_preset = Some(7);
    assert_eq!(secondary_preset_to_load(&slots, frame), Some(7));
    frame.outgoing_snapshot_id = Some(1);
    assert_eq!(secondary_preset_to_load(&slots, frame), Some(8));
}

#[test]
fn long_backdrop_errors_wrap_inside_a_600px_stage() {
    let context = egui::Context::default();
    let stage = Rect::from_min_size(egui::pos2(20.0, 40.0), egui::vec2(600.0, 300.0));
    let output = context.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            paint_stage_message(
                ui,
                stage,
                format!("Missing asset {}.png", "long-path".repeat(25)),
            );
        });
    });
    let text = output
        .shapes
        .iter()
        .find_map(|s| match &s.shape {
            egui::Shape::Text(text) => Some(text),
            _ => None,
        })
        .unwrap();
    let bounds = text.galley.rect.translate(text.pos.to_vec2());
    assert!(stage.contains_rect(bounds));
    assert!(bounds.center().distance(stage.center()) < 1.0);
    assert!(text.galley.rows.len() > 1);
}

#[test]
fn crossfade_keeps_outgoing_and_incoming_feedback_streams_independent() {
    let mut crossfade = CrossfadeFeedback::default();
    assert_eq!(
        crossfade.step(0, None, None),
        (FeedbackInput::Active(0), None, false)
    );
    assert_eq!(
        crossfade.step(1, None, None),
        (FeedbackInput::Active(1), None, false)
    );

    // Frame 1 of crossfade from preset 0: outgoing inherits Active(0),
    // incoming starts clean from Black.
    assert_eq!(
        crossfade.step(0, Some(0), None),
        (FeedbackInput::Black, Some(FeedbackInput::Active(0)), false)
    );
    // Subsequent frames keep each preset on its own ping-pong pair.
    assert_eq!(
        crossfade.step(1, Some(0), None),
        (
            FeedbackInput::Active(1),
            Some(FeedbackInput::Outgoing(1)),
            false
        )
    );
    assert_eq!(
        crossfade.step(0, Some(0), None),
        (
            FeedbackInput::Active(0),
            Some(FeedbackInput::Outgoing(0)),
            false
        )
    );

    // Back-to-back 1-bar crossfade from preset 1 hands Active(1) to the
    // new outgoing preset and starts the next preset from Black.
    assert_eq!(
        crossfade.step(1, Some(1), None),
        (FeedbackInput::Black, Some(FeedbackInput::Active(1)), false)
    );
    assert_eq!(
        crossfade.step(0, Some(1), None),
        (
            FeedbackInput::Active(0),
            Some(FeedbackInput::Outgoing(0)),
            false
        )
    );

    // Crossfade finishes.
    assert_eq!(
        crossfade.step(1, None, None),
        (FeedbackInput::Active(1), None, false)
    );

    // Each interrupted morph captures the currently composed image once,
    // and starts the next preset's feedback from black.
    assert_eq!(
        crossfade.step(0, Some(1), Some(1)),
        (FeedbackInput::Black, None, true)
    );
    assert_eq!(
        crossfade.step(1, Some(1), Some(1)),
        (FeedbackInput::Active(1), None, false)
    );
    assert_eq!(
        crossfade.step(0, Some(2), Some(2)),
        (FeedbackInput::Black, None, true)
    );
}

#[test]
fn the_stage_gate_follows_the_camera_and_dims_for_a_passage() {
    let host = Arc::new(Mutex::new(PartyGlHost::default()));
    let mut still = (*frame(&host, false)).clone();
    still.active_preset = 14;
    still.outgoing_preset = None;
    let stage = Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1376.0, 768.0));
    let rest = still.stage_gate(stage, |_| BACKDROP_SIZE);
    assert_eq!(rest.dim, 0.0);
    let opening = rest.opening.unwrap();
    // The Citadel doorway is centered at (2409, 1622) on the 4K backdrop.
    assert!(opening.center().distance(egui::pos2(863.2, 578.2)) < 1.0);
    assert!(opening.height() > opening.width());

    still.side_b.shot.push = 1.0;
    let pushed = still.stage_gate(stage, |_| BACKDROP_SIZE);
    assert_eq!(pushed.dim, 1.0);
    assert!(pushed.opening.unwrap().height() > stage.height() * 0.6);

    still.active_preset = 10;
    assert_eq!(still.stage_gate(stage, |_| BACKDROP_SIZE).opening, None);

    still.outgoing_preset = Some(14);
    still.side_a = still.side_b;
    still.passage = Passage::IntoGate;
    let from_gate = still.stage_gate(stage, |preset| {
        assert_eq!(preset, 14);
        BACKDROP_SIZE
    });
    assert_eq!(from_gate, pushed);
}

#[test]
fn prism_bridge_stage_gate_bounds_contain_the_rotated_aperture_corners() {
    let host = Arc::new(Mutex::new(PartyGlHost::default()));
    let mut frame = (*frame(&host, false)).clone();
    frame.active_preset = 27;
    frame.outgoing_preset = None;
    frame.passage = Passage::Morph;
    let stage = Rect::from_min_size(egui::pos2(11.0, 17.0), egui::vec2(1376.0, 768.0));
    let gate = gate_of(frame.active_preset).unwrap();
    let cam = camera(
        Some(gate),
        [stage.width(), stage.height()],
        BACKDROP_SIZE,
        frame.side_b.shot,
    );
    let on_screen = screen_gate(gate, cam, [stage.width(), stage.height()], BACKDROP_SIZE);
    let opening = frame.stage_gate(stage, |_| BACKDROP_SIZE).opening.unwrap();
    let (sin, cos) = gate.tilt.sin_cos();
    for x_sign in [-1.0, 1.0] {
        for y_sign in [-1.0, 1.0] {
            let local_x = x_sign * on_screen.half[0];
            let local_y = y_sign * on_screen.half[1];
            let rotated_x = cos * local_x - sin * local_y;
            let rotated_y = sin * local_x + cos * local_y;
            let corner = egui::pos2(
                stage.left() + on_screen.center[0] * stage.width() + rotated_x * stage.height(),
                stage.top() + (1.0 - on_screen.center[1] - rotated_y) * stage.height(),
            );
            assert!(
                opening.expand(0.001).contains(corner),
                "rotated corner {corner:?} escaped the stage bounds {opening:?}"
            );
        }
    }
}

#[test]
fn the_stage_reports_the_cause_of_a_preset_failure() {
    let mut slots = PresetSlot::unloaded_all();
    let slot = &mut slots[14];
    assert_eq!(slot.failure_message(), None);
    slot.backdrop_error = Some("OpenGL texture upload failed (0x0501).".into());
    assert_eq!(slot.failure_message(), slot.backdrop_error);
    slot.compile_error = Some("Citadel shader failed to compile".into());
    assert_eq!(
        slot.failure_message().as_deref(),
        Some("Citadel shader failed to compile")
    );
}

#[test]
fn a_prismatic_gate_turns_its_hue_and_the_others_keep_theirs() {
    assert_eq!(gate_color(14, 3.0), gate_of(14).unwrap().color);
    let aurora_canyon = gate_of(17).unwrap();
    assert!(aurora_canyon.hue_drift > 0.0);
    let later = gate_color(17, std::f32::consts::TAU / 3.0 / aurora_canyon.hue_drift);
    // A third of a turn moves each channel to the next one.
    for i in 0..3 {
        assert!(
            (later[(i + 1) % 3] - aurora_canyon.color[i]).abs() < 1e-3,
            "{later:?}"
        );
    }
}

#[test]
fn view_uniforms_report_depth_and_gate_light_state() {
    let resting = ViewUniforms::of(
        7,
        [1920, 1080],
        BACKDROP_SIZE,
        Side::default(),
        [0.0; 3],
        0.0,
        true,
    );
    assert_eq!(resting.has_depth, 1.0);
    assert_eq!(resting.gate_light[3], 0.0);

    let mut active_side = Side::default();
    active_side.shot.ambient = 1.0;
    active_side.light.lit = 1.0;
    let lit = ViewUniforms::of(
        7,
        [1920, 1080],
        BACKDROP_SIZE,
        active_side,
        [0.0; 3],
        0.0,
        false,
    );
    assert_eq!(lit.has_depth, 0.0);
    assert!(
        (lit.gate_light[3] - 1.0).abs() < 1e-4,
        "{:?}",
        lit.gate_light
    );
}

#[test]
fn step_scene_available_skips_missing_landscapes_and_stage_falls_back() {
    let first_gate = step_scene_available(0, 0, LANDSCAPE_MASK);
    assert_eq!(PRESETS[first_gate].kind, PresetKind::Gate);
    let mut cur = first_gate;
    for _ in 0..PRESET_COUNT {
        cur = step_scene_available(cur, 1, LANDSCAPE_MASK);
        assert_eq!(PRESETS[cur].kind, PresetKind::Gate);
    }

    let ctx = egui::Context::default();
    let bands = BandFeatures::default();
    let beat = BeatClock::default();
    let stage = PartyStageState {
        bands: &bands,
        beat: &beat,
        sample_map: None,
        sections: &[],
        audio_bars: None,
        generation: 1,
        playing_mix: false,
        fullscreen: false,
        video_export_active: Some(false),
        unavailable_scenes: LANDSCAPE_MASK,
    };
    let host = Arc::new(Mutex::new(PartyGlHost::default()));
    let mut opts = VisualizerOptions {
        party_preset: super::super::shaders::LANDSCAPE_CYCLE[0],
        party_voyage: PartyVoyage::Arctic,
        ..VisualizerOptions::default()
    };
    let mut changed = false;
    let mut action = VisualizerAction::default();
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        draw_backdrop_stage(
            ctx,
            &stage,
            &host,
            &mut opts,
            &mut changed,
            &mut action,
            |_, _, _| {},
        );
    });
    assert_eq!(PRESETS[opts.party_preset].kind, PresetKind::Gate);
}
