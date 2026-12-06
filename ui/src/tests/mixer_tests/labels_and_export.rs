use super::*;

/// Each drag runs again with the primary button, which must move the
/// control: that shows the drag is on the control.
#[test]
fn a_secondary_drag_moves_no_fader_and_no_send() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    app.boards.module = BottomModule::Mixer;
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let rail = screen(&output).node("Track 1 gain").rect().center();
    let send = screen(&output).node("Track 1 send FX 1").rect().center();
    let lane = screen(&output)
        .node("Arrangement track 1 pan")
        .rect()
        .center();
    let drags = [
        ("the Mixer fader", rail, rail + Vec2::new(0.0, 20.0)),
        ("the send knob", send, send + Vec2::new(30.0, 0.0)),
        ("the lane pan knob", lane, lane + Vec2::new(12.0, 0.0)),
    ];
    let mix = |app: &MixJamApp| {
        let track = &app.session.project().tracks[0];
        (track.gain, track.sends[0], track.pan)
    };
    let mut moved = Vec::new();
    for add_primary in [false, true] {
        for (name, from, to) in drags {
            let before = mix(&app);
            if add_primary {
                button_at(&ctx, &mut app, from, egui::PointerButton::Secondary, true);
                frame(
                    &ctx,
                    &mut app,
                    vec![egui::Event::PointerMoved(to)],
                    egui::Modifiers::NONE,
                );
                pointer(&ctx, &mut app, to, true, egui::Modifiers::NONE);
                pointer(&ctx, &mut app, to, false, egui::Modifiers::NONE);
                button_at(&ctx, &mut app, to, egui::PointerButton::Secondary, false);
            } else {
                secondary_drag(&ctx, &mut app, from, to);
            }
            if mix(&app) != before {
                moved.push((add_primary, name));
            }
        }
    }
    assert!(moved.is_empty(), "A secondary drag moved {moved:?}.");
    for (name, from, to) in drags {
        let before = mix(&app);
        drag(&ctx, &mut app, from, to, egui::Modifiers::NONE);
        assert_ne!(mix(&app), before, "The primary button must move {name}.");
    }
}

#[test]
fn fx_deep_edit_drive_workspace_edits_parameters_and_renders_across_themes() {
    use mixjam_techno::application::fx::{DistortionShape, Module};
    each_theme(|theme| {
        let (ctx, mut app) = fixture();
        ctx.enable_accesskit();
        app.boards.module = BottomModule::FxReturns;
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);

        choose(&ctx, &mut app, "FX 1 effect", "Emberform Drive");
        choose(&ctx, &mut app, "FX 1 preset", "Drum Crunch");
        let Module::EmberformDrive(drive) = app.session.project().fx.buses[0].module else {
            panic!("{theme:?}: FX 1 must hold Emberform Drive");
        };
        assert_eq!(drive.shape, DistortionShape::Overdrive);
        assert_eq!(drive.drive_db, 24.0);

        click_named(&ctx, &mut app, "Clear all FX tails");
        assert!(matches!(
            app.session.project().fx.buses[0].module,
            Module::EmberformDrive(_)
        ));

        click_named(&ctx, &mut app, "Deep edit FX 1");
        choose(&ctx, &mut app, "Deep edit drive type", "Bitcrush");
        let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        assert!(
            !accessible_node(&output, "Deep edit bits").1.is_disabled(),
            "{theme:?}: bits must be enabled under Bitcrush"
        );
        assert!(
            !accessible_node(&output, "Deep edit crush rate")
                .1
                .is_disabled(),
            "{theme:?}: crush rate must be enabled under Bitcrush"
        );

        for (control, value) in [("Deep edit bits", 6.0), ("Deep edit drive", 20.0)] {
            let (target, _) = accessible_node(&output, control);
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
        let Module::EmberformDrive(drive) = app.session.project().fx.buses[0].module else {
            panic!("{theme:?}: FX 1 must still hold Emberform Drive");
        };
        assert_eq!(drive.bits, 6);
        assert_eq!(drive.drive_db, 20.0);

        choose(&ctx, &mut app, "Deep edit drive type", "Tube");
        let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        assert!(
            accessible_node(&output, "Deep edit bits").1.is_disabled(),
            "{theme:?}: bits must disable outside Bitcrush"
        );
        assert!(
            accessible_node(&output, "Deep edit crush rate")
                .1
                .is_disabled(),
            "{theme:?}: crush rate must disable outside Bitcrush"
        );

        click_named(&ctx, &mut app, "Deep edit level match");
        let Module::EmberformDrive(drive) = app.session.project().fx.buses[0].module else {
            panic!("{theme:?}: FX 1 must hold Emberform Drive");
        };
        assert!(!drive.level_match);
        // Clicking the right-hand text label on an FX switch must also toggle it.
        let toggle_rect = screen(&frame(&ctx, &mut app, vec![], egui::Modifiers::NONE))
            .node("Deep edit level match")
            .rect();
        assert!(toggle_rect.width() >= 80.0);
        let label_pt = Pos2::new(toggle_rect.right() - 8.0, toggle_rect.center().y);
        click(&ctx, &mut app, label_pt, egui::Modifiers::NONE);
        let Module::EmberformDrive(drive) = app.session.project().fx.buses[0].module else {
            panic!("{theme:?}: FX 1 must still hold Emberform Drive");
        };
        assert!(
            drive.level_match,
            "{theme:?}: clicking switch label text must toggle it"
        );
        click(&ctx, &mut app, label_pt, egui::Modifiers::NONE);
        let Module::EmberformDrive(drive) = app.session.project().fx.buses[0].module else {
            panic!("{theme:?}: FX 1 must still hold Emberform Drive");
        };
        assert!(
            !drive.level_match,
            "{theme:?}: second click on switch label must toggle it off"
        );

        frame(
            &ctx,
            &mut app,
            vec![key_event(egui::Key::Z, egui::Modifiers::COMMAND)],
            egui::Modifiers::COMMAND,
        );
        let Module::EmberformDrive(drive) = app.session.project().fx.buses[0].module else {
            panic!("{theme:?}: FX 1 must still hold Emberform Drive");
        };
        assert!(
            drive.level_match,
            "{theme:?}: Ctrl+Z must restore level match"
        );
    });
}

