//! Drive pattern tools through their accessible controls, including the
//! tool's target, local history and the popup's keyboard ownership.

use super::drum_controls::{assert_disjoint, hardware_surfaces};
use super::*;
use egui::accesskit::{Action, ActionData, ActionRequest};
use egui::{Key, Modifiers};
use mixjam_techno::application::pattern::{SourceMode, Transform};

const MODES: [SourceMode; 2] = [SourceMode::Synth, SourceMode::Drums];
const RHYTHM: [(&str, Transform); 5] = [
    ("Shift left", Transform::Shift(-1)),
    ("Shift right", Transform::Shift(1)),
    ("Reverse", Transform::Reverse),
    ("Double time", Transform::DoubleTime),
    ("Half time", Transform::HalfTime),
];
const PITCH: [(&str, Transform); 6] = [
    (
        "Invert",
        Transform::Invert {
            pivot: None,
            snap: false,
        },
    ),
    ("Legato", Transform::Legato),
    ("Transpose -12", Transform::Transpose(-12)),
    ("Transpose -1", Transform::Transpose(-1)),
    ("Transpose +1", Transform::Transpose(1)),
    ("Transpose +12", Transform::Transpose(12)),
];

fn tools_fixture(mode: SourceMode) -> (egui::Context, MixJamApp) {
    let (ctx, mut app) = board_fixture();
    no_animation(&ctx);
    let board = &mut app.step_synth;
    board.state.set_source_mode(mode);
    board.state.length = 16;
    board.state.steps.fill(Step::default());
    for (index, pitch) in [(0, 3), (2, 1), (5, 6), (8, -3), (15, 5)] {
        board.state.steps[index] = Step::note(pitch);
        if let Some(drums) = board.state.active_drums_mut() {
            drums.voices[1].steps[index].trigger = true;
        }
    }
    if let Some(drums) = board.state.active_drums_mut() {
        board.grid.drum_voice = 1;
        drums.voices[0].steps[1].trigger = true;
    }
    (ctx, app)
}

fn open(ctx: &egui::Context, app: &mut MixJamApp) -> egui::FullOutput {
    let before = settle(ctx, app, 3);
    let output = activate_control(ctx, app, &before, "Pattern tools");
    assert!(app.step_synth.grid.tools_open());
    assert!(egui::Popup::is_any_open(ctx));
    assert_eq!(focused_label(&output), Some("Shift left"));
    output
}

fn check_commit(ctx: &egui::Context, app: &mut MixJamApp, before: StepSynthState, op: Transform) {
    let name = op.name();
    let board = &app.step_synth;
    assert!(!board.grid.tools_open());
    assert!(!egui::Popup::is_any_open(ctx));
    let after = board.state.clone();
    assert_ne!(after, before, "{name}");
    assert_eq!(after, board.grid.preview_tool(&before, op), "{name}");
    assert!(after.validate().is_ok());
    press(ctx, app, Key::Z, Modifiers::COMMAND);
    assert_eq!(app.step_synth.state, before, "Undo {name}");
    assert!(!app.step_synth.grid.can_undo(false));
    assert_eq!(
        app.step_synth.feedback.message,
        Some(format!("Undid {name}."))
    );
    press(ctx, app, Key::Y, Modifiers::COMMAND);
    assert_eq!(app.step_synth.state, after, "Redo {name}");
    assert!(!app.step_synth.grid.can_undo(true));
    assert_eq!(
        app.step_synth.feedback.message,
        Some(format!("Redid {name}."))
    );
}

#[test]
fn each_immediate_action_edits_the_selection_once_and_restores_focus() {
    for mode in MODES {
        for (name, op) in RHYTHM.into_iter().chain(PITCH) {
            if mode == SourceMode::Drums && op.pitched_only() {
                continue;
            }
            let (ctx, mut app) = tools_fixture(mode);
            app.step_synth.grid.selection = Some((2, 12));
            let popup = open(&ctx, &mut app);
            let before = app.step_synth.state.clone();
            let output = activate_control(&ctx, &mut app, &popup, name);
            assert_eq!(focused_label(&output), Some("Pattern tools"));
            if let Some(drums) = app.step_synth.state.active_drums() {
                assert_eq!(drums.voices[0], before.active_drums().unwrap().voices[0]);
                assert!(drums.voices[1].steps[15].trigger);
            }
            assert_eq!(app.step_synth.state.steps[0], before.steps[0]);
            check_commit(&ctx, &mut app, before, op);
        }
    }
}

