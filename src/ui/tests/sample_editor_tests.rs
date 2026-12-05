//! Sample editor: readiness, native fields, compact layout and trim.

use super::*;

#[test]
fn sample_editor_readiness_keeps_actions_visible_and_offers_missing_source_recovery() {
    for (available, missing, frames, start, end) in [
        (false, false, 0, 0, 0),
        (false, true, 0, 0, 0),
        (true, false, 0, 0, 0),
        (true, false, 32, 0, 32),
        (true, false, 32, 17, 17),
        (true, false, 32, 18, 17),
        (true, false, 32, 31, 32),
    ] {
        let ctx = egui::Context::default();
        configure_style(&ctx);
        ctx.enable_accesskit();
        ctx.style_mut(|style| {
            style.interaction.tooltip_delay = 0.0;
            style.animation_time = 0.0;
        });
        let ready = available && !missing && frames > 0 && start < end && end <= frames;
        let range = format!("{start}..{end}");
        let (mut open, mut start, mut end, mut pitch) = (true, start, end, 0.0);
        let mut render = |events| {
            let mut action = sample_editor::Action::None;
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(960.0, 720.0))),
                    events,
                    focused: true,
                    ..Default::default()
                },
                |ctx| {
                    action = sample_editor::show(
                        ctx,
                        &mut open,
                        sample_editor::Source {
                            name: "Source",
                            id: available.then_some(1),
                            samples: &[],
                            catalog_revision: 0,
                            frames,
                            sample_rate: 1000,
                            available,
                            missing,
                            peaks: mixjam_techno::application::PeakState::Unavailable,
                        },
                        &mut start,
                        &mut end,
                        &mut pitch,
                    );
                },
            );
            (output, action)
        };
        for _ in 0..3 {
            render(vec![]);
        }
        let (mut output, _) = render(vec![]);
        for label in ["Listen edit", "Save edited sound"] {
            assert_eq!(
                !accessible_node(&output, label).1.is_disabled(),
                ready,
                "{label}: available={available}, missing={missing}, frames={frames}, {range}"
            );
        }
        let footer = screen(&output).node("Sample editor status").rect();
        let live_messages = screen(&output)
            .within(footer)
            .nodes()
            .filter(|node| node.node().live() == Some(egui::accesskit::Live::Polite))
            .count();
        assert_eq!(live_messages, 1, "Announce each footer message once.");
        let actions = if missing {
            assert_full_recovery_caption(&output);
            vec![("Import details", sample_editor::Action::Details)]
        } else if ready {
            vec![
                ("Listen edit", sample_editor::Action::Listen),
                ("Save edited sound", sample_editor::Action::Save),
            ]
        } else {
            vec![]
        };
        for (label, expected) in actions {
            let target = accessible_node(&output, label).0;
            render(vec![egui::Event::AccessKitActionRequest(
                egui::accesskit::ActionRequest {
                    action: egui::accesskit::Action::Focus,
                    target,
                    data: None,
                },
            )]);
            let (_, action) = render(vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)]);
            assert_eq!(
                std::mem::discriminant(&action),
                std::mem::discriminant(&expected),
                "{label} must return its action without performing audio or file work in the view."
            );
            (output, _) = render(vec![]);
        }
        if !ready {
            let reason = if missing {
                "This sound is missing and plays silence. Open Import details to resolve it."
            } else if !available {
                "Select a sound to edit."
            } else if frames == 0 {
                "This sound has no audio to edit."
            } else {
                "End time must be after Start time and within the sound."
            };
            let copies = |output: &egui::FullOutput| {
                screen(output)
                    .texts()
                    .filter(|text| {
                        text.label() == reason
                            && text
                                .clip()
                                .contains_rect(text.shape().visual_bounding_rect())
                    })
                    .count()
            };
            let footer_copies = copies(&output);
            assert!(
                footer_copies > 0,
                "The status footer must explain unavailable processing."
            );
            for label in ["Listen edit", "Save edited sound"] {
                let center = screen(&output).node(label).rect().center();
                render(vec![egui::Event::PointerMoved(center)]);
                let mut shown = false;
                for _ in 0..4 {
                    let (hovered, action) = render(vec![]);
                    assert!(matches!(action, sample_editor::Action::None));
                    shown |= copies(&hovered) > footer_copies;
                }
                assert!(
                    shown,
                    "Disabled {label} must explain why it is unavailable on hover."
                );
            }
        }
    }
}

