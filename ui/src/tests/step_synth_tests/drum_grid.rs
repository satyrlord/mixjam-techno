//! Drum triggers, voice keys and focus in the Step synth grid.
use super::readiness::Standalone;
use super::*;
use egui::accesskit::{Action, Role};
use egui::{Key, Modifiers};
use mixjam_techno::application::pattern::{DrumKitKind, DrumStep, DrumVoiceState, SourceMode};

fn drum_board() -> (egui::Context, MixJamApp) {
    let (ctx, mut app) = board_fixture();
    no_animation(&ctx);
    app.step_synth.state.set_source_mode(SourceMode::Drums);
    (ctx, app)
}

fn voice(app: &MixJamApp, row: usize) -> &DrumVoiceState {
    &app.step_synth.state.active_drums().unwrap().voices[row]
}

#[test]
fn keyboard_and_assistive_audition_request_only_the_named_voice() {
    let mut board = Standalone::new(false, false, false);
    board.state.set_source_mode(SourceMode::Drums);
    let before = board.state.clone();
    let (output, _) = board.render(vec![]);
    let (target, node) = accessible_node(&output, "Audition Snare");
    assert_eq!(node.role(), Role::Button);
    assert!(node.supports_action(Action::Focus) && node.supports_action(Action::Click));
    board.render(vec![access_request(target, Action::Focus)]);
    for event in [
        key_event(Key::Space, Modifiers::NONE),
        access_request(target, Action::Click),
    ] {
        let (_, action) = board.render(vec![event]);
        assert!(matches!(action, step_synth::Action::AuditionDrum(1)));
        assert_eq!(board.state, before);
    }
}

#[test]
fn mute_and_solo_are_undoable_and_pointer_audition_keeps_the_redo() {
    let (ctx, mut app) = drum_board();
    let output = settle(&ctx, &mut app, 3);
    let output = activate_control(&ctx, &mut app, &output, "Select Snare");
    assert_eq!(app.step_synth.grid.drum_voice, 1);
    let before = app.step_synth.state.clone();
    let output = activate_control(&ctx, &mut app, &output, "Kick mute");
    assert!(screen(&output).node("Kick mute").toggled());
    assert!(voice(&app, 0).mute);
    let muted = app.step_synth.state.clone();
    let output = activate_control(&ctx, &mut app, &output, "Kick solo");
    assert!(screen(&output).node("Kick solo").toggled());
    assert!(voice(&app, 0).solo);
    let soloed = app.step_synth.state.clone();
    app.step_synth_undo(false);
    app.step_synth.grid.selection = Some((2, 4));
    let output = settle(&ctx, &mut app, 2);
    let at = screen(&output).node("Audition Kick").rect().center();
    click(&ctx, &mut app, at, Modifiers::NONE);
    assert_eq!(
        app.step_synth.feedback.message.as_deref(),
        Some("Audio output is unavailable.")
    );
    assert_eq!(app.step_synth.state, muted);
    assert_eq!(app.step_synth.grid.selection, Some((2, 4)));
    assert_eq!(app.step_synth.grid.drum_voice, 1);
    app.step_synth_undo(true);
    assert_eq!(app.step_synth.state, soloed);
    app.step_synth_undo(false);
    app.step_synth_undo(false);
    assert_eq!(app.step_synth.state, before);
    assert!(!app.step_synth.grid.can_undo(false));
}

#[test]
fn editing_repeats_targets_the_original_and_preserves_steps_behind_the_cycle() {
    let (ctx, mut app) = drum_board();
    let kick = &mut app.step_synth.state.active_drums_mut().unwrap().voices[0];
    kick.cycle_length = Some(3);
    kick.steps[3].velocity = 47;
    let output = settle(&ctx, &mut app, 3);
    let at = |step| {
        screen(&output)
            .node(&format!("Kick, step {step}"))
            .rect()
            .center()
    };
    click(&ctx, &mut app, at(4), Modifiers::NONE);
    assert!(voice(&app, 0).steps[0].trigger);
    click(&ctx, &mut app, at(7), Modifiers::SHIFT);
    let accented = voice(&app, 0).steps[0];
    assert!(accented.trigger && accented.accent);
    let updated = settle(&ctx, &mut app, 1);
    for label in ["Kick, step 1", "Kick, step 4", "Kick, step 7"] {
        assert!(screen(&updated).node(label).toggled());
    }
    let repeat = screen(&updated).node("Kick, step 4");
    assert!(
        repeat
            .node()
            .description()
            .unwrap()
            .contains("Repeats step 1.")
    );
    for down in [true, false] {
        button_at(&ctx, &mut app, at(4), egui::PointerButton::Secondary, down);
    }
    assert_eq!(voice(&app, 0).steps[0], DrumStep::default());
    assert_eq!(voice(&app, 0).steps[3].velocity, 47);
    assert!(!voice(&app, 0).steps[3].trigger);
    app.step_synth_undo(false);
    assert_eq!(voice(&app, 0).steps[0], accented);
    press(&ctx, &mut app, Key::End, Modifiers::NONE);
    let output = settle(&ctx, &mut app, 1);
    assert_eq!(focused_label(&output), Some("Drum grid: Kick, step 3"));
}

