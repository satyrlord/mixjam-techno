use super::*;

#[test]
fn the_eq_window_fits_the_smallest_viewport() {
    let viewport_size = Vec2::new(960.0, 720.0);
    let viewport = Rect::from_min_size(Pos2::ZERO, viewport_size);
    each_theme(|theme| {
        let (ctx, output) = eq_window_frame(viewport_size);
        let window = dialog::window_rect(&ctx, "Track 1 EQ").expect("EQ window open");
        assert!(
            viewport.contains_rect(window),
            "{theme:?}: window {window:?} leaves viewport {viewport:?}"
        );
        for name in [
            "Track 1 EQ previous track",
            "Track 1 EQ response curve",
            "Track 1 drive output value",
            "Track 1 ducker release value",
        ] {
            let bounds = accessible_node(&output, name)
                .1
                .bounds()
                .expect("control bounds");
            let rect = Rect::from_min_max(
                Pos2::new(bounds.x0 as f32, bounds.y0 as f32),
                Pos2::new(bounds.x1 as f32, bounds.y1 as f32),
            );
            assert!(
                window.expand(0.5).contains_rect(rect),
                "{theme:?}: {name} {rect:?} falls outside {window:?}"
            );
        }
        assert_fixed_window_holds_controls(&ctx, &output, "Track 1 EQ", "Track 1 ");
    });
}

#[test]
fn eq_controls_do_not_overlap() {
    each_theme(|theme| {
        for size in [Vec2::new(960.0, 720.0), Vec2::new(1440.0, 1000.0)] {
            let (_ctx, output) = eq_window_frame(size);
            let controls = interactive_eq_controls(&output);
            assert!(
                controls.len() >= 40,
                "{theme:?} {size:?}: too few controls ({})",
                controls.len()
            );
            for (i, (name_a, rect_a)) in controls.iter().enumerate() {
                for (name_b, rect_b) in &controls[i + 1..] {
                    assert!(
                        !rect_a.intersects(*rect_b),
                        "{theme:?} {size:?}: `{name_a}` {rect_a:?} overlaps `{name_b}` {rect_b:?}"
                    );
                }
            }
        }
        for group in ["Low", "Mid", "Peak 2", "High"] {
            for label in ["Hz", "Gain", "Q"] {
                assert!(!master::dial_row::label_repeats_group(label, group));
            }
        }
    });
}

#[test]
fn channel_strip_header_and_value_controls_keep_bounds_across_themes() {
    let names = [
        "Track 1 EQ previous track",
        "Track 1 EQ next track",
        "Reset Track 1 EQ",
        "Track 1 EQ low cut value",
        "Track 1 EQ mid gain value",
        "Track 1 drive output value",
        "Track 1 width value",
        "Track 1 ducker release value",
    ];
    let mut baseline: Option<[Rect; 8]> = None;
    each_theme(|theme| {
        let (ctx, output) = eq_window_frame(Vec2::new(960.0, 720.0));
        let offset = dialog::window_rect(&ctx, "Track 1 EQ")
            .expect("EQ window")
            .min
            .to_vec2();
        let screen = screen(&output);
        let bounds = names.map(|name| screen.node(name).rect().translate(-offset));
        if let Some(studio) = baseline {
            for ((name, actual), expected) in names.into_iter().zip(bounds).zip(studio) {
                assert!(
                    (actual.min - expected.min).length() <= 1.0
                        && (actual.size() - expected.size()).length() <= 0.5,
                    "{theme:?} {name}: {actual:?} differs from Studio {expected:?}",
                );
            }
        } else {
            baseline = Some(bounds);
        }
    });
}

#[test]
fn the_eq_window_opts_in_to_hardware() {
    each_theme(|theme| {
        let (ctx, output) = eq_window_frame(Vec2::new(1440.0, 1000.0));
        assert!(
            !theme::hardware(),
            "{theme:?}: hardware scope must close after draw"
        );
        let window = dialog::window_rect(&ctx, "Track 1 EQ").expect("EQ window open");
        let hardware_displays: Vec<Rect> = output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Rect(rect)
                    if rect.fill == theme::HARDWARE_DISPLAY && rect.rect.top() > TOP_BAR_HEIGHT =>
                {
                    Some(rect.rect)
                }
                _ => None,
            })
            .collect();
        if theme == theme::Theme::Studio {
            assert!(
                !hardware_displays.is_empty(),
                "Studio EQ window must paint hardware displays"
            );
            assert!(
                hardware_displays
                    .iter()
                    .all(|rect| window.expand(2.0).contains_rect(*rect)),
                "Hardware display leaked outside EQ window: {hardware_displays:?} vs {window:?}"
            );
            assert!(screen(&output).within(window).shows("RESET"));
            assert!(screen(&output).within(window).shows("FILTER"));
        } else {
            assert!(
                hardware_displays.is_empty(),
                "{theme:?} must keep its native material instead of Studio hardware"
            );
            assert!(screen(&output).within(window).shows("Reset"));
        }
    });
}

