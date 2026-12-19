//! Drum settings, local history and the layout of the two scrolling columns.

use super::*;
use mixjam_techno::application::pattern::{DrumKitKind, DrumState, SourceMode};

fn drum_fixture(kit: DrumKitKind) -> (egui::Context, MixJamApp) {
    let (ctx, mut app) = board_fixture();
    no_animation(&ctx);
    app.step_synth.state.set_source_mode(SourceMode::Drums);
    app.step_synth
        .state
        .active_drums_mut()
        .unwrap()
        .switch_kit(kit);
    (ctx, app)
}

#[test]
fn a_modal_blocks_queued_drum_and_lane_actions() {
    use egui::accesskit::Action;
    let (ctx, mut app) = drum_fixture(DrumKitKind::TinSoldier);
    app.step_synth.state.active_drums_mut().unwrap().voices[0].steps[0].trigger = true;
    let output = settle(&ctx, &mut app, 3);
    let actions = [
        ("Kick mute", Action::Click),
        ("Kick, step 1", Action::Click),
        ("Accent, step 1", Action::Click),
        ("Velocity, step 1", Action::Decrement),
        ("Length", Action::Increment),
        ("Tune", Action::Increment),
        ("Tune value", Action::Increment),
        ("Source mode Sample", Action::Click),
    ]
    .map(|(name, action)| access_request(accessible_node(&output, name).0, action));
    app.files.pending_action = Some(PendingAction::New);
    assert_eq!(app.blocking_modal(&ctx), Some("Save your changes?"));
    let before = app.step_synth.state.clone();
    frame(&ctx, &mut app, actions.into(), egui::Modifiers::NONE);
    assert_eq!(app.step_synth.state, before);
    assert!(!app.step_synth.grid.can_undo(false));
}

#[test]
fn source_keys_preserve_both_grids_and_record_each_change_once() {
    let (ctx, mut app) = board_fixture();
    app.selection.sample = Some(1);
    app.step_synth.state.steps[0] = Step::note(7);
    app.step_synth.state.steps[63] = Step::note(-8);
    app.step_synth.state.loop_source = true;
    app.step_synth.state.osc2_mix = 0.4;
    let output = settle(&ctx, &mut app, 3);
    let sample = app.step_synth.state.clone();
    assert_eq!(sample.source_mode, SourceMode::Sample);
    assert!(sample.drums.is_none());

    let output = activate_control(&ctx, &mut app, &output, "Source mode Synth");
    let synth = StepSynthState {
        source_mode: SourceMode::Synth,
        ..sample.clone()
    };
    assert_eq!(app.step_synth.state, synth);
    let output = activate_control(&ctx, &mut app, &output, "Source mode Drums");
    let drums = StepSynthState {
        source_mode: SourceMode::Drums,
        drums: Some(DrumState::default()),
        ..sample.clone()
    };
    assert_eq!(app.step_synth.state, drums);
    let kick = screen(&output).node("Kick, step 1").rect().center();
    click(&ctx, &mut app, kick, egui::Modifiers::NONE);
    let mut edited = drums.clone();
    edited.active_drums_mut().unwrap().voices[0].steps[0].trigger = true;
    assert_eq!(app.step_synth.state, edited);

    let output = activate_control(&ctx, &mut app, &output, "Source mode Sample");
    let restored = StepSynthState {
        source_mode: SourceMode::Sample,
        ..edited.clone()
    };
    assert_eq!(app.step_synth.state, restored);
    assert!(has_control(&output, "Step 1, +7 semitones"));
    activate_control(&ctx, &mut app, &output, "Source mode Drums");
    assert_eq!(app.step_synth.state, edited);
    let states = [&sample, &synth, &drums, &edited, &restored, &edited];
    for expected in states.iter().rev().skip(1) {
        press(&ctx, &mut app, egui::Key::Z, egui::Modifiers::COMMAND);
        assert_eq!(&app.step_synth.state, *expected);
    }
    assert!(!app.step_synth.grid.can_undo(false));
    for expected in states.iter().skip(1) {
        press(&ctx, &mut app, egui::Key::Y, egui::Modifiers::COMMAND);
        assert_eq!(&app.step_synth.state, *expected);
    }
    assert!(!app.step_synth.grid.can_undo(true));
}