#[test]
fn fx_delay_division_matches_value_font_and_empty_slot_tiles_lay_out() {
    use mixjam_techno::application::fx::{Division, Echoform, Module, TimeMode};
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    app.boards.module = BottomModule::FxReturns;
    let mut buses = app.session.project().fx;
    buses.buses[0].module = Module::EchoformDelay(Echoform {
        mode: TimeMode::Sync,
        link_times: false,
        division_l: Division::Quarter,
        division_r: Division::SixteenthTriplet,
        ..Echoform::default()
    });
    buses.buses[1].module = Module::Empty;
    app.session.edit(EditCommand::SetEffects(buses)).unwrap();

    let large = Vec2::new(1440.0, 1000.0);
    frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, large);
    let output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, large);
    let s = screen(&output);
    let effect_rect = s.node("FX 2 effect").rect();
    let tiles = [
        s.node("FX 2 Echoform Delay").rect(),
        s.node("FX 2 Aetherform Reverb").rect(),
        s.node("FX 2 Emberform Drive").rect(),
    ];
    for tile in tiles {
        assert!(
            tile.top() > effect_rect.bottom(),
            "Empty tile {tile:?} must sit below selector {effect_rect:?}"
        );
    }
    for pair in tiles.windows(2) {
        assert!(
            (pair[0].center().y - pair[1].center().y).abs() < 1.0,
            "Wide empty tiles must align in one row: {:?} vs {:?}",
            pair[0],
            pair[1]
        );
        assert!(
            pair[1].left() > pair[0].right(),
            "Wide empty tiles must not overlap: {:?} vs {:?}",
            pair[0],
            pair[1]
        );
    }

    click_named(&ctx, &mut app, "Deep edit FX 1");
    let output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, large);
    let s = screen(&output);
    for (name, label) in [
        ("Deep edit left division", "1/4"),
        ("Deep edit right division", "1/16T"),
    ] {
        let text = s.within(s.node(name).rect()).text(label);
        assert!(!text.shape().galley.elided, "{label} must not elide");
        let font = &text.format().font_id;
        assert_eq!(font.family, theme::value_family(), "{label}");
        assert!(
            (font.size - 11.0).abs() < 0.1,
            "{label} should match value font size (11.0), got {}",
            font.size
        );
    }
}

