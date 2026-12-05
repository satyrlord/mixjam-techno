use super::*;

#[test]
fn project_tempo_slider_drag_is_one_undo_step() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    // Simulated frames can take longer than the user's gesture under load.
    app.session.hold_gestures();
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let bounds = accessible_node(&output, "Project BPM").1.bounds().unwrap();
    let notch = |index: usize| {
        let (left, right) = (bounds.x0 as f32 + 8.0, bounds.x1 as f32 - 32.0);
        Pos2::new(
            left + (right - left) * index as f32 / 6.0,
            (bounds.y0 + bounds.y1) as f32 / 2.0,
        )
    };
    assert_eq!(app.session.project().bpm, 140.0);
    assert!(!app.session.unsaved());
    pointer(&ctx, &mut app, notch(4), true, egui::Modifiers::NONE);
    for (index, expected) in [(3, 135.0), (2, 130.0), (1, 125.0)] {
        frame(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(notch(index))],
            egui::Modifiers::NONE,
        );
        assert_eq!(app.session.project().bpm, expected);
    }
    pointer(&ctx, &mut app, notch(1), false, egui::Modifiers::NONE);
    assert!(app.session.unsaved());
    assert!(app.session.history_step(false).unwrap());
    assert_eq!(
        app.session.project().bpm,
        140.0,
        "Undo must restore the tempo before the complete drag."
    );
    assert!(!app.session.history_step(false).unwrap());
    assert!(app.session.history_step(true).unwrap());
    assert_eq!(app.session.project().bpm, 125.0);
}

#[test]
fn native_tempo_slider_and_pan_controls_accept_user_input() {
    let ctx = egui::Context::default();
    configure_style(&ctx);
    let bpm = std::cell::Cell::new(140.0);
    let mut pan = 0.0;
    let mut draw = |events: Vec<egui::Event>| {
        let mut tempo_rect = Rect::NOTHING;
        let mut pan_rect = Rect::NOTHING;
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(500.0, 400.0))),
                events,
                focused: true,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let mut value = bpm.get();
                    tempo_rect = bpm_picker(ui, "Fixture tempo", &mut value, 150.0).rect;
                    bpm.set(value);
                    pan_rect = pan_control(ui, "Track 1", &mut pan, false).rect;
                });
            },
        );
        (output, tempo_rect, pan_rect)
    };
    let (_, tempo, _) = draw(vec![]);
    let mouse = |pos, pressed| {
        vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            },
        ]
    };
    // Seven even notches between the cap's end positions; the value
    // reads in the last 24 points.
    let notch = |index: usize| {
        let (left, right) = (tempo.left() + 8.0, tempo.right() - 32.0);
        Pos2::new(left + (right - left) * index as f32 / 6.0, tempo.center().y)
    };
    for (index, expected) in [(3, 135.0), (1, 125.0), (6, 180.0)] {
        draw(mouse(notch(index), true));
        draw(mouse(notch(index), false));
        assert_eq!(bpm.get(), expected, "notch {index}");
    }
    // Dragging snaps to the nearest notch; the arrow keys then step.
    draw(mouse(notch(0), true));
    draw(vec![egui::Event::PointerMoved(
        notch(2) + Vec2::new(4.0, 0.0),
    )]);
    draw(mouse(notch(2) + Vec2::new(4.0, 0.0), false));
    assert_eq!(bpm.get(), 130.0);
    draw(vec![key_event(
        egui::Key::ArrowRight,
        egui::Modifiers::NONE,
    )]);
    assert_eq!(bpm.get(), 135.0);
    draw(vec![key_event(egui::Key::End, egui::Modifiers::NONE)]);
    assert_eq!(bpm.get(), 180.0);
    draw(vec![key_event(egui::Key::ArrowLeft, egui::Modifiers::NONE)]);
    assert_eq!(bpm.get(), 160.0);
    let (_, _, pan_rect) = draw(vec![]);
    draw(mouse(
        Pos2::new(pan_rect.right() - 2.0, pan_rect.center().y),
        true,
    ));
    draw(mouse(
        Pos2::new(pan_rect.right() - 2.0, pan_rect.center().y),
        false,
    ));
    assert_eq!(bpm.get(), 160.0);
    assert!(pan > 0.95 && pan <= 1.0);
}