struct Generator {
    name: &'static str,
    fields: &'static [(&'static str, u8)],
    op: Transform,
}

const GENERATORS: [Generator; 5] = [
    Generator {
        name: "Euclidean",
        fields: &[
            ("Euclidean steps", 7),
            ("Euclidean pulses", 3),
            ("Euclidean rotation", 2),
        ],
        op: Transform::Euclidean {
            cycle_len: 7,
            pulses: 3,
            rotation: 2,
        },
    },
    Generator {
        name: "Humanize",
        fields: &[("Humanize timing", 88), ("Humanize velocity", 36)],
        op: Transform::Humanize {
            timing: 0.88,
            velocity: 0.36,
        },
    },
    Generator {
        name: "Variation",
        fields: &[("Variation similarity", 31)],
        op: Transform::Variation { similarity: 0.31 },
    },
    Generator {
        name: "Vary expression",
        fields: &[("Expression strength", 73)],
        op: Transform::Randomise { strength: 0.73 },
    },
    Generator {
        name: "Stretch pattern",
        fields: &[("Stretch length", 23)],
        op: Transform::Stretch(23),
    },
];

fn configure(ctx: &egui::Context, app: &mut MixJamApp, tool: &Generator) -> egui::FullOutput {
    let output = click_named(ctx, app, tool.name);
    assert!(screen(&output).node(tool.name).toggled());
    let events = tool
        .fields
        .iter()
        .map(|&(name, value)| {
            let (target, node) = accessible_node(&output, name);
            assert!(node.supports_action(Action::SetValue), "{name}");
            egui::Event::AccessKitActionRequest(ActionRequest {
                target,
                action: Action::SetValue,
                data: Some(ActionData::NumericValue(value.into())),
            })
        })
        .collect();
    frame(ctx, app, events, Modifiers::NONE);
    let output = settle(ctx, app, 1);
    for &(name, value) in tool.fields {
        assert_eq!(
            accessible_node(&output, name).1.numeric_value(),
            Some(value.into()),
            "{name}"
        );
    }
    output
}

#[test]
fn each_generator_applies_its_parameters_as_one_named_loop_or_voice_edit() {
    for mode in MODES {
        for tool in GENERATORS {
            let (ctx, mut app) = tools_fixture(mode);
            open(&ctx, &mut app);
            let before = app.step_synth.state.clone();
            let output = configure(&ctx, &mut app, &tool);
            assert_eq!(app.step_synth.state, before);
            assert!(!app.step_synth.grid.can_undo(false));
            activate_control(&ctx, &mut app, &output, "Apply pattern");
            check_commit(&ctx, &mut app, before, tool.op);
        }
    }
}

#[test]
fn a_wrapped_voice_selection_limits_the_fields_and_a_no_op_keeps_history_clean() {
    let (ctx, mut app) = tools_fixture(SourceMode::Drums);
    app.step_synth.state.active_drums_mut().unwrap().voices[1].cycle_length = Some(5);
    app.step_synth.grid.selection = Some((3, 10));
    let output = open(&ctx, &mut app);
    let before = app.step_synth.state.clone();
    let cycle = screen(&output).node("Euclidean steps").node();
    assert_eq!(cycle.max_numeric_value(), Some(5.0));
    assert_eq!(cycle.numeric_value(), Some(5.0));
    let edits = vec![
        access_request(
            screen(&output).node("Euclidean steps").id(),
            Action::Decrement
        );
        4
    ];
    frame(&ctx, &mut app, edits, Modifiers::NONE);
    let output = settle(&ctx, &mut app, 1);
    for (field, limit) in [("Euclidean pulses", 1.0), ("Euclidean rotation", 0.0)] {
        let node = screen(&output).node(field).node();
        assert_eq!(node.max_numeric_value(), Some(limit));
        assert_eq!(node.numeric_value(), Some(limit));
    }
    let output = click_named(&ctx, &mut app, "Stretch pattern");
    let length = screen(&output).node("Stretch length").node();
    assert_eq!(length.max_numeric_value(), Some(5.0));
    let unchanged = Generator {
        name: "Variation",
        fields: &[("Variation similarity", 100)],
        op: Transform::Variation { similarity: 1.0 },
    };
    configure(&ctx, &mut app, &unchanged);
    click_named(&ctx, &mut app, "Apply pattern");
    assert_eq!(app.step_synth.state, before);
    assert!(!app.step_synth.grid.can_undo(false));
    assert_eq!(
        app.step_synth.feedback.message.as_deref(),
        Some("Variation left the pattern unchanged.")
    );
}

