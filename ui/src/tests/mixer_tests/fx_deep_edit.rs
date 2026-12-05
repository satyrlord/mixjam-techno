use super::*;

#[test]
fn mixer_sends_and_the_effects_module_edit_the_fx_buses() {
    use mixjam_techno::application::fx::{Aetherform, Echoform, Module};
    let set = |ctx: &egui::Context,
               app: &mut MixJamApp,
               output: &egui::FullOutput,
               name: &str,
               value: f64| {
        let (target, _) = accessible_node(output, name);
        frame(
            ctx,
            app,
            vec![egui::Event::AccessKitActionRequest(
                egui::accesskit::ActionRequest {
                    action: egui::accesskit::Action::SetValue,
                    target,
                    data: Some(egui::accesskit::ActionData::NumericValue(value)),
                },
            )],
            egui::Modifiers::NONE,
        );
    };
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    app.boards.module = BottomModule::Mixer;
    for _ in 0..3 {
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    }
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    set(&ctx, &mut app, &output, "Track 1 send FX 2", 0.4);
    assert_eq!(app.session.project().tracks[0].sends, [0.0, 0.4, 0.0, 0.0]);
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert!(!accessible_node(&output, "FX 1 power").1.is_disabled());
    set(&ctx, &mut app, &output, "FX 2 return level", 0.5);
    assert_eq!(app.session.project().fx.buses[1].return_level, 0.5);
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    focus_control(&ctx, &mut app, &output, "Edit FX 2");
    frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)],
        egui::Modifiers::NONE,
    );
    assert_eq!(app.boards.module, BottomModule::FxReturns);

    let mut buses = app.session.project().fx;
    buses.buses[0].module = Module::EchoformDelay(Echoform::default());
    buses.buses[1].module = Module::AetherformReverb(Aetherform::default());
    app.session.edit(EditCommand::SetEffects(buses)).unwrap();
    for _ in 0..3 {
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    }
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    for name in [
        "Clear all FX tails",
        "FX 1 effect",
        "FX 1 solo",
        "Deep edit FX 1",
        "FX 2 preset",
        "Clear FX 2 tail",
        "FX 4 limiter",
    ] {
        accessible_node(&output, name);
    }
    app.fx_deep_edit = Some(1);
    for _ in 0..3 {
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    }
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    for name in [
        "Deep edit bus 1",
        "Deep edit bus 2",
        "Deep edit duck key",
        "Deep edit space Room",
        "Deep edit shimmer",
        "Deep edit power",
        "Deep edit toggle ducker",
        "Deep edit reset effect",
    ] {
        accessible_node(&output, name);
    }
    assert!(
        accessible_node(&output, "Deep edit shimmer amount")
            .1
            .is_disabled(),
        "the amount waits for Shimmer"
    );
    set(&ctx, &mut app, &output, "Deep edit decay", 5.0);
    let Module::AetherformReverb(reverb) = app.session.project().fx.buses[1].module else {
        panic!("FX 2 holds the reverb")
    };
    assert_eq!(reverb.decay_seconds, 5.0);
    frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Z, egui::Modifiers::COMMAND)],
        egui::Modifiers::COMMAND,
    );
    let Module::AetherformReverb(reverb) = app.session.project().fx.buses[1].module else {
        panic!("FX 2 holds the reverb")
    };
    assert_eq!(reverb.decay_seconds, 2.8, "Undo restores the decay.");
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    set(&ctx, &mut app, &output, "Deep edit duck key", 4.0);
    let Module::AetherformReverb(reverb) = app.session.project().fx.buses[1].module else {
        panic!("FX 2 holds the reverb")
    };
    assert_eq!(reverb.duck_key, 4);
    app.fx_deep_edit = None;
}

#[test]
fn fx_deep_edit_tab_changes_the_control_target() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    app.boards.module = BottomModule::FxReturns;
    load_reverbs(&mut app, &[0, 1]);
    let output = click_named(&ctx, &mut app, "Deep edit FX 1");
    let old_power = accessible_node(&output, "Deep edit power").0;
    let output = click_named(&ctx, &mut app, "Deep edit bus 2");
    assert_eq!(app.fx_deep_edit, Some(1));
    assert_ne!(accessible_node(&output, "Deep edit power").0, old_power);

    click_named(&ctx, &mut app, "Deep edit power");
    let buses = &app.session.project().fx.buses;
    assert!(buses[0].powered);
    assert!(!buses[1].powered);
}

