use super::*;

#[test]
fn reduced_meter_display_holds_values_and_retains_peak_events() {
    let mut display = view::MeterDisplay::default();
    let scope = [(0.0, 0.0); mixjam_techno::application::VECTORSCOPE_POINTS];
    let mut sample = |reading, now| display.sample(reading, scope, true, now).0;
    let mut reading = MeterReading {
        run: 1,
        input_vu: -4.0,
        ..MeterReading::default()
    };
    assert_eq!(sample(reading, 0.0).input_vu, -4.0);
    reading.input_vu = -2.0;
    reading.input_peak_counts = [1, 0];
    reading.overs = 1;
    let held = sample(reading, 0.02);
    assert_eq!(held.input_vu, -4.0);
    assert_eq!(held.overs, 0);
    reading.input_vu = -6.0;
    let shown = sample(reading, 0.07);
    assert_eq!(shown.input_vu, -6.0);
    assert_eq!(shown.overs, 1);
    assert_eq!(shown.input_peaks, [true, false]);
    assert_eq!(sample(reading, 0.09), shown);
    assert!(!sample(reading, 0.14).input_peaks[0]);
    reading.run = 2;
    reading.input_peak_counts = [0, 0];
    reading.overs = 0;
    let restarted = sample(reading, 0.15);
    assert_eq!(restarted.input_peaks, [false, false]);
    assert_eq!(restarted.overs, 0);
}

#[test]
fn reduced_meter_display_holds_the_vectorscope_with_its_reading() {
    let points = |value: f32| [(value, -value); mixjam_techno::application::VECTORSCOPE_POINTS];
    let reading = |correlation| MeterReading {
        run: 1,
        stereo_correlation: correlation,
        ..MeterReading::default()
    };
    let mut display = view::MeterDisplay::default();
    assert_eq!(
        display.sample(reading(0.1), points(0.1), true, 0.0),
        (reading(0.1), points(0.1))
    );
    // Within 1/15 s, a reduced display holds the points with the reading.
    let (held, scope) = display.sample(reading(0.2), points(0.2), true, 0.02);
    assert_eq!(held.stereo_correlation, 0.1);
    assert_eq!(scope, points(0.1));
    let (shown, scope) = display.sample(reading(0.3), points(0.3), true, 0.07);
    assert_eq!(shown.stereo_correlation, 0.3);
    assert_eq!(scope, points(0.3));
    // A normal display shows every frame's points.
    let (_, scope) = display.sample(reading(0.4), points(0.4), false, 0.08);
    assert_eq!(scope, points(0.4));
}

#[test]
fn reduced_meter_needle_does_not_interpolate_between_display_samples() {
    let ctx = egui::Context::default();
    let id = egui::Id::new("reduced-needle-test");
    for (index, target) in [0.2_f32, 0.8, 0.4, 0.9].into_iter().enumerate() {
        let _ = ctx.run(
            egui::RawInput {
                time: Some(index as f64 * 0.02),
                ..Default::default()
            },
            |ctx| {
                assert_eq!(master::display_needle(ctx, id, target, true), target);
            },
        );
    }
    let reduced = master::Metering {
        reading: MeterReading::default(),
        vectorscope: [(0.0, 0.0); mixjam_techno::application::VECTORSCOPE_POINTS],
        playing: true,
        reduced: true,
    };
    assert!(reduced.repaint_delay().as_secs_f64() >= 1.0 / 15.0);
    let normal = master::Metering {
        reduced: false,
        ..reduced
    };
    assert_eq!(normal.repaint_delay(), Duration::from_millis(33));
}

#[test]
fn mastering_compact_board_fits_960_by_720_with_no_overlap_across_themes() {
    let size = Vec2::new(960.0, 720.0);
    each_theme(|_| {
        let (ctx, mut app) = fixture();
        ctx.enable_accesskit();
        ctx.style_mut(|style| style.animation_time = 0.0);
        app.boards.module = BottomModule::Mastering;
        let mut output = egui::FullOutput::default();
        for _ in 0..4 {
            output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
        }
        let board = screen(&output).node("Mastering board").rect();
        let trim = screen(&output).node("Trim").rect();
        let row = screen(&output).node("Drag Booster EQ").rect();
        let clear_over = screen(&output).node("Clear OVER").rect();
        let chip = screen(&output).node("Show Limiter").rect();
        assert!(board.contains_rect(trim), "Trim must fit inside board.");
        assert!(
            board.contains_rect(clear_over),
            "Output Clear OVER must fit."
        );
        assert!(
            board.contains_rect(chip),
            "Signal chip strip must fit at 960x720."
        );
        assert!(
            trim.right() < row.left(),
            "Input and pedals must not overlap."
        );
        assert!(
            row.right() < clear_over.left(),
            "Pedals and Output must not overlap."
        );
    });
}