#[test]
fn cancel_after_preview_preserves_the_selection_draft_and_redo() {
    for mode in MODES {
        let (ctx, mut app) = tools_fixture(mode);
        open(&ctx, &mut app);
        let before = app.step_synth.state.clone();
        click_named(&ctx, &mut app, "Reverse");
        let after = app.step_synth.state.clone();
        app.step_synth_undo(false);
        app.step_synth.grid.selection = Some((2, 12));
        open(&ctx, &mut app);
        configure(&ctx, &mut app, &GENERATORS[1]);
        let output = click_named(&ctx, &mut app, "Preview pattern");
        assert!(app.step_synth.grid.tools_open());
        assert_eq!(app.step_synth.state, before);
        let output = activate_control(&ctx, &mut app, &output, "Cancel pattern tools");
        assert_eq!(focused_label(&output), Some("Pattern tools"));
        assert!(!egui::Popup::is_any_open(&ctx));
        assert_eq!(app.step_synth.grid.selection, Some((2, 12)));
        assert_eq!(app.step_synth.state, before);
        assert!(!app.step_synth.grid.can_undo(false));
        press(&ctx, &mut app, Key::Y, Modifiers::COMMAND);
        assert_eq!(app.step_synth.state, after);
    }
}

#[test]
fn keyboard_visits_the_popup_fields_and_escape_precedes_a_floating_window() {
    let (ctx, mut app) = tools_fixture(SourceMode::Synth);
    app.stretch.open = true;
    let output = open(&ctx, &mut app);
    let back = press(&ctx, &mut app, Key::Tab, Modifiers::SHIFT);
    assert_eq!(focused_label(&back), Some("Cancel pattern tools"));
    let first = press(&ctx, &mut app, Key::Tab, Modifiers::NONE);
    assert_eq!(focused_label(&first), Some("Shift left"));
    focus_control(&ctx, &mut app, &output, "Euclidean pulses");
    press(&ctx, &mut app, Key::ArrowUp, Modifiers::NONE);
    let output = settle(&ctx, &mut app, 1);
    assert_eq!(
        screen(&output)
            .node("Euclidean pulses")
            .node()
            .numeric_value(),
        Some(5.0)
    );
    press(&ctx, &mut app, Key::Escape, Modifiers::NONE);
    assert!(!egui::Popup::is_any_open(&ctx));
    assert!(app.stretch.open);
    let output = settle(&ctx, &mut app, 2);
    assert_eq!(focused_label(&output), Some("Pattern tools"));
    press(&ctx, &mut app, Key::Escape, Modifiers::NONE);
    assert!(!app.stretch.open);
    assert!(!app.step_synth.grid.can_undo(false));
}

#[test]
fn a_pointer_click_outside_closes_tools_and_keeps_the_draft() {
    let (ctx, mut app) = tools_fixture(SourceMode::Drums);
    let output = settle(&ctx, &mut app, 3);
    let anchor = screen(&output).node("Pattern tools").rect();
    click(&ctx, &mut app, anchor.center(), Modifiers::NONE);
    let output = settle(&ctx, &mut app, 2);
    assert_eq!(
        screen(&output).node("Pattern tools").node().is_expanded(),
        Some(true)
    );
    let before = app.step_synth.state.clone();
    let outside = screen(&output).node("View bar 2").rect().center();
    click(&ctx, &mut app, outside, Modifiers::NONE);
    assert!(!app.step_synth.grid.tools_open());
    assert!(!egui::Popup::is_any_open(&ctx));
    assert_eq!(app.step_synth.state, before);
}

#[test]
fn unavailable_audio_disables_preview_and_keeps_apply_available() {
    let (ctx, mut app) = tools_fixture(SourceMode::Sample);
    app.selection.sample = None;
    let popup = open(&ctx, &mut app);
    let preview = screen(&popup).node("Preview pattern").node();
    assert!(preview.is_disabled());
    assert_eq!(
        preview.description(),
        Some("Choose an available source file or palette sound.")
    );
    let before = app.step_synth.state.clone();
    click_named(&ctx, &mut app, "Preview pattern");
    assert_eq!(app.step_synth.state, before);
    assert!(app.step_synth.grid.tools_open());
    click_named(&ctx, &mut app, "Apply pattern");
    assert_ne!(app.step_synth.state, before);
}