#[test]
fn sample_editor_native_fields_slider_and_steppers_edit_only_the_draft() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    app.selection.sample = Some(1);
    app.sample_edit.open = true;
    for _ in 0..3 {
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    }
    let project = app.session.project().clone();
    let unsaved = app.session.unsaved();
    let set_value = |app: &mut MixJamApp, label: &str, value: f64| {
        let output = frame(&ctx, app, vec![], egui::Modifiers::NONE);
        let target = accessible_node(&output, label).0;
        frame(
            &ctx,
            app,
            vec![egui::Event::AccessKitActionRequest(
                egui::accesskit::ActionRequest {
                    action: egui::accesskit::Action::SetValue,
                    target,
                    data: Some(egui::accesskit::ActionData::NumericValue(value)),
                },
            )],
            egui::Modifiers::NONE,
        );
    };
    let activate = |app: &mut MixJamApp, label: &str, modifiers: egui::Modifiers| {
        let output = frame(&ctx, app, vec![], egui::Modifiers::NONE);
        focus_control(&ctx, app, &output, label);
        frame(
            &ctx,
            app,
            vec![key_event(egui::Key::Enter, modifiers)],
            modifiers,
        );
    };
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let rate = 44100.0;
    for (label, min, max) in [
        ("Start time", 0.0, 75599.0 / rate),
        ("End time", 1.0 / rate, 75600.0 / rate),
        ("Pitch value", -24.0, 24.0),
        ("Pitch (semitones)", -24.0, 24.0),
    ] {
        let node = accessible_node(&output, label).1;
        assert_eq!(node.min_numeric_value(), Some(min), "{label}");
        assert_eq!(node.max_numeric_value(), Some(max), "{label}");
    }
    set_value(&mut app, "Start time", 17.0 / rate);
    set_value(&mut app, "End time", 19.0 / rate);
    assert_eq!(
        (app.sample_edit.start, app.sample_edit.end),
        (17, 19),
        "A typed time reaches the exact frame."
    );
    activate(&mut app, "Increase End time", egui::Modifiers::NONE);
    assert_eq!(
        app.sample_edit.end, 63,
        "One step is 1 ms: 44.1 frames, rounded."
    );
    activate(&mut app, "Decrease Start time", egui::Modifiers::SHIFT);
    assert_eq!(
        app.sample_edit.start, 0,
        "Shift time stepping clamps at the source boundary."
    );
    activate(&mut app, "Increase Start time", egui::Modifiers::NONE);
    assert_eq!(app.sample_edit.start, 44);
    set_value(&mut app, "Start time", 100.0);
    set_value(&mut app, "End time", 0.0);
    assert_eq!((app.sample_edit.start, app.sample_edit.end), (75599, 1));
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    for label in ["Listen edit", "Save edited sound"] {
        assert!(
            accessible_node(&output, label).1.is_disabled(),
            "A reversed trim must remain editable without allowing audio processing."
        );
    }
    set_value(&mut app, "Start time", 0.0);
    set_value(&mut app, "End time", 75600.0 / rate);
    set_value(&mut app, "Pitch value", 3.5);
    assert_eq!(app.sample_edit.pitch, 3.5);
    activate(&mut app, "Increase Pitch", egui::Modifiers::NONE);
    assert!((app.sample_edit.pitch - 3.6).abs() < 0.0001);
    activate(&mut app, "Decrease Pitch", egui::Modifiers::SHIFT);
    assert!((app.sample_edit.pitch - 2.6).abs() < 0.0001);
    set_value(&mut app, "Pitch (semitones)", -12.0);
    assert_eq!(app.sample_edit.pitch, -12.0);
    set_value(&mut app, "Pitch value", 100.0);
    assert_eq!(app.sample_edit.pitch, 24.0);
    activate(&mut app, "Increase Pitch", egui::Modifiers::NONE);
    assert_eq!(app.sample_edit.pitch, 24.0);
    set_value(&mut app, "Pitch value", -100.0);
    assert_eq!(app.sample_edit.pitch, -24.0);
    activate(&mut app, "Decrease Pitch", egui::Modifiers::NONE);
    assert_eq!(app.sample_edit.pitch, -24.0);
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    focus_control(&ctx, &mut app, &output, "Pitch value");
    frame(
        &ctx,
        &mut app,
        vec![
            key_event(egui::Key::A, egui::Modifiers::COMMAND),
            egui::Event::Text("-4.5678".into()),
        ],
        egui::Modifiers::COMMAND,
    );
    frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)],
        egui::Modifiers::NONE,
    );
    assert_eq!(
        app.sample_edit.pitch, -4.5678,
        "The amber readout supports exact keyboard entry."
    );
    assert_eq!(app.session.project(), &project);
    assert_eq!(app.session.unsaved(), unsaved);
}

