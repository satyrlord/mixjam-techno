//! The numeric lane picker, selected steps, keyboard focus and local history.
use super::drum_controls::{assert_disjoint, hardware_surfaces};
use super::*;
use egui::accesskit::{Action, ActionData, ActionRequest, Role};
use egui::{Key, Modifiers};
use mixjam_techno::application::pattern::{Lane, LaneTarget, SourceMode};

const MODES: [SourceMode; 2] = [SourceMode::Synth, SourceMode::Drums];

fn lane_board(mode: SourceMode) -> (egui::Context, MixJamApp) {
    let (ctx, mut app) = board_fixture();
    no_animation(&ctx);
    let board = &mut app.step_synth;
    board.state.set_source_mode(mode);
    board.state.steps[..3].fill(Step::note(0));
    board.state.steps[3] = Step::tie();
    if let Some(drums) = board.state.active_drums_mut() {
        board.grid.drum_voice = 1;
        drums.voices[1].steps[..3].fill(Step::note(0).into());
    }
    (ctx, app)
}

fn target(lane: Lane) -> LaneTarget {
    LaneTarget {
        lane,
        voice: 1,
        selection: None,
    }
}

fn cell(output: &egui::FullOutput, lane: Lane, step: usize) -> Rect {
    screen(output)
        .node(&format!("{}, step {step}", lane.label()))
        .rect()
}

fn pick(ctx: &egui::Context, app: &mut MixJamApp, lane: Lane) -> egui::FullOutput {
    let before = settle(ctx, app, 3);
    assert_eq!(screen(&before).node("Value lane").value(), Some("Velocity"));
    let state = app.step_synth.state.clone();
    choose(ctx, app, "Value lane", lane.label());
    let output = settle(ctx, app, 1);
    assert_eq!(
        screen(&output).node("Value lane").value(),
        Some(lane.label())
    );
    assert_eq!(app.step_synth.state, state);
    assert!(!app.step_synth.grid.can_undo(false));
    output
}

fn assert_history(ctx: &egui::Context, app: &mut MixJamApp, before: &StepSynthState, edit: &str) {
    let after = app.step_synth.state.clone();
    assert_ne!(&after, before);
    let mut output = settle(ctx, app, 1);
    for (button, verb, expected, redo) in [
        ("Undo pattern edit", "Undid", before, false),
        ("Redo pattern edit", "Redid", &after, true),
    ] {
        output = activate_control(ctx, app, &output, button);
        assert_eq!(&app.step_synth.state, expected, "{button} for {edit}");
        let message = format!("{verb} {edit}.");
        assert_eq!(
            app.step_synth.feedback.message.as_deref(),
            Some(message.as_str())
        );
        assert!(
            !app.step_synth.grid.can_undo(redo),
            "{edit} must be one edit."
        );
    }
}

#[test]
fn each_numeric_lane_paints_a_ramp_with_one_named_undo_and_redo() {
    for mode in MODES {
        for lane in Lane::NUMERIC {
            let (ctx, mut app) = lane_board(mode);
            let output = pick(&ctx, &mut app, lane);
            let before = app.step_synth.state.clone();
            let top = cell(&output, lane, 1).center_top() + Vec2::Y;
            let bottom = cell(&output, lane, 3).center_bottom() - Vec2::Y;
            pointer(&ctx, &mut app, top, true, Modifiers::NONE);
            frame(
                &ctx,
                &mut app,
                vec![egui::Event::PointerMoved(top.lerp(bottom, 0.5))],
                Modifiers::NONE,
            );
            pointer(&ctx, &mut app, bottom, false, Modifiers::NONE);
            let [first, middle, last] =
                [0, 1, 2].map(|i| target(lane).value(&app.step_synth.state, i));
            assert_eq!(last..=first, lane.range(), "{mode:?} {lane:?}");
            assert!(
                last < middle && middle < first,
                "{mode:?} {lane:?} {middle}"
            );
            let edit = format!("the {} edit", lane.label().to_lowercase());
            assert_history(&ctx, &mut app, &before, &edit);
        }
    }
}