#[test]
fn track_export_asks_for_a_folder_and_writes_stem_wavs() {
    let (context, mut app, port) = agent_fixture();
    let send = |app: &mut MixJamApp, words: &[&str]| agent(&context, app, &port, words);

    // A song whose sound has audio, on track 3.
    let dir = mixjam_techno::test_folder::TestFolder::new("mixjam-ui-tracks");
    let wave = dir.join("source.wav");
    Pcm {
        sample_rate: 44_100,
        channels: 1,
        samples: vec![0.25; 4410],
    }
    .write_wav(&wave)
    .unwrap();
    app.session = app.session.with_settings_root(dir.join("settings"));
    app.session.new_mix().unwrap();
    let source = app.session.register_file(&wave, "Wave", 140.0).unwrap();
    app.session.place(source, 2, 0).unwrap();
    let reply = send(&mut app, &["click", "target=Export tracks"]);
    assert_eq!(reply["modal"], "Choose path", "{reply}");
    let state = send(&mut app, &["state"]);
    assert_eq!(state["path_prompt"]["kind"], "folder", "{state}");
    assert_eq!(state["path_prompt"]["title"], "Export tracks", "{state}");
    send(
        &mut app,
        &["set", "target=Path", &format!("value={}", dir.display())],
    );
    let reply = send(&mut app, &["click", "target=Confirm path"]);
    assert_eq!(reply["ok"], true, "{reply}");
    let reply = send(&mut app, &["wait", "idle=true", "timeout_ms=30000"]);
    assert_eq!(reply["ok"], true, "{reply}");
    let state = send(&mut app, &["state"]);
    assert_eq!(state["busy"]["exporting"], false, "{state}");
    assert_eq!(
        state["status"]["text"],
        format!("Exported 1 track and 0 FX returns to {}.", dir.display()),
        "{state}"
    );
    let title = app.session.project().title.clone();
    let part =
        mixjam_techno::audio::read_wav(&dir.join(format!("{title} - Track 03.wav"))).unwrap();
    assert!(part.samples.iter().any(|sample| *sample > 0.1));
}

#[test]
fn a_mixer_strip_shows_its_value_and_name_in_one_display() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    app.session
        .edit(EditCommand::SetSwitch {
            track: 0,
            switch: TrackSwitch::Mute,
            on: true,
        })
        .unwrap();
    app.boards.module = BottomModule::Mixer;
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let displays: Vec<Rect> = output
        .shapes
        .iter()
        .filter_map(|shape| match &shape.shape {
            egui::Shape::Rect(rect) if rect.fill == theme::HARDWARE_DISPLAY => Some(rect.rect),
            _ => None,
        })
        .collect();
    let gain_value = screen(&output).node("Track 1 gain value").rect();
    let header_display = displays
        .iter()
        .copied()
        .find(|rect| {
            rect.width() >= 90.0 && rect.height() >= 34.0 && rect.contains(gain_value.center())
        })
        .expect("Track 1 should show one header display around its dB value");
    let lane_number = screen(&output).within(header_display).text("1").rect();
    let summary = screen(&output)
        .within(header_display)
        .text("warm pulse 2")
        .rect();
    assert!(header_display.contains(lane_number.center()));
    assert!(header_display.contains(summary.center()));

    let status_text = text_rect(&output, "Muted");
    assert!(
        displays
            .iter()
            .any(|rect| rect.height() <= 18.0 && rect.contains(status_text.center())),
        "Track status text must sit inside a hardware display."
    );
}

#[test]
fn mixer_pan_reaches_full_pan_at_the_painted_end_ticks() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    app.boards.module = BottomModule::Mixer;
    let mods = egui::Modifiers::NONE;
    frame(&ctx, &mut app, vec![], mods);
    let output = frame(&ctx, &mut app, vec![], mods);
    let pan = screen(&output).node("Track 1 pan").rect();
    let mut ticks: Vec<f32> = output
        .shapes
        .iter()
        .filter_map(|shape| match &shape.shape {
            egui::Shape::LineSegment {
                points: [top, bottom],
                stroke,
            } if stroke.color
                == theme::HARDWARE_LEGEND
                    .gamma_multiply(crate::hardware::fader::PAN_MAJOR_TICK_ALPHA)
                && top.x == bottom.x
                && pan.x_range().contains(top.x)
                && (top.y - pan.center().y - 6.0).abs() < 0.1
                && (bottom.y - top.y - 5.0).abs() < 0.1 =>
            {
                Some(top.x)
            }
            _ => None,
        })
        .collect();
    ticks.sort_by(f32::total_cmp);
    assert_eq!(ticks.len(), 3, "The pan rail must have three major ticks.");
    let at = |x| Pos2::new(x, pan.center().y);
    drag(&ctx, &mut app, at(ticks[1]), at(ticks[0]), mods);
    assert_eq!(app.session.project().tracks[0].pan, -1.0);
    drag(&ctx, &mut app, at(ticks[0]), at(ticks[2]), mods);
    assert_eq!(app.session.project().tracks[0].pan, 1.0);
}