#[test]
fn sample_editor_compact_layout_uses_complete_assets_and_preserves_collapsed_edits() {
    let size = Vec2::new(960.0, 720.0);
    let viewport = Rect::from_min_size(Pos2::ZERO, size);
    each_theme(|_| {
        let (ctx, mut app) = fixture();
        ctx.enable_accesskit();
        ctx.style_mut(|style| style.animation_time = 0.0);
        app.selection.sample = Some(1);
        app.sample_edit.open = true;
        frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
        app.sample_edit.start = 123;
        app.sample_edit.end = 34567;
        app.sample_edit.pitch = -3.56789;
        let before = (
            app.sample_edit.start,
            app.sample_edit.end,
            app.sample_edit.pitch,
        );
        let mut output = egui::FullOutput::default();
        for _ in 0..4 {
            output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
        }
        let window = screen(&output).node("SAMPLE EDITOR").rect();
        assert_hardware_chassis(&output, "Granite");
        assert!(viewport.contains_rect(window));
        let footer = screen(&output).node("Sample editor status").rect();
        assert!(window.contains_rect(footer));
        let controls = [
            "Start time",
            "End time",
            "Pitch (semitones)",
            "Pitch value",
            "Listen edit",
            "Save edited sound",
            "Collapse Sample editor",
            "Close Sample editor",
        ];
        let bounds = controls.map(|label| screen(&output).node(label).rect());
        for (label, bounds) in controls.iter().zip(bounds) {
            assert!(window.contains_rect(bounds), "{label} must fit the skin.");
            assert!(!bounds.intersects(footer), "{label} must not touch status.");
        }
        let start_value = screen(&output).node("Start time").rect();
        let end_value = screen(&output).node("End time").rect();
        assert!(
            (start_value.width() - end_value.width()).abs() < 0.1,
            "Time fields must share a width."
        );
        assert!(
            (start_value.center().y - end_value.center().y).abs() < 0.1,
            "Time values must share a baseline."
        );
        for name in ["Start time", "End time", "Pitch value"] {
            let value = accessible_node(&output, name).1.value().unwrap();
            let container = screen(&output).node(name).rect();
            let glyph = screen(&output)
                .texts()
                .map(|text| (text.label(), text.shape().visual_bounding_rect()))
                .find(|(label, glyph)| *label == value && container.contains(glyph.center()))
                .map(|(_, glyph)| glyph)
                .expect("Numeric field must paint its value inside its own container.");
            let offset = (glyph.center() - container.center()).abs();
            assert!(
                offset.x <= 1.0 && offset.y <= 1.0,
                "{name} glyph offset {offset:?}"
            );
        }
        let pitch_value = screen(&output).node("Pitch value").rect();
        let pitch_rail = screen(&output).node("Pitch (semitones)").rect();
        assert!(
            (pitch_value.center().y - pitch_rail.center().y).abs() < 0.6,
            "Pitch rail and value must align vertically."
        );
        for (index, first) in bounds.iter().enumerate() {
            for (second, name) in bounds.iter().zip(controls).skip(index + 1) {
                assert!(
                    !first.intersects(*second),
                    "Controls must not overlap: {} and {name}.",
                    controls[index]
                );
            }
        }
        for label in [
            "SAMPLE EDITOR",
            "Start time",
            "End time",
            "Pitch (semitones)",
            "Listen",
            "Save edited sound",
        ] {
            assert!(
                window.contains_rect(text_rect(&output, label)),
                "{label} must remain readable inside the panel."
            );
        }
        for (label, text) in [
            ("Listen edit", "Listen"),
            ("Save edited sound", "Save edited sound"),
        ] {
            assert!(
                screen(&output)
                    .node(label)
                    .rect()
                    .shrink(2.0)
                    .contains_rect(effects_text_mesh_bounds(&output, text)),
                "{label} needs clear space inside its button."
            );
        }
        focus_control(&ctx, &mut app, &output, "Collapse Sample editor");
        frame(
            &ctx,
            &mut app,
            vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)],
            egui::Modifiers::NONE,
        );
        for _ in 0..3 {
            frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
        }
        let output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
        let collapsed = screen(&output).node("SAMPLE EDITOR").rect();
        assert_eq!(collapsed.min, window.min);
        assert_eq!(collapsed.width(), window.width());
        assert!((collapsed.height() - 44.0).abs() < 0.1);
        for label in [
            "Start time",
            "End time",
            "Trim waveform",
            "Pitch value",
            "Listen edit",
            "Sample editor status",
        ] {
            assert!(
                screen(&output).find_node(label).is_none(),
                "{label} must hide while collapsed."
            );
        }
        assert_eq!(
            (
                app.sample_edit.start,
                app.sample_edit.end,
                app.sample_edit.pitch
            ),
            before
        );
        focus_control(&ctx, &mut app, &output, "Expand Sample editor");
        frame(
            &ctx,
            &mut app,
            vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)],
            egui::Modifiers::NONE,
        );
        for _ in 0..3 {
            frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
        }
        let output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
        assert_eq!(screen(&output).node("SAMPLE EDITOR").rect(), window);
        assert_eq!(
            (
                app.sample_edit.start,
                app.sample_edit.end,
                app.sample_edit.pitch
            ),
            before
        );
        focus_control(&ctx, &mut app, &output, "Close Sample editor");
        frame(
            &ctx,
            &mut app,
            vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)],
            egui::Modifiers::NONE,
        );
        assert!(!app.sample_edit.open);
        assert_eq!(
            (
                app.sample_edit.start,
                app.sample_edit.end,
                app.sample_edit.pitch
            ),
            before
        );
    });
}

