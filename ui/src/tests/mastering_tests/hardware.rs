use super::*;

#[test]
fn mastering_board_opts_in_to_hardware() {
    each_theme(|theme| {
        let size = Vec2::new(1440.0, 1000.0);
        let (ctx, mut app, output) = master_board_frame(size);
        assert!(!theme::hardware(), "{theme:?} hardware scope leaked");
        assert_hardware_chassis(&output, "Indigo");
        let board_rect = screen(&output).node("Mastering board").rect();
        let (rails, displays, knobs, outside_before) =
            count_master_board_shapes(&output, board_rect);
        if theme == theme::Theme::Studio {
            assert!(
                !has_indigo_flat_frame(&output, board_rect),
                "Studio Mastering board must replace flat Indigo panel and accent stripe"
            );
            assert!(
                rails >= 2,
                "Studio Mastering board must paint horizontal rails"
            );
            assert!(
                displays >= 6,
                "Studio Mastering units, pedals, and strip must paint recessed displays (got {displays})"
            );
            assert!(
                knobs >= 6,
                "Studio Mastering board must paint spun hardware knob textures (got {knobs})"
            );
            assert_eq!(
                app.session.project().master.order.last(),
                Some(&PedalKind::Limiter)
            );
            focus_control(&ctx, &mut app, &output, "Mastering preset");
            frame_at_size(
                &ctx,
                &mut app,
                vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)],
                egui::Modifiers::NONE,
                size,
            );
            let popup = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
            assert!(
                screen(&popup).find_node("Hard Techno").is_some(),
                "Mastering preset menu must open"
            );
            let (_, _, _, outside_after) = count_master_board_shapes(&popup, board_rect);
            assert_eq!(
                outside_after, outside_before,
                "Mastering preset popup must stay flat"
            );
        } else {
            assert_eq!(
                rails, 0,
                "{theme:?} keeps its original Indigo board without Studio rails"
            );
            assert_eq!(
                displays, 0,
                "{theme:?} keeps its original signal-order strip without Studio displays"
            );
        }
    });
}

#[test]
fn mastering_board_controls_do_not_overlap() {
    each_theme(|theme| {
        for size in [Vec2::new(960.0, 720.0), Vec2::new(1440.0, 1000.0)] {
            let (ctx, mut app, output) = master_board_frame(size);
            let board_rect = screen(&output).node("Mastering board").rect();
            let controls = mastering_board_control_rects(&output, board_rect);
            assert!(
                controls.len() >= 16,
                "{theme:?} {size:?}: too few mastering board controls ({})",
                controls.len()
            );
            let outer = board_rect.expand(1.0);
            for (name, rect) in &controls {
                assert!(
                    outer.contains_rect(*rect),
                    "{theme:?} {size:?} {name}: {rect:?}"
                );
            }
            for i in 0..controls.len() {
                for j in (i + 1)..controls.len() {
                    assert!(
                        !controls[i]
                            .1
                            .shrink(0.5)
                            .intersects(controls[j].1.shrink(0.5)),
                        "{theme:?} {size:?}: {} ({:?}) overlaps {} ({:?})",
                        controls[i].0,
                        controls[i].1,
                        controls[j].0,
                        controls[j].1,
                    );
                }
            }
            let show_limiter_id = screen(&output).node("Show Limiter").id();
            frame_at_size(
                &ctx,
                &mut app,
                vec![egui::Event::AccessKitActionRequest(
                    egui::accesskit::ActionRequest {
                        action: egui::accesskit::Action::Click,
                        target: show_limiter_id,
                        data: None,
                    },
                )],
                egui::Modifiers::NONE,
                size,
            );
            let after = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
            assert_eq!(
                app.session.project().master.order.last(),
                Some(&PedalKind::Limiter)
            );
            assert!(
                screen(&after)
                    .find_node("Limiter always runs last")
                    .is_some(),
                "{theme:?} {size:?}: Limiter grip missing after reveal"
            );
        }
    });
}

#[test]
fn mastering_deep_edit_opts_in_to_hardware() {
    each_theme(|theme| {
        let size = Vec2::new(1440.0, 1000.0);
        let (ctx, mut app, output) = master_deep_edit_test_frame(size, PedalKind::Limiter);
        assert!(!theme::hardware(), "{theme:?} hardware scope leaked");
        assert_hardware_chassis(&output, "Indigo");
        let win_rect = dialog::window_rect(&ctx, master::DEEP_EDIT_TITLE).unwrap();
        let (_, displays, knobs, outside_before) = count_master_board_shapes(&output, win_rect);
        if theme == theme::Theme::Studio {
            assert!(
                !has_indigo_flat_frame(&output, win_rect),
                "Studio Mastering deep edit must replace flat Indigo panel and accent stripe"
            );
            assert!(
                displays >= 4,
                "Studio Mastering deep edit must paint ribbon, scope, readout, and telemetry displays (got {displays})"
            );
            assert!(
                knobs >= 3,
                "Studio Mastering deep edit must paint spun hardware knob textures (got {knobs})"
            );
            focus_control(&ctx, &mut app, &output, "Deep edit preset");
            frame_at_size(
                &ctx,
                &mut app,
                vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)],
                egui::Modifiers::NONE,
                size,
            );
            let popup = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
            assert!(
                screen(&popup).find_node("Hard Techno").is_some(),
                "Mastering deep edit preset menu must open"
            );
            let (_, _, _, outside_after) = count_master_board_shapes(&popup, win_rect);
            assert_eq!(
                outside_after, outside_before,
                "Mastering deep edit preset popup must stay flat"
            );
        } else {
            assert_eq!(
                displays, 0,
                "{theme:?} keeps its original Deep Edit wells without Studio displays"
            );
        }
    });
}

