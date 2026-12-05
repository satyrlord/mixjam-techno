//! Stretch tool window controls: the Original BPM field, the Target BPM
//! slider, layout, targets and wheel input.

use super::*;

#[test]
fn stretch_hover_does_not_change_tempo_and_only_the_target_takes_the_wheel() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    app.selection.sample = Some(1);
    app.stretch.open = true;
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let mut output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    for label in ["Original BPM", "Target BPM"] {
        let modifiers = if label == "Target BPM" {
            egui::Modifiers::SHIFT
        } else {
            egui::Modifiers::NONE
        };
        let bounds = accessible_node(&output, label).1.bounds().unwrap();
        let position = Pos2::new(
            (bounds.x0 + bounds.x1) as f32 / 2.0,
            (bounds.y0 + bounds.y1) as f32 / 2.0,
        );
        let before = (app.stretch.source_bpm, app.stretch.target_bpm);
        for _ in 0..12 {
            output = frame(
                &ctx,
                &mut app,
                vec![egui::Event::PointerMoved(position)],
                egui::Modifiers::NONE,
            );
            assert_eq!(
                (app.stretch.source_bpm, app.stretch.target_bpm),
                before,
                "Hovering {label} must not change its value."
            );
        }
        frame(
            &ctx,
            &mut app,
            vec![egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: Vec2::new(0.0, 20.0),
                modifiers,
            }],
            modifiers,
        );
        // The detected tempo is corrected now and then, so the wheel never
        // changes it by accident.
        let expected = if label == "Original BPM" {
            (140.0, 140.0)
        } else {
            (140.0, 160.0)
        };
        assert_eq!((app.stretch.source_bpm, app.stretch.target_bpm), expected);
        for _ in 0..20 {
            output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
            assert_eq!(
                (app.stretch.source_bpm, app.stretch.target_bpm),
                expected,
                "A wheel event must not keep changing {label} on later frames."
            );
        }
    }
}

#[test]
fn stretch_original_field_steps_and_restores_the_detected_tempo() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    app.selection.sample = Some(1);
    app.stretch.open = true;
    for _ in 0..3 {
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    }
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert!(
        screen(&output).find_node("Use detected tempo").is_none(),
        "The reset shows only after a correction."
    );
    assert!(
        screen(&output)
            .texts()
            .any(|text| text.label() == "Detected 140 BPM"),
        "The bay names the detected tempo."
    );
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
    activate(&mut app, "Increase Original BPM", egui::Modifiers::NONE);
    assert_eq!(app.stretch.source_bpm, 141.0);
    activate(&mut app, "Decrease Original BPM", egui::Modifiers::SHIFT);
    assert_eq!(app.stretch.source_bpm, 131.0);
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let (node_id, node) = accessible_node(&output, "Original BPM");
    assert_eq!(node.min_numeric_value(), Some(30.0));
    assert_eq!(node.max_numeric_value(), Some(300.0));
    frame(
        &ctx,
        &mut app,
        vec![egui::Event::AccessKitActionRequest(
            egui::accesskit::ActionRequest {
                action: egui::accesskit::Action::SetValue,
                target: node_id,
                data: Some(egui::accesskit::ActionData::NumericValue(128.5)),
            },
        )],
        egui::Modifiers::NONE,
    );
    assert_eq!(app.stretch.source_bpm, 128.5, "Exact entry keeps decimals.");
    activate(&mut app, "Use detected tempo", egui::Modifiers::NONE);
    assert_eq!(app.stretch.source_bpm, 140.0);
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert!(screen(&output).find_node("Use detected tempo").is_none());

    // The target slider snaps to the nearest notch during a drag.
    let bounds = accessible_node(&output, "Target BPM").1.bounds().unwrap();
    let notch = |index: usize| {
        let (left, right) = (bounds.x0 as f32 + 8.0, bounds.x1 as f32 - 8.0);
        Pos2::new(
            left + (right - left) * index as f32 / 6.0,
            bounds.y0 as f32 + 10.0,
        )
    };
    pointer(&ctx, &mut app, notch(4), true, egui::Modifiers::NONE);
    for (position, expected) in [
        (notch(6), 180.0),
        (notch(0), 120.0),
        (notch(2) + Vec2::new(3.0, 0.0), 130.0),
        (notch(4) - Vec2::new(4.0, 0.0), 140.0),
    ] {
        frame(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(position)],
            egui::Modifiers::NONE,
        );
        assert_eq!(app.stretch.target_bpm, expected, "Target BPM");
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        assert_eq!(
            app.stretch.target_bpm, expected,
            "Holding the slider still must retain its value."
        );
    }
    pointer(&ctx, &mut app, notch(4), false, egui::Modifiers::NONE);
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert_eq!(app.stretch.target_bpm, 140.0);
}

