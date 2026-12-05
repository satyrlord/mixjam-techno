use super::*;

#[test]
fn studio_fx_macro_values_share_one_recess_per_card() {
    theme::paint_as(theme::Theme::Studio);
    for size in [Vec2::new(960.0, 720.0), Vec2::new(1440.0, 1000.0)] {
        let (_, _, output) = fx_rack_test_frame(size);
        let s = screen(&output);
        let division = s.node("FX 1 left division");
        let return_level = s.node("FX 1 return level value");
        let shared = output.shapes.iter().any(|shape| {
            matches!(&shape.shape, egui::Shape::Rect(face)
                if face.fill == theme::HARDWARE_DISPLAY
                    && face.rect.contains(division.rect().center())
                    && face.rect.contains(return_level.rect().center()))
        });
        assert!(
            shared,
            "{size:?}: Sync and numeric values share one display"
        );
        let division_text = s
            .within(division.rect())
            .text(division.node().value().unwrap());
        assert_eq!(division_text.format().font_id.family, theme::value_family());
        assert!(!division_text.shape().galley.elided);
    }
}

#[test]
fn fx_rack_opts_in_to_hardware() {
    each_theme(|theme| {
        let (ctx, mut app, output) = fx_rack_test_frame(Vec2::new(1440.0, 1000.0));
        assert!(!theme::hardware(), "{theme:?} hardware scope leaked");
        assert_hardware_chassis(&output, "Marine");
        let board_rect = screen(&output).node("FX returns board").rect();
        let (displays, knobs, outside_before) = fx_hardware_shape_counts(&output, board_rect);
        if theme == theme::Theme::Studio {
            assert!(
                !has_marine_flat_frame(&output, board_rect),
                "Studio FX rack frame must replace flat Marine panel and accent stripe"
            );
            assert!(
                count_fx_rack_rails(&output, board_rect) >= 2,
                "Studio FX rack must draw top and bottom hardware rails"
            );
            assert_eq!(
                displays, 6,
                "Each populated Studio FX unit has two displays"
            );
            assert!(
                knobs >= 12,
                "Studio FX units must render spun hardware knob textures, got {knobs}"
            );
            focus_control(&ctx, &mut app, &output, "FX 1 effect");
            frame(
                &ctx,
                &mut app,
                vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)],
                egui::Modifiers::NONE,
            );
            let popup = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
            assert!(
                screen(&popup).find_node("Emberform Drive").is_some(),
                "FX effect menu must open"
            );
            let (_, _, outside_after) = fx_hardware_shape_counts(&popup, board_rect);
            assert_eq!(outside_after, outside_before, "FX combo popup stays flat");
        } else {
            assert_eq!(
                count_fx_rack_rails(&output, board_rect),
                0,
                "{theme:?} keeps its original Marine board without Studio rails"
            );
            assert_eq!(
                displays, 0,
                "{theme:?} keeps its original unit wells without Studio displays"
            );
        }
    });
}

#[test]
fn fx_rack_controls_do_not_overlap() {
    each_theme(|theme| {
        for size in [Vec2::new(960.0, 720.0), Vec2::new(1440.0, 1000.0)] {
            let (_, _, output) = fx_rack_test_frame(size);
            let board_rect = screen(&output).node("FX returns board").rect();
            let controls = container_control_rects(&output, board_rect, "FX returns board");
            assert!(
                controls.len() >= 20,
                "{theme:?} {size:?}: expected FX rack controls, found {}",
                controls.len()
            );
            assert_controls_contained_and_disjoint(
                board_rect,
                &controls,
                &format!("{theme:?} {size:?}"),
            );
            let clear_all = screen(&output).node("Clear all FX tails").rect();
            assert!(
                !clear_all.shrink(0.5).intersects(board_rect.shrink(0.5)),
                "{theme:?} {size:?}: toolbar button Clear all FX tails overlaps board"
            );
        }
    });
}

