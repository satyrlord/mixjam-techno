//! Staging uses the normal audio render without changing the editable state.
use super::*;
use mixjam_techno::application::pattern::{SourceMode, Transform};

#[test]
fn the_staged_audio_matches_the_applied_generator_and_undo_restores_the_original() {
    for mode in [SourceMode::Synth, SourceMode::Drums] {
        let (ctx, mut app) = board_fixture();
        no_animation(&ctx);
        app.step_synth.state.set_source_mode(mode);
        app.step_synth.grid.drum_voice = 2;
        if let Some(drums) = app.step_synth.state.active_drums_mut() {
            drums.voices[2].cycle_length = Some(7);
            drums.voices[2].steps[0].trigger = true;
        }
        settle(&ctx, &mut app, 3);
        click_named(&ctx, &mut app, "Pattern tools");
        click_named(&ctx, &mut app, "Humanize");
        let before = app.step_synth.state.clone();
        let op = Transform::Humanize {
            timing: 0.5,
            velocity: 0.5,
        };
        let staged = app.step_synth.grid.preview_tool(&before, op);
        let (preview, gain) = app.step_synth_pcm(&staged).unwrap();
        let render = |app: &MixJamApp| app.step_synth_pcm(&app.step_synth.state).unwrap();
        let original = render(&app).0;
        assert!(original.samples != preview.samples);
        click_named(&ctx, &mut app, "Preview pattern");
        assert_eq!(app.step_synth.state, before);
        assert!(!app.step_synth.grid.can_undo(false));
        click_named(&ctx, &mut app, "Apply pattern");
        assert_eq!(app.step_synth.state, staged);
        let (applied, level) = render(&app);
        assert!(applied.samples == preview.samples);
        assert_eq!(level, gain);
        app.step_synth_undo(false);
        assert!(original.samples == render(&app).0.samples);
    }
}

#[test]
fn another_edit_or_drum_target_invalidates_an_open_generator() {
    use mixjam_techno::application::pattern::Lane;
    for (mode, action) in [
        (SourceMode::Synth, "Reseed"),
        (SourceMode::Drums, "Select Snare"),
    ] {
        let (ctx, mut app) = board_fixture();
        no_animation(&ctx);
        app.step_synth.state.set_source_mode(mode);
        app.step_synth.grid.lane = Lane::Probability;
        if let Some(kit) = app.step_synth.state.active_drums_mut() {
            kit.voices[0].steps[0].trigger = true;
        }
        let mut expected = app.step_synth.state.clone();
        if mode == SourceMode::Synth {
            expected.pattern_seed =
                mixjam_techno::application::pattern::next_pattern_seed(expected.pattern_seed);
        }
        click_named(&ctx, &mut app, "Pattern tools");
        click_named(&ctx, &mut app, "Humanize");
        let popup = click_named(&ctx, &mut app, "Preview pattern");
        let apply = screen(&popup).node("Apply pattern").id();
        click_named(&ctx, &mut app, action);
        assert!(!app.step_synth.grid.tools_open());
        assert!(!egui::Popup::is_any_open(&ctx));
        frame(
            &ctx,
            &mut app,
            vec![access_request(apply, egui::accesskit::Action::Click)],
            egui::Modifiers::NONE,
        );
        assert_eq!(app.step_synth.state, expected);
        assert_eq!(
            app.step_synth.grid.drum_voice,
            usize::from(mode == SourceMode::Drums)
        );
    }
}

#[test]
fn opening_and_dismissing_tools_does_not_consume_a_transport_revision() {
    let (ctx, mut app) = board_fixture();
    app.step_synth.state.set_source_mode(SourceMode::Synth);
    let initial = app.session.preview_revision();
    click_named(&ctx, &mut app, "Pattern tools");
    assert!(app.step_synth.grid.tools_open());
    app.step_synth.effects_expanded = true;
    settle(&ctx, &mut app, 1);
    assert!(!app.step_synth.grid.tools_open());
    assert!(!egui::Popup::is_any_open(&ctx));
    app.step_synth.effects_expanded = false;
    click_named(&ctx, &mut app, "Pattern tools");
    app.boards.module = BottomModule::Mixer;
    settle(&ctx, &mut app, 1);
    assert!(!app.step_synth.grid.tools_open());
    assert!(!egui::Popup::is_any_open(&ctx));
    assert_eq!(app.session.preview_revision(), initial);
}