#[test]
fn fx_deep_edit_tabs_keep_focus_across_arrow_steps() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    app.boards.module = BottomModule::FxReturns;
    load_reverbs(&mut app, &[0, 1, 2, 3]);
    let output = click_named(&ctx, &mut app, "Deep edit FX 1");
    focus_control(&ctx, &mut app, &output, "Deep edit bus 1");
    let none = egui::Modifiers::NONE;
    for expected in [1, 2] {
        press(&ctx, &mut app, egui::Key::ArrowRight, none);
        let output = frame(&ctx, &mut app, vec![], none);
        assert_eq!(app.fx_deep_edit, Some(expected));
        let label = format!("Deep edit bus {}", expected + 1);
        assert_eq!(focused_label(&output), Some(label.as_str()));
    }
}

#[test]
fn fx_deep_edit_takes_the_new_bus_height_on_the_frame_of_the_tab_click() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    app.boards.module = BottomModule::FxReturns;
    // Bus 1 has a reverb and an open ducker; bus 2 is empty, so its
    // workspace is shorter.
    load_reverbs(&mut app, &[0]);
    click_named(&ctx, &mut app, "Deep edit FX 1");
    let none = egui::Modifiers::NONE;
    frame(&ctx, &mut app, vec![], none);
    let output = frame(&ctx, &mut app, vec![], none);
    let full = dialog::window_rect(&ctx, "FX deep edit").unwrap();
    // Only the click frame: the next frame would hide a lag.
    let click = egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
        action: egui::accesskit::Action::Click,
        target: accessible_node(&output, "Deep edit bus 2").0,
        data: None,
    });
    frame(&ctx, &mut app, vec![click], none);
    assert_eq!(app.fx_deep_edit, Some(1));
    let clicked = dialog::window_rect(&ctx, "FX deep edit").unwrap();
    frame(&ctx, &mut app, vec![], none);
    let settled = dialog::window_rect(&ctx, "FX deep edit").unwrap();
    assert!(settled.height() < full.height(), "{settled:?} {full:?}");
    assert_eq!(
        clicked, settled,
        "The click frame draws the new bus at its own height."
    );
}

#[test]
fn fx_deep_edit_is_listed_as_an_agent_window() {
    let (ctx, mut app, port) = agent_fixture();
    app.boards.module = BottomModule::FxReturns;
    load_reverbs(&mut app, &[0]);
    let opened = agent(&ctx, &mut app, &port, &["click", "target=Deep edit FX 1"]);
    assert_eq!(opened["windows"], serde_json::json!(["FX deep edit"]));
    let closed = agent(
        &ctx,
        &mut app,
        &port,
        &["click", "target=Close FX deep edit"],
    );
    assert_eq!(closed["windows"], serde_json::json!([]));
}

#[test]
fn fx_linked_delay_edits_both_channels_and_undoes_one_free_time_gesture() {
    use mixjam_techno::application::fx::{Division, Echoform, Module};
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    app.session.hold_gestures();
    app.boards.module = BottomModule::FxReturns;
    let mut buses = app.session.project().fx;
    buses.buses[0].module = Module::EchoformDelay(Echoform::default());
    app.session.edit(EditCommand::SetEffects(buses)).unwrap();

    choose(&ctx, &mut app, "FX 1 left division", "1/2");
    click_named(&ctx, &mut app, "Deep edit FX 1");
    let output = click_named(&ctx, &mut app, "Deep edit link times");
    // In Sync the time dials step note lengths; the right one follows the
    // left while linked.
    for name in ["Deep edit right division", "Deep edit right division dial"] {
        assert!(accessible_node(&output, name).1.is_disabled());
    }
    assert!(
        !accessible_node(&output, "Deep edit left division dial")
            .1
            .is_disabled()
    );
    choose(&ctx, &mut app, "Deep edit left division", "1/2.");
    let delay = |app: &MixJamApp| {
        let Module::EchoformDelay(delay) = app.session.project().fx.buses[0].module else {
            panic!("FX 1 holds the delay");
        };
        delay
    };
    assert_eq!(delay(&app).division_l, Division::HalfDotted);
    assert_eq!(delay(&app).division_r, Division::HalfDotted);

    let output = click_named(&ctx, &mut app, "Deep edit sync");
    assert!(
        accessible_node(&output, "Deep edit right time")
            .1
            .is_disabled()
    );
    let initial = delay(&app);
    let (target, _) = accessible_node(&output, "Deep edit left time");
    for value in [800.0, 900.0] {
        frame(
            &ctx,
            &mut app,
            vec![egui::Event::AccessKitActionRequest(
                egui::accesskit::ActionRequest {
                    action: egui::accesskit::Action::SetValue,
                    target,
                    data: Some(egui::accesskit::ActionData::NumericValue(value)),
                },
            )],
            egui::Modifiers::NONE,
        );
        let current = delay(&app);
        assert_eq!([current.time_ms_l, current.time_ms_r], [value as f32; 2]);
    }
    let command = egui::Modifiers::COMMAND;
    frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Z, command)],
        command,
    );
    assert_eq!(delay(&app), initial);
}