#[test]
fn fx_deep_edit_opts_in_to_hardware() {
    each_theme(|theme| {
        let size = Vec2::new(1440.0, 1000.0);
        let (ctx, mut app, output) = fx_deep_edit_test_frame(size, 2);
        assert!(!theme::hardware(), "{theme:?} hardware scope leaked");
        assert_hardware_chassis(&output, "Marine");
        let win_rect = dialog::window_rect(&ctx, fx::DEEP_EDIT_TITLE).unwrap();
        let (displays, knobs, outside_before) = fx_hardware_shape_counts(&output, win_rect);
        if theme == theme::Theme::Studio {
            assert!(
                !has_marine_flat_frame(&output, win_rect),
                "Studio FX Deep Edit must replace flat Marine panel and accent stripe"
            );
            assert_eq!(
                displays, 5,
                "Drive window uses 1 meter+tail display, 1 scope, and 3 row readout strips"
            );
            assert!(
                knobs >= 12,
                "Studio FX Deep Edit must paint spun hardware knob textures, got {knobs}"
            );
            click_named(&ctx, &mut app, "Deep edit bus 2");
            let reverb = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
            let reverb_win = dialog::window_rect(&ctx, fx::DEEP_EDIT_TITLE).unwrap();
            let (rev_displays, _, _) = fx_hardware_shape_counts(&reverb, reverb_win);
            assert_eq!(
                rev_displays, 6,
                "Reverb uses 1 shared meter+tail display, 1 shared Decay & Space scope, and 4 row strips"
            );
            focus_control(&ctx, &mut app, &reverb, "Deep edit effect");
            frame_at_size(
                &ctx,
                &mut app,
                vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)],
                egui::Modifiers::NONE,
                size,
            );
            let popup = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
            assert!(
                screen(&popup).find_node("Emberform Drive").is_some(),
                "Deep edit effect menu must open"
            );
            let (_, _, outside_after) = fx_hardware_shape_counts(&popup, reverb_win);
            assert_eq!(
                outside_after, outside_before,
                "Deep edit effect popup must stay flat"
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
fn fx_deep_edit_controls_do_not_overlap() {
    use mixjam_techno::application::fx::{
        Aetherform, DistortionShape, Echoform, Emberform, Module,
    };
    each_theme(|theme| {
        for size in [Vec2::new(960.0, 720.0), Vec2::new(1440.0, 1000.0)] {
            let (ctx, mut app, _) = fx_deep_edit_test_frame(size, 0);
            for (bus_idx, module) in [
                Module::Empty,
                Module::EchoformDelay(Echoform::default()),
                Module::AetherformReverb(Aetherform {
                    shimmer_enabled: true,
                    ..Aetherform::default()
                }),
                Module::EmberformDrive(Emberform {
                    shape: DistortionShape::Bitcrush,
                    ..Emberform::default()
                }),
            ]
            .into_iter()
            .enumerate()
            {
                let mut fx = app.session.project().fx;
                fx.buses[bus_idx].module = module;
                app.session.edit(EditCommand::SetEffects(fx)).unwrap();
                app.fx_deep_edit = Some(bus_idx);
                frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
                let output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
                let win_rect = dialog::window_rect(&ctx, fx::DEEP_EDIT_TITLE).unwrap();
                let controls = fx_deep_edit_control_rects(&output);
                assert!(
                    controls.len() >= 8,
                    "{theme:?} {size:?} bus {bus_idx}: too few controls ({})",
                    controls.len()
                );
                assert_controls_contained_and_disjoint(
                    win_rect,
                    &controls,
                    &format!("{theme:?} {size:?} bus {bus_idx}"),
                );
            }
        }
    });
}

#[test]
fn fx_deep_edit_tab_title_clears_bypass_and_solo_badges() {
    use mixjam_techno::application::fx::{Aetherform, Module};

    each_theme(|theme| {
        let size = Vec2::new(960.0, 720.0);
        let (ctx, mut app, _) = fx_deep_edit_test_frame(size, 1);
        let mut fx = app.session.project().fx;
        fx.buses[1].module = Module::AetherformReverb(Aetherform {
            bypass: true,
            ..Aetherform::default()
        });
        app.session.edit(EditCommand::SetEffects(fx)).unwrap();
        app.session.toggle_fx_solo(1);
        let output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
        let screen = screen(&output);
        let tab_rect = screen.node("Deep edit bus 2").rect();
        let tab = screen.within(tab_rect);
        let title = tab.text("FX 2 · Reverb");
        assert!(title.whole() && !title.shape().galley.elided, "{theme:?}");
        let badges = ["BYP", "S"].map(|badge| tab.text(badge));
        for badge in badges {
            assert!(
                badge.whole() && title.bounds().right() + 2.0 <= badge.bounds().left(),
                "{theme:?}: tab title overlaps {}",
                badge.label(),
            );
        }
        assert!(
            !badges[0].bounds().intersects(badges[1].bounds()),
            "{theme:?}"
        );
        if theme != theme::Theme::Studio {
            for badge in badges {
                let background = output.shapes.iter().find_map(|shape| match &shape.shape {
                    egui::Shape::Rect(rect)
                        if rect.rect.width() <= 22.0
                            && rect.rect.contains(badge.bounds().center()) =>
                    {
                        Some(rect.rect)
                    }
                    _ => None,
                });
                let background = background.expect("each badge has a background");
                assert!(background.top() >= tab_rect.top() + 4.0, "{theme:?}");
                assert!(background.bottom() <= tab_rect.bottom() - 1.8, "{theme:?}");
            }
        }
    });
}

#[test]
fn fx_deep_edit_delay_divisions_share_the_time_row_display() {
    theme::paint_as(theme::Theme::Studio);
    for size in [Vec2::new(960.0, 720.0), Vec2::new(1440.0, 1000.0)] {
        let (_, _, output) = fx_deep_edit_test_frame(size, 0);
        let screen = screen(&output);
        let [left, right, feedback] = [
            "Deep edit left division",
            "Deep edit right division",
            "Deep edit feedback value",
        ]
        .map(|name| screen.node(name).rect());
        // Numeric entry has a hit area that extends 2pt above and below its well.
        let controls = [left, right, feedback.shrink2(Vec2::new(0.0, 2.0))];
        assert!(
            output.shapes.iter().any(|shape| {
                matches!(&shape.shape, egui::Shape::Rect(face)
                    if face.fill == theme::HARDWARE_DISPLAY
                        && controls.iter().all(|rect| face.rect.expand(0.5).contains_rect(*rect)))
            }),
            "{size:?}: no shared display covers {controls:?}"
        );
    }
}

#[test]
fn fx_reverb_deep_edit_strip_labels_do_not_truncate_in_studio() {
    theme::paint_as(theme::Theme::Studio);
    let (ctx, _, output) = fx_deep_edit_test_frame(Vec2::new(1440.0, 900.0), 1);
    let win_rect = dialog::window_rect(&ctx, fx::DEEP_EDIT_TITLE).unwrap();
    let texts = screen(&output).within(win_rect);
    for label in [
        "Room", "Hall", "Plate", "Chamber", "Natural", "Vintage", "Bloom",
    ] {
        let rendered = texts.text(label).shape();
        assert!(
            !rendered.galley.elided,
            "Studio FX Deep Edit Reverb strip label {label:?} truncated"
        );
        let has_ellipsis = rendered
            .galley
            .rows
            .iter()
            .any(|row| row.glyphs.iter().any(|glyph| glyph.chr == '…'));
        assert!(
            !has_ellipsis,
            "Studio FX Deep Edit Reverb strip label {label:?} rendered ellipsis"
        );
    }
}