#[test]
fn collapsed_sample_editor_retains_trim_when_palette_changes_away_and_back() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    let a = app.session.library().samples[0].clone();
    let mut b = a.clone();
    b.id = 2;
    b.name = "Other source".into();
    app.session = Session::headless(
        Arc::new(Library::fixture(vec![a, b])),
        app.session.project().clone(),
    )
    .unwrap();
    app.selection.sample = Some(1);
    app.sample_edit.open = true;
    for _ in 0..3 {
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    }
    app.sample_edit.start = 100;
    app.sample_edit.end = 1000;
    app.sample_edit.pitch = 3.25;
    let before = (
        app.sample_edit.start,
        app.sample_edit.end,
        app.sample_edit.pitch,
    );
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    focus_control(&ctx, &mut app, &output, "Collapse Sample editor");
    frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)],
        egui::Modifiers::NONE,
    );
    app.selection.sample = Some(2);
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    app.selection.sample = Some(1);
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert_eq!(
        (
            app.sample_edit.start,
            app.sample_edit.end,
            app.sample_edit.pitch
        ),
        before
    );
    focus_control(&ctx, &mut app, &output, "Expand Sample editor");
    frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)],
        egui::Modifiers::NONE,
    );
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert_eq!(
        (
            app.sample_edit.start,
            app.sample_edit.end,
            app.sample_edit.pitch
        ),
        before
    );
}