#[test]
fn studio_master_displays_have_one_glass_layer() {
    theme::paint_as(theme::Theme::Studio);
    let size = Vec2::new(1440.0, 1000.0);
    let (ctx, mut app, _) = master_board_frame(size);
    for (pedal, label) in [
        (PedalKind::BoosterEq, "Booster EQ curve"),
        (PedalKind::Multiband, "Multiband gain reduction L"),
    ] {
        app.boards.master_reveal = Some(pedal);
        frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
        let output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
        let display = screen(&output)
            .nodes()
            .find(|node| {
                node.node()
                    .label()
                    .or_else(|| node.value())
                    .is_some_and(|name| name.starts_with(label))
            })
            .unwrap()
            .rect();
        let layers = output
            .shapes
            .iter()
            .filter(|shape| {
                let egui::Shape::Mesh(mesh) = &shape.shape else {
                    return false;
                };
                let bounds = mesh.calc_bounds();
                display.expand(0.6).contains_rect(bounds)
                    && bounds.expand(0.6).contains_rect(display)
            })
            .count();
        assert_eq!(layers, 1, "{label} glass layers at {display:?}");
    }
}

#[test]
fn studio_master_eq_preview_glows_only_while_active() {
    theme::paint_as(theme::Theme::Studio);
    let size = Vec2::new(1440.0, 1000.0);
    let (ctx, mut app, _) = master_board_frame(size);
    for (on, bypass) in [(false, false), (true, false), (true, true)] {
        let mut chain = app.session.project().master;
        chain.set_on(PedalKind::BoosterEq, on);
        chain.bypass = bypass;
        app.session.edit(EditCommand::SetMaster(chain)).unwrap();
        let output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
        let display = screen(&output).node("Booster EQ curve").rect();
        let strokes = output
            .shapes
            .iter()
            .filter(|shape| {
                let egui::Shape::Path(path) = &shape.shape else {
                    return false;
                };
                path.points.len() == 10 && path.points.iter().all(|p| display.contains(*p))
            })
            .count();
        assert_eq!(strokes, if on && !bypass { 2 } else { 1 });
    }
}

#[test]
fn studio_master_bypass_key_shows_the_new_state_on_activation() {
    theme::paint_as(theme::Theme::Studio);
    let size = Vec2::new(1440.0, 1000.0);
    let (ctx, mut app, output) = master_deep_edit_test_frame(size, PedalKind::Limiter);
    let bypass = screen(&output).node("Deep edit bypass all");
    let output = frame_at_size(
        &ctx,
        &mut app,
        vec![egui::Event::AccessKitActionRequest(
            egui::accesskit::ActionRequest {
                action: egui::accesskit::Action::Click,
                target: bypass.id(),
                data: None,
            },
        )],
        egui::Modifiers::NONE,
        size,
    );
    assert!(app.session.project().master.bypass);
    assert_eq!(
        screen(&output)
            .within(bypass.rect())
            .text("Bypass all")
            .color(),
        theme::HARDWARE_KEY_INK,
    );
}

#[test]
fn mastering_deep_edit_controls_do_not_overlap() {
    each_theme(|theme| {
        for size in [Vec2::new(960.0, 720.0), Vec2::new(1440.0, 1000.0)] {
            let (ctx, mut app, _) = master_deep_edit_test_frame(size, PedalKind::BoosterEq);
            for kind in [
                PedalKind::BoosterEq,
                PedalKind::BusCompressor,
                PedalKind::Tape,
                PedalKind::Imaging,
                PedalKind::Multiband,
                PedalKind::Limiter,
            ] {
                app.master_deep_edit = Some(kind);
                frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
                let output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
                let win_rect = dialog::window_rect(&ctx, master::DEEP_EDIT_TITLE).unwrap();
                let controls = deep_edit_control_rects(&output);
                assert!(
                    controls.len() >= 18,
                    "{theme:?} {size:?} {kind:?}: too few controls ({})",
                    controls.len()
                );
                let outer = win_rect.expand(1.0);
                for (name, rect) in &controls {
                    assert!(
                        outer.contains_rect(*rect),
                        "{theme:?} {size:?} {kind:?} {name}: {rect:?}"
                    );
                }
                for i in 0..controls.len() {
                    for j in (i + 1)..controls.len() {
                        assert!(
                            !controls[i]
                                .1
                                .shrink(0.5)
                                .intersects(controls[j].1.shrink(0.5)),
                            "{theme:?} {size:?} {kind:?}: {} ({:?}) overlaps {} ({:?})",
                            controls[i].0,
                            controls[i].1,
                            controls[j].0,
                            controls[j].1,
                        );
                    }
                }
                if theme == theme::Theme::Studio && kind == PedalKind::Limiter {
                    let texts = screen(&output).within(win_rect);
                    for label in ["Transparent", "Punchy", "Modern"] {
                        let rendered = texts.text(label).shape();
                        assert!(
                            !rendered.galley.elided,
                            "Limiter style {label:?} truncated in Studio {size:?}"
                        );
                    }
                }
            }
        }
    });
}