#[test]
fn song_length_metadata_does_not_move_the_transport_controls() {
    each_theme(|theme| {
        for width in [960.0, 1440.0] {
            for title in ["A", "Song"] {
                let (ctx, mut app) = fixture();
                ctx.enable_accesskit();
                let mut project = app.session.project().clone();
                project.title = title.into();
                project.clips.clear();
                app.session = Session::headless(
                    Arc::new(Library::fixture(app.session.library().samples.to_vec())),
                    project,
                )
                .unwrap();
                app.session.set_theme_fixture(theme);
                let size = Vec2::new(width, 1000.0);
                let controls = |output: &egui::FullOutput| {
                    TRANSPORT_BUTTONS
                        .map(|button| screen(output).node(button).rect())
                        .into_iter()
                        .chain(
                            ["Recording track", "Project BPM", "Help"]
                                .map(|name| screen(output).node(name).rect()),
                        )
                        .collect::<Vec<_>>()
                };
                for _ in 0..3 {
                    frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
                }
                let output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
                let before = controls(&output);
                for bar in [0, 9, 99, 999] {
                    app.session.place(1, 0, bar * TICKS_PER_BAR).unwrap();
                    let output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
                    assert_eq!(
                        controls(&output),
                        before,
                        "Song length must not move transport controls: {title}, {width}, {bar}."
                    );
                }
                app.session.edit(EditCommand::SetTempo(160.0)).unwrap();
                let output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
                assert_eq!(
                    controls(&output),
                    before,
                    "Tempo changes only the metadata."
                );
            }
        }
    });
}

#[test]
fn top_bar_names_every_control_inside_the_bar_at_every_supported_size() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    let controls: Vec<&str> = TRANSPORT_BUTTONS
        .into_iter()
        .chain([
            "MixJam Techno tribal mask",
            RailIcon::Record.label(),
            "Recording track",
            "Project BPM",
            "Undo",
            "Redo",
            "Help",
        ])
        .collect();
    for size in [
        Vec2::new(960.0, 720.0),
        Vec2::new(1024.0, 768.0),
        Vec2::new(1440.0, 1000.0),
        Vec2::new(1920.0, 1080.0),
    ] {
        frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
        let output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
        let bar = Rect::from_min_max(Pos2::ZERO, Pos2::new(size.x, 64.0)).expand(0.5);
        let mut rects: Vec<(&str, Rect)> = controls
            .iter()
            .map(|name| (*name, screen(&output).node(name).rect()))
            .collect();
        for text in ["MIXJAM", "TECHNO", "00 : 00"] {
            rects.push((text, accessible_label(&output, text)));
        }
        for (name, rect) in &rects {
            assert!(bar.contains_rect(*rect), "{size:?} {name}: {rect:?}");
        }
        // Left to right, without overlap, below the brand.
        rects.sort_by(|a, b| a.1.left().total_cmp(&b.1.left()));
        for pair in rects.windows(2) {
            if pair[0].0 == "MIXJAM" || pair[1].0 == "TECHNO" {
                continue;
            }
            assert!(
                pair[0].1.right() <= pair[1].1.left() + 0.5,
                "{size:?}: {} overlaps {}",
                pair[0].0,
                pair[1].0
            );
        }
    }
}

#[test]
fn score_toolbar_controls_fit_with_the_inspector_open() {
    each_theme(|theme| {
        let (ctx, mut app) = fixture();
        ctx.enable_accesskit();
        app.open_sounds_panel();
        app.open_inspector();
        for size in [
            Vec2::new(960.0, 720.0),
            Vec2::new(1024.0, 768.0),
            Vec2::new(1134.0, 768.0),
            Vec2::new(1440.0, 1000.0),
        ] {
            for _ in 0..3 {
                frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
            }
            let output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
            let inspector =
                egui::containers::panel::PanelState::load(&ctx, egui::Id::new("inspector"))
                    .unwrap()
                    .rect;
            let controls = [
                "Automation lane",
                "Follow",
                "Sections",
                "Zoom",
                "Maximise the score",
            ]
            .map(|name| screen(&output).node(name).rect());
            for rect in controls {
                assert!(
                    rect.right() <= inspector.left() - 18.0 + 0.5,
                    "{theme:?}, {size:?}: {rect:?} must stay inside the score."
                );
            }
            for pair in controls.windows(2) {
                assert!(pair[0].right() <= pair[1].left(), "{pair:?}");
            }
        }
    });
}