#[test]
fn fx_delay_deep_edit_controls_and_scope_cover_all_bays() {
    use mixjam_techno::application::fx::{DelayCharacter, Echoform, Module};
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    app.boards.module = BottomModule::FxReturns;
    let mut buses = app.session.project().fx;
    buses.buses[0].module = Module::EchoformDelay(Echoform::default());
    app.session.edit(EditCommand::SetEffects(buses)).unwrap();

    let output = click_named(&ctx, &mut app, "Deep edit FX 1");
    assert!(screen(&output).shows("Tap & Decay"));
    assert!(screen(&output).shows("L/R PING"));
    for dial in ["Deep edit left division dial", "Deep edit feedback"] {
        assert_eq!(screen(&output).node(dial).rect().width(), 48.0, "{dial}");
    }

    let (target, _) = accessible_node(&output, "Deep edit ping-pong");
    let output = frame(
        &ctx,
        &mut app,
        vec![egui::Event::AccessKitActionRequest(
            egui::accesskit::ActionRequest {
                action: egui::accesskit::Action::Click,
                target,
                data: None,
            },
        )],
        egui::Modifiers::NONE,
    );
    assert!(screen(&output).shows("L/R DUAL"));
    for (name, val) in [
        ("Deep edit smear", 36.0),
        ("Deep edit filter resonance", 44.0),
        ("Deep edit drive", 25.0),
        ("Deep edit duck amount", 48.0),
    ] {
        let (target, _) = accessible_node(&output, name);
        frame(
            &ctx,
            &mut app,
            vec![egui::Event::AccessKitActionRequest(
                egui::accesskit::ActionRequest {
                    action: egui::accesskit::Action::SetValue,
                    target,
                    data: Some(egui::accesskit::ActionData::NumericValue(val)),
                },
            )],
            egui::Modifiers::NONE,
        );
    }
    click_named(&ctx, &mut app, "Deep edit delay character Analog");
    let Module::EchoformDelay(delay) = app.session.project().fx.buses[0].module else {
        panic!("FX 1 holds Echoform Delay");
    };
    assert!(!delay.ping_pong);
    assert_eq!(delay.smear_percent, 36.0);
    assert_eq!(delay.filter_resonance, 44.0);
    assert_eq!(delay.drive, 25.0);
    assert_eq!(delay.duck_amount, 48.0);
    assert_eq!(delay.character, DelayCharacter::Analog);
}

#[test]
fn fx_card_clear_tail_is_off_for_an_effect_without_a_tail() {
    use mixjam_techno::application::fx::{Echoform, Emberform, Module};
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    app.boards.module = BottomModule::FxReturns;
    let mut buses = app.session.project().fx;
    buses.buses[0].module = Module::EmberformDrive(Emberform::default());
    buses.buses[1].module = Module::EchoformDelay(Echoform::default());
    app.session.edit(EditCommand::SetEffects(buses)).unwrap();
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert!(accessible_node(&output, "Clear FX 1 tail").1.is_disabled());
    assert!(!accessible_node(&output, "Clear FX 2 tail").1.is_disabled());
}