#[test]
fn the_eq_scopes_share_one_display() {
    let scope_names = [
        "Track 1 EQ response curve",
        "Track 1 drive transfer curve",
        "Track 1 compressor gain reduction",
        "Track 1 ducker gain reduction",
    ];
    each_theme(|theme| {
        let (_ctx, output) = eq_window_frame(Vec2::new(1440.0, 1000.0));
        let mut scope_rects = Vec::new();
        for name in scope_names {
            let bounds = accessible_node(&output, name).1.bounds().expect(name);
            scope_rects.push(Rect::from_min_max(
                Pos2::new(bounds.x0 as f32, bounds.y0 as f32),
                Pos2::new(bounds.x1 as f32, bounds.y1 as f32),
            ));
        }
        let shared_displays: Vec<Rect> = output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Rect(rect)
                    if rect.fill == theme::HARDWARE_DISPLAY
                        && rect.rect.width() > 700.0
                        && rect.rect.height() > 50.0 =>
                {
                    Some(rect.rect)
                }
                _ => None,
            })
            .collect();
        for name in &scope_names[2..] {
            let node = screen(&output).node(name);
            assert_eq!(
                node.value(),
                Some("Current reduction 0.0 dB"),
                "{theme:?} {name} must state its reading"
            );
        }
        if theme == theme::Theme::Studio {
            assert_eq!(
                shared_displays.len(),
                1,
                "Studio EQ must draw one 736x104 shared display: {shared_displays:?}"
            );
            let display = shared_displays[0];
            assert!((display.height() - 104.0).abs() <= 2.0, "{display:?}");
            let dividers = output
                .shapes
                .iter()
                .filter(|shape| match &shape.shape {
                    egui::Shape::LineSegment { points: [a, b], .. } => {
                        (a.x - b.x).abs() < 0.5
                            && (b.y - a.y).abs() > 80.0
                            && display.contains(*a)
                            && display.contains(*b)
                    }
                    _ => false,
                })
                .count();
            assert_eq!(dividers, 3, "shared display must draw 3 divider lines");
            let value_texts = screen(&output)
                .within(display)
                .texts()
                .filter(|text| {
                    text.shape()
                        .galley
                        .job
                        .sections
                        .iter()
                        .any(|s| s.format.font_id.family == theme::value_family())
                })
                .count();
            assert!(value_texts >= 8, "values in display must use Value font");
        } else {
            assert!(
                shared_displays.is_empty(),
                "{theme:?} must keep separate scope recesses"
            );
            for (i, a) in scope_rects.iter().enumerate() {
                for b in &scope_rects[i + 1..] {
                    assert!(
                        !a.intersects(*b),
                        "{theme:?} scopes must remain separate: {a:?} vs {b:?}"
                    );
                }
            }
        }
    });
}

#[test]
fn section_keys_keep_their_power_names() {
    let power_names = [
        "Track 1 EQ power",
        "Track 1 drive power",
        "Track 1 compressor power",
        "Track 1 ducker power",
    ];
    each_theme(|theme| {
        let (ctx, mut app) = fixture();
        ctx.enable_accesskit();
        app.eq_track = Some(0);
        for _ in 0..4 {
            frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        }
        for power in power_names {
            let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
            assert_eq!(
                accessible_node(&output, power).1.role(),
                egui::accesskit::Role::CheckBox,
                "{theme:?}: missing checkbox {power}"
            );
            click_named(&ctx, &mut app, power);
        }
        let track = &app.session.project().tracks[0];
        assert!(track.eq.on && track.drive.on && track.compressor.on && track.ducker.on);
        let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        let window = dialog::window_rect(&ctx, "Track 1 EQ").expect("EQ window");
        if theme == theme::Theme::Studio {
            let scope = screen(&output).node("Track 1 EQ response curve").rect();
            for key in ["EQ", "DRIVE", "COMP", "DUCK"] {
                assert!(
                    screen(&output)
                        .within(window)
                        .texts()
                        .any(|text| text.label() == key && text.rect().top() > scope.bottom()),
                    "missing Studio section key label {key}"
                );
            }
            assert!(
                !screen(&output).within(window).shows("Power"),
                "Studio EQ bays must use section keys instead of Power switches"
            );
        } else {
            assert!(screen(&output).within(window).shows("Power"));
        }
    });
}

#[test]
fn studio_drive_scope_announces_its_power_state() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    app.eq_track = Some(0);
    let mods = egui::Modifiers::NONE;
    for _ in 0..4 {
        frame(&ctx, &mut app, vec![], mods);
    }
    let output = frame(&ctx, &mut app, vec![], mods);
    assert_eq!(
        accessible_node(&output, "Drive Curve").1.value(),
        Some("Non-linear transfer curve (Off)"),
    );
    click_named(&ctx, &mut app, "Track 1 drive power");
    let output = frame(&ctx, &mut app, vec![], mods);
    assert_eq!(
        accessible_node(&output, "Drive Curve").1.value(),
        Some("Non-linear transfer curve (Active)"),
    );
}

#[test]
fn switching_themes_back_to_studio_with_eq_open_keeps_print_and_value_fonts() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    app.eq_track = Some(0);
    for _ in 0..4 {
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    }
    for next in [
        theme::Theme::Aero,
        theme::Theme::Vintage,
        theme::Theme::Studio,
    ] {
        app.session.set_theme_fixture(next);
        let transition = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        let settled = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        if next == theme::Theme::Studio {
            let window = dialog::window_rect(&ctx, "Track 1 EQ").expect("EQ window open");
            for output in [&transition, &settled] {
                let texts = screen(output).within(window);
                let reset = texts.text("RESET").format();
                assert_eq!(reset.font_id.family, theme::print_family());
                let reduction = texts.text("0.0 dB").format();
                assert_eq!(reduction.font_id.family, theme::value_family());
            }
        }
    }
    theme::paint_as(theme::Theme::Studio);
}