#[test]
fn stretch_opens_with_source_tempo_and_accepts_accessible_adjustments() {
    let (ctx, mut app) = fixture();
    let mut sample = app.session.library().samples[0].clone();
    sample.source_bpm = 160.0;
    app.session = Session::headless(
        Arc::new(Library::fixture(vec![sample])),
        app.session.project().clone(),
    )
    .unwrap();
    app.selection.sample = Some(1);
    ctx.enable_accesskit();
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let bounds = accessible_node(&output, "Stretch").1.bounds().unwrap();
    click(
        &ctx,
        &mut app,
        Pos2::new(
            (bounds.x0 + bounds.x1) as f32 / 2.0,
            (bounds.y0 + bounds.y1) as f32 / 2.0,
        ),
        egui::Modifiers::NONE,
    );
    assert!(app.stretch.open);
    assert_eq!(app.stretch.source_bpm, 160.0);
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let (node_id, node) = accessible_node(&output, "Target BPM");
    assert_eq!(node.min_numeric_value(), Some(120.0));
    assert_eq!(node.max_numeric_value(), Some(180.0));
    frame(
        &ctx,
        &mut app,
        vec![egui::Event::AccessKitActionRequest(
            egui::accesskit::ActionRequest {
                action: egui::accesskit::Action::SetValue,
                target: node_id,
                data: Some(egui::accesskit::ActionData::NumericValue(155.0)),
            },
        )],
        egui::Modifiers::NONE,
    );
    assert_eq!(app.stretch.target_bpm, 160.0);
    frame(
        &ctx,
        &mut app,
        vec![egui::Event::AccessKitActionRequest(
            egui::accesskit::ActionRequest {
                action: egui::accesskit::Action::Decrement,
                target: node_id,
                data: None,
            },
        )],
        egui::Modifiers::NONE,
    );
    assert_eq!(app.stretch.target_bpm, 140.0);
}

#[test]
fn stretch_chassis_paints_procedurally_in_every_theme() {
    each_theme(|_| {
        let (ctx, mut app) = fixture();
        app.stretch.open = true;
        for _ in 0..3 {
            frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        }
        let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        assert_hardware_chassis(&output, "Marine");
    });
}

#[test]
fn stretch_header_controls_use_corner_positions_and_a_complete_collapsed_skin() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    app.stretch.open = true;
    app.stretch.source_bpm = 160.0;
    app.stretch.target_bpm = 120.0;
    for _ in 0..4 {
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    }
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let expanded = screen(&output).node("TIME STRETCHER").rect();
    for (name, x) in [
        ("Collapse Time Stretcher", 24.0),
        ("Close Time Stretcher", expanded.width() - 24.0),
    ] {
        assert!((screen(&output).node(name).rect().center().x - expanded.left() - x).abs() <= 1.0);
    }
    assert!(!screen(&output).shows("Help"));
    focus_control(&ctx, &mut app, &output, "Collapse Time Stretcher");
    frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)],
        egui::Modifiers::NONE,
    );
    for _ in 0..4 {
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    }
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let collapsed = screen(&output).node("TIME STRETCHER").rect();
    assert_eq!(collapsed.min, expanded.min);
    assert_eq!(collapsed.width(), expanded.width());
    assert!((collapsed.height() - 44.0).abs() < 0.1);
    for hidden in [
        "Source sound",
        "Listen to stretched sound",
        "Time Stretcher status",
    ] {
        assert!(
            screen(&output).find_node(hidden).is_none(),
            "{hidden} must hide when collapsed."
        );
    }
    focus_control(&ctx, &mut app, &output, "Expand Time Stretcher");
    frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)],
        egui::Modifiers::NONE,
    );
    for _ in 0..4 {
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    }
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert_eq!(screen(&output).node("TIME STRETCHER").rect(), expanded);
    assert_eq!(
        (app.stretch.source_bpm, app.stretch.target_bpm),
        (160.0, 120.0)
    );
    focus_control(&ctx, &mut app, &output, "Time Stretcher help");
    frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)],
        egui::Modifiers::NONE,
    );
    assert!(
        app.help.stretch,
        "The help icon must support keyboard activation."
    );
    app.help.stretch = false;
    click_named(&ctx, &mut app, "Collapse Time Stretcher");
    for _ in 0..4 {
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    }
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    focus_control(&ctx, &mut app, &output, "Close Time Stretcher");
    frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)],
        egui::Modifiers::NONE,
    );
    assert!(!app.stretch.open, "Close must work in the collapsed state.");
}