#[test]
fn mixer_return_automation_status_fits_its_display() {
    let (ctx, mut app) = fixture();
    app.session
        .edit(EditCommand::SetReturnAutomation {
            bus: 0,
            points: vec![mixjam_techno::automation::Point {
                tick: 0,
                value: 1.0,
            }],
        })
        .unwrap();
    app.boards.module = BottomModule::Mixer;
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let status = effects_text_mesh_bounds(&output, "Return automated");
    assert!(
        output.shapes.iter().any(|shape| {
            matches!(&shape.shape, egui::Shape::Rect(display)
            if display.fill == theme::HARDWARE_DISPLAY
                && (display.rect.height() - 15.0).abs() < 0.5
                && display.rect.shrink(2.0).contains_rect(status))
        }),
        "The full return automation status must clear the display edges."
    );
}

#[test]
fn mixer_master_gain_uses_the_value_font_and_clears_its_title() {
    let (ctx, mut app) = fixture();
    let master_gain = f32::from_bits(1);
    app.session
        .edit(EditCommand::SetMixer {
            tracks: app.session.project().tracks.clone(),
            master_gain,
        })
        .unwrap();
    app.boards.module = BottomModule::Mixer;
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let text = format!(
        "{:.1} dB",
        mixjam_techno::engine::amplitude_to_db(master_gain)
    );
    let screen = screen(&output);
    let title = screen.text("Master").shape().visual_bounding_rect();
    let value = screen.text(&text);
    assert_eq!(value.format().font_id.family, theme::value_family());
    assert!(title.right() + 2.0 <= value.shape().visual_bounding_rect().left());
    assert_eq!(app.session.project().master_gain, master_gain);
}

#[test]
fn mixer_u_and_c_keys_keep_their_full_names() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    let mut track = app.session.project().tracks[0].clone();
    track.gain = 0.5;
    track.pan = -0.5;
    track.sends = [0.35, 0.0, 0.7, 0.0];
    app.session
        .edit(EditCommand::SetTrack {
            index: 0,
            track: Box::new(track),
        })
        .unwrap();
    app.boards.module = BottomModule::Mixer;
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);

    let unity = screen(&output).node("Reset Track 1 gain to unity").rect();
    let master_unity = screen(&output).node("Reset Master gain to unity").rect();
    let center = screen(&output).node("Center Track 1 pan").rect();
    assert!(
        !screen(&output)
            .within(unity)
            .text("U")
            .shape()
            .galley
            .elided
    );
    assert!(
        !screen(&output)
            .within(master_unity)
            .text("U")
            .shape()
            .galley
            .elided
    );
    assert!(
        !screen(&output)
            .within(center)
            .text("C")
            .shape()
            .galley
            .elided
    );

    for (bus, active) in [(1, true), (2, false), (3, true), (4, false)] {
        let knob = screen(&output)
            .node(&format!("Track 1 send FX {bus}"))
            .rect();
        let label = screen(&output)
            .within(Rect::from_min_max(
                Pos2::new(knob.left() - 6.0, knob.bottom()),
                Pos2::new(knob.right() + 6.0, knob.bottom() + 20.0),
            ))
            .text(&bus.to_string());
        let expected = if active {
            theme::HARDWARE_LEGEND
        } else {
            theme::HARDWARE_LEGEND_DIM
        };
        assert_eq!(label.format().color, expected, "send {bus}");
    }

    click(&ctx, &mut app, unity.center(), egui::Modifiers::NONE);
    click(&ctx, &mut app, center.center(), egui::Modifiers::NONE);
    assert_eq!(app.session.project().tracks[0].gain, 1.0);
    assert_eq!(app.session.project().tracks[0].pan, 0.0);
}

