//! The single and multi-clip pages share the same controls and field order.
use super::*;
use mixjam_techno::application::{ClipSound, Fade, FadeCurve, Fades, TICKS_PER_BEAT};

fn mixed_selection() -> (egui::Context, MixJamApp) {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    app.open_inspector();
    let ids = [
        app.session.project().clips[0].id,
        app.session.project().clips[1].id,
    ];
    let sounds = ids
        .into_iter()
        .enumerate()
        .map(|(index, id)| ClipSound {
            id,
            gain: [0.75, 0.5][index],
            fades: Fades {
                fade_in: Fade {
                    ticks: [16, 32][index],
                    curve: [FadeCurve::Linear, FadeCurve::EqualPower][index],
                },
                fade_out: Fade {
                    ticks: [48, 64][index],
                    curve: [FadeCurve::EqualPower, FadeCurve::Exponential][index],
                },
            },
            pitch_cents: [-125, 275][index],
            reverse: index == 1,
        })
        .collect();
    app.session
        .edit_discrete(EditCommand::SetClipSounds(sounds))
        .unwrap();
    app.select_clip(ids[0], false);
    app.select_clip(ids[1], true);
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    (ctx, app)
}

#[test]
fn mixed_fade_edits_touch_one_field_and_keep_separate_history_steps() {
    let (ctx, mut app) = mixed_selection();
    app.session.hold_gestures();
    let original = app.session.project().clips.clone();
    choose(&ctx, &mut app, "Inspector clip fade in curve", "Linear");
    let mut curves = original.clone();
    curves[1].fades.fade_in.curve = FadeCurve::Linear;
    assert_eq!(app.session.project().clips, curves);

    // Both choices have the same gesture key. Each must still have its own Undo step.
    choose(
        &ctx,
        &mut app,
        "Inspector clip fade in curve",
        "Exponential",
    );
    let mut exponential = curves.clone();
    for clip in &mut exponential {
        clip.fades.fade_in.curve = FadeCurve::Exponential;
    }
    assert_eq!(app.session.project().clips, exponential);

    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    focus_control(&ctx, &mut app, &output, "Inspector clip fade out (beats)");
    type_inspector_value(&ctx, &mut app, "1.5");
    press(&ctx, &mut app, egui::Key::Enter, egui::Modifiers::NONE);
    let mut durations = exponential.clone();
    for clip in &mut durations {
        clip.fades.fade_out.ticks = TICKS_PER_BEAT * 3 / 2;
    }
    assert_eq!(app.session.project().clips, durations);
    app.history_step(false);
    assert_eq!(app.session.project().clips, exponential);
    app.history_step(false);
    assert_eq!(app.session.project().clips, curves);
    app.history_step(false);
    assert_eq!(app.session.project().clips, original);
    app.history_step(true);
    app.history_step(true);
    app.history_step(true);
    assert_eq!(app.session.project().clips, durations);
}

#[test]
fn mixed_reverse_can_explicitly_set_the_first_clips_direction() {
    use egui::accesskit::{Action, ActionData, ActionRequest, Toggled};
    let (ctx, mut app) = mixed_selection();
    let original = app.session.project().clips.clone();
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let (target, node) = accessible_node(&output, "Inspector clip reverse");
    assert_eq!(node.toggled(), Some(Toggled::Mixed));
    assert!(screen(&output).shows("Some play backwards"));
    frame(
        &ctx,
        &mut app,
        vec![egui::Event::AccessKitActionRequest(ActionRequest {
            target,
            action: Action::SetValue,
            data: Some(ActionData::NumericValue(0.0)),
        })],
        egui::Modifiers::NONE,
    );
    let mut expected = original.clone();
    expected[1].reverse = false;
    assert_eq!(app.session.project().clips, expected);
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let (id, node) = accessible_node(&output, "Inspector clip reverse");
    assert_eq!(id, target);
    assert_eq!(node.toggled(), Some(Toggled::False));
    assert!(screen(&output).shows("Plays forwards"));
    app.history_step(false);
    assert_eq!(app.session.project().clips, original);
}