#[test]
fn musical_tools_collapsed_help_icons_preserve_processing_drafts() {
    for (tool, title, collapse, help, expand, collapse_id, height) in [
        (
            "stretch",
            "TIME STRETCHER",
            "Collapse Time Stretcher",
            "Time Stretcher help",
            "Expand Time Stretcher",
            "Time Stretcher",
            44.0,
        ),
        (
            "effects",
            "EFFECT STUDIO",
            "Collapse Effect Studio",
            "Effect Studio help",
            "Expand Effect Studio",
            "Effect Studio",
            44.0,
        ),
    ] {
        let (ctx, mut app) = fixture();
        ctx.enable_accesskit();
        ctx.style_mut(|style| style.animation_time = 0.0);
        app.selection.sample = Some(1);
        app.stretch.source_bpm = 160.0;
        app.stretch.target_bpm = 120.0;
        app.effects.state.echo.enabled = true;
        app.effects.state.dirty = 0.375;
        app.step_synth.state.steps[19] = Step::note(-7);
        app.step_synth.state.length = 32;
        app.step_synth.state.bpm = 160.0;
        match tool {
            "stretch" => app.stretch.open = true,
            "effects" => app.effects.open = true,
            _ => unreachable!(),
        }
        for _ in 0..3 {
            frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        }
        let before = (
            app.effects.state.clone(),
            app.step_synth.state.clone(),
            app.stretch.source_bpm,
            app.stretch.target_bpm,
            app.source_id(),
            app.session.project().clone(),
        );
        let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        focus_control(&ctx, &mut app, &output, collapse);
        frame(
            &ctx,
            &mut app,
            vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)],
            egui::Modifiers::NONE,
        );
        for _ in 0..3 {
            frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        }
        let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        let window = screen(&output).node(title).rect();
        assert!(
            (window.height() - height).abs() < 0.1,
            "{title} must be collapsed."
        );
        assert!(
            window.contains_rect(screen(&output).node(help).rect()),
            "The collapsed header must keep {help} available."
        );
        assert!(!accessible_node(&output, help).1.is_disabled());
        focus_control(&ctx, &mut app, &output, help);
        frame(
            &ctx,
            &mut app,
            vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)],
            egui::Modifiers::NONE,
        );
        for _ in 0..3 {
            frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        }
        let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        accessible_node(&output, &title_text(help));
        assert!(match tool {
            "stretch" => app.stretch.open && app.help.stretch,
            "effects" => app.effects.open && app.help.effects,
            _ => unreachable!(),
        });
        assert!(dialog::is_collapsed(&ctx, collapse_id));
        accessible_node(&output, expand);
        focus_control(&ctx, &mut app, &output, &format!("Close {help}"));
        frame(
            &ctx,
            &mut app,
            vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)],
            egui::Modifiers::NONE,
        );
        let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        assert!(
            (screen(&output).node(title).rect().height() - height).abs() < 0.1,
            "Closing {help} must return to the collapsed tool."
        );
        assert_eq!(
            (
                app.effects.state.clone(),
                app.step_synth.state.clone(),
                app.stretch.source_bpm,
                app.stretch.target_bpm,
                app.source_id(),
                app.session.project().clone()
            ),
            before,
            "Opening and closing {help} must preserve the source, all processing drafts, and song."
        );
        assert!(!app.session.is_stretching());
    }
}