#[test]
fn fx_key_strip_keeps_focus_across_arrow_steps() {
    use mixjam_techno::application::fx::{DelayCharacter, Echoform, Module};
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    app.boards.module = BottomModule::FxReturns;
    let mut buses = app.session.project().fx;
    buses.buses[0].module = Module::EchoformDelay(Echoform {
        character: DelayCharacter::Digital,
        ..Echoform::default()
    });
    app.session.edit(EditCommand::SetEffects(buses)).unwrap();
    let output = click_named(&ctx, &mut app, "Deep edit FX 1");
    focus_control(&ctx, &mut app, &output, "Deep edit delay character Digital");
    let none = egui::Modifiers::NONE;
    for (character, label) in [
        (DelayCharacter::Analog, "Deep edit delay character Analog"),
        (DelayCharacter::Tape, "Deep edit delay character Tape"),
    ] {
        press(&ctx, &mut app, egui::Key::ArrowRight, none);
        let output = frame(&ctx, &mut app, vec![], none);
        let Module::EchoformDelay(delay) = app.session.project().fx.buses[0].module else {
            panic!("FX 1 holds Echoform Delay");
        };
        assert_eq!(delay.character, character);
        assert_eq!(focused_label(&output), Some(label));
    }
}

#[test]
fn fx_reverb_deep_edit_controls_and_scope_cover_all_bays() {
    use mixjam_techno::application::fx::{Aetherform, Module, ReverbCharacter, SpaceModel};
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    app.boards.module = BottomModule::FxReturns;
    let mut buses = app.session.project().fx;
    buses.buses[0].module = Module::AetherformReverb(Aetherform::default());
    app.session.edit(EditCommand::SetEffects(buses)).unwrap();

    let output = click_named(&ctx, &mut app, "Deep edit FX 1");
    assert!(screen(&output).shows("Decay & Space"));
    assert!(screen(&output).shows("CHAMBER · VINTAGE"));
    assert!(
        accessible_node(&output, "Deep edit shimmer amount")
            .1
            .is_disabled()
    );
    let output = click_named(&ctx, &mut app, "Deep edit shimmer");
    assert!(screen(&output).shows("CHAMBER · VINTAGE +12"));
    assert!(
        !accessible_node(&output, "Deep edit shimmer amount")
            .1
            .is_disabled()
    );
    for (name, value) in [
        ("Deep edit bass multiplier", 1.4),
        ("Deep edit treble multiplier", 0.6),
        ("Deep edit pre-delay", 40.0),
    ] {
        let (target, _) = accessible_node(&output, name);
        frame(
            &ctx,
            &mut app,
            vec![egui::Event::AccessKitActionRequest(
                egui::accesskit::ActionRequest {
                    action: egui::accesskit::Action::SetValue,
                    target,
                    data: Some(egui::accesskit::ActionData::NumericValue(value)),
                },
            )],
            egui::Modifiers::NONE,
        );
    }
    click_named(&ctx, &mut app, "Deep edit space Hall");
    click_named(&ctx, &mut app, "Deep edit reverb character Bloom");
    let Module::AetherformReverb(reverb) = app.session.project().fx.buses[0].module else {
        panic!("FX 1 holds Aetherform Reverb");
    };
    assert!(reverb.shimmer_enabled);
    assert_eq!(reverb.bass_mult, 1.4);
    assert_eq!(reverb.treble_mult, 0.6);
    assert_eq!(reverb.pre_delay_ms, 40.0);
    assert_eq!(reverb.space_model, SpaceModel::Hall);
    assert_eq!(reverb.character, ReverbCharacter::Bloom);
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let readout = accessible_node(&output, "Decay & Space").1.value().unwrap();
    assert!(readout.starts_with("Decay & Space."), "{readout}");
    assert!(readout.contains("Pre-delay 40 ms"), "{readout}");
    assert!(readout.contains("Bass"), "{readout}");
    assert!(readout.contains("Middle"), "{readout}");
    assert!(readout.contains("Treble"), "{readout}");
}

#[test]
fn fx_deep_edit_at_960x720_clears_transport_and_toggles_ducker() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    app.boards.module = BottomModule::FxReturns;
    load_reverbs(&mut app, &[0]);
    click_named(&ctx, &mut app, "Deep edit FX 1");
    let small = Vec2::new(960.0, 720.0);
    let mut output = egui::FullOutput::default();
    for _ in 0..3 {
        output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, small);
    }
    let win = dialog::window_rect(&ctx, fx::DEEP_EDIT_TITLE).unwrap();
    assert!(
        win.top() >= 68.0,
        "FX Deep Edit must clear transport bar: {win:?}"
    );
    assert!(
        win.bottom() <= 708.0,
        "FX Deep Edit must fit 960x720: {win:?}"
    );
    assert!(
        screen(&output).find_node("Deep edit duck key").is_none(),
        "Ducker dials must start folded on 960x720"
    );
    let toggle = assert_fx_ducker_disclosure(&output, false).center();
    frame_at_size(
        &ctx,
        &mut app,
        vec![
            egui::Event::PointerMoved(toggle),
            egui::Event::PointerButton {
                pos: toggle,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
            egui::Event::PointerButton {
                pos: toggle,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ],
        egui::Modifiers::NONE,
        small,
    );
    let expanded = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, small);
    accessible_node(&expanded, "Deep edit duck key");
    assert_fx_ducker_disclosure(&expanded, true);
}