#[test]
fn a_secondary_press_on_the_tempo_slider_keeps_the_tempo() {
    for add_primary in [false, true] {
        let (ctx, mut app) = fixture();
        ctx.enable_accesskit();
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        let slider = screen(&output).node("Project BPM").rect();
        let low = slider.left_center() + Vec2::new(8.0, 0.0);
        let aside = low + Vec2::new(2.0, 0.0);
        let before = app.session.project().bpm;
        if add_primary {
            button_at(&ctx, &mut app, low, egui::PointerButton::Secondary, true);
            frame(
                &ctx,
                &mut app,
                vec![egui::Event::PointerMoved(aside)],
                egui::Modifiers::NONE,
            );
            pointer(&ctx, &mut app, aside, true, egui::Modifiers::NONE);
            pointer(&ctx, &mut app, aside, false, egui::Modifiers::NONE);
            button_at(&ctx, &mut app, aside, egui::PointerButton::Secondary, false);
        } else {
            secondary_drag(&ctx, &mut app, low, aside);
        }
        assert_eq!(
            app.session.project().bpm,
            before,
            "Only the primary button moves a slider (add_primary={add_primary})."
        );
        drag(&ctx, &mut app, low, aside, egui::Modifiers::NONE);
        assert_ne!(
            app.session.project().bpm,
            before,
            "The primary button must still move the slider."
        );
    }
}

#[test]
fn transport_opts_in_to_hardware() {
    each_theme(|theme| {
        let (ctx, mut app) = fixture();
        ctx.enable_accesskit();
        let output = frame_at_size(
            &ctx,
            &mut app,
            vec![],
            egui::Modifiers::NONE,
            Vec2::new(1440.0, 1000.0),
        );
        let top_grain = output.shapes.iter().any(|shape| match &shape.shape {
            egui::Shape::Rect(rect) => {
                rect.fill_texture_id() != egui::TextureId::default()
                    && rect.rect.bottom() <= TOP_BAR_HEIGHT + 1.0
                    && rect.rect.width() > 300.0
            }
            _ => false,
        });
        let value_font = screen(&output).texts().any(|text| {
            text.label() == "00 : 00"
                && text
                    .shape()
                    .galley
                    .job
                    .sections
                    .iter()
                    .any(|s| s.format.font_id.family == theme::value_family())
        });
        assert_eq!(top_grain, theme == theme::Theme::Studio, "{theme:?}");
        assert!(value_font, "{theme:?}");
    });

    // When Record is active in Studio hardware mode, its key lights coral.
    let ctx = egui::Context::default();
    configure_style(&ctx);
    let rec_output = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            theme::with_hardware(|| {
                transport_button(ui, 42.0, TransportIcon::Record, true, "Record");
            });
        });
    });
    let lit_coral = rec_output.shapes.iter().any(|shape| match &shape.shape {
        egui::Shape::Rect(filled) => {
            let [r, g, b, _] = filled.fill.to_array();
            r > g.saturating_add(60) && b >= g.saturating_sub(15)
        }
        _ => false,
    });
    assert!(lit_coral, "Active Record key must light coral in Studio.");
}

#[test]
fn the_active_record_ring_keeps_its_size_outside_hardware() {
    each_theme(|theme| {
        for hardware in [false, theme == theme::Theme::Studio] {
            let ctx = egui::Context::default();
            configure_style(&ctx);
            let output = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let mut show = || {
                        transport_button(ui, 42.0, TransportIcon::Record, true, "Record");
                    };
                    if hardware {
                        theme::with_hardware(show);
                    } else {
                        show();
                    }
                });
            });
            let (radius, width) = if hardware { (12.5, 1.2) } else { (13.0, 1.0) };
            assert!(
                output.shapes.iter().any(|shape| matches!(
                    &shape.shape,
                    egui::Shape::Circle(circle)
                        if circle.radius == radius && circle.stroke.width == width
                )),
                "{theme:?} hardware={hardware}"
            );
        }
    });
}