#[test]
fn stretch_controls_accept_keyboard_input_and_keep_supported_target_tempos() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    app.selection.sample = Some(1);
    app.stretch.open = true;
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    focus_control(&ctx, &mut app, &output, "Increase Original BPM");
    frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)],
        egui::Modifiers::NONE,
    );
    assert_eq!(app.stretch.source_bpm, 141.0);
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    focus_control(&ctx, &mut app, &output, "Target BPM");
    let focused_slider = ctx.memory(|memory| memory.focused());
    frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::ArrowRight, egui::Modifiers::NONE)],
        egui::Modifiers::NONE,
    );
    assert_eq!(app.stretch.target_bpm, 160.0);
    assert_eq!(
        ctx.memory(|memory| memory.focused()),
        focused_slider,
        "Arrow keys must keep focus on the target slider."
    );
    frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::End, egui::Modifiers::NONE)],
        egui::Modifiers::NONE,
    );
    assert_eq!(app.stretch.target_bpm, 180.0);
    frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Escape, egui::Modifiers::NONE)],
        egui::Modifiers::NONE,
    );
    assert!(!app.stretch.open);
}

#[test]
fn stretch_escape_closes_an_open_list_or_a_window_above_before_the_tool() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    // Test frames share one instant; a closing window must not keep fading.
    ctx.style_mut(|style| style.animation_time = 0.0);
    app.selection.sample = Some(1);
    app.stretch.open = true;
    for _ in 0..3 {
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    }
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let bounds = accessible_node(&output, "Source sound").1.bounds().unwrap();
    click(
        &ctx,
        &mut app,
        Pos2::new(
            (bounds.x0 + bounds.x1) as f32 / 2.0,
            (bounds.y0 + bounds.y1) as f32 / 2.0,
        ),
        egui::Modifiers::NONE,
    );
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert!(egui::Popup::is_any_open(&ctx));
    frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Escape, egui::Modifiers::NONE)],
        egui::Modifiers::NONE,
    );
    assert!(
        app.stretch.open,
        "Esc must close the source list, not the tool."
    );
    for _ in 0..2 {
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    }
    assert!(!egui::Popup::is_any_open(&ctx));
    // The tool's own Help opens above it and takes Esc first.
    app.help.stretch = true;
    for _ in 0..2 {
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    }
    frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Escape, egui::Modifiers::NONE)],
        egui::Modifiers::NONE,
    );
    assert!(
        app.stretch.open,
        "Esc must not close the tool under another window."
    );
    app.help.stretch = false;
    for _ in 0..2 {
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    }
    frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Escape, egui::Modifiers::NONE)],
        egui::Modifiers::NONE,
    );
    assert!(!app.stretch.open);
}

#[test]
fn stretch_actions_fit_supported_windows_and_require_an_available_source() {
    for size in [
        Vec2::new(960.0, 720.0),
        Vec2::new(1024.0, 768.0),
        Vec2::new(1440.0, 1000.0),
    ] {
        let (ctx, mut app) = fixture();
        ctx.enable_accesskit();
        app.stretch.open = true;
        app.selection.sample = Some(1);
        for _ in 0..3 {
            frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
        }
        let output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
        let studio = theme::current() == theme::Theme::Studio;
        for text in [
            "TIME STRETCHER",
            if studio {
                "ORIGINAL BPM"
            } else {
                "Original BPM"
            },
            if studio { "TARGET BPM" } else { "Target BPM" },
            "Listen",
            "Save stretched sound",
            "No tempo change.",
        ] {
            let text_bounds = text_rect(&output, text);
            assert!(
                Rect::from_min_size(Pos2::ZERO, size).contains_rect(text_bounds),
                "{text} outside {size:?}: {text_bounds:?}"
            );
        }
        for label in ["Listen to stretched sound", "Save stretched sound"] {
            assert!(!accessible_node(&output, label).1.is_disabled());
        }
        app.selection.sample = None;
        app.selection.clip = None;
        let output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
        for label in ["Listen to stretched sound", "Save stretched sound"] {
            assert!(accessible_node(&output, label).1.is_disabled());
        }
    }
}