#[test]
fn sound_controls_keep_tab_order_on_both_clip_pages() {
    for multiple in [false, true] {
        let (ctx, mut app) = mixed_selection();
        if !multiple {
            let first = app.session.project().clips[0].id;
            app.select_clip(first, false);
        }
        let before = app.session.project().clips.clone();
        let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        focus_control(&ctx, &mut app, &output, "Inspector clip fade in (beats)");
        for expected in [
            "Inspector clip fade in curve",
            "Inspector clip fade out (beats)",
            "Inspector clip fade out curve",
            "Inspector clip gain",
            "Inspector clip gain value",
            "Inspector clip pitch (semitones)",
            "Inspector clip pitch (cents)",
            "Inspector clip reverse",
        ] {
            press(&ctx, &mut app, egui::Key::Tab, egui::Modifiers::NONE);
            let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
            assert_eq!(
                focused_label(&output),
                Some(expected),
                "multiple={multiple}"
            );
        }
        assert_eq!(app.session.project().clips, before);
    }
}

#[test]
fn queued_inspector_clip_actions_leave_the_song_unchanged_while_a_modal_is_open() {
    use egui::accesskit::{Action, ActionData, ActionRequest};

    for multiple in [false, true] {
        let (ctx, mut app) = mixed_selection();
        if !multiple {
            let first = app.session.project().clips[0].id;
            app.select_clip(first, false);
        }
        let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        let mut names = vec![
            ("Inspector clip fade in (beats)", 1.0),
            ("Inspector clip gain", -6.0),
            ("Inspector clip gain value", -6.0),
            ("Inspector clip pitch (semitones)", 4.0),
            ("Inspector clip reverse", 1.0),
        ];
        if !multiple {
            names.push(("Inspector clip fade in handle", 1.0));
            names.push(("Inspector clip start (bar)", 3.0));
        }
        let targets: Vec<_> = names
            .into_iter()
            .map(|(name, value)| (name, accessible_node(&output, name).0, value))
            .collect();

        app.files.pending_action = Some(PendingAction::New);
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        assert_eq!(app.blocking_modal(&ctx), Some("Save your changes?"));

        let before = app.session.project().clone();
        let events = targets
            .iter()
            .map(|&(_, target, value)| {
                egui::Event::AccessKitActionRequest(ActionRequest {
                    target,
                    action: Action::SetValue,
                    data: Some(ActionData::NumericValue(value)),
                })
            })
            .collect();
        let blocked = frame(&ctx, &mut app, events, egui::Modifiers::NONE);
        assert_eq!(app.session.project(), &before, "multiple={multiple}");
        for &(name, _, _) in &targets {
            let (_, node) = accessible_node(&blocked, name);
            assert!(
                !node.supports_action(Action::SetValue),
                "{name} must not advertise SetValue behind a modal (multiple={multiple})"
            );
        }
    }
}

#[test]
fn unmixed_reverse_noop_preserves_continuous_gesture_and_set_value_syncs_same_frame() {
    use egui::accesskit::{Action, ActionData, ActionRequest, Toggled};

    let (ctx, mut app) = mixed_selection();
    app.session.hold_gestures();
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let (reverse_id, _) = accessible_node(&output, "Inspector clip reverse");
    // Unify both clips to forwards first.
    frame(
        &ctx,
        &mut app,
        vec![egui::Event::AccessKitActionRequest(ActionRequest {
            target: reverse_id,
            action: Action::SetValue,
            data: Some(ActionData::NumericValue(0.0)),
        })],
        egui::Modifiers::NONE,
    );
    let forwards = app.session.project().clips.clone();
    assert!(forwards.iter().all(|clip| !clip.reverse));

    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let (gain_id, _) = accessible_node(&output, "Inspector clip gain");
    let (reverse_id, _) = accessible_node(&output, "Inspector clip reverse");
    for db in [-3.0, -6.0] {
        frame(
            &ctx,
            &mut app,
            vec![egui::Event::AccessKitActionRequest(ActionRequest {
                target: gain_id,
                action: Action::SetValue,
                data: Some(ActionData::NumericValue(db)),
            })],
            egui::Modifiers::NONE,
        );
        if db == -3.0 {
            // Repeating the existing forwards direction must not break the fader gesture.
            frame(
                &ctx,
                &mut app,
                vec![egui::Event::AccessKitActionRequest(ActionRequest {
                    target: reverse_id,
                    action: Action::SetValue,
                    data: Some(ActionData::NumericValue(0.0)),
                })],
                egui::Modifiers::NONE,
            );
        }
    }
    app.history_step(false);
    assert_eq!(app.session.project().clips, forwards);

    // Setting Reverse to true updates both visible text and switch state on that frame.
    let same_frame = frame(
        &ctx,
        &mut app,
        vec![egui::Event::AccessKitActionRequest(ActionRequest {
            target: reverse_id,
            action: Action::SetValue,
            data: Some(ActionData::NumericValue(1.0)),
        })],
        egui::Modifiers::NONE,
    );
    let (_, node) = accessible_node(&same_frame, "Inspector clip reverse");
    assert_eq!(node.toggled(), Some(Toggled::True));
    assert!(screen(&same_frame).shows("Plays backwards"));
    let switch_rect = screen(&same_frame).node("Inspector clip reverse").rect();
    assert!(
        same_frame.shapes.iter().any(|clipped| matches!(
            &clipped.shape,
            egui::Shape::Circle(circle)
                if switch_rect.contains(circle.center) && circle.center.x > switch_rect.center().x
        )),
        "Switch thumb must paint in the On position on the SetValue frame"
    );
    assert!(app.session.project().clips.iter().all(|clip| clip.reverse));
}