fn assert_fx_ducker_disclosure(output: &egui::FullOutput, expanded: bool) -> Rect {
    let toggle = screen(output).node("Deep edit toggle ducker");
    assert_eq!(toggle.node().is_expanded(), Some(expanded));
    let header = toggle.rect();
    assert!(
        screen(output)
            .within(header)
            .text("Post-Limiter Ducker")
            .whole()
    );
    let icon = Rect::from_center_size(
        header.right_center() - Vec2::new(13.0, 0.0),
        Vec2::splat(12.0),
    );
    let points = output.shapes.iter().find_map(|shape| match &shape.shape {
        egui::Shape::Path(path) if path.closed && path.points.iter().all(|p| icon.contains(*p)) => {
            <&[Pos2; 3]>::try_from(path.points.as_slice()).ok()
        }
        _ => None,
    });
    let [base_a, base_b, tip] = points.expect("Ducker header draws a disclosure triangle");
    if expanded {
        assert!(tip.y > base_a.y && tip.y > base_b.y);
    } else {
        assert!(tip.x > base_a.x && tip.x > base_b.x);
    }
    header
}

#[test]
fn fx_deep_edit_active_clears_bypass_resets_effect_and_exposes_scope_nodes() {
    use mixjam_techno::application::fx::{Division, Echoform, Module};

    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    app.boards.module = BottomModule::FxReturns;
    let mut buses = app.session.project().fx;
    let delay = Echoform {
        bypass: true,
        mode: mixjam_techno::application::fx::TimeMode::Sync,
        division_l: Division::Whole,
        feedback: 85.0,
        ..Default::default()
    };
    buses.buses[0].module = Module::EchoformDelay(delay);
    buses.buses[0].powered = false;
    app.session.edit(EditCommand::SetEffects(buses)).unwrap();

    click_named(&ctx, &mut app, "Deep edit FX 1");
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    accessible_node(&output, "Tap & Decay");
    accessible_node(&output, "Deep edit tail status");

    click_named(&ctx, &mut app, "Deep edit power");
    let bus = app.session.project().fx.buses[0];
    let Module::EchoformDelay(d) = bus.module else {
        panic!("FX 1 holds Echoform Delay");
    };
    assert!(bus.powered && !d.bypass, "Active must clear legacy bypass");

    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let dial_pos = screen(&output)
        .node("Deep edit left division dial")
        .rect()
        .center();
    click(&ctx, &mut app, dial_pos, egui::Modifiers::NONE);
    click(&ctx, &mut app, dial_pos, egui::Modifiers::NONE);
    let Module::EchoformDelay(d) = app.session.project().fx.buses[0].module else {
        panic!("FX 1 holds Echoform Delay");
    };
    assert_eq!(d.division_l, Echoform::default().division_l);

    click_named(&ctx, &mut app, "Deep edit reset effect");
    let Module::EchoformDelay(d) = app.session.project().fx.buses[0].module else {
        panic!("FX 1 holds Echoform Delay");
    };
    assert_eq!(d.feedback, Echoform::default().feedback);
    assert!(app.session.project().fx.buses[0].powered);
    frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Z, egui::Modifiers::COMMAND)],
        egui::Modifiers::COMMAND,
    );
    let Module::EchoformDelay(d) = app.session.project().fx.buses[0].module else {
        panic!("FX 1 holds Echoform Delay");
    };
    assert_eq!(d.feedback, 85.0);
}

#[test]
fn fx_meters_expose_their_values_to_assistive_technology() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    app.boards.module = BottomModule::FxReturns;
    load_reverbs(&mut app, &[0]);
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let readout = accessible_node(&output, "FX 1 return meters")
        .1
        .value()
        .unwrap();
    assert!(
        readout.contains("Left peak silent, RMS silent"),
        "{readout}"
    );
    assert!(readout.contains("Ducker reduction 0.0 dB"), "{readout}");
    assert!(readout.contains("Limiter reduction 0.0 dB"), "{readout}");
    assert!(readout.contains("Tail idle"), "{readout}");
    let output = click_named(&ctx, &mut app, "Deep edit FX 1");
    assert_eq!(
        accessible_node(&output, "Deep edit return meters")
            .1
            .value(),
        Some(readout)
    );
}