#[test]
fn stretch_source_names_stay_bounded_and_search_selects_the_matching_sound() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    let mut sample = app.session.library().samples[0].clone();
    sample.name = format!("{} distinctive ending.wav", "Long source name ".repeat(40));
    let mut other = sample.clone();
    other.id = 2;
    other.name = "Unique searchable sound".into();
    other.source_bpm = 160.0;
    app.session = Session::headless(
        Arc::new(Library::fixture(vec![sample, other])),
        app.session.project().clone(),
    )
    .unwrap();
    app.selection.sample = Some(1);
    app.stretch.open = true;
    for _ in 0..3 {
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    }
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let bounds = accessible_node(&output, "Source sound").1.bounds().unwrap();
    let window = accessible_node(&output, "TIME STRETCHER")
        .1
        .bounds()
        .unwrap();
    assert!(bounds.x0 >= window.x0 && bounds.x1 <= window.x1);
    assert!(
        bounds.x1 - bounds.x0 <= 620.0,
        "Long source label expanded the slot: {bounds:?}"
    );
    click(
        &ctx,
        &mut app,
        Pos2::new(
            (bounds.x0 + bounds.x1) as f32 / 2.0,
            (bounds.y0 + bounds.y1) as f32 / 2.0,
        ),
        egui::Modifiers::NONE,
    );
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    focus_control(&ctx, &mut app, &output, "Find source sound");
    let output = frame(
        &ctx,
        &mut app,
        vec![egui::Event::Text("unique".into())],
        egui::Modifiers::NONE,
    );
    let (_, node) = accessible_node(&output, "Unique searchable sound");
    let bounds = node.bounds().unwrap();
    assert!(bounds.x1 - bounds.x0 <= 620.0);
    click(
        &ctx,
        &mut app,
        Pos2::new(
            (bounds.x0 + bounds.x1) as f32 / 2.0,
            (bounds.y0 + bounds.y1) as f32 / 2.0,
        ),
        egui::Modifiers::NONE,
    );
    assert_eq!(app.selection.sample, Some(2));
    assert_eq!(app.stretch.source_bpm, 160.0);
    assert!(!egui::Popup::is_any_open(&ctx));
}