#[test]
fn hit_height_tracks_velocity_and_the_accent_edge_repeats_with_the_voice() {
    let (ctx, mut app) = drum_board();
    let kick = &mut app.step_synth.state.active_drums_mut().unwrap().voices[0];
    kick.cycle_length = Some(2);
    kick.steps[0] = DrumStep {
        trigger: true,
        velocity: 20,
        ..DrumStep::default()
    };
    kick.steps[1] = DrumStep {
        trigger: true,
        accent: true,
        ..DrumStep::default()
    };
    let output = settle(&ctx, &mut app, 3);
    let fill = |step, color| {
        let cell = screen(&output).node(&format!("Kick, step {step}")).rect();
        output.shapes.iter().find_map(|shape| match &shape.shape {
            egui::Shape::Rect(r) if r.fill == color && cell.contains_rect(r.rect) => Some(r.rect),
            _ => None,
        })
    };
    let colors = theme::roles();
    let quiet = fill(1, colors.coral).unwrap();
    let loud = fill(2, colors.coral).unwrap();
    assert!(quiet.height() < loud.height());
    assert_eq!(quiet.bottom(), loud.bottom());
    assert!(fill(1, colors.legend).is_none());
    let edge = fill(2, colors.legend).unwrap();
    assert_eq!(edge.top(), loud.top());
    assert!(edge.height() < loud.height());
    let repeat = fill(4, colors.coral).unwrap();
    assert_eq!(repeat.height(), loud.height());
    assert_eq!(fill(4, colors.legend).unwrap().top(), repeat.top());
    assert_eq!(
        output
            .shapes
            .iter()
            .filter(|shape| matches!(
                &shape.shape,
                egui::Shape::Rect(r) if r.fill == colors.ink.gamma_multiply(0.35)
                    && r.rect.contains_rect(repeat) && !r.rect.intersects(loud)
            ))
            .count(),
        1,
        "Only the cycle overlay dims a repeated hit."
    );
}

#[test]
fn fast_drags_paint_and_erase_skipped_steps_through_release_as_one_edit() {
    let (ctx, mut app) = drum_board();
    let output = settle(&ctx, &mut app, 3);
    let before = app.step_synth.state.clone();
    let at = |step| {
        screen(&output)
            .node(&format!("Snare, step {step}"))
            .rect()
            .center()
    };
    for (from, middle, to, on) in [(2, 9, 14, true), (14, 8, 2, false)] {
        pointer(&ctx, &mut app, at(from), true, Modifiers::NONE);
        frame(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(at(middle))],
            Modifiers::NONE,
        );
        pointer(&ctx, &mut app, at(to), false, Modifiers::NONE);
        assert_eq!(app.step_synth.grid.drum_voice, 1);
        for (index, hit) in voice(&app, 1).steps.iter().enumerate() {
            assert_eq!(
                hit.trigger,
                on && (1..14).contains(&index),
                "step {}",
                index + 1
            );
        }
    }
    assert_eq!(app.step_synth.state, before);
    app.step_synth_undo(false);
    assert!(voice(&app, 1).steps[1..14].iter().all(|hit| hit.trigger));
    app.step_synth_undo(false);
    assert_eq!(app.step_synth.state, before);
    assert!(!app.step_synth.grid.can_undo(false));
}