#[test]
fn mastering_deep_edit_opens_edits_eq_and_saturation_with_undo() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    ctx.style_mut(|style| style.animation_time = 0.0);
    app.boards.module = BottomModule::Mastering;
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    click_named(&ctx, &mut app, "Edit Booster EQ");
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert_eq!(app.master_deep_edit, Some(PedalKind::BoosterEq));
    assert_eq!(
        accessible_node(&output, "Deep edit Booster EQ 1100 Hz value")
            .1
            .value(),
        Some("+0.0")
    );
    click_named(&ctx, &mut app, "Deep edit pedal power");
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert!(app.session.project().master.booster_eq.on);
    focus_control(&ctx, &mut app, &output, "Deep edit Booster EQ 60 Hz");
    frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::ArrowUp, egui::Modifiers::NONE)],
        egui::Modifiers::NONE,
    );
    assert!(app.session.project().master.booster_eq.bands[0] > 50);

    click_named(&ctx, &mut app, "Deep edit select Tape");
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert_eq!(app.master_deep_edit, Some(PedalKind::Tape));
    click_named(&ctx, &mut app, "Deep edit pedal power");
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert!(app.session.project().master.tape.on);
    focus_control(&ctx, &mut app, &output, "Deep edit Tape drive");
    frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::End, egui::Modifiers::NONE)],
        egui::Modifiers::NONE,
    );
    assert_eq!(app.session.project().master.tape.drive, 10.0);
    assert!(app.session.history_step(false).unwrap());
    assert_eq!(
        app.session.project().master.tape.drive,
        MasterChain::default().tape.drive
    );
}

#[test]
fn mastering_deep_edit_tape_speed_dial_matches_its_compact_neighbours() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    ctx.style_mut(|style| style.animation_time = 0.0);
    app.boards.module = BottomModule::Mastering;
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    click_named(&ctx, &mut app, "Edit Booster EQ");
    click_named(&ctx, &mut app, "Deep edit select Limiter");
    click_named(&ctx, &mut app, "Deep edit bypass all");
    assert!(app.session.project().master.bypass);
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let power = accessible_node(&output, "Deep edit pedal power").1;
    assert!(power.is_disabled());
    assert_eq!(power.toggled(), Some(egui::accesskit::Toggled::True));
    assert!(!screen(&output).shows("Limiter · Chain bypassed"));
    assert!(!screen(&output).shows("CHAIN BYPASSED"));
    assert!(
        !accessible_node(&output, "Deep edit Limiter gain")
            .1
            .is_disabled()
    );
    focus_control(&ctx, &mut app, &output, "Deep edit Limiter gain");
    frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Home, egui::Modifiers::NONE)],
        egui::Modifiers::NONE,
    );
    assert_eq!(app.session.project().master.limiter.gain, -60.0);
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert_eq!(
        accessible_node(&output, "Deep edit Limiter gain value")
            .1
            .value(),
        Some("Mute")
    );
    assert!(app.session.project().master.runs(PedalKind::Limiter));
    assert!(app.session.history_step(false).unwrap());
    assert_eq!(app.session.project().master.limiter.gain, 0.0);
    assert!(app.session.project().master.bypass);
    click_named(&ctx, &mut app, "Deep edit bypass all");

    click_named(&ctx, &mut app, "Deep edit select Tape");
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert_eq!(app.master_deep_edit, Some(PedalKind::Tape));
    let speed = screen(&output).node("Deep edit Tape speed value").rect();
    let drive = screen(&output).node("Deep edit Tape drive value").rect();
    assert_eq!(speed.width(), drive.width());
    // The label under each dial in the grid has the same letter size.
    let label_height = |label: &str, column: Rect| {
        screen(&output)
            .texts()
            .find_map(|text| {
                let bounds = text.rect();
                (text.label() == label && (bounds.center().x - column.center().x).abs() < 1.0)
                    .then_some(bounds.height())
            })
            .unwrap_or_else(|| panic!("Missing Deep Edit label: {label}"))
    };
    assert_eq!(label_height("Speed", speed), label_height("Drive", drive));
}

