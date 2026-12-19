//! Synth source dials share the board's gesture history and scrolling column.
use super::*;
use mixjam_techno::application::pattern::SourceMode;

#[test]
fn second_oscillator_drags_and_resets_are_single_named_edits() {
    for (name, travel, modifiers, mix, cents, message) in [
        (
            "Osc 2",
            75.0,
            egui::Modifiers::NONE,
            0.5,
            0.0,
            "Undid the Osc 2 mix change.",
        ),
        (
            "Detune",
            -75.0,
            egui::Modifiers::SHIFT,
            0.0,
            -5.0,
            "Undid the Detune change.",
        ),
    ] {
        let (ctx, mut app) = board_fixture();
        app.step_synth.state.source_mode = SourceMode::Synth;
        let output = settle(&ctx, &mut app, 3);
        let initial = app.step_synth.state.clone();
        let center = step_synth_control_rect(&output, name).center();
        let end = center + Vec2::new(travel, 0.0);
        drag(&ctx, &mut app, center, end, modifiers);
        let edited = app.step_synth.state.clone();
        assert_eq!(edited.osc2_mix, mix);
        assert_eq!(edited.osc2_detune_cents, cents);

        press(&ctx, &mut app, egui::Key::Z, egui::Modifiers::COMMAND);
        assert_eq!(app.step_synth.feedback.message.as_deref(), Some(message));
        assert_eq!(app.step_synth.state, initial);
        assert!(!app.step_synth.grid.can_undo(false));
        press(&ctx, &mut app, egui::Key::Y, egui::Modifiers::COMMAND);
        assert_eq!(app.step_synth.state, edited);

        click(&ctx, &mut app, center, egui::Modifiers::NONE);
        assert_eq!(app.step_synth.state, edited);
        click(&ctx, &mut app, center, egui::Modifiers::NONE);
        assert_eq!(app.step_synth.state, initial);
        press(&ctx, &mut app, egui::Key::Z, egui::Modifiers::COMMAND);
        assert_eq!(app.step_synth.state, edited);
        assert_eq!(app.step_synth.feedback.message.as_deref(), Some(message));
    }
}

#[test]
fn oscillator_keyboard_edits_use_percent_and_cents_only_in_synth_mode() {
    let (ctx, mut app) = board_fixture();
    let sample = settle(&ctx, &mut app, 3);
    for name in ["Osc 2", "Osc 2 value", "Detune", "Detune value"] {
        assert!(!has_control(&sample, name));
    }
    let synth = activate_control(&ctx, &mut app, &sample, "Source mode Synth");
    let length_y = |output| step_synth_control_rect(output, "Length").top();
    assert_eq!(length_y(&synth) - length_y(&sample), 54.0);
    for (name, low, high) in [("Osc 2", 0.0, 100.0), ("Detune", -50.0, 50.0)] {
        let node = step_synth_accessible_node(&synth, name).1;
        assert_eq!(node.min_numeric_value(), Some(low));
        assert_eq!(node.max_numeric_value(), Some(high));
        assert!(
            node.description()
                .is_some_and(|text| text.contains("Shift"))
        );
        focus_control(&ctx, &mut app, &synth, name);
        press(&ctx, &mut app, egui::Key::End, egui::Modifiers::NONE);
    }
    assert_eq!(app.step_synth.state.osc2_mix, 1.0);
    assert_eq!(app.step_synth.state.osc2_detune_cents, 50.0);
    press(&ctx, &mut app, egui::Key::ArrowDown, egui::Modifiers::SHIFT);
    assert_eq!(app.step_synth.state.osc2_detune_cents, 49.9);
    focus_control(&ctx, &mut app, &synth, "Osc 2 value");
    press(&ctx, &mut app, egui::Key::ArrowDown, egui::Modifiers::NONE);
    assert_eq!(app.step_synth.state.osc2_mix, 0.99);
    assert!(app.step_synth.state.validate().is_ok());
}

fn check_oscillator_row(output: &egui::FullOutput) {
    let rect = |name: &str| step_synth_control_rect(output, name);
    let mix = rect("Osc 2");
    let detune = rect("Detune");
    assert_eq!(mix.top(), detune.top());
    assert!(rect("Sub value").bottom() < mix.top());
    assert!(rect("Osc 2 value").right() < detune.left());
    assert!(rect("Detune value").bottom() < rect("Length").top());
    for name in ["Osc 2", "Detune"] {
        let knob = rect(name);
        let value = rect(&format!("{name} value"));
        let caption = step_synth_text_mesh_bounds(output, name);
        assert_eq!(knob.size(), Vec2::splat(44.0));
        assert!(knob.right() < value.left());
        assert!(caption.left() >= knob.right());
        assert!(caption.right() <= value.right());
        assert!(caption.bottom() < value.top());
        assert!(step_synth_board_rect(output).contains_rect(knob.union(value)));
    }
}

#[test]
fn step_synth_oscillator_controls_do_not_overlap() {
    each_theme(|_| {
        for size in [Vec2::new(960.0, 720.0), Vec2::new(1440.0, 1000.0)] {
            let (ctx, mut app) = board_fixture();
            no_animation(&ctx);
            app.step_synth.state.source_mode = SourceMode::Synth;
            app.step_synth.state.osc2_mix = 1.0;
            app.step_synth.state.osc2_detune_cents = -50.0;
            let mut output = settle_at(&ctx, &mut app, 3, size);
            for name in ["Env decay value", "Detune"] {
                let target = step_synth_accessible_node(&output, name).0;
                let focus = access_request(target, egui::accesskit::Action::Focus);
                frame_at_size(&ctx, &mut app, vec![focus], egui::Modifiers::NONE, size);
                output = settle_at(&ctx, &mut app, 3, size);
                assert!(
                    step_synth_board_rect(&output)
                        .contains_rect(step_synth_control_rect(&output, name)),
                    "{name} must scroll into view at {size:?}."
                );
            }
            check_oscillator_row(&output);
        }
    });
}