#[test]
fn local_history_from_inside_tools_does_not_undo_the_song() {
    let (ctx, mut app) = board_fixture();
    app.step_synth.state.set_source_mode(SourceMode::Synth);
    let before = app.step_synth.state.clone();
    click_named(&ctx, &mut app, "Pattern tools");
    click_named(&ctx, &mut app, "Shift right");
    assert_ne!(before, app.step_synth.state);
    let position = app.session.project_change_token();
    click_named(&ctx, &mut app, "Pattern tools");
    press(&ctx, &mut app, egui::Key::Z, egui::Modifiers::COMMAND);
    assert!(!app.step_synth.grid.tools_open());
    assert_eq!(app.step_synth.state, before);
    assert_eq!(app.session.project_change_token(), position);
    assert_eq!(
        app.step_synth.feedback.message.as_deref(),
        Some("Undid Shift.")
    );
}

#[test]
fn closing_pattern_tools_stops_only_its_own_live_preview() {
    use egui::{Key, Modifiers};
    let start_tool_preview = |ctx: &egui::Context, app: &mut MixJamApp| {
        click_named(ctx, app, "Pattern tools");
        click_named(ctx, app, "Humanize");
        click_named(ctx, app, "Preview pattern");
        assert!(app.step_synth.grid.tools_open());
        assert!(app.session.is_previewing());
    };
    for dismiss in [
        "cancel", "escape", "outside", "apply", "undo", "effects", "setting",
    ] {
        let (ctx, mut app) = board_fixture();
        no_animation(&ctx);
        app.session.enable_preview_fixture();
        app.step_synth.state.set_source_mode(SourceMode::Synth);
        settle(&ctx, &mut app, 3);
        start_tool_preview(&ctx, &mut app);
        match dismiss {
            "cancel" => {
                click_named(&ctx, &mut app, "Cancel pattern tools");
                assert!(!app.step_synth.grid.tools_open());
            }
            "escape" => {
                press(&ctx, &mut app, Key::Escape, Modifiers::NONE);
                assert!(!app.step_synth.grid.tools_open());
            }
            "outside" => {
                click(&ctx, &mut app, Pos2::new(10.0, 10.0), Modifiers::NONE);
                assert!(!app.step_synth.grid.tools_open());
            }
            "apply" => {
                click_named(&ctx, &mut app, "Apply pattern");
                assert!(!app.step_synth.grid.tools_open());
            }
            "undo" => {
                press(&ctx, &mut app, Key::Z, Modifiers::COMMAND);
                assert!(!app.step_synth.grid.tools_open());
            }
            "effects" => {
                app.step_synth.effects_expanded = true;
                settle(&ctx, &mut app, 1);
                assert!(!app.step_synth.grid.tools_open());
            }
            "setting" => {
                click_named(&ctx, &mut app, "Variation");
                assert!(app.step_synth.grid.tools_open());
            }
            _ => unreachable!(),
        }
        assert!(
            !app.session.is_previewing(),
            "{dismiss} must stop the active tool preview."
        );
    }

    // A newer preview on the transport must survive closing the tools popup.
    let (ctx, mut app) = board_fixture();
    no_animation(&ctx);
    app.session.enable_preview_fixture();
    app.step_synth.state.set_source_mode(SourceMode::Synth);
    settle(&ctx, &mut app, 3);
    start_tool_preview(&ctx, &mut app);
    let other = mixjam_techno::application::Pcm {
        sample_rate: 44_100,
        channels: 1,
        samples: vec![0.1; 441],
    };
    app.session.play_pcm(other, "Listening: another preview");
    let newer_rev = app.session.preview_revision();
    assert!(app.session.is_previewing());
    click_named(&ctx, &mut app, "Cancel pattern tools");
    assert!(!app.step_synth.grid.tools_open());
    assert!(app.session.is_previewing());
    assert_eq!(app.session.preview_revision(), newer_rev);
}