fn assert_mixed(output: &egui::FullOutput, lane: Lane, mixed: bool) {
    let row = screen(output).node(&format!("{} lane", lane.label()));
    let described = row
        .node()
        .description()
        .is_some_and(|s| s.starts_with("Mixed"));
    assert_eq!(described, mixed, "{lane:?}");
    let dot = output.shapes.iter().any(|shape| {
        matches!(
            &shape.shape, egui::Shape::Circle(c)
                if c.fill == theme::roles().coral
                    && c.center.distance(row.rect().left_center() - Vec2::new(6.0, 0.0)) < 1.0
        )
    });
    assert_eq!(dot, mixed, "{lane:?}");
}

#[test]
fn relative_drags_keep_the_mixed_dot_until_shift_paints_one_value() {
    for mode in MODES {
        for lane in Lane::NUMERIC {
            let (ctx, mut app) = lane_board(mode);
            let low = *lane.range().start();
            let edit = target(lane);
            edit.set(&mut app.step_synth.state, 0, None, low);
            edit.set(&mut app.step_synth.state, 1, None, low + 1);
            let output = pick(&ctx, &mut app, lane);
            let first = cell(&output, lane, 1);
            let y = screen(&output).node("Step ruler").rect().center().y;
            let at = |step| Pos2::new(cell(&output, lane, step).center().x, y);
            drag(&ctx, &mut app, at(1), at(2), Modifiers::NONE);
            assert_eq!(app.step_synth.grid.selection, Some((0, 1)));
            let from = first.center_bottom() - Vec2::Y;
            drag(
                &ctx,
                &mut app,
                from,
                first.center() + Vec2::Y,
                Modifiers::NONE,
            );
            let a = edit.value(&app.step_synth.state, 0);
            assert!(a > low, "{mode:?} {lane:?}");
            assert_eq!(edit.value(&app.step_synth.state, 1), a + 1);
            assert_mixed(&settle(&ctx, &mut app, 1), lane, true);
            drag(
                &ctx,
                &mut app,
                from,
                first.center_top() + Vec2::Y,
                Modifiers::SHIFT,
            );
            for i in [0, 1] {
                assert_eq!(edit.value(&app.step_synth.state, i), *lane.range().end());
            }
            assert_mixed(&settle(&ctx, &mut app, 1), lane, false);
        }
    }
}

fn assert_markers(output: &egui::FullOutput, marked: &[Lane]) {
    for lane in Lane::NUMERIC {
        let option = screen(output).node(lane.label());
        let described = option
            .node()
            .description()
            .is_some_and(|s| s.contains("Non-default values"));
        let dot = option.rect().right_center() - Vec2::new(9.0, 0.0);
        let accent = theme::roles().accent;
        let painted = output.shapes.iter().any(|shape| {
            matches!(
                &shape.shape,
                egui::Shape::Circle(c) if c.fill == accent && c.center.distance(dot) < 1.0
            )
        });
        assert_eq!(described, marked.contains(&lane), "{lane:?}");
        assert_eq!(painted, described, "{lane:?}");
    }
}

fn assert_slider(output: &egui::FullOutput, lane: Lane, value: i32) {
    let (low, high) = lane.range().into_inner();
    for label in [
        format!("{} lane", lane.label()),
        format!("{}, step 2", lane.label()),
    ] {
        let node = screen(output).node(&label).node();
        assert_eq!(node.role(), Role::Slider);
        assert_eq!(node.numeric_value(), Some(f64::from(value)));
        assert_eq!(node.min_numeric_value(), Some(f64::from(low)));
        assert_eq!(node.max_numeric_value(), Some(f64::from(high)));
        assert_eq!(node.numeric_value_step(), Some(1.0));
        for action in [Action::SetValue, Action::Increment, Action::Decrement] {
            assert!(node.supports_action(action), "{label} {action:?}");
        }
    }
}

#[test]
fn escape_dismisses_the_picker_before_clearing_selected_steps() {
    let (ctx, mut app) = lane_board(SourceMode::Synth);
    app.step_synth.grid.selection = Some((1, 5));
    settle(&ctx, &mut app, 3);
    click_named(&ctx, &mut app, "Value lane");
    assert!(egui::Popup::is_any_open(&ctx));
    press(&ctx, &mut app, Key::Escape, Modifiers::NONE);
    assert!(!egui::Popup::is_any_open(&ctx));
    assert_eq!(app.step_synth.grid.selection, Some((1, 5)));
    press(&ctx, &mut app, Key::Escape, Modifiers::NONE);
    assert_eq!(app.step_synth.grid.selection, None);
}