#[test]
fn fader_labels_keep_their_minus_signs() {
    each_theme(|_| {
        let (ctx, mut app) = fixture();
        ctx.enable_accesskit();
        app.boards.module = BottomModule::Mixer;
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        for label in ["+12", "0", "\u{2212}12", "\u{2212}24", "\u{2212}inf"] {
            let rect = text_rect(&output, label);
            assert!(rect.is_positive(), "Missing fader label {label}");
        }
    });
}

#[test]
fn every_fader_label_has_a_bright_tick_at_its_own_gain() {
    theme::paint_as(theme::Theme::Studio);
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    app.boards.module = BottomModule::Mixer;
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let bright = theme::HARDWARE_LEGEND.gamma_multiply(crate::mixer::FADER_MAJOR_TICK_ALPHA);
    for label in ["+12", "0", "\u{2212}12", "\u{2212}24", "\u{2212}inf"] {
        let text = text_rect(&output, label);
        let nearest = output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::LineSegment { points, stroke }
                    if stroke.color == bright
                        && points[0].y == points[1].y
                        && (text.left() - 30.0..text.left()).contains(&points[1].x) =>
                {
                    Some((points[0].y - text.center().y).abs())
                }
                _ => None,
            })
            .fold(f32::INFINITY, f32::min);
        assert!(nearest <= 1.0, "{label} is {nearest} pt from its tick");
    }
}

#[test]
fn mixer_keys_follow_the_lit_color_rule() {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum KeyHue {
        Lime,
        Amber,
        Coral,
    }
    fn classify_key_hue(color: egui::Color32) -> Option<KeyHue> {
        let [r, g, b, _] = color.to_array();
        if g > r.saturating_add(15) && g > b.saturating_add(40) {
            Some(KeyHue::Lime)
        } else if r > g.saturating_add(25) && g > b.saturating_add(40) {
            Some(KeyHue::Amber)
        } else if r > g.saturating_add(60) && b >= g.saturating_sub(15) {
            Some(KeyHue::Coral)
        } else {
            None
        }
    }
    fn key_hue(output: &egui::FullOutput, name: &str) -> KeyHue {
        let rect = screen(output).node(name).rect();
        output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Rect(filled)
                    if rect.expand(2.0).contains(filled.rect.center())
                        && filled.rect.width() <= rect.width() + 2.0
                        && filled.rect.height() <= rect.height() + 2.0 =>
                {
                    classify_key_hue(filled.fill)
                }
                egui::Shape::Circle(circle)
                    if rect.expand(2.0).contains(circle.center) && circle.radius <= 4.0 =>
                {
                    classify_key_hue(circle.fill)
                }
                _ => None,
            })
            .next()
            .unwrap_or_else(|| panic!("Missing lit indicator hue on {name}"))
    }

    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    let mut track = app.session.project().tracks[0].clone();
    track.eq.on = true;
    track.muted = true;
    track.solo = true;
    track.polarity_inverted = true;
    track.left_enabled = true;
    track.right_enabled = true;
    app.session
        .edit(EditCommand::SetTrack {
            index: 0,
            track: Box::new(track),
        })
        .unwrap();
    let mut master = app.session.project().master;
    master.bypass = true;
    app.session.edit(EditCommand::SetMaster(master)).unwrap();
    app.boards.module = BottomModule::Mixer;
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);

    for name in [
        "Track 1 EQ",
        "Track 1 solo",
        "Track 1 left output",
        "Track 1 right output",
        "FX 1 power",
        "FX 1 limiter",
    ] {
        assert_eq!(key_hue(&output, name), KeyHue::Lime, "{name}");
    }
    for name in ["Track 1 mute", "Track 1 polarity invert", "Master bypass"] {
        assert_eq!(key_hue(&output, name), KeyHue::Amber, "{name}");
    }
    for name in [
        "Track 1 EQ",
        "Track 1 mute",
        "Track 1 solo",
        "Track 1 polarity invert",
        "Track 1 left output",
        "Track 1 right output",
        "Master bypass",
    ] {
        assert_ne!(key_hue(&output, name), KeyHue::Coral, "{name}");
    }
}