#[test]
fn drum_cells_offer_direct_assistive_actions_and_share_one_keyboard_stop() {
    let (ctx, mut app) = drum_board();
    let output = settle(&ctx, &mut app, 3);
    let (id, cell) = accessible_node(&output, "Snare, step 3");
    assert!(cell.supports_action(Action::Focus) && cell.supports_action(Action::Click));
    frame(
        &ctx,
        &mut app,
        vec![access_request(id, Action::Click)],
        Modifiers::NONE,
    );
    assert!(voice(&app, 1).steps[2].trigger);
    focus_control(&ctx, &mut app, &output, "Kick, step 1");
    for key in [
        Key::ArrowDown,
        Key::ArrowRight,
        Key::Space,
        Key::ArrowUp,
        Key::Enter,
    ] {
        press(&ctx, &mut app, key, Modifiers::NONE);
    }
    let output = settle(&ctx, &mut app, 1);
    assert_eq!(focused_label(&output), Some("Drum grid: Kick, step 2"));
    assert!(voice(&app, 0).steps[1].trigger && voice(&app, 1).steps[1].trigger);
    press(&ctx, &mut app, Key::Tab, Modifiers::NONE);
    let output = settle(&ctx, &mut app, 1);
    assert_eq!(focused_label(&output), Some("Accent lane"));
}

#[test]
fn compact_grid_scrolls_to_the_keyboard_cursor_and_keeps_the_settings_in_place() {
    let (ctx, mut app) = drum_board();
    app.step_synth
        .state
        .active_drums_mut()
        .unwrap()
        .switch_kit(DrumKitKind::TwinEngine);
    for size in [Vec2::new(960.0, 720.0), Vec2::new(1024.0, 768.0)] {
        let output = settle_at(&ctx, &mut app, 3, size);
        let s = screen(&output);
        let settings = s.node("Drum kit").rect();
        let id = s.node("Open hat, step 16").id();
        frame_at_size(
            &ctx,
            &mut app,
            vec![access_request(id, Action::Focus)],
            Modifiers::NONE,
            size,
        );
        let down = key_event(Key::ArrowDown, Modifiers::NONE);
        frame_at_size(&ctx, &mut app, vec![down], Modifiers::NONE, size);
        let output = settle_at(&ctx, &mut app, 2, size);
        let s = screen(&output);
        let row = s.node("Ride, step 16").rect();
        assert_eq!(focused_label(&output), Some("Drum grid: Ride, step 16"));
        assert!(row.width() >= 28.0 && row.height() >= 24.0);
        assert!(row.top() >= s.node("Step ruler").rect().bottom());
        assert!(row.bottom() <= s.node("Accent lane").rect().top());
        assert_eq!(settings, s.node("Drum kit").rect());
    }
}

#[test]
fn ctrl_arrows_page_drum_bars_by_the_visible_page_width() {
    for (size, step) in [(Vec2::new(960.0, 720.0), 1), (Vec2::new(1440.0, 1000.0), 2)] {
        let (ctx, mut app) = drum_board();
        let output = settle_at(&ctx, &mut app, 3, size);
        let id = screen(&output).node("Kick, step 1").id();
        frame_at_size(
            &ctx,
            &mut app,
            vec![access_request(id, Action::Focus)],
            Modifiers::NONE,
            size,
        );
        frame_at_size(
            &ctx,
            &mut app,
            vec![key_event(Key::ArrowLeft, Modifiers::COMMAND)],
            Modifiers::COMMAND,
            size,
        );
        assert_eq!(app.step_synth.bar, 0, "{size:?}");
        frame_at_size(
            &ctx,
            &mut app,
            vec![key_event(Key::ArrowRight, Modifiers::COMMAND)],
            Modifiers::COMMAND,
            size,
        );
        assert_eq!(app.step_synth.bar, step, "{size:?}");
        for _ in 0..4 {
            frame_at_size(
                &ctx,
                &mut app,
                vec![key_event(Key::ArrowRight, Modifiers::COMMAND)],
                Modifiers::COMMAND,
                size,
            );
        }
        assert_eq!(app.step_synth.bar, 4 - step, "{size:?}");
        frame_at_size(
            &ctx,
            &mut app,
            vec![key_event(Key::ArrowLeft, Modifiers::COMMAND)],
            Modifiers::COMMAND,
            size,
        );
        assert_eq!(app.step_synth.bar, 4 - 2 * step, "{size:?}");
    }
}