#[test]
fn escape_closes_a_floating_window_before_clearing_selected_steps() {
    let (ctx, mut app) = lane_board(SourceMode::Synth);
    app.step_synth.grid.selection = Some((1, 5));
    settle(&ctx, &mut app, 3);
    app.run_command(commands::Command::Help, &ctx);
    settle(&ctx, &mut app, 2);
    assert!(app.help.main);
    press(&ctx, &mut app, Key::Escape, Modifiers::NONE);
    assert!(!app.help.main);
    assert_eq!(app.step_synth.grid.selection, Some((1, 5)));
    press(&ctx, &mut app, Key::Escape, Modifiers::NONE);
    assert_eq!(app.step_synth.grid.selection, None);
}

#[test]
fn step_ruler_keyboard_selection_and_bar_switches_keep_selected_steps() {
    let (ctx, mut app) = lane_board(SourceMode::Synth);
    let output = settle(&ctx, &mut app, 3);
    focus_control(&ctx, &mut app, &output, "Step ruler");
    press(&ctx, &mut app, Key::Space, Modifiers::NONE);
    assert_eq!(app.step_synth.grid.selection, Some((0, 0)));
    press(&ctx, &mut app, Key::ArrowRight, Modifiers::SHIFT);
    let output = press(&ctx, &mut app, Key::ArrowRight, Modifiers::SHIFT);
    assert_eq!(app.step_synth.grid.selection, Some((0, 2)));
    assert_eq!(
        accessible_node(&output, "Step ruler").1.value(),
        Some("Step 3. Selected steps 1–3.")
    );
    press(&ctx, &mut app, Key::ArrowLeft, Modifiers::SHIFT);
    assert_eq!(app.step_synth.grid.selection, Some((0, 1)));
    press(&ctx, &mut app, Key::ArrowRight, Modifiers::NONE);
    press(&ctx, &mut app, Key::Enter, Modifiers::NONE);
    assert_eq!(app.step_synth.grid.selection, Some((2, 2)));
    app.step_synth.grid.selection = Some((1, 4));
    let output = settle(&ctx, &mut app, 1);
    activate_control(&ctx, &mut app, &output, "View bar 2");
    assert_eq!(app.step_synth.bar, 1);
    assert_eq!(app.step_synth.grid.selection, Some((1, 4)));
}

#[test]
fn arrow_keys_set_mixed_flags_even_when_the_focused_flag_already_matches() {
    for lane in [Lane::Accent, Lane::Slide] {
        for (key, value) in [(Key::ArrowUp, 1), (Key::ArrowDown, 0)] {
            let (ctx, mut app) = lane_board(SourceMode::Synth);
            let state = &mut app.step_synth.state;
            let edit = target(lane);
            edit.set(state, 0, None, value);
            edit.set(state, 1, None, 1 - value);
            app.step_synth.grid.selection = Some((0, 1));
            let output = settle(&ctx, &mut app, 3);
            focus_control(&ctx, &mut app, &output, &format!("{} lane", lane.label()));
            press(&ctx, &mut app, key, Modifiers::NONE);
            for step in [0, 1] {
                assert_eq!(edit.value(&app.step_synth.state, step), value);
            }
            assert!(app.step_synth.grid.can_undo(false));
        }
    }
}

#[test]
fn keyboard_edits_move_with_the_cursor_and_mark_only_the_changed_lane() {
    for mode in MODES {
        for lane in Lane::NUMERIC {
            let (ctx, mut app) = lane_board(mode);
            let output = pick(&ctx, &mut app, lane);
            focus_control(
                &ctx,
                &mut app,
                &output,
                &format!("{}, step 1", lane.label()),
            );
            let moved = press(&ctx, &mut app, Key::ArrowRight, Modifiers::NONE);
            let name = format!("{} lane", lane.label());
            assert_eq!(
                focused_label(&moved),
                Some(name.as_str()),
                "{mode:?} {lane:?}"
            );
            let before = target(lane).value(&app.step_synth.state, 1);
            let (key, delta) = if before == *lane.range().end() {
                (Key::ArrowDown, -1)
            } else {
                (Key::ArrowUp, 1)
            };
            press(&ctx, &mut app, key, Modifiers::NONE);
            let output = settle(&ctx, &mut app, 1);
            assert_eq!(target(lane).value(&app.step_synth.state, 0), before);
            assert_eq!(
                target(lane).value(&app.step_synth.state, 1),
                before + delta,
                "{mode:?} {lane:?}"
            );
            assert_slider(&output, lane, before + delta);
            let popup = activate_control(&ctx, &mut app, &output, "Value lane");
            assert_markers(&popup, &[lane]);
        }
    }
}

