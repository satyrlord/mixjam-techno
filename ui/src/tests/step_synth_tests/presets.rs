//! Select presets through the board, including choices below the popup's fold.

use super::drum_controls::hardware_surfaces;
use super::*;
use egui::{Key, Modifiers, accesskit::Action};
use mixjam_techno::application::pattern::{
    DrumKitKind, DrumState, DrumStep, SourceMode, step_synth_presets,
};

const LIST: &str = "Step synth preset";
const LAST: &str = "Dusty Perc Groove";

fn preset_board(mode: SourceMode) -> (egui::Context, MixJamApp) {
    let (ctx, mut app) = board_fixture();
    no_animation(&ctx);
    let state = &mut app.step_synth.state;
    state.set_source_mode(mode);
    state.length = 12;
    state.gate = 73;
    state.swing = 61;
    state.steps[3] = Step {
        probability: 57,
        accent: true,
        ..Step::note(-5)
    };
    state.steps[4] = Step::tie();
    state.steps[63] = Step::note(11);
    (ctx, app)
}

fn check_menu(ctx: &egui::Context, before: &egui::FullOutput, popup: &egui::FullOutput) {
    let menu = screen(popup);
    assert!(ctx.content_rect().contains_rect(menu.node("Menu").rect()));
    assert!(!theme::hardware());
    assert_eq!(
        hardware_surfaces(popup).count(),
        hardware_surfaces(before).count()
    );
    for preset in step_synth_presets() {
        let name = preset.name;
        assert_eq!(menu.named_count(name), 1, "{name}");
        let item = menu.node(name).node();
        assert!(!item.is_disabled(), "{name}");
        assert!(item.supports_action(Action::Focus), "{name}");
        assert!(item.supports_action(Action::Click), "{name}");
    }
}

#[test]
fn scrolling_beside_kit_dials_preserves_the_sound_and_the_preset_anchor() {
    let (ctx, mut app) = preset_board(SourceMode::Drums);
    app.step_synth.state.drums = Some(DrumState::new(DrumKitKind::TwinEngine));
    let output = settle(&ctx, &mut app, 3);
    let panel = screen(&output);
    let pinned = panel.node(LIST).rect();
    let bar = panel.node("Step synth settings vertical scroll bar").rect();
    assert!(bar.width() >= 14.0);
    let top = panel.node("Drum kit").rect().top();
    let draft = app.step_synth.state.clone();
    frame(
        &ctx,
        &mut app,
        vec![
            egui::Event::PointerMoved(bar.center()),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: Vec2::new(0.0, -180.0),
                modifiers: Modifiers::NONE,
            },
        ],
        Modifiers::NONE,
    );
    let away = egui::Event::PointerMoved(Pos2::new(6.0, 58.0));
    frame(&ctx, &mut app, vec![away], Modifiers::NONE);
    let before = settle(&ctx, &mut app, 2);
    let anchor = screen(&before).node(LIST).rect();
    assert_eq!(pinned, anchor);
    assert_eq!(draft, app.step_synth.state);
    assert!(screen(&before).node("Drum kit").rect().top() < top);
    assert!(step_synth_board_rect(&before).contains_rect(anchor));
    click(&ctx, &mut app, anchor.center(), Modifiers::NONE);
    let popup = settle(&ctx, &mut app, 2);
    assert!(egui::Popup::is_any_open(&ctx));
    assert_eq!(screen(&popup).node(LIST).rect(), anchor);
    assert!(
        !screen(&popup)
            .node("Menu")
            .rect()
            .shrink(1.0)
            .intersects(anchor)
    );
}

#[test]
fn all_presets_have_full_names_in_a_flat_menu_and_the_last_accepts_enter() {
    // Cover each source at both sizes in six menus.
    let mut modes = [SourceMode::Sample, SourceMode::Synth, SourceMode::Drums]
        .into_iter()
        .cycle();
    each_theme(|_| {
        for size in [Vec2::new(960.0, 720.0), Vec2::new(1440.0, 1000.0)] {
            let (ctx, mut app) = preset_board(modes.next().unwrap());
            let output = settle_at(&ctx, &mut app, 3, size);
            let send = |app: &mut MixJamApp, events| {
                frame_at_size(&ctx, app, events, Modifiers::NONE, size);
                settle_at(&ctx, app, 2, size)
            };
            let list = screen(&output).node(LIST);
            assert!(list.node().description().is_some());
            let before = send(&mut app, vec![access_request(list.id(), Action::Focus)]);
            assert!(
                step_synth_board_rect(&before).contains_rect(screen(&before).node(LIST).rect())
            );
            let enter = || key_event(Key::Enter, Modifiers::NONE);
            let popup = send(&mut app, vec![enter()]);
            check_menu(&ctx, &before, &popup);
            let target = screen(&popup).node(LAST).id();
            let events = [Action::ScrollIntoView, Action::Focus]
                .map(|action| access_request(target, action));
            let focused = send(&mut app, events.into());
            assert_eq!(focused_label(&focused), Some(LAST));
            assert!(screen(&focused).text(LAST).whole());
            let selected = send(&mut app, vec![enter()]);
            assert_eq!(screen(&selected).node(LIST).value(), Some(LAST));
            assert!(screen(&selected).node("Source mode Drums").toggled());
            assert!(!egui::Popup::is_any_open(&ctx));
        }
    });
}