#[test]
fn deleting_digits_in_clip_number_fields_commits_the_shortened_value() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    app.open_inspector();
    let clip = app.session.project().clips[0].clone();
    let set_pitch = |app: &mut MixJamApp, pitch_cents: i32| {
        app.session
            .edit_discrete(EditCommand::SetClip {
                id: clip.id,
                start_tick: clip.start_tick,
                gain: clip.gain,
                offset_frames: clip.offset_frames,
                length_ticks: clip.length_ticks,
                fades: clip.fades,
                pitch_cents,
                reverse: clip.reverse,
            })
            .unwrap();
    };
    set_pitch(&mut app, 1200);
    app.select_clip(clip.id, false);
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    focus_control(&ctx, &mut app, &output, "Inspector clip pitch (semitones)");
    frame(
        &ctx,
        &mut app,
        vec![
            key_event(egui::Key::ArrowRight, egui::Modifiers::NONE),
            key_event(egui::Key::Backspace, egui::Modifiers::NONE),
            key_event(egui::Key::Enter, egui::Modifiers::NONE),
        ],
        egui::Modifiers::NONE,
    );
    assert_eq!(app.session.project().clips[0].pitch_cents, 100);

    // Inline clip menu fields commit live on Backspace without Enter.
    set_pitch(&mut app, 1200);
    open_clip_menu(&ctx, &mut app, clip.id);
    let menu = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    focus_control(&ctx, &mut app, &menu, "Clip pitch (semitones)");
    frame(
        &ctx,
        &mut app,
        vec![
            key_event(egui::Key::ArrowRight, egui::Modifiers::NONE),
            key_event(egui::Key::Backspace, egui::Modifiers::NONE),
        ],
        egui::Modifiers::NONE,
    );
    assert_eq!(app.session.project().clips[0].pitch_cents, 100);
}

#[test]
fn mixed_signed_pitch_edits_preserve_untouched_components_and_clamp_to_limits() {
    use mixjam_techno::application::MAX_PITCH_CENTS;

    let (ctx, mut app) = mixed_selection();
    let original = app.session.project().clips.clone();

    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    focus_control(&ctx, &mut app, &output, "Inspector clip pitch (semitones)");
    type_inspector_value(&ctx, &mut app, "24");
    press(&ctx, &mut app, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(app.session.project().clips[0].pitch_cents, 2375);
    assert_eq!(app.session.project().clips[1].pitch_cents, MAX_PITCH_CENTS);

    app.history_step(false);
    assert_eq!(app.session.project().clips, original);

    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    focus_control(&ctx, &mut app, &output, "Inspector clip pitch (cents)");
    type_inspector_value(&ctx, &mut app, "-40");
    press(&ctx, &mut app, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(app.session.project().clips[0].pitch_cents, -140);
    assert_eq!(app.session.project().clips[1].pitch_cents, 160);

    app.history_step(false);
    assert_eq!(app.session.project().clips, original);
}