#[test]
fn sample_editor_trim_uses_stereo_source_frames_and_an_exclusive_end() {
    let (context, mut app, _dir) = sample_conflicts_fixture("sample-editor-trim");
    app.session.confirm_sample_conflicts().unwrap();
    app.conflicts.open = false;
    app.selection.sample = Some(1_000_000);
    app.sample_edit.open = true;
    let path = app.session.sample_conflicts()[0].candidates[0].clone();
    Pcm {
        sample_rate: 1000,
        channels: 2,
        samples: (0..2000)
            .flat_map(|frame| {
                let value = frame as f32 / 4000.0;
                [value, -value]
            })
            .collect(),
    }
    .write_wav(&path)
    .unwrap();
    frame(&context, &mut app, vec![], egui::Modifiers::NONE);
    assert_eq!((app.sample_edit.start, app.sample_edit.end), (0, 2000));
    app.sample_edit.start = 17;
    app.sample_edit.end = 19;
    app.sample_edit.pitch = 0.0;
    let source = app.session.source_pcm(app.source_id()).unwrap();
    let edited = app.edited_pcm().unwrap();
    assert_eq!(
        (edited.channels, edited.sample_rate, edited.frames()),
        (2, 1000, 2)
    );
    assert_eq!(
        edited.samples,
        source.samples[34..38],
        "Start is inclusive, end is exclusive, and each stereo frame includes both channels."
    );
    app.sample_edit.start = 1999;
    app.sample_edit.end = 2000;
    assert_eq!(
        app.edited_pcm().unwrap().samples,
        source.samples[3998..4000]
    );
    for (start, end) in [(10, 10), (11, 10), (0, 2001)] {
        app.sample_edit.start = start;
        app.sample_edit.end = end;
        assert!(
            app.edited_pcm().is_err(),
            "Invalid trim {start}..{end} must not render."
        );
    }
    app.sample_edit.start = 0;
    app.sample_edit.end = 2000;
    app.sample_edit.pitch = 12.0;
    assert_eq!(
        app.edited_pcm().unwrap().frames(),
        1000,
        "Pitch changes source speed and duration after trimming."
    );
    app.sample_edit.pitch = -12.0;
    assert_eq!(app.edited_pcm().unwrap().frames(), 4000);
}

#[test]
fn sample_editor_trim_keeps_the_handle_grab_when_first_drag_update_is_far_away() {
    let (context, mut app) = fixture();
    context.enable_accesskit();
    app.selection.sample = Some(1);
    app.sample_edit.open = true;
    frame(&context, &mut app, vec![], egui::Modifiers::NONE);
    app.sample_edit.start = 20_000;
    app.sample_edit.end = 55_000;
    let output = frame(&context, &mut app, vec![], egui::Modifiers::NONE);
    let waveform = screen(&output).node("Trim waveform").rect();
    let plot_left = waveform.left() + 6.0;
    let plot_width = waveform.width() - 12.0;
    let position = |frame: u64| {
        Pos2::new(
            plot_left + frame as f32 / 75_600.0 * plot_width,
            waveform.center().y,
        )
    };
    let drag = |app: &mut MixJamApp, origin: Pos2, moved: Pos2| {
        pointer(&context, app, origin, true, egui::Modifiers::NONE);
        frame(
            &context,
            app,
            vec![egui::Event::PointerMoved(moved)],
            egui::Modifiers::NONE,
        );
        pointer(&context, app, moved, false, egui::Modifiers::NONE);
    };

    // The first drag frame is already 30 points past the handle. Capture must
    // use the press location because `drag_started` waits for movement.
    drag(&mut app, position(20_000), position(24_000));
    assert!(app.sample_edit.start > 20_000);
    assert_eq!(app.sample_edit.end, 55_000, "Moving Start keeps End fixed.");

    app.sample_edit.start = 20_000;
    app.sample_edit.end = 55_000;
    frame(&context, &mut app, vec![], egui::Modifiers::NONE);
    drag(&mut app, position(55_000), position(51_000));
    assert_eq!(
        app.sample_edit.start, 20_000,
        "Moving End keeps Start fixed."
    );
    assert!(app.sample_edit.end < 55_000);

    app.sample_edit.start = 20_000;
    app.sample_edit.end = 55_000;
    frame(&context, &mut app, vec![], egui::Modifiers::NONE);
    drag(&mut app, position(34_000), position(38_000));
    assert!(app.sample_edit.start < app.sample_edit.end);
    assert!(app.sample_edit.start.abs_diff(34_000) < 100);
    assert!(app.sample_edit.end.abs_diff(38_000) < 100);
}

