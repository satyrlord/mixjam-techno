use super::*;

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