#[test]
fn mastering_deep_edit_does_not_carry_a_trim_drag_into_a_new_mix() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    ctx.style_mut(|style| style.animation_time = 0.0);
    app.boards.module = BottomModule::Mastering;
    let output = click_named(&ctx, &mut app, "Edit Booster EQ");
    let dial = screen(&output).node("Deep edit Trim").rect().center();
    let none = egui::Modifiers::NONE;
    pointer(&ctx, &mut app, dial, true, none);
    for rise in [15.0, 30.0] {
        frame(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(dial - Vec2::new(0.0, rise))],
            none,
        );
    }
    assert_ne!(app.session.project().master.trim, 0.0);

    app.new_mix();
    let end = dial - Vec2::new(0.0, 60.0);
    frame(&ctx, &mut app, vec![egui::Event::PointerMoved(end)], none);
    pointer(&ctx, &mut app, end, false, none);
    assert_eq!(app.session.project().master.trim, 0.0);
}

#[test]
fn mastering_deep_edit_keeps_telemetry_clear_and_does_not_resize() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    ctx.style_mut(|style| style.animation_time = 0.0);
    app.boards.module = BottomModule::Mastering;
    click_named(&ctx, &mut app, "Edit Booster EQ");
    let output = click_named(&ctx, &mut app, "Deep edit select Bus compressor");
    let peak = accessible_label(&output, "True peak: - dBTP");
    let over = screen(&output).node("Deep edit Clear OVER").rect();
    assert!(peak.bottom() < over.top());
    let window = dialog::window_rect(&ctx, master::DEEP_EDIT_TITLE).unwrap();
    let corner = window.right_bottom() - Vec2::splat(2.0);
    let none = egui::Modifiers::NONE;
    drag(
        &ctx,
        &mut app,
        corner,
        corner - Vec2::new(160.0, 160.0),
        none,
    );
    let output = frame(&ctx, &mut app, vec![], none);
    let after = dialog::window_rect(&ctx, master::DEEP_EDIT_TITLE).unwrap();
    assert_eq!(after.size(), window.size());
    assert_fixed_window_holds_controls(&ctx, &output, master::DEEP_EDIT_TITLE, "Deep edit");
}

#[test]
fn mastering_deep_edit_shows_every_pedal_whole() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    ctx.style_mut(|style| style.animation_time = 0.0);
    app.boards.module = BottomModule::Mastering;
    let output = click_named(&ctx, &mut app, "Edit Booster EQ");
    let pedals: Vec<String> = screen(&output)
        .nodes()
        .filter_map(|node| node.node().label())
        .filter(|label| label.starts_with("Deep edit select "))
        .map(str::to_owned)
        .collect();
    assert_eq!(pedals.len(), PedalKind::ALL.len());
    let none = egui::Modifiers::NONE;
    for pedal in pedals {
        click_named(&ctx, &mut app, &pedal);
        frame(&ctx, &mut app, vec![], none);
        let output = frame(&ctx, &mut app, vec![], none);
        assert_fixed_window_holds_controls(&ctx, &output, master::DEEP_EDIT_TITLE, "Deep edit");
    }
}

#[test]
fn mastering_help_opens_beside_the_board_after_deep_edit_closes() {
    let place = |open_deep_edit: bool| {
        let (ctx, mut app) = fixture();
        ctx.enable_accesskit();
        ctx.style_mut(|style| style.animation_time = 0.0);
        app.boards.module = BottomModule::Mastering;
        let none = egui::Modifiers::NONE;
        frame(&ctx, &mut app, vec![], none);
        if open_deep_edit {
            click_named(&ctx, &mut app, "Edit Booster EQ");
            assert!(dialog::window_rect(&ctx, master::DEEP_EDIT_TITLE).is_some());
            app.master_deep_edit = None;
            frame(&ctx, &mut app, vec![], none);
        }
        app.help.open_tool(help::Topic::Mastering);
        frame(&ctx, &mut app, vec![], none);
        frame(&ctx, &mut app, vec![], none);
        dialog::window_rect(&ctx, "Mastering help").unwrap()
    };
    assert_eq!(place(true), place(false));
}