#[test]
fn returning_to_sample_mode_drops_a_source_file_that_went_missing() {
    let dir = mixjam_techno::test_folder::TestFolder::new("step-synth-dormant-source");
    let gone = dir.join("deleted.wav");
    let (ctx, mut app) = board_fixture();
    app.selection.sample = Some(1);
    app.step_synth.state.set_source_mode(SourceMode::Synth);
    app.step_synth.state.source = Some(gone);
    let output = settle(&ctx, &mut app, 3);
    let synth = app.step_synth.state.clone();

    activate_control(&ctx, &mut app, &output, "Source mode Sample");
    assert_eq!(app.step_synth.state.source_mode, SourceMode::Sample);
    assert_eq!(app.step_synth.state.source, None);
    assert!(app.status.contains("deleted.wav"), "{}", app.status);
    assert!(app.status.contains("palette sound"), "{}", app.status);

    // The mode change and the fallback are one undo step.
    press(&ctx, &mut app, egui::Key::Z, egui::Modifiers::COMMAND);
    assert_eq!(app.step_synth.state, synth);
    assert!(!app.step_synth.grid.can_undo(false));
}

#[test]
fn kit_choice_maps_the_hat_reports_lost_hits_and_undo_restores_every_voice() {
    let (ctx, mut app) = drum_fixture(DrumKitKind::TinSoldier);
    app.step_synth.grid.drum_voice = 4;
    let tin = app.step_synth.state.active_drums_mut().unwrap();
    tin.voices[0].steps[2].trigger = true;
    tin.voices[1].steps[5].trigger = true;
    tin.voices[4].steps[1].trigger = true;
    tin.voices[4].steps[1].velocity = 43;
    tin.voices[4].cycle_length = Some(7);
    // Rim and Open hat have no destination. Count even the hit after the loop.
    tin.voices[2].steps[4].trigger = true;
    tin.voices[2].steps[63].trigger = true;
    tin.voices[5].steps[0].trigger = true;
    tin.voices[5].pan = -0.5;
    settle(&ctx, &mut app, 3);
    let before = app.step_synth.state.clone();
    choose(&ctx, &mut app, "Drum kit", "Dusty Mosaic");
    let output = settle(&ctx, &mut app, 1);
    let dusty = app.step_synth.state.active_drums().unwrap();
    assert_eq!(dusty.kit, DrumKitKind::DustyMosaic);
    assert_eq!(screen(&output).node("Selected voice").value(), Some("Hat"));
    for (from, to) in [(0, 0), (1, 1), (4, 2)] {
        let old = &before.active_drums().unwrap().voices[from];
        assert_eq!(dusty.voices[to].steps, old.steps);
        assert_eq!(dusty.voices[to].cycle_length, old.cycle_length);
    }
    let message = "Selected Dusty Mosaic. 3 unmapped triggers.";
    assert_eq!(app.step_synth.feedback.message.as_deref(), Some(message));
    assert!(screen(&output).nodes().any(|node| {
        node.node().live() == Some(egui::accesskit::Live::Polite)
            && [node.node().label(), node.value()].contains(&Some(message))
    }));
    press(&ctx, &mut app, egui::Key::Z, egui::Modifiers::COMMAND);
    let output = settle(&ctx, &mut app, 1);
    assert_eq!(app.step_synth.state, before);
    assert_eq!(
        screen(&output).node("Drum kit").value(),
        Some("Tin Soldier")
    );
    assert_eq!(
        screen(&output).node("Selected voice").value(),
        Some("Closed hat")
    );
    assert!(!app.step_synth.grid.can_undo(false));
    app.step_synth_undo(true);
    let output = settle(&ctx, &mut app, 2);
    assert_eq!(screen(&output).node("Selected voice").value(), Some("Hat"));
}

#[test]
fn lo_fi_disables_both_dials_and_wells_without_resetting_them() {
    for kit in [DrumKitKind::GrayGhost, DrumKitKind::DustyMosaic] {
        let (ctx, mut app) = drum_fixture(kit);
        let bus = &mut app.step_synth.state.active_drums_mut().unwrap().bus;
        bus.bits = 0.57;
        bus.rate = 0.64;
        let before = *bus;
        let mut output = settle(&ctx, &mut app, 3);
        for enabled in [false, true] {
            output = activate_control(&ctx, &mut app, &output, "Lo-Fi");
            let bus = app.step_synth.state.active_drums().unwrap().bus;
            assert_eq!(bus.lofi_enabled, enabled);
            assert_eq!((bus.bits, bus.rate), (before.bits, before.rate));
            assert_eq!(screen(&output).node("Lo-Fi").toggled(), enabled);
            let controls = ["Bits", "Bits value", "Rate", "Rate value"];
            for name in controls {
                let control = screen(&output).node(name);
                assert_eq!(control.node().is_disabled(), !enabled, "{kit:?} {name}");
            }
            if !enabled {
                // An assistive edit can arrive after Lo-Fi has been switched off.
                let edits = controls.map(|name| {
                    access_request(
                        screen(&output).node(name).id(),
                        egui::accesskit::Action::Increment,
                    )
                });
                output = frame(&ctx, &mut app, edits.into(), egui::Modifiers::NONE);
                assert_eq!(app.step_synth.state.active_drums().unwrap().bus, bus);
            }
        }
    }
}