#[test]
fn fx_empty_bus_cannot_solo_in_the_rack_or_deep_edit() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    app.boards.module = BottomModule::FxReturns;
    let output = click_named(&ctx, &mut app, "FX 1 solo");
    assert!(accessible_node(&output, "FX 1 solo").1.is_disabled());
    assert!(!app.session.fx_solo(0));
    // An empty bus has nothing to feed, limit, or edit, and shows no meter.
    for name in ["FX 1 power", "FX 1 limiter", "Deep edit FX 1"] {
        assert!(accessible_node(&output, name).1.is_disabled(), "{name}");
    }
    assert!(
        screen(&output)
            .nodes()
            .all(|node| node.node().label() != Some("FX 1 return meters"))
    );
    app.fx_deep_edit = Some(0);
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    for name in ["Deep edit solo", "Deep edit power", "Deep edit limiter"] {
        assert!(accessible_node(&output, name).1.is_disabled(), "{name}");
    }
    accessible_node(&output, "Deep edit Aetherform Reverb");
}

#[test]
fn fx_empty_bus_loads_an_effect_from_its_key() {
    use mixjam_techno::application::fx::Module;
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    app.boards.module = BottomModule::FxReturns;
    click_named(&ctx, &mut app, "FX 2 Echoform Delay");
    let bus = app.session.project().fx.buses[1];
    assert!(matches!(bus.module, Module::EchoformDelay(_)));
    let (_, mix) = bus.module.presets()[0];
    assert_eq!(bus.return_level, mix / 100.0);
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert!(!accessible_node(&output, "Deep edit FX 2").1.is_disabled());
}

#[test]
fn fx_deep_edit_shows_every_effect_whole_and_does_not_resize() {
    use mixjam_techno::application::fx::Module;
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    ctx.style_mut(|style| style.animation_time = 0.0);
    app.boards.module = BottomModule::FxReturns;
    let none = egui::Modifiers::NONE;
    for module in [
        Module::Empty,
        Module::EchoformDelay(Default::default()),
        Module::AetherformReverb(Default::default()),
        Module::EmberformDrive(Default::default()),
    ] {
        let mut fx = app.session.project().fx;
        fx.buses[0].module = module;
        app.session.edit(EditCommand::SetEffects(fx)).unwrap();
        app.fx_deep_edit = Some(0);
        frame(&ctx, &mut app, vec![], none);
        let output = frame(&ctx, &mut app, vec![], none);
        assert_fixed_window_holds_controls(&ctx, &output, fx::DEEP_EDIT_TITLE, "Deep edit");
    }
    let window = dialog::window_rect(&ctx, fx::DEEP_EDIT_TITLE).unwrap();
    let corner = window.right_bottom() - Vec2::splat(2.0);
    drag(
        &ctx,
        &mut app,
        corner,
        corner + Vec2::new(120.0, 120.0),
        none,
    );
    frame(&ctx, &mut app, vec![], none);
    let after = dialog::window_rect(&ctx, fx::DEEP_EDIT_TITLE).unwrap();
    assert_eq!(after.size(), window.size());
}

/// Put an Aetherform Reverb on each of `buses`.
fn load_reverbs(app: &mut MixJamApp, buses: &[usize]) {
    use mixjam_techno::application::fx::Module;
    let mut fx = app.session.project().fx;
    for &bus in buses {
        fx.buses[bus].module = Module::AetherformReverb(Default::default());
    }
    app.session.edit(EditCommand::SetEffects(fx)).unwrap();
}