fn set_value(output: &egui::FullOutput, name: &str, value: f64) -> egui::Event {
    egui::Event::AccessKitActionRequest(ActionRequest {
        action: Action::SetValue,
        target: screen(output).node(name).id(),
        data: Some(ActionData::NumericValue(value)),
    })
}

#[test]
fn only_filter_mod_accepts_assistive_edits_on_ties_and_rests() {
    for mode in MODES {
        for lane in Lane::NUMERIC {
            let (ctx, mut app) = lane_board(mode);
            let output = pick(&ctx, &mut app, lane);
            let mut expected = app.step_synth.state.clone();
            let value = if matches!(lane, Lane::Roll | Lane::Flam) {
                2.0
            } else {
                -120.0
            };
            let edits = [4, 5].map(|step| {
                let name = format!("{}, step {step}", lane.label());
                assert_eq!(
                    screen(&output).node(&name).node().is_disabled(),
                    lane != Lane::FilterMod
                );
                set_value(&output, &name, value)
            });
            frame(&ctx, &mut app, edits.into(), Modifiers::NONE);
            if lane == Lane::FilterMod {
                if let Some(drums) = expected.active_drums_mut() {
                    drums.filter_mod[3..5].fill(-100);
                } else {
                    for step in &mut expected.steps[3..5] {
                        step.filter_mod = -100;
                    }
                }
            }
            assert_eq!(app.step_synth.state, expected, "{mode:?} {lane:?}");
        }
    }
}

#[test]
fn reseed_changes_only_the_pattern_seed_and_has_one_history_entry() {
    for mode in MODES {
        let (ctx, mut app) = lane_board(mode);
        let output = pick(&ctx, &mut app, Lane::Probability);
        let before = app.step_synth.state.clone();
        activate_control(&ctx, &mut app, &output, "Reseed");
        let mut expected = before.clone();
        expected.pattern_seed = app.step_synth.state.pattern_seed;
        assert_ne!(expected.pattern_seed, before.pattern_seed);
        assert_eq!(app.step_synth.state, expected);
        assert_history(&ctx, &mut app, &before, "Reseed");
    }
}

#[test]
fn picker_marks_the_selected_voice_and_the_shared_kit_filter() {
    let (ctx, mut app) = lane_board(SourceMode::Drums);
    let drums = app.step_synth.state.active_drums_mut().unwrap();
    drums.voices[1].cycle_length = Some(2);
    drums.voices[1].steps[2].roll = 3;
    drums.voices[0].steps[0].trigger = true;
    drums.voices[0].steps[0].flam = 2;
    let output = pick(&ctx, &mut app, Lane::FilterMod);
    let mut expected = app.step_synth.state.clone();
    expected.active_drums_mut().unwrap().filter_mod[2] = -70;
    let event = set_value(&output, "Filter mod, step 3", -70.0);
    frame(&ctx, &mut app, vec![event], Modifiers::NONE);
    assert_eq!(app.step_synth.state, expected);
    let popup = activate_control(&ctx, &mut app, &output, "Value lane");
    assert_markers(&popup, &[Lane::Roll, Lane::FilterMod]);
    press(&ctx, &mut app, Key::Escape, Modifiers::NONE);
    let output = settle(&ctx, &mut app, 1);
    let output = activate_control(&ctx, &mut app, &output, "Select Kick");
    let popup = activate_control(&ctx, &mut app, &output, "Value lane");
    assert_markers(&popup, &[Lane::Flam, Lane::FilterMod]);
    assert_eq!(app.step_synth.state, expected);
}