#[test]
fn keyboard_edits_apply_only_to_the_selected_voice_and_can_rejoin_the_loop() {
    let (ctx, mut app) = drum_fixture(DrumKitKind::TinSoldier);
    let output = settle(&ctx, &mut app, 3);
    let before = app.step_synth.state.clone();
    let output = activate_control(&ctx, &mut app, &output, "Select Snare");
    assert_eq!(
        screen(&output).node("Selected voice").value(),
        Some("Snare")
    );
    assert!(!app.step_synth.grid.can_undo(false));
    for (name, key) in [
        ("Tune", egui::Key::End),
        ("Cycle length", egui::Key::ArrowDown),
    ] {
        focus_control(&ctx, &mut app, &output, name);
        press(&ctx, &mut app, key, egui::Modifiers::NONE);
    }
    let output = settle(&ctx, &mut app, 2);
    let mut expected = before.clone();
    let snare = &mut expected.active_drums_mut().unwrap().voices[1];
    snare.tune = 24;
    snare.cycle_length = Some(15);
    assert_eq!(app.step_synth.state, expected);
    assert!(!screen(&output).node("Follow length").toggled());
    let output = activate_control(&ctx, &mut app, &output, "Follow length");
    assert!(screen(&output).node("Follow length").toggled());
    assert_eq!(
        app.step_synth.state.active_drums().unwrap().voices[1].cycle_length,
        None
    );
    press(&ctx, &mut app, egui::Key::Z, egui::Modifiers::COMMAND);
    assert_eq!(app.step_synth.state, expected);
    for _ in 0..2 {
        press(&ctx, &mut app, egui::Key::Z, egui::Modifiers::COMMAND);
    }
    assert_eq!(app.step_synth.state, before);
    assert!(!app.step_synth.grid.can_undo(false));
}

fn settings_names(kit: DrumKitKind) -> Vec<String> {
    let mut keys = vec![
        "Source mode Sample",
        "Source mode Synth",
        "Source mode Drums",
        "Drum kit",
        "Selected voice",
        "Follow length",
        "Length",
        "Double length",
        "Halve length",
        "Load pattern",
        "Clear pattern",
        "Step synth BPM",
        "Step synth preset",
    ];
    let mut dials = vec![
        "Kit level",
        "Voice level",
        "Pan",
        "Tune",
        "Decay",
        "Distortion",
        "Cycle length",
        "Swing",
    ];
    match kit {
        DrumKitKind::TinSoldier => dials.extend(["Tone", "Drive", "Snap"]),
        DrumKitKind::SoftThunder => dials.extend(["Tone", "Compression", "Punch"]),
        DrumKitKind::TwinEngine => {
            keys.extend([
                "Voice sample…",
                "Voice sample file",
                "Clear sample",
                "Find start",
            ]);
            dials.extend(["Filter", "Blend", "Start", "Attack"]);
        }
        DrumKitKind::GrayGhost => {
            keys.push("Lo-Fi");
            dials.extend(["Compression", "Bits", "Rate"]);
        }
        DrumKitKind::DustyMosaic => {
            keys.push("Lo-Fi");
            dials.extend(["Filter", "Bits", "Rate", "Noise"]);
        }
    }
    let mut names: Vec<_> = keys.into_iter().map(String::from).collect();
    for dial in dials {
        names.extend([dial.to_owned(), format!("{dial} value")]);
    }
    names
}

pub(super) fn assert_disjoint(s: Screen<'_>, area: Rect, names: impl IntoIterator<Item = String>) {
    let mut checked: Vec<(String, Rect)> = Vec::new();
    for name in names {
        let rect = s.node(&name).rect();
        assert!(
            rect.is_positive() && area.expand(0.5).contains_rect(rect),
            "{name} {rect:?} in {area:?}"
        );
        for (other, bounds) in &checked {
            assert!(
                !bounds.shrink(0.5).intersects(rect.shrink(0.5)),
                "{name} {rect:?} overlaps {other} {bounds:?}"
            );
        }
        checked.push((name, rect));
    }
}