#[test]
fn fx_rack_shows_all_four_cards_at_the_smallest_window_size() {
    use mixjam_techno::application::fx::{Division, Echoform, Module};
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    app.boards.module = BottomModule::FxReturns;
    let mut buses = app.session.project().fx;
    buses.buses[0].module = Module::EchoformDelay(Echoform {
        division_l: Division::SixteenthTriplet,
        ..Echoform::default()
    });
    app.session.edit(EditCommand::SetEffects(buses)).unwrap();
    let size = Vec2::new(960.0, 720.0);
    let mut output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
    for _ in 0..3 {
        output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
    }
    let edits: Vec<_> = screen(&output)
        .texts()
        .filter(|text| text.label() == "Edit" && text.rect().center().x > 100.0)
        .collect();
    assert_eq!(edits.len(), 4);
    assert!(
        edits
            .into_iter()
            .all(|text| text.whole() && !text.shape().galley.elided)
    );
    for label in ["1/16T", "Custom", "Delay"] {
        assert!(
            output.shapes.iter().any(|shape| {
                matches!(&shape.shape, egui::Shape::Text(text)
                if text.galley.job.text == label && !text.galley.elided)
            }),
            "{label} must fit in its selector"
        );
    }
    assert_eq!(
        accessible_node(&output, "FX 1 effect").1.value(),
        Some("Echoform Delay")
    );
}

/// The meter's D lane shows only while the bus's ducker can act.
#[test]
fn fx_meter_shows_the_ducker_lane_only_while_the_bus_ducks() {
    use mixjam_techno::application::fx::{Echoform, Module};
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    app.boards.module = BottomModule::FxReturns;
    let mut buses = app.session.project().fx;
    for (bus, duck_amount) in [(0, 0.0), (1, 30.0)] {
        buses.buses[bus].module = Module::EchoformDelay(Echoform {
            duck_amount,
            ..Echoform::default()
        });
    }
    app.session.edit(EditCommand::SetEffects(buses)).unwrap();
    let size = Vec2::new(1440.0, 1000.0);
    frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
    let output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
    let s = screen(&output);
    let meter = |bus: usize| s.within(s.node(&format!("FX {bus} return meters")).rect());
    assert!(!meter(1).shows("D"), "a bus without ducking hides D");
    assert!(meter(2).shows("D"), "a ducking bus shows D");
}

/// In Sync mode the left time's dial steps through the note lengths, and its
/// value row shows the one it chose.
#[test]
fn fx_synced_time_dial_steps_the_note_length() {
    use mixjam_techno::application::fx::{Division, Echoform, Module, TimeMode};
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    app.boards.module = BottomModule::FxReturns;
    let mut buses = app.session.project().fx;
    buses.buses[0].module = Module::EchoformDelay(Echoform {
        mode: TimeMode::Sync,
        division_l: Division::ALL[0],
        ..Echoform::default()
    });
    app.session.edit(EditCommand::SetEffects(buses)).unwrap();
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    focus_control(&ctx, &mut app, &output, "FX 1 left division dial");
    press(&ctx, &mut app, egui::Key::ArrowUp, egui::Modifiers::NONE);
    let Module::EchoformDelay(delay) = app.session.project().fx.buses[0].module else {
        panic!("FX 1 keeps its delay");
    };
    assert_eq!(delay.division_l, Division::ALL[1]);
}