#[test]
fn sample_editor_resets_its_range_when_a_conflict_replaces_the_same_source_id() {
    let (context, mut app, _dir) = sample_conflicts_fixture("edit-range");
    app.session.confirm_sample_conflicts().unwrap();
    app.conflicts.open = false;
    app.selection.sample = Some(1_000_000);
    app.sample_edit.open = true;
    frame(&context, &mut app, vec![], egui::Modifiers::NONE);
    assert_eq!((app.sample_edit.start, app.sample_edit.end), (0, 2000));
    app.sample_edit.start = 200;
    app.sample_edit.end = 600;
    frame(&context, &mut app, vec![], egui::Modifiers::NONE);
    assert_eq!((app.sample_edit.start, app.sample_edit.end), (200, 600));

    app.session.resolve_sample_conflict(0, 1).unwrap();
    frame(&context, &mut app, vec![], egui::Modifiers::NONE);
    assert_eq!(app.source_id(), Some(1_000_000));
    assert_eq!((app.sample_edit.start, app.sample_edit.end), (0, 2000));

    app.sample_edit.start = 300;
    app.sample_edit.end = 800;
    app.history_step(false);
    frame(&context, &mut app, vec![], egui::Modifiers::NONE);
    assert_eq!((app.sample_edit.start, app.sample_edit.end), (0, 2000));
}

#[test]
fn sample_editor_pitch_scale_shows_the_engine_pitch_range() {
    let ctx = egui::Context::default();
    configure_style(&ctx);
    ctx.enable_accesskit();
    let (mut open, mut start, mut end, mut pitch) = (true, 0, 32, 0.0);
    let mut output = egui::FullOutput::default();
    for _ in 0..4 {
        output = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(960.0, 720.0))),
                focused: true,
                ..Default::default()
            },
            |ctx| {
                sample_editor::show(
                    ctx,
                    &mut open,
                    sample_editor::Source {
                        name: "Source",
                        id: Some(1),
                        samples: &[],
                        catalog_revision: 0,
                        frames: 32,
                        sample_rate: 1000,
                        available: true,
                        missing: false,
                        peaks: mixjam_techno::application::PeakState::Pending,
                    },
                    &mut start,
                    &mut end,
                    &mut pitch,
                );
            },
        );
    }
    let semitones = mixjam_techno::application::MAX_PITCH_CENTS / 100;
    for label in [format!("-{semitones}"), format!("+{semitones}")] {
        assert!(
            screen(&output).texts().any(|text| text.label() == label),
            "The pitch scale must show the engine limit {label}."
        );
    }
}

#[test]
fn sample_editor_opts_in_to_hardware() {
    each_theme(|theme| {
        let (ctx, mut app) = fixture();
        ctx.enable_accesskit();
        app.selection.sample = Some(1);
        app.sample_edit.open = true;
        for _ in 0..3 {
            frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        }
        let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        assert_hardware_chassis(&output, "Granite");
        let speed_is_value = screen(&output).texts().any(|text| {
            text.label() == "Speed 1.00x"
                && text
                    .shape()
                    .galley
                    .job
                    .sections
                    .iter()
                    .any(|s| s.format.font_id.family == theme::value_family())
        });
        assert!(speed_is_value, "{theme:?}");
    });
}

#[test]
fn sample_editor_controls_do_not_overlap() {
    each_theme(|theme| {
        for size in [Vec2::new(960.0, 720.0), Vec2::new(1440.0, 1000.0)] {
            let (ctx, mut app) = fixture();
            ctx.enable_accesskit();
            app.selection.sample = Some(1);
            app.sample_edit.open = true;
            for _ in 0..3 {
                frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
            }
            let output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
            let window = screen(&output).node("SAMPLE EDITOR").rect().expand(0.5);
            let names = [
                "Source sound",
                "Trim waveform",
                "Start time",
                "Increase Start time",
                "Decrease Start time",
                "End time",
                "Increase End time",
                "Decrease End time",
                "Pitch (semitones)",
                "Pitch value",
                "Increase Pitch",
                "Decrease Pitch",
                "Listen edit",
                "Save edited sound",
                "Sample editor status",
            ];
            let rects: Vec<_> = names
                .into_iter()
                .map(|name| (name, screen(&output).node(name).rect()))
                .collect();
            for (name, rect) in &rects {
                assert!(
                    window.contains_rect(*rect),
                    "{theme:?} {size:?} {name}: {rect:?}"
                );
            }
            for i in 0..rects.len() {
                for j in (i + 1)..rects.len() {
                    assert!(
                        !rects[i].1.shrink(0.5).intersects(rects[j].1.shrink(0.5)),
                        "{theme:?} {size:?}: {} ({:?}) overlaps {} ({:?})",
                        rects[i].0,
                        rects[i].1,
                        rects[j].0,
                        rects[j].1
                    );
                }
            }
        }
    });
}