#[test]
fn transport_controls_do_not_overlap() {
    each_theme(|theme| {
        for size in [Vec2::new(960.0, 720.0), Vec2::new(1440.0, 1000.0)] {
            let (ctx, mut app) = fixture();
            ctx.enable_accesskit();
            for _ in 0..2 {
                frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
            }
            let output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
            let bar = Rect::from_min_max(Pos2::ZERO, Pos2::new(size.x, TOP_BAR_HEIGHT)).expand(0.5);
            let mut rects: Vec<(&str, Rect)> = TRANSPORT_BUTTONS
                .into_iter()
                .chain(["Recording track", "Project BPM", "Undo", "Redo", "Help"])
                .map(|name| (name, screen(&output).node(name).rect()))
                .collect();
            rects.push(("00 : 00", accessible_label(&output, "00 : 00")));
            for (name, rect) in &rects {
                assert!(
                    bar.contains_rect(*rect),
                    "{theme:?} {size:?} {name}: {rect:?}"
                );
            }
            rects.sort_by(|a, b| a.1.left().total_cmp(&b.1.left()));
            for pair in rects.windows(2) {
                assert!(
                    pair[0].1.right() <= pair[1].1.left() + 0.5,
                    "{theme:?} {size:?}: {} overlaps {}",
                    pair[0].0,
                    pair[1].0
                );
            }
        }
    });
}

#[test]
fn transport_readouts_fit_long_songs() {
    each_theme(|theme| {
        let (ctx, mut app) = fixture();
        app.session.edit(EditCommand::SetTempo(120.0)).unwrap();
        app.session.seek(3000 * TICKS_PER_BAR);
        let compact = frame_at_size(
            &ctx,
            &mut app,
            vec![],
            egui::Modifiers::NONE,
            Vec2::new(960.0, 720.0),
        );
        let time = screen(&compact).text("100 : 00");
        assert!(
            time.clip()
                .contains_rect(time.shape().visual_bounding_rect()),
            "{theme:?}: compact time must show every digit"
        );

        app.session.seek(4096 * TICKS_PER_BAR - 1);
        let wide = frame_at_size(
            &ctx,
            &mut app,
            vec![],
            egui::Modifiers::NONE,
            Vec2::new(1440.0, 1000.0),
        );
        let position = screen(&wide).text("4096 . 4");
        assert!(
            position
                .clip()
                .contains_rect(position.shape().visual_bounding_rect())
                && position.shape().visual_bounding_rect().right() <= position.rect().left() + 44.0,
            "{theme:?}: bar and beat must fit in their slot"
        );
    });
}

#[test]
fn the_wide_header_divider_reserves_the_same_space_in_every_theme() {
    let mut gap = None;
    each_theme(|theme| {
        let (ctx, mut app) = fixture();
        let title = app.session.project().title.clone();
        let output = frame_at_size(
            &ctx,
            &mut app,
            vec![],
            egui::Modifiers::NONE,
            Vec2::new(1440.0, 1000.0),
        );
        let brand_right = text_rect(&output, "MIXJAM")
            .right()
            .max(text_rect(&output, "TECHNO").right());
        let (song, _) = song_name_text(&output, &title);
        let current = song.left() - brand_right;
        let expected = *gap.get_or_insert(current);
        assert!(
            (current - expected).abs() <= 0.5,
            "{theme:?}: gap {current} differs from {expected}"
        );
    });
}

#[test]
fn header_actions_remain_accessible_without_artwork() {
    each_theme(|theme| {
        let (ctx, mut app) = fixture();
        app.rail_icons = Some(Err("Fixture artwork missing".into()));
        ctx.enable_accesskit();
        let size = Vec2::new(960.0, 720.0);
        let header = Rect::from_min_size(Pos2::ZERO, Vec2::new(size.x, TOP_BAR_HEIGHT));
        let frame =
            |app: &mut MixJamApp| frame_at_size(&ctx, app, vec![], egui::Modifiers::NONE, size);
        let _ = frame(&mut app);
        let output = frame(&mut app);
        for (name, enabled) in [("Undo", false), ("Redo", false), ("Help", true)] {
            let control = screen(&output).node(name);
            let caption = screen(&output).within(header).text(name);
            assert!(header.contains_rect(control.rect()), "{theme:?} {name}");
            assert!(caption.whole() && !caption.shape().galley.elided);
            assert_eq!(accessible_node(&output, name).1.is_disabled(), !enabled);
        }

        app.session.edit(EditCommand::SetTempo(160.0)).unwrap();
        let output = frame(&mut app);
        assert!(!accessible_node(&output, "Undo").1.is_disabled());
        assert!(accessible_node(&output, "Redo").1.is_disabled());
    });
}