fn select_preset(ctx: &egui::Context, app: &mut MixJamApp, name: &str) -> egui::FullOutput {
    let before = settle(ctx, app, 2);
    let popup = activate_control(ctx, app, &before, LIST);
    let target = screen(&popup).node(name).id();
    frame(
        ctx,
        app,
        vec![access_request(target, Action::Click)],
        Modifiers::NONE,
    );
    let output = settle(ctx, app, 2);
    assert_eq!(screen(&output).node(LIST).value(), Some(name));
    assert!(!egui::Popup::is_any_open(ctx));
    output
}

fn check_rhythm(state: &StepSynthState, original: &StepSynthState) {
    assert_eq!(state.steps, original.steps);
    assert_eq!(state.length, original.length);
    assert_eq!(state.swing, original.swing);
    assert_eq!(state.gate, original.gate);
    state.validate().unwrap();
}

#[test]
fn pitched_presets_switch_sources_and_keep_both_grids() {
    use SourceMode::{Sample, Synth};
    let (ctx, mut app) = preset_board(SourceMode::Drums);
    app.step_synth.state.active_drums_mut().unwrap().voices[0].steps[8].trigger = true;
    let original = app.step_synth.state.clone();
    for (name, mode) in [
        ("Clean Sample", Sample),
        ("303 Acid Saw", Synth),
        ("303 Hollow Square", Synth),
        ("Sub Punch Bass", Synth),
        ("Detuned Chorus Lead", Synth),
        ("Dub Chord Stab", Sample),
        ("Pluck Percussion", Synth),
        ("Industrial Crush", Sample),
        ("Dual Acid Squelch", Synth),
        ("Wide Detune Rave", Synth),
    ] {
        select_preset(&ctx, &mut app, name);
        let state = &app.step_synth.state;
        assert_eq!(state.source_mode, mode, "{name}");
        check_rhythm(state, &original);
        assert_eq!(state.drums, original.drums, "{name}");
        if matches!(name, "Dual Acid Squelch" | "Wide Detune Rave") {
            assert!(
                state.osc2_mix > 0.0 && state.osc2_detune_cents != 0.0,
                "{name}"
            );
        }
    }
}

#[test]
fn drum_presets_start_a_blank_grid_with_their_kit_bus_and_effects() {
    for (name, kit) in [
        ("Tin Electro", DrumKitKind::TinSoldier),
        ("Thunder Sub Boom", DrumKitKind::SoftThunder),
        ("Twin Engine Techno", DrumKitKind::TwinEngine),
        ("Ghost Crushed Kit", DrumKitKind::GrayGhost),
        (LAST, DrumKitKind::DustyMosaic),
    ] {
        let (ctx, mut app) = preset_board(SourceMode::Synth);
        let original = app.step_synth.state.clone();
        let output = select_preset(&ctx, &mut app, name);
        let state = &app.step_synth.state;
        check_rhythm(state, &original);
        let drums = state.active_drums().unwrap();
        assert_eq!(screen(&output).node("Drum kit").value(), Some(kit.name()));
        assert_eq!(drums.kit, kit);
        assert_ne!(drums.bus, kit.defaults().bus, "{name}");
        assert_ne!(state.effects, original.effects, "{name}");
        assert!(
            drums
                .voices
                .iter()
                .any(|voice| voice.steps[..usize::from(state.length)]
                    .iter()
                    .any(|hit| hit.trigger)),
            "{name}"
        );
    }
}

#[test]
fn a_drum_preset_maps_hits_reports_loss_and_undoes_in_one_edit() {
    let (ctx, mut app) = preset_board(SourceMode::Drums);
    let tin = app.step_synth.state.active_drums_mut().unwrap();
    tin.voices[4].steps[2] = DrumStep {
        trigger: true,
        velocity: 62,
        micro_timing: -17,
        roll: 2,
        ..DrumStep::default()
    };
    tin.voices[4].cycle_length = Some(5);
    tin.voices[2].steps[63].trigger = true; // Rim has no match, even outside the loop.
    tin.filter_mod[4] = -36;
    let original = app.step_synth.state.clone();
    let output = select_preset(&ctx, &mut app, LAST);
    let applied = app.step_synth.state.clone();
    check_rhythm(&applied, &original);
    let tin = original.active_drums().unwrap();
    let dusty = applied.active_drums().unwrap();
    assert_eq!(dusty.filter_mod, tin.filter_mod);
    assert_eq!(dusty.voices[2].steps, tin.voices[4].steps);
    assert_eq!(dusty.voices[2].cycle_length, Some(5));
    assert_eq!(trigger_count(dusty), 1);
    let notice = app.step_synth.feedback.message.as_deref().unwrap();
    assert!(notice.contains("1 unmapped trigger"), "{notice}");

    focus_control(&ctx, &mut app, &output, LIST);
    for (key, expected, message, redo) in [
        (Key::Z, &original, "Undid the preset change.", false),
        (Key::Y, &applied, "Redid the preset change.", true),
    ] {
        press(&ctx, &mut app, key, Modifiers::COMMAND);
        assert_eq!(&app.step_synth.state, expected);
        assert_eq!(app.step_synth.feedback.message.as_deref(), Some(message));
        assert!(!app.step_synth.grid.can_undo(redo));
    }
}

fn trigger_count(drums: &DrumState) -> usize {
    drums
        .voices
        .iter()
        .flat_map(|voice| &voice.steps)
        .filter(|hit| hit.trigger)
        .count()
}

#[test]
fn losing_the_only_hit_does_not_insert_a_starter_groove() {
    let (ctx, mut app) = preset_board(SourceMode::Drums);
    app.step_synth.state.active_drums_mut().unwrap().voices[2].steps[63].trigger = true;
    select_preset(&ctx, &mut app, LAST);
    assert_eq!(
        trigger_count(app.step_synth.state.active_drums().unwrap()),
        0
    );
}