fn check_grid(s: Screen<'_>, area: Rect, kit: DrumKitKind) {
    for hidden in [
        "Scale",
        "Scale root",
        "Octave up",
        "Octave down",
        "Slide lane",
    ] {
        assert!(
            s.find_node(hidden).is_none(),
            "{hidden} has no function in Drums."
        );
    }
    let header = [
        "Listen",
        "View bar 1",
        "View bar 2",
        "View bar 3",
        "View bar 4",
        "New groove",
        "Copy to 2",
        "Fill",
        "Clear bar",
        "Step ruler",
        "Accent lane",
        "Velocity lane",
    ];
    assert_disjoint(s, area, header.map(String::from));
    let ruler = s.node("Step ruler").rect();
    let first = s.node("Kick, step 1").rect();
    let count = (ruler.width() / first.width()).round() as usize;
    assert!(matches!(count, 16 | 32));
    assert!(
        first.width() >= 28.0 && first.height() >= 24.0,
        "{kit:?} {first:?}"
    );
    assert!(first.bottom() <= s.node("Accent lane").rect().top());
    let mut names = Vec::new();
    for row in 0..kit.voice_count() {
        let voice = kit.voice_name(row);
        names.extend([
            format!("Select {voice}"),
            format!("{voice} mute"),
            format!("{voice} solo"),
            format!("Audition {voice}"),
        ]);
        names.extend((1..=count).map(|step| format!("{voice}, step {step}")));
    }
    // Checks include rows below the fold. They share the grid's scroll offset.
    assert_disjoint(
        s,
        area.with_min_y(ruler.bottom()).with_max_y(f32::INFINITY),
        names,
    );
}

#[test]
fn drum_controls_do_not_overlap_and_both_columns_scroll_independently() {
    each_theme(|_| {
        for size in [Vec2::new(960.0, 720.0), Vec2::new(1440.0, 1000.0)] {
            for kit in DrumKitKind::ALL {
                let (ctx, mut app) = drum_fixture(kit);
                let output = settle_at(&ctx, &mut app, 3, size);
                let s = screen(&output);
                let board = step_synth_board_rect(&output);
                let split = s.node("Listen").rect().left();
                let settings = board.with_max_x(split).with_max_y(f32::INFINITY);
                assert_disjoint(s, settings, settings_names(kit));
                // The pinned keys sit outside the scrolling content checked above.
                let footer = layout::save_footer(&output);
                check_grid(s, board.with_min_x(split), kit);
                let last = format!("Select {}", kit.voice_name(kit.voice_count() - 1));
                let focus = |app: &mut MixJamApp, name: &str| {
                    let event = access_request(s.node(name).id(), egui::accesskit::Action::Focus);
                    frame_at_size(&ctx, app, vec![event], egui::Modifiers::NONE, size);
                    settle_at(&ctx, app, 2, size)
                };
                let bottom = focus(&mut app, "Swing");
                let preset = screen(&bottom).node("Step synth preset").rect();
                assert_eq!(preset, s.node("Step synth preset").rect());
                assert!(screen(&bottom).node("Swing").rect().bottom() < footer.top());
                assert_eq!(layout::save_footer(&bottom), footer);
                assert!(
                    board.with_max_y(footer.top()).contains_rect(preset),
                    "{kit:?} {size:?} {preset:?}"
                );
                assert_eq!(
                    s.node("Kick, step 1").rect(),
                    screen(&bottom).node("Kick, step 1").rect()
                );
                let scrolled = focus(&mut app, &last);
                let end = screen(&scrolled);
                let row = end.node(&last).rect();
                assert!(row.top() >= end.node("Step ruler").rect().bottom());
                assert!(row.bottom() <= end.node("Accent lane").rect().top());
                assert_eq!(preset, end.node("Step synth preset").rect());
            }
        }
    });
}

/// Studio uses both textured rectangles and image meshes for its hardware.
pub(super) fn hardware_surfaces(output: &egui::FullOutput) -> impl Iterator<Item = Rect> + '_ {
    output.shapes.iter().filter_map(|shape| match &shape.shape {
        egui::Shape::Rect(r)
            if r.fill == theme::HARDWARE_DISPLAY
                || r.fill_texture_id() != egui::TextureId::default() =>
        {
            Some(r.rect)
        }
        egui::Shape::Mesh(mesh) if mesh.texture_id != egui::TextureId::default() => {
            Some(mesh.calc_bounds())
        }
        _ => None,
    })
}