#[test]
fn a_modal_blocks_queued_tool_actions_and_closes_the_popup() {
    let (ctx, mut app) = tools_fixture(SourceMode::Synth);
    let popup = open(&ctx, &mut app);
    let events = [
        ("Euclidean steps", Action::Decrement),
        ("Apply pattern", Action::Click),
        ("Velocity, step 1", Action::Decrement),
    ]
    .map(|(name, action)| access_request(screen(&popup).node(name).id(), action));
    app.files.pending_action = Some(PendingAction::New);
    assert_eq!(app.blocking_modal(&ctx), Some("Save your changes?"));
    let before = app.step_synth.state.clone();
    frame(&ctx, &mut app, events.into(), Modifiers::NONE);
    assert!(!app.step_synth.grid.tools_open());
    assert!(!app.step_synth.grid.can_undo(false));
    assert_eq!(app.step_synth.state, before);
}

fn check_panel(output: &egui::FullOutput, size: Vec2, mode: SourceMode, tool: &Generator) {
    let s = screen(output);
    let mut names = RHYTHM.map(|(name, _)| name).to_vec();
    for (name, _) in PITCH {
        if mode == SourceMode::Synth {
            names.push(name);
        } else {
            assert!(s.find_node(name).is_none());
        }
    }
    for name in &names {
        let hint = s.node(name).node().description().unwrap();
        assert!(hint.starts_with("Apply now."), "{name}: {hint}");
    }
    for heading in ["APPLY NOW", "GENERATE"] {
        assert!(s.text(heading).whole(), "{heading}");
    }
    names.extend(GENERATORS.map(|g| g.name));
    names.extend(tool.fields.iter().map(|(name, _)| *name));
    names.extend(["Preview pattern", "Apply pattern", "Cancel pattern tools"]);
    let nodes = crate::agent::nodes(output.platform_output.accesskit_update.as_ref().unwrap());
    for name in &names {
        let control = s.node(name).node();
        assert!(control.supports_action(Action::Focus), "{name}");
        assert!(control.description().is_some(), "{name}");
        assert_eq!(s.named_count(name), 1, "{name}");
        assert!(
            nodes
                .iter()
                .any(|node| node.label == *name && node.window.as_deref() == Some("Step synth")),
            "{name} must be in the Step synth agent scope."
        );
    }
    let viewport = Rect::from_min_size(Pos2::ZERO, size);
    assert_disjoint(s, viewport, names.into_iter().map(String::from));
    assert!(
        s.node("Apply pattern").rect().bottom() < s.node("Pattern tools").rect().top(),
        "Keep the grid and playback marker visible while tools are open."
    );
    for (name, text) in [
        ("Shift left", "Shift ←"),
        ("Double time", "Double time"),
        ("Vary expression", "Vary expression"),
    ] {
        let key = s.node(name).rect();
        let caption = s.within(key).text(text);
        assert!(caption.whole() && caption.rows() == 1, "{name}");
    }
}

#[test]
fn tools_fit_the_bar_strip_and_the_flat_popup_in_both_grid_modes() {
    each_theme(|_| {
        for size in [Vec2::new(960.0, 720.0), Vec2::new(1440.0, 1000.0)] {
            for mode in MODES {
                let (ctx, mut app) = tools_fixture(mode);
                let before = settle_at(&ctx, &mut app, 3, size);
                let (action, scope) = if mode == SourceMode::Drums {
                    ("New groove", "every voice")
                } else {
                    ("New line", "whole loop")
                };
                let hint = screen(&before).node(action).node().description().unwrap();
                assert!(hint.contains(scope) && hint.contains("steps selected"));
                let strip = [
                    "View bar 4",
                    action,
                    "Pattern tools",
                    "Copy to 2",
                    "Fill",
                    "Clear bar",
                ];
                assert_disjoint(
                    screen(&before),
                    step_synth_board_rect(&before),
                    strip.map(String::from),
                );
                app.step_synth.grid.show_tools = true;
                let mut output = settle_at(&ctx, &mut app, 3, size);
                for tool in GENERATORS {
                    let target = screen(&output).node(tool.name).id();
                    frame_at_size(
                        &ctx,
                        &mut app,
                        vec![access_request(target, Action::Click)],
                        Modifiers::NONE,
                        size,
                    );
                    output = settle_at(&ctx, &mut app, 1, size);
                    check_panel(&output, size, mode, &tool);
                    assert!(!theme::hardware());
                    assert_eq!(
                        hardware_surfaces(&output).count(),
                        hardware_surfaces(&before).count()
                    );
                }
            }
        }
    });
}