#[test]
fn stretch_source_search_refreshes_after_same_size_library_scan() {
    let dir = mixjam_techno::test_folder::TestFolder::new("mixjam-stretch-source-scan");
    let old = dir.join("old");
    let new = dir.join("new");
    std::fs::create_dir_all(&old).unwrap();
    std::fs::create_dir_all(&new).unwrap();
    for (folder, names) in [
        (&old, ["a needle.wav", "b other.wav"]),
        (&new, ["a other.wav", "b needle.wav"]),
    ] {
        for name in names {
            Pcm {
                sample_rate: 44_100,
                channels: 1,
                samples: vec![0.25; 1000],
            }
            .write_wav(&folder.join(name))
            .unwrap();
        }
    }
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    app.session = Session::headless(
        Arc::new(Library::open_wav_folder(&old, 140.0).unwrap()),
        Project::default(),
    )
    .unwrap()
    .with_settings_root(dir.join("settings"));
    app.stretch.open = true;
    app.options = None;
    for _ in 0..3 {
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    }
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let bounds = accessible_node(&output, "Source sound").1.bounds().unwrap();
    click(
        &ctx,
        &mut app,
        Pos2::new(
            (bounds.x0 + bounds.x1) as f32 / 2.0,
            (bounds.y0 + bounds.y1) as f32 / 2.0,
        ),
        egui::Modifiers::NONE,
    );
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    focus_control(&ctx, &mut app, &output, "Find source sound");
    let output = frame(
        &ctx,
        &mut app,
        vec![egui::Event::Text("needle".into())],
        egui::Modifiers::NONE,
    );
    accessible_node(&output, "a needle");
    let revision = app.session.catalog_revision();
    app.session.start_wave_scan(&[new], 140.0).unwrap();
    let deadline = std::time::Instant::now() + Duration::from_secs(30);
    while app.session.wave_scan().is_some() {
        assert!(std::time::Instant::now() < deadline);
        app.poll_application(&ctx);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(app.session.catalog_revision() > revision);
    assert_eq!(app.session.library().samples.len(), 2);
    assert!(egui::Popup::is_any_open(&ctx));
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    accessible_node(&output, "b needle");
    assert!(
        screen(&output).find_node("a other").is_none(),
        "The open source search must use the replacement library."
    );
}

#[test]
fn stretch_target_notches_are_even_and_resets_use_140_and_source_tempo() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    let mut sample = app.session.library().samples[0].clone();
    sample.source_bpm = 160.0;
    app.session = Session::headless(
        Arc::new(Library::fixture(vec![sample])),
        app.session.project().clone(),
    )
    .unwrap();
    app.selection.sample = Some(1);
    app.stretch.open = true;
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    for (index, bpm) in SUPPORTED_BPMS.into_iter().enumerate() {
        app.stretch.target_bpm = bpm;
        let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        let bounds = accessible_node(&output, "Target BPM").1.bounds().unwrap();
        let (left, right) = (bounds.x0 as f32 + 8.0, bounds.x1 as f32 - 8.0);
        let expected = Pos2::new(
            left + (right - left) * index as f32 / 6.0,
            bounds.y0 as f32 + 10.0,
        );
        assert!(
            output.shapes.iter().any(|shape| {
                let (rect, texture_id) = match &shape.shape {
                    egui::Shape::Mesh(mesh) => (mesh.calc_bounds(), mesh.texture_id),
                    egui::Shape::Rect(rect) => (rect.rect, rect.fill_texture_id()),
                    _ => return false,
                };
                texture_id != egui::TextureId::default()
                    && (rect.width() - 20.0).abs() < 0.1
                    && (rect.height() - 28.0).abs() < 0.1
                    && rect.center().distance(expected) < 0.6
            }),
            "No cap at {bpm} BPM"
        );
        let target = Rect::from_min_max(
            Pos2::new(bounds.x0 as f32, bounds.y0 as f32),
            Pos2::new(bounds.x1 as f32, bounds.y1 as f32),
        );
        let caption = format!("{bpm:.0}");
        let labels: Vec<_> = screen(&output)
            .texts()
            .filter(|text| text.label() == caption)
            .map(|text| text.rect())
            .filter(|rect| target.contains(rect.center()))
            .collect();
        assert_eq!(labels.len(), 1, "Target BPM must have one {bpm} caption");
        assert!(
            (labels[0].center().x - expected.x).abs() < 0.5,
            "{bpm} BPM must be labelled under its notch"
        );
    }
    app.stretch.source_bpm = 100.0;
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let bounds = accessible_node(&output, "Use detected tempo")
        .1
        .bounds()
        .unwrap();
    click(
        &ctx,
        &mut app,
        Pos2::new(
            (bounds.x0 + bounds.x1) as f32 / 2.0,
            (bounds.y0 + bounds.y1) as f32 / 2.0,
        ),
        egui::Modifiers::NONE,
    );
    assert_eq!(app.stretch.source_bpm, 160.0);
    // Test frames share one instant, so check the target reset in a fresh
    // context; four clicks in one would count as a quadruple click.
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    app.selection.sample = Some(1);
    app.stretch.open = true;
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let bounds = accessible_node(&output, "Target BPM").1.bounds().unwrap();
    let end = Pos2::new(bounds.x1 as f32 - 8.0, bounds.y0 as f32 + 10.0);
    click(&ctx, &mut app, end, egui::Modifiers::NONE);
    click(&ctx, &mut app, end, egui::Modifiers::NONE);
    assert_eq!(
        app.stretch.target_bpm, 140.0,
        "Double-click must reset the target to 140 BPM."
    );
}

#[test]
fn stretch_tempo_controls_wait_for_a_source() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    app.stretch.open = true;
    for _ in 0..3 {
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    }
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    for label in [
        "Original BPM",
        "Increase Original BPM",
        "Decrease Original BPM",
        "Target BPM",
    ] {
        assert!(
            accessible_node(&output, label).1.is_disabled(),
            "{label} must wait for a source sound."
        );
    }
    app.selection.sample = Some(1);
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    for label in ["Original BPM", "Increase Original BPM", "Target BPM"] {
        assert!(!accessible_node(&output, label).1.is_disabled(), "{label}");
    }
}