/// Each card at the smallest and a large window: the header labels clear
/// every switch, the controls stay inside the card, the preset reads whole,
/// the value windows keep apart in one row, and the meter names its lanes
/// right under the dial labels.
#[test]
fn fx_cards_lay_out_without_collisions_or_dead_space() {
    use mixjam_techno::application::fx::{Aetherform, Echoform, Emberform, Module};
    let sizes = [Vec2::new(960.0, 720.0), Vec2::new(1440.0, 1000.0)];
    each_theme(|theme| {
        for size in sizes {
            let (ctx, mut app) = fixture();
            ctx.enable_accesskit();
            app.boards.module = BottomModule::FxReturns;
            let mut buses = app.session.project().fx;
            buses.buses[0].module = Module::EchoformDelay(Echoform::default());
            buses.buses[1].module = Module::AetherformReverb(Aetherform::default());
            buses.buses[2].module = Module::EmberformDrive(Emberform::default());
            buses.buses[3].module = Module::AetherformReverb(Aetherform::default());
            for (bus, preset) in [
                "Wide Tape Echo",
                "Warm Chamber",
                "Warm Tube",
                "Endless Cathedral",
            ]
            .into_iter()
            .enumerate()
            {
                assert!(buses.buses[bus].load_preset(preset));
            }
            app.session.edit(EditCommand::SetEffects(buses)).unwrap();
            // The lower panel opens at its default height, as the app starts.
            ctx.data_mut(|data| {
                data.remove::<egui::containers::panel::PanelState>(egui::Id::new("sounds"))
            });
            let mut output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
            for _ in 0..3 {
                output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
            }
            let s = screen(&output);
            for bus in 1..=4 {
                let rect = |part: &str| s.node(&format!("FX {bus} {part}")).rect();
                let (power, solo, limiter) = (rect("power"), rect("solo"), rect("limiter"));
                let edit = s.node(&format!("Deep edit FX {bus}")).rect();
                let meter = rect("return meters");
                // The bus name opens the header row, left of its In switch.
                let name = s
                    .texts()
                    .filter(|text| text.label() == format!("FX {bus}"))
                    .map(|text| text.rect())
                    .find(|name| {
                        solo.y_range().contains(name.center().y) && name.right() < power.left()
                    })
                    .unwrap_or_else(|| panic!("FX {bus} names its card"));
                let card = Rect::from_x_y_ranges(
                    name.left() - 8.0..=edit.right() + 8.0,
                    edit.top() - 6.0..=meter.bottom(),
                );
                let at = format!("FX {bus} in {theme:?} at {size:?}, card {card:?}");
                let header = Rect::from_x_y_ranges(card.x_range(), solo.y_range());
                let controls = [power, solo, limiter, edit];
                for text in s.within(header).texts() {
                    assert!(
                        !text.shape().galley.elided,
                        "{at}: {:?} is cut off",
                        text.label()
                    );
                    for control in controls {
                        assert!(
                            control.contains_rect(text.rect())
                                || !text.rect().shrink(0.5).intersects(control),
                            "{at}: {:?} {:?} touches {control:?}",
                            text.label(),
                            text.rect()
                        );
                    }
                }
                assert!(s.within(header).shows("Lim"), "{at}: Lim names the limiter");
                for control in [rect("effect"), rect("preset"), meter] {
                    assert!(
                        control.left() >= card.left() + 7.5
                            && control.right() <= card.right() - 7.5,
                        "{at}: {control:?} leaves the card's padding"
                    );
                }
                let values: Vec<Rect> = s
                    .within(card)
                    .nodes()
                    .filter(|node| {
                        node.node().label().is_some_and(|label| {
                            label.starts_with("FX ") && label.ends_with(" value")
                        })
                    })
                    .map(|node| node.rect())
                    .collect();
                let mut row = values.clone();
                if let Some(division) = s.find_node(&format!("FX {bus} left division")) {
                    row.push(division.rect());
                }
                row.sort_by(|a, b| a.left().total_cmp(&b.left()));
                assert_eq!(row.len(), 4, "{at}: four controls in the value row");
                for pair in row.windows(2) {
                    assert!(
                        pair[1].left() - pair[0].right() >= 4.0,
                        "{at}: value windows {:?} and {:?} crowd",
                        pair[0],
                        pair[1]
                    );
                    assert!(
                        (pair[1].center().y - pair[0].center().y).abs() < 1.0,
                        "{at}: {:?} and {:?} share one row",
                        pair[0],
                        pair[1]
                    );
                }
                // A value keeps clear of its window's frame.
                for window in &row {
                    for text in s.within(*window).texts() {
                        assert!(
                            window
                                .shrink2(Vec2::new(2.0, 0.0))
                                .x_range()
                                .contains(text.rect().left())
                                && text.rect().right() <= window.right() - 2.0,
                            "{at}: {:?} {:?} overflows {window:?}",
                            text.label(),
                            text.rect()
                        );
                    }
                }
                for lane in ["L", "R"] {
                    let letter = s.within(meter).text(lane);
                    let size = letter.shape().galley.job.sections[0].format.font_id.size;
                    assert!(size >= 8.5, "{at}: lane {lane} is lettered at {size} pt");
                }
                let labels = s.within(card).text("Return").rect();
                assert!(
                    meter.top() - labels.bottom() <= 16.0,
                    "{at}: {:.0} points of dead space over the meter",
                    meter.top() - labels.bottom()
                );
            }
            assert!(
                s.find_node("Effects vertical scroll bar").is_none(),
                "the cards fit the board's height in {theme:?} at {size:?}"
            );
            for preset in ["Wide Tape Echo", "Warm Chamber", "Warm Tube"]
                .into_iter()
                .chain((size.x > 1000.0).then_some("Endless Cathedral"))
            {
                let text = s.text(preset);
                assert!(
                    !text.shape().galley.elided && text.whole(),
                    "{preset} reads whole at {size:?}"
                );
            }
        }
    });
}