fn check_lane_layout(output: &egui::FullOutput, mode: SourceMode, lane: Lane) {
    let s = screen(output);
    let area = step_synth_board_rect(output).with_min_x(s.node("Listen").rect().left());
    let mut controls = vec!["Accent lane".to_owned(), "Value lane".to_owned()];
    for (name, visible) in [
        ("Slide lane", mode != SourceMode::Drums),
        ("Reseed", lane == Lane::Probability),
    ] {
        assert_eq!(
            s.find_node(name).is_some(),
            visible,
            "{mode:?} {lane:?} {name}"
        );
        if visible {
            controls.push(name.to_owned());
        }
    }
    for other in Lane::NUMERIC {
        let name = format!("{} lane", other.label());
        assert_eq!(s.named_count(&name), usize::from(other == lane), "{name}");
    }
    let name = format!("{} lane", lane.label());
    let row = s.node(&name).rect();
    controls.push(name);
    assert_disjoint(
        s,
        area.with_min_y(s.node("Step ruler").rect().bottom()),
        controls,
    );
    if lane == Lane::Probability {
        let reseed = s.node("Reseed").rect();
        let accent_label = output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(text)
                    if matches!(text.galley.text(), "Accent" | "Acc.")
                        && area.contains(text.pos) =>
                {
                    Some(text.visual_bounding_rect())
                }
                _ => None,
            })
            .expect("Accent heading text must be painted.");
        assert!(
            accent_label.right() + 2.0 <= reseed.left(),
            "{mode:?} Accent label {accent_label:?} crowds Reseed {reseed:?}"
        );
    }
    let width = cell(output, lane, 1).width();
    assert!(width >= 28.0, "{mode:?} {lane:?} {width}");
    let count = (row.width() / width).round() as usize;
    assert!(matches!(count, 16 | 32 | 64));
    assert_disjoint(
        s,
        row,
        (1..=count).map(|step| format!("{}, step {step}", lane.label())),
    );
}

fn check_lane_paint(output: &egui::FullOutput, lane: Lane) {
    let accent = if theme::current() == theme::Theme::Studio {
        theme::HARDWARE_LIT
    } else {
        controls::Palette::Olive.accent()
    };
    let shape_at = |step| {
        let bounds = cell(output, lane, step);
        output.shapes.iter().find_map(|shape| match &shape.shape {
            egui::Shape::Rect(r) if r.fill == accent && bounds.contains_rect(r.rect) => {
                assert!(shape.clip_rect.contains_rect(r.rect));
                Some(r.rect)
            }
            _ => None,
        })
    };
    let first = cell(output, lane, 1);
    let high = shape_at(1).expect("The maximum must be visible.");
    if *lane.range().start() < 0 {
        let low = shape_at(2).expect("The minimum must be visible.");
        assert_eq!(high.bottom(), first.center().y);
        assert_eq!(low.top(), first.center().y);
        assert_eq!(high.height(), low.height());
        assert!(shape_at(3).is_none(), "Zero must have no stem.");
    } else {
        assert!(high.height() > first.height() / 4.0);
        assert!(shape_at(2).is_none_or(|bar| bar.height() < high.height()));
    }
    if matches!(lane, Lane::Flam | Lane::Roll) {
        let label = if lane == Lane::Flam { "F3" } else { "R8" };
        let text = screen(output).within(first).text(label);
        assert!(text.whole() && text.rect().bottom() <= high.top());
    }
}

#[test]
fn one_numeric_lane_fits_below_the_flags_in_both_grids() {
    each_theme(|_| {
        for mode in MODES {
            let (ctx, mut app) = lane_board(mode);
            for lane in Lane::NUMERIC {
                let (low, high) = lane.range().into_inner();
                target(lane).set(&mut app.step_synth.state, 0, None, high);
                target(lane).set(&mut app.step_synth.state, 1, None, low);
            }
            for size in [Vec2::new(960.0, 720.0), Vec2::new(1440.0, 1000.0)] {
                for lane in Lane::NUMERIC {
                    app.step_synth.grid.lane = lane;
                    let output = settle_at(&ctx, &mut app, 2, size);
                    check_lane_layout(&output, mode, lane);
                    check_lane_paint(&output, lane);
                }
            }
        }
    });
}

#[test]
fn picker_opens_as_a_flat_list_with_all_six_accessible_choices() {
    each_theme(|_| {
        let (ctx, mut app) = lane_board(SourceMode::Synth);
        let output = settle(&ctx, &mut app, 3);
        let popup = activate_control(&ctx, &mut app, &output, "Value lane");
        let labels = [
            "Velocity",
            "Probability",
            "Micro-timing",
            "Flam",
            "Roll",
            "Filter mod",
        ];
        assert_disjoint(screen(&popup), ctx.content_rect(), labels.map(String::from));
        assert!(!theme::hardware());
        assert_eq!(
            hardware_surfaces(&popup).count(),
            hardware_surfaces(&output).count()
        );
        assert_markers(&popup, &[]);
    });
}