#[test]
fn stretch_action_labels_remain_centered_in_every_playback_state() {
    for (processing, listening, saved, listen_text) in [
        (false, false, false, "Listen"),
        (false, true, false, "Stop listening"),
        (true, false, false, "Processing..."),
        (false, false, true, "Listen"),
    ] {
        let output = stretch_layout_output(
            false,
            stretch::Feedback {
                processing,
                listening,
                saved,
                audition: Some((1, 160.0, 120.0)),
                message: None,
                error: false,
            },
        );
        for (accessible_name, visible_text) in [
            (
                if listening {
                    "Stop listening"
                } else {
                    "Listen to stretched sound"
                },
                listen_text,
            ),
            ("Save stretched sound", "Save stretched sound"),
        ] {
            let button = screen(&output).node(accessible_name).rect();
            // Measure visible glyph meshes, including the one-pixel shadow.
            let painted = screen(&output)
                .texts()
                .filter(|text| text.label() == visible_text)
                .map(|text| text.shape().visual_bounding_rect())
                .reduce(|bounds, text| bounds.union(text))
                .unwrap_or_else(|| panic!("Missing action label: {visible_text}"));
            assert!(
                button.contains_rect(painted),
                "{visible_text} leaves its button: {painted:?} / {button:?}"
            );
            let offset = painted.center() - (button.center() - Vec2::new(0.0, 1.0));
            assert!(
                offset.x.abs() <= 1.0 && offset.y.abs() <= 3.0,
                "Shared button label must stay centered: {offset:?}"
            );
        }
    }
}

#[test]
fn stretch_listen_click_keeps_the_save_button_in_the_same_frame() {
    let ctx = egui::Context::default();
    configure_style(&ctx);
    ctx.enable_accesskit();
    let (mut original, mut target, mut open) = (160.0, 120.0, true);
    let mut run = |events: Vec<egui::Event>| {
        let mut action = stretch::Action::None;
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(960.0, 720.0))),
                focused: true,
                events,
                ..Default::default()
            },
            |ctx| {
                action = stretch::show(
                    ctx,
                    &mut open,
                    stretch::Source {
                        name: "Sound",
                        id: Some(1),
                        samples: &[],
                        catalog_revision: 0,
                        missing: false,
                        bpm: 160.0,
                    },
                    stretch::Feedback {
                        processing: false,
                        listening: false,
                        saved: false,
                        audition: None,
                        message: None,
                        error: false,
                    },
                    &mut original,
                    &mut target,
                );
            },
        );
        (output, action)
    };
    let mut output = run(vec![]).0;
    for _ in 0..3 {
        output = run(vec![]).0;
    }
    let listen = screen(&output).node("Listen to stretched sound").id();
    let (output, action) = run(vec![egui::Event::AccessKitActionRequest(
        egui::accesskit::ActionRequest {
            action: egui::accesskit::Action::Click,
            target: listen,
            data: None,
        },
    )]);
    assert!(matches!(action, stretch::Action::Listen));
    assert!(
        screen(&output).find_node("Save stretched sound").is_some(),
        "The Save button must stay on screen in the frame of a Listen click."
    );
}

#[test]
fn stretch_opts_in_to_hardware() {
    each_theme(|theme| {
        let (ctx, mut app) = fixture();
        ctx.enable_accesskit();
        app.stretch.open = true;
        app.selection.sample = Some(1);
        for _ in 0..3 {
            frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        }
        let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        assert_hardware_chassis(&output, "Marine");
        let ratio_is_value = screen(&output).texts().any(|text| {
            text.label().starts_with("Speed ")
                && text
                    .shape()
                    .galley
                    .job
                    .sections
                    .iter()
                    .any(|s| s.format.font_id.family == theme::value_family())
        });
        assert!(ratio_is_value, "{theme:?}");
        if theme == theme::Theme::Studio {
            let blue = Color32::from_rgb(56, 172, 216);
            assert!(
                !output.shapes.iter().any(|shape| match &shape.shape {
                    egui::Shape::Circle(circle) => circle.fill == blue,
                    _ => false,
                }),
                "Studio Time Stretcher drops its blue knob tint."
            );
        }
    });
}

#[test]
fn stretch_controls_do_not_overlap() {
    each_theme(|theme| {
        for size in [Vec2::new(960.0, 720.0), Vec2::new(1440.0, 1000.0)] {
            let (ctx, mut app) = fixture();
            ctx.enable_accesskit();
            app.stretch.open = true;
            app.selection.sample = Some(1);
            for _ in 0..3 {
                frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
            }
            let output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
            let window = screen(&output).node("TIME STRETCHER").rect().expand(0.5);
            let names = [
                "Source sound",
                "Original BPM",
                "Increase Original BPM",
                "Decrease Original BPM",
                "Target BPM",
                "Listen to stretched sound",
                "Save stretched sound",
                "Time Stretcher status",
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