#[test]
fn a_silent_deep_edit_bay_names_its_reason_beside_its_title() {
    // The motif art fills the right of the header: the Tube vents and the
    // Booster wide blocks. The status must not paint over it.
    for (kind, bypass, title) in [
        (PedalKind::Tube, false, "Tube · Pedal off"),
        (
            PedalKind::BoosterWide,
            true,
            "Booster wide · Chain bypassed",
        ),
    ] {
        let (ctx, mut app) = fixture();
        app.boards.module = BottomModule::Mastering;
        let chain = MasterChain {
            bypass,
            ..MasterChain::default()
        };
        app.session.edit(EditCommand::SetMaster(chain)).unwrap();
        app.master_deep_edit = Some(kind);
        let none = egui::Modifiers::NONE;
        frame(&ctx, &mut app, vec![], none);
        let output = frame(&ctx, &mut app, vec![], none);
        let screen = screen(&output);
        assert!(screen.shows(title), "{title}");
        for tag in ["Pedal off", "Chain bypassed"] {
            assert!(!screen.shows(tag), "{tag} paints apart from the title.");
        }
    }
}

#[test]
fn mastering_deep_edit_chips_keep_focus_across_arrow_steps() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    ctx.style_mut(|style| style.animation_time = 0.0);
    app.boards.module = BottomModule::Mastering;
    let output = click_named(&ctx, &mut app, "Edit Booster EQ");
    // The chip in signal slot `slot`, counted from 0, by its "Slot N of M" value.
    let chip = |slot: usize| -> String {
        let value = format!("Slot {} of ", slot + 1);
        screen(&output)
            .nodes()
            .find(|node| {
                node.node()
                    .label()
                    .is_some_and(|label| label.starts_with("Deep edit select "))
                    && node.node().value().is_some_and(|v| v.starts_with(&value))
            })
            .and_then(|node| node.node().label())
            .map(str::to_owned)
            .unwrap()
    };
    let chips: Vec<String> = (0..3).map(chip).collect();
    let order = app.session.project().master.order;
    focus_control(&ctx, &mut app, &output, &chips[0]);
    let none = egui::Modifiers::NONE;
    for step in [1, 2] {
        press(&ctx, &mut app, egui::Key::ArrowRight, none);
        let output = frame(&ctx, &mut app, vec![], none);
        assert_eq!(app.master_deep_edit, Some(order[step]));
        assert_eq!(focused_label(&output), Some(chips[step].as_str()));
    }
}

#[test]
fn mastering_strip_double_click_opens_the_chosen_pedal() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    ctx.style_mut(|style| style.animation_time = 0.0);
    app.boards.module = BottomModule::Mastering;
    let none = egui::Modifiers::NONE;
    frame(&ctx, &mut app, vec![], none);
    let output = frame(&ctx, &mut app, vec![], none);
    let chip = screen(&output).node("Show Limiter").rect().center();
    click(&ctx, &mut app, chip, none);
    assert!(app.master_deep_edit.is_none());
    click(&ctx, &mut app, chip, none);
    assert_eq!(app.master_deep_edit, Some(PedalKind::Limiter));
}

#[test]
fn mastering_deep_edit_reset_preset_value_and_transfer_scope_work() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    ctx.style_mut(|style| style.animation_time = 0.0);
    app.boards.module = BottomModule::Mastering;
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let output = click_named(&ctx, &mut app, "Edit Soft clip");
    accessible_node(&output, "Soft clip transfer curve");
    assert!(
        accessible_node(&output, "Deep edit preset")
            .1
            .value()
            .is_some(),
        "Deep edit preset must expose selected value"
    );

    click_named(&ctx, &mut app, "Deep edit pedal power");
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    focus_control(&ctx, &mut app, &output, "Deep edit Soft clip amount");
    frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::End, egui::Modifiers::NONE)],
        egui::Modifiers::NONE,
    );
    let max_amount = app.session.project().master.soft_clip.amount;
    assert_ne!(max_amount, MasterChain::default().soft_clip.amount);

    click_named(&ctx, &mut app, "Deep edit reset pedal");
    assert_eq!(
        app.session.project().master.soft_clip.amount,
        MasterChain::default().soft_clip.amount
    );
    assert!(app.session.project().master.soft_clip.on);
    frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Z, egui::Modifiers::COMMAND)],
        egui::Modifiers::COMMAND,
    );
    assert_eq!(app.session.project().master.soft_clip.amount, max_amount);
}