#[test]
fn step_synth_opts_in_to_hardware_in_drums_and_keeps_the_kit_menu_flat() {
    let mut geometry = None;
    each_theme(|theme| {
        let (ctx, mut app) = drum_fixture(DrumKitKind::TinSoldier);
        let output = settle(&ctx, &mut app, 4);
        let s = screen(&output);
        assert_hardware_chassis(&output, "Olive");
        layout::assert_board_materials(&output, theme);
        assert!(!theme::hardware());
        let dial = s.node("Kit level").rect();
        let first = s.node("Kick, step 1").rect();
        let keys = ["Sample", "Synth", "Drums"].map(|name| {
            let key = s.node(&format!("Source mode {name}"));
            assert_eq!(key.toggled(), name == "Drums");
            let glyphs = s.within(key.rect()).text(name);
            assert!(glyphs.whole() && !glyphs.shape().galley.elided);
            key.rect()
        });
        for key in keys {
            assert!((key.width() - keys[0].width()).abs() < 0.5);
        }
        let hit_areas = (keys, dial, first);
        assert_eq!(hit_areas, *geometry.get_or_insert(hit_areas), "{theme:?}");
        let display = output.shapes.iter().any(|shape| {
            matches!(
                &shape.shape, egui::Shape::Rect(r) if r.fill == theme::HARDWARE_DISPLAY
                    && r.rect.contains(first.center())
                    && r.rect.contains(s.node("Select Kick").rect().center())
            )
        });
        assert_eq!(display, theme == theme::Theme::Studio);
        if theme == theme::Theme::Studio {
            let knob = hardware_surfaces(&output)
                .filter(|rect| rect.center().distance(dial.center()) < 1.0)
                .count();
            assert!(knob >= 2, "The spun kit dial needs both its skirt and cap.");
        }
        let popup = activate_control(&ctx, &mut app, &output, "Drum kit");
        assert!(!theme::hardware());
        let items = DrumKitKind::ALL.map(|kit| kit.name().to_owned());
        assert_disjoint(screen(&popup), ctx.content_rect(), items);
        assert_eq!(
            hardware_surfaces(&popup).count(),
            hardware_surfaces(&output).count(),
            "The kit menu must not add hardware surfaces."
        );
    });
}

#[test]
fn twin_engine_sample_buttons_find_start_clear_and_report_missing_files() {
    use mixjam_techno::application::Pcm;
    let (ctx, mut app) = drum_fixture(DrumKitKind::TwinEngine);
    let dir = mixjam_techno::test_folder::TestFolder::new("twin-engine-buttons");
    let wav = dir.join("kick-layer.wav");
    let mut pcm = Pcm {
        sample_rate: 1000,
        channels: 1,
        samples: vec![0.0; 1001],
    };
    pcm.samples[301..].fill(0.5);
    pcm.write_wav(&wav).unwrap();

    let output = settle(&ctx, &mut app, 3);
    assert!(!screen(&output).node("Voice sample…").node().is_disabled());
    assert!(screen(&output).node("Find start").node().is_disabled());
    assert!(screen(&output).node("Clear sample").node().is_disabled());

    app.set_voice_sample(0, wav.clone());
    app.step_synth.state.active_drums_mut().unwrap().voices[0].start = 0.0;
    app.step_synth.grid.finish_edit(&app.step_synth.state);
    let output = settle(&ctx, &mut app, 2);
    assert!(!screen(&output).node("Find start").node().is_disabled());
    assert!(!screen(&output).node("Clear sample").node().is_disabled());

    let output = activate_control(&ctx, &mut app, &output, "Find start");
    assert_eq!(
        app.step_synth.state.active_drums().unwrap().voices[0].start,
        0.3
    );
    app.step_synth_undo(false);
    assert_eq!(
        app.step_synth.state.active_drums().unwrap().voices[0].start,
        0.0
    );
    assert_eq!(
        app.step_synth.feedback.message.as_deref(),
        Some("Undid the layer start change.")
    );
    app.step_synth_undo(true);
    assert_eq!(
        app.step_synth.state.active_drums().unwrap().voices[0].start,
        0.3
    );

    std::fs::remove_file(&wav).unwrap();
    let output = activate_control(&ctx, &mut app, &output, "Find start");
    assert!(app.status_error);
    assert!(app.status.contains("Cannot open the voice sample."));

    let output = activate_control(&ctx, &mut app, &output, "Clear sample");
    let voice = &app.step_synth.state.active_drums().unwrap().voices[0];
    assert!(voice.sample.is_none());
    assert_eq!(voice.start, 0.0);
    assert!(screen(&output).node("Find start").node().is_disabled());
    assert!(screen(&output).node("Clear sample").node().is_disabled());
    app.step_synth_undo(false);
    let voice = &app.step_synth.state.active_drums().unwrap().voices[0];
    assert_eq!(voice.sample.as_ref(), Some(&wav));
    assert_eq!(voice.start, 0.3);
}
