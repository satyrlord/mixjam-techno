//! The pitch labels play the voice independently of the pattern editor.

use super::readiness::Standalone;
use super::*;
use egui::accesskit::{Action, Role};
use mixjam_techno::application::pattern::SourceMode;

#[test]
fn pitch_buttons_audition_the_displayed_semitones_in_both_source_modes() {
    for (mode, note) in [(SourceMode::Sample, -48), (SourceMode::Synth, 48)] {
        let mut board = Standalone::new(mode == SourceMode::Sample, false, false);
        board.state.source_mode = mode;
        // The note puts the view at its lowest or highest octave.
        board.state.steps.fill(Step::default());
        board.state.steps[0] = Step::note(note);
        let draft = board.state.clone();
        let (output, _) = board.render(vec![]);
        let label = format!("Audition {note:+} semitones");
        let (target, button) = accessible_node(&output, &label);
        assert_eq!(button.role(), Role::Button);
        assert!(button.supports_action(Action::Click));
        assert!(button.supports_action(Action::Focus));
        let (_, action) = board.render(vec![access_request(target, Action::Click)]);
        assert!(matches!(action, step_synth::Action::AuditionNote(n) if n == note));
        assert_eq!(board.state, draft);
    }
}

#[test]
fn pitch_gutter_has_one_tab_stop_and_plays_the_focused_pitch() {
    let mut board = Standalone::new(true, false, false);
    board.state.steps.fill(Step::default());
    let draft = board.state.clone();
    let (output, _) = board.render(vec![]);
    let target = accessible_node(&output, "Audition -1 semitone").0;
    let (_, action) = board.render(vec![access_request(target, Action::Focus)]);
    assert!(matches!(action, step_synth::Action::None));
    let mut key = |k| board.render(vec![key_event(k, egui::Modifiers::NONE)]);
    assert!(matches!(
        key(egui::Key::Enter).1,
        step_synth::Action::AuditionNote(-1)
    ));
    let (output, action) = key(egui::Key::ArrowUp);
    assert!(matches!(action, step_synth::Action::None));
    assert_eq!(focused_label(&output), Some("Audition +0 semitones"));
    assert!(matches!(
        key(egui::Key::Space).1,
        step_synth::Action::AuditionNote(0)
    ));
    let (output, _) = key(egui::Key::Tab);
    assert_eq!(
        focused_label(&output),
        Some("Pitch grid: step 1, +0 semitones")
    );
    assert_eq!(board.state, draft);
}

#[test]
fn pitch_audition_needs_a_playable_sample() {
    for (available, missing) in [(false, false), (true, true)] {
        let mut board = Standalone::new(available, missing, false);
        let (output, _) = board.render(vec![]);
        let (target, button) = accessible_node(&output, "Audition +3 semitones");
        assert!(button.is_disabled());
        assert_eq!(
            button.description(),
            Some("Choose an available source file or palette sound.")
        );
        let (_, action) = board.render(vec![access_request(target, Action::Click)]);
        assert!(matches!(action, step_synth::Action::None));
    }
}

#[test]
fn compact_gutter_focus_reveals_each_edge_between_the_ruler_and_lanes() {
    let (ctx, mut app) = board_fixture();
    no_animation(&ctx);
    app.step_synth.state.source_mode = SourceMode::Synth;
    let size = Vec2::new(960.0, 720.0);
    let mut output = settle_at(&ctx, &mut app, 4, size);
    for label in ["Audition -12 semitones", "Audition +12 semitones"] {
        let target = accessible_node(&output, label).0;
        let events = vec![access_request(target, Action::Focus)];
        frame_at_size(&ctx, &mut app, events, egui::Modifiers::NONE, size);
        output = settle_at(&ctx, &mut app, 2, size);
        let row = step_synth_control_rect(&output, label);
        assert_eq!(focused_label(&output), Some(label));
        assert!(row.top() >= step_synth_control_rect(&output, "Step ruler").bottom());
        assert!(row.bottom() <= step_synth_control_rect(&output, "Accent lane").top());
    }
}

#[test]
fn clicking_a_pitch_keeps_the_selection_and_both_sides_of_pattern_history() {
    let (ctx, mut app) = board_fixture();
    no_animation(&ctx);
    app.step_synth.state.source_mode = SourceMode::Synth;
    app.step_synth.state.steps.fill(Step::default());
    let output = settle(&ctx, &mut app, 3);
    let initial = app.step_synth.state.clone();
    let output = activate_control(&ctx, &mut app, &output, "Step 1, +3 semitones");
    let edited = app.step_synth.state.clone();
    activate_control(&ctx, &mut app, &output, "Step 2, +7 semitones");
    let redo = app.step_synth.state.clone();
    app.step_synth_undo(false);
    app.step_synth.grid.selection = Some((0, 3));
    let output = settle(&ctx, &mut app, 2);
    let label = "Audition +3 semitones";
    let gutter = step_synth_control_rect(&output, label);
    let cell = step_synth_control_rect(&output, "Step 1, +3 semitones");
    assert!(gutter.right() <= cell.left());
    assert_eq!(gutter.center().y, cell.center().y);
    click(&ctx, &mut app, gutter.center(), egui::Modifiers::NONE);
    // The headless host reports this error only after the preview request.
    assert_eq!(
        app.step_synth.feedback.message.as_deref(),
        Some("Audio output is unavailable.")
    );
    let output = settle(&ctx, &mut app, 1);
    assert_eq!(focused_label(&output), Some(label));
    assert_eq!(app.step_synth.state, edited);
    assert_eq!(app.step_synth.grid.selection, Some((0, 3)));
    app.step_synth_undo(true);
    assert_eq!(app.step_synth.state, redo);
    app.step_synth_undo(false);
    app.step_synth_undo(false);
    assert_eq!(app.step_synth.state, initial);
    assert!(!app.step_synth.grid.can_undo(false));
}
