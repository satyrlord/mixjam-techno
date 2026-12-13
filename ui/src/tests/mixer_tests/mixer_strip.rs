use super::*;

#[test]
fn mixer_output_switches_show_a_bar_only_when_enabled() {
    each_theme(|theme| {
        let (ctx, mut app) = fixture();
        ctx.enable_accesskit();
        app.boards.module = BottomModule::Mixer;

        for on in [true, false] {
            for switch in [TrackSwitch::Left, TrackSwitch::Right] {
                app.session
                    .edit(EditCommand::SetSwitch {
                        track: 0,
                        switch,
                        on,
                    })
                    .unwrap();
            }
            frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
            let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
            for label in ["Track 1 left output", "Track 1 right output"] {
                let key = screen(&output).node(label).rect();
                let bar = output.shapes.iter().any(|shape| {
                    matches!(&shape.shape, egui::Shape::Rect(bar)
                        if key.contains_rect(bar.rect)
                            && (bar.rect.center().x - key.center().x).abs() <= 1.0
                            && bar.rect.center().y < key.center().y
                            && (8.0..=14.0).contains(&bar.rect.width())
                            && (1.0..=3.0).contains(&bar.rect.height()))
                });
                assert_eq!(bar, on, "{theme:?} {label}: indicator presence");
            }
        }
    });
}

#[test]
fn mixer_master_stays_visible_while_scrolling_all_tracks_at_supported_sizes() {
    for size in [
        Vec2::new(960.0, 720.0),
        Vec2::new(1024.0, 768.0),
        Vec2::new(1440.0, 1000.0),
    ] {
        let (ctx, mut app) = fixture();
        ctx.enable_accesskit();
        app.boards.module = BottomModule::Mixer;
        for track in 2..TRACK_COUNT {
            app.session.place(1, track, 0).unwrap();
        }
        for _ in 0..12 {
            frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
        }
        let output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
        let master = text_rect(&output, "Master");
        assert!(Rect::from_min_size(Pos2::ZERO, size).contains_rect(master));
        let bank =
            screen(&output).node("Track 1 gain value").rect().left_top() + Vec2::new(-8.0, 4.0);
        frame_at_size(
            &ctx,
            &mut app,
            vec![
                egui::Event::PointerMoved(bank),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: Vec2::new(-20_000.0, 0.0),
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            egui::Modifiers::NONE,
            size,
        );
        for _ in 0..60 {
            frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
        }
        let output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
        assert_eq!(text_rect(&output, "Master"), master, "Window: {size:?}");
        let last = text_rect(&output, "64");
        assert!(last.right() < master.left(), "Window: {size:?}; {last:?}");
        assert!(
            screen(&output)
                .texts()
                .any(|text| text.label() == "64" && text.clip().contains_rect(last))
        );
        let bounds = accessible_node(&output, "Master gain").1.bounds().unwrap();
        let pos = Pos2::new((bounds.x0 + bounds.x1) as f32 / 2.0, bounds.y0 as f32 + 2.0);
        for pressed in [true, false] {
            frame_at_size(
                &ctx,
                &mut app,
                vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
                egui::Modifiers::NONE,
                size,
            );
        }
        assert!(app.session.project().master_gain > 1.5, "Window: {size:?}");
    }
}

#[test]
fn arrangement_and_mixer_switches_mirror_states_edits_and_history() {
    fn assert_switches(output: &egui::FullOutput, track: usize, state: &Track) {
        for switch in [TrackSwitch::Mute, TrackSwitch::Solo] {
            let enabled = switch.get(state);
            let label = format!("Arrangement track {track} {}", switch.name());
            let node = screen(output).node(&label);
            assert_eq!(
                node.node().toggled(),
                Some(if enabled {
                    egui::accesskit::Toggled::True
                } else {
                    egui::accesskit::Toggled::False
                }),
                "{label}"
            );
            let rect = node.rect();
            let painted = screen(output)
                .texts()
                .find(|painted| {
                    painted.label() == switch.letter() && rect.contains(painted.rect().min)
                })
                .unwrap_or_else(|| panic!("Missing painted state for {label}"));
            assert_eq!(
                painted.format().color,
                if enabled {
                    roles().on_light
                } else {
                    roles().muted
                },
                "{label}"
            );
        }
        for switch in [TrackSwitch::Left, TrackSwitch::Right] {
            assert!(
                !has_control(
                    output,
                    &format!("Arrangement track {track} {}", switch.name())
                ),
                "Track {track} lane must not carry {}",
                switch.name()
            );
        }
        for switch in TrackSwitch::ALL {
            let enabled = switch.get(state);
            let label = format!("Track {track} {}", switch.name());
            let node = screen(output).node(&label);
            assert_eq!(
                node.node().toggled(),
                Some(if enabled {
                    egui::accesskit::Toggled::True
                } else {
                    egui::accesskit::Toggled::False
                }),
                "{label}"
            );
            let rect = node.rect();
            let painted = screen(output)
                .texts()
                .find(|painted| {
                    painted.label() == switch.letter() && rect.contains(painted.rect().min)
                })
                .unwrap_or_else(|| panic!("Missing painted state for {label}"));
            let routing = matches!(switch, TrackSwitch::Left | TrackSwitch::Right);
            assert_eq!(
                painted.format().color,
                if routing {
                    if enabled {
                        theme::HARDWARE_LEGEND
                    } else {
                        theme::HARDWARE_LEGEND_DIM
                    }
                } else if enabled {
                    theme::HARDWARE_KEY_INK
                } else {
                    theme::HARDWARE_LEGEND
                },
                "{label}"
            );
        }
    }
    let (ctx, mut app) = fixture();
    let mut project = app.session.project().clone();
    project.clips[1].track = 63;
    project.tracks[0].pan = -0.75;
    project.tracks[63].pan = 0.5;
    project.tracks[63].gain = 1.25;
    app.session = Session::headless(
        Arc::new(Library::fixture(app.session.library().samples.to_vec())),
        project,
    )
    .unwrap();
    app.boards.module = BottomModule::Mixer;
    ctx.enable_accesskit();
    for (left, right, muted, solo) in [
        (true, true, false, false),
        (true, false, true, false),
        (false, false, false, true),
        (false, true, true, true),
    ] {
        for (switch, on) in TrackSwitch::ALL.into_iter().zip([muted, solo, left, right]) {
            app.session
                .edit(EditCommand::SetSwitch {
                    track: 0,
                    switch,
                    on,
                })
                .unwrap();
        }
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        let expected = Track {
            left_enabled: left,
            right_enabled: right,
            muted,
            solo,
            ..app.session.project().tracks[0].clone()
        };
        assert_switches(&output, 1, &expected);
        assert_switches(&output, 64, &app.session.project().tracks[63].clone());
    }
    for (label, track, switch) in [
        ("Track 1 left output", 0, TrackSwitch::Left),
        ("Track 64 right output", 63, TrackSwitch::Right),
        ("Arrangement track 1 mute", 0, TrackSwitch::Mute),
        ("Track 64 solo", 63, TrackSwitch::Solo),
    ] {
        let before = app.session.project().tracks[track].clone();
        let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        let bounds = accessible_node(&output, label).1.bounds().unwrap();
        click(
            &ctx,
            &mut app,
            Pos2::new(
                (bounds.x0 + bounds.x1) as f32 * 0.5,
                (bounds.y0 + bounds.y1) as f32 * 0.5,
            ),
            egui::Modifiers::NONE,
        );
        let changed = app.session.project().tracks[track].clone();
        let mut expected = before.clone();
        *switch.get_mut(&mut expected) = !switch.get(&before);
        assert_eq!(changed, expected, "{label}");
        let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        assert_switches(&output, track + 1, &changed);
        app.history_step(false);
        let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        assert_switches(&output, track + 1, &before);
        app.history_step(true);
        let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        assert_switches(&output, track + 1, &changed);
    }
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    focus_control(&ctx, &mut app, &output, "Track 64 left output");
    frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Space, egui::Modifiers::NONE)],
        egui::Modifiers::NONE,
    );
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert!(!app.session.project().tracks[63].left_enabled);
    assert_switches(&output, 64, &app.session.project().tracks[63].clone());
    assert_eq!(app.session.project().tracks[0].pan, -0.75);
    assert_eq!(app.session.project().tracks[63].pan, 0.5);
}

#[test]
fn mixer_status_names_why_a_track_is_silent() {
    let (ctx, mut app) = fixture();
    let mut project = app.session.project().clone();
    project.clips[1].track = 1;
    app.session = Session::headless(
        Arc::new(Library::fixture(app.session.library().samples.to_vec())),
        project,
    )
    .unwrap();
    app.boards.module = BottomModule::Mixer;
    // Track 1 shows each cause in turn; the order is Muted, No output, Solo elsewhere.
    for (switches, expected) in [
        (vec![(1, TrackSwitch::Solo, true)], "Solo elsewhere"),
        (
            vec![
                (0, TrackSwitch::Left, false),
                (0, TrackSwitch::Right, false),
            ],
            "No output",
        ),
        (vec![(0, TrackSwitch::Mute, true)], "Muted"),
    ] {
        for (track, switch, on) in switches {
            app.session
                .edit(EditCommand::SetSwitch { track, switch, on })
                .unwrap();
        }
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        text_rect(&output, expected);
    }
}

#[test]
fn muted_and_solo_silenced_lanes_dim_their_track_numbers() {
    fn number_color(output: &egui::FullOutput, track: usize) -> egui::Color32 {
        let rect = screen(output)
            .node(&format!("Record on track {track}"))
            .rect();
        screen(output)
            .texts()
            .find(|text| text.label() == track.to_string() && rect.contains(text.rect().min))
            .map(|text| text.format().color)
            .unwrap_or_else(|| panic!("Missing track number {track}"))
    }
    let (ctx, mut app) = fixture();
    let mut project = app.session.project().clone();
    project.clips[1].track = 1;
    app.session = Session::headless(
        Arc::new(Library::fixture(app.session.library().samples.to_vec())),
        project,
    )
    .unwrap();
    ctx.enable_accesskit();
    for (track, switch, expected) in [
        (0, TrackSwitch::Mute, [roles().muted, roles().text]),
        (1, TrackSwitch::Solo, [roles().muted, roles().text]),
        (0, TrackSwitch::Mute, [roles().muted, roles().text]),
        (1, TrackSwitch::Solo, [roles().text, roles().text]),
    ] {
        let on = !switch.get(&app.session.project().tracks[track]);
        app.session
            .edit(EditCommand::SetSwitch { track, switch, on })
            .unwrap();
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
        assert_eq!(
            [number_color(&output, 1), number_color(&output, 2)],
            expected
        );
    }
}

#[test]
fn mixer_yields_its_extra_height_only_in_a_short_window() {
    // The shared layout gives the same heights in every theme.
    each_theme(|theme| {
        for (size, minimum) in [
            (Vec2::new(1440.0, 1000.0), 400.0),
            (Vec2::new(960.0, 720.0), 370.0),
        ] {
            let (ctx, mut app) = fixture();
            app.boards.module = BottomModule::Mixer;
            for track in 2..5 {
                app.session.place(1, track, 0).unwrap();
            }
            for _ in 0..3 {
                frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
            }
            let panel = egui::containers::panel::PanelState::load(&ctx, egui::Id::new("sounds"))
                .unwrap()
                .rect;
            assert!(
                panel.height() >= minimum - 0.5,
                "{theme:?} {size:?}: {panel:?}"
            );
            let lanes = app.score.drop_rect.unwrap().height();
            assert!(lanes >= 150.0, "{theme:?} {size:?}: {lanes}");
        }
    });
}

#[test]
fn a_soloed_empty_track_stays_visible_so_its_solo_can_be_cleared() {
    let (ctx, mut app) = fixture();
    app.session
        .edit(EditCommand::SetSwitch {
            track: 40,
            switch: TrackSwitch::Solo,
            on: true,
        })
        .unwrap();
    assert!(app.session.project().occupied_tracks().contains(&40));
    ctx.enable_accesskit();
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let bounds = accessible_node(&output, "Arrangement track 41 solo")
        .1
        .bounds()
        .unwrap();
    click(
        &ctx,
        &mut app,
        Pos2::new(
            (bounds.x0 + bounds.x1) as f32 * 0.5,
            (bounds.y0 + bounds.y1) as f32 * 0.5,
        ),
        egui::Modifiers::NONE,
    );
    assert!(!app.session.project().any_solo());
    assert!(!app.session.project().occupied_tracks().contains(&40));
}

#[test]
fn mixer_summaries_and_control_identity_follow_sparse_project_tracks() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    let mut samples = app.session.library().samples.to_vec();
    let mut second = samples[0].clone();
    second.id = 2;
    second.name = "Second sound".into();
    samples.push(second);
    let mut project = app.session.project().clone();
    project.clips[1].track = 63;
    app.session = Session::headless(Arc::new(Library::fixture(samples)), project).unwrap();
    app.session.place(2, 0, TICKS_PER_BAR * 2).unwrap();
    app.boards.module = BottomModule::Mixer;
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    text_rect(&output, "warm pulse 2 +1");
    text_rect(&output, "warm pulse 2");
    let track64 = accessible_node(&output, "Track 64 gain").0;
    let track1_ids = app
        .session
        .project()
        .clips
        .iter()
        .filter(|clip| clip.track == 0)
        .map(|clip| clip.id)
        .collect();
    app.session
        .edit(EditCommand::DeleteClips(track1_ids))
        .unwrap();
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert_eq!(accessible_node(&output, "Track 64 gain").0, track64);
    focus_control(&ctx, &mut app, &output, "Track 64 gain");
    frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::ArrowUp, egui::Modifiers::NONE)],
        egui::Modifiers::NONE,
    );
    assert!(app.session.project().tracks[63].gain > 1.0);
    assert_eq!(app.session.project().tracks[0].gain, 1.0);
    app.session.place(1, 0, 0).unwrap();
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert_eq!(accessible_node(&output, "Track 64 gain").0, track64);
    assert!(has_control(&output, "Track 1 gain"));
    assert!(has_control(&output, "Track 64 gain"));
    text_rect(&output, "1");
    text_rect(&output, "64");
}

#[test]
fn mixer_compact_rails_and_inline_resets_fit_in_every_theme() {
    each_theme(|theme| {
        let (ctx, mut app) = fixture();
        ctx.enable_accesskit();
        let mut project = app.session.project().clone();
        project.tracks[0].gain = 10.0_f32.powf(12.0 / 20.0);
        project.tracks[1].gain = 0.0;
        app.session = Session::headless(
            Arc::new(Library::fixture(app.session.library().samples.to_vec())),
            project,
        )
        .unwrap();
        app.session.set_theme_fixture(theme::current());
        app.boards.module = BottomModule::Mixer;
        let size = Vec2::new(960.0, 720.0);
        let viewport = Rect::from_min_size(Pos2::ZERO, size);
        for _ in 0..12 {
            frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
        }
        let output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
        let mut caps = Vec::new();
        for track in ["Track 1", "Track 2", "Master"] {
            let gain = screen(&output).node(&format!("{track} gain")).rect();
            let value = screen(&output).node(&format!("{track} gain value")).rect();
            let unity = screen(&output)
                .node(&format!("Reset {track} gain to unity"))
                .rect();
            assert!(
                viewport.contains_rect(gain)
                    && viewport.contains_rect(value)
                    && viewport.contains_rect(unity),
                "{track} gain controls must fit."
            );
            assert!(
                gain.height() >= 86.0,
                "The minimum-window rail must remain usable."
            );
            assert!(
                gain.height() - 32.0 >= 68.0,
                "The physical rail must retain at least 68 points of travel."
            );
            assert!(
                value.bottom() <= gain.top(),
                "The dB readout must have room above its rail."
            );
            // Vintage's machined cap, Aero's molded cap, and Studio's hardware
            // cap sit cleanly inside the rail envelope.
            let (width, height) = if theme == theme::Theme::Studio {
                let size = crate::hardware::fader::FADER_CAP_SIZE;
                (size.x, size.y)
            } else {
                (
                    24.0,
                    match roles().material {
                        theme::Material::Metal => 32.0,
                        theme::Material::Plastic => 24.0,
                        theme::Material::Flat => 16.0,
                    },
                )
            };
            let cap = output
                .shapes
                .iter()
                .find_map(|shape| {
                    let bounds = match &shape.shape {
                        egui::Shape::Mesh(mesh)
                            if theme == theme::Theme::Studio
                                && mesh.texture_id != egui::TextureId::Managed(0)
                                && (mesh.calc_bounds().width() - 52.0).abs() <= 1.0 =>
                        {
                            Rect::from_center_size(
                                mesh.calc_bounds().center(),
                                crate::hardware::fader::FADER_CAP_SIZE,
                            )
                        }
                        egui::Shape::Mesh(mesh) => mesh.calc_bounds(),
                        egui::Shape::Rect(rect) if rect.fill == roles().cap => rect.rect,
                        _ => return None,
                    };
                    ((bounds.width() - width).abs() <= 1.0
                        && (bounds.height() - height).abs() <= 1.0
                        && (bounds.center().x - gain.center().x).abs() <= 1.0
                        && gain.expand(1.0).contains(bounds.center()))
                    .then_some(bounds)
                })
                .unwrap_or_else(|| {
                    panic!(
                        "Missing {track} fader cap in {}.",
                        options::labels::theme(theme::current())
                    )
                });
            assert!(
                cap.top() - value.bottom() >= 3.0,
                "The fader cap must clear the dB readout even at +12 dB."
            );
            assert!(
                gain.expand(1.0).contains_rect(cap),
                "The whole fader cap must remain draggable at either endpoint."
            );
            caps.push((track, cap));
            assert!(
                gain.y_range().contains(unity.center().y),
                "Unity must sit directly beside the gain rail."
            );
            assert!(
                unity.width() <= 48.0 && unity.height() <= 20.0,
                "Unity must be a small rail button."
            );
        }
        for track in ["Track 1", "Track 2"] {
            let pan = screen(&output).node(&format!("{track} pan")).rect();
            let center = screen(&output).node(&format!("Center {track} pan")).rect();
            let polarity = screen(&output)
                .node(&format!("{track} polarity invert"))
                .rect();
            let left = screen(&output).node(&format!("{track} left output")).rect();
            let right = screen(&output)
                .node(&format!("{track} right output"))
                .rect();
            let mute = screen(&output).node(&format!("{track} mute")).rect();
            let solo = screen(&output).node(&format!("{track} solo")).rect();
            let eq = screen(&output).node(&format!("{track} EQ")).rect();
            for rect in [pan, center, polarity, left, right, mute, solo, eq] {
                assert!(
                    viewport.contains_rect(rect),
                    "{track} lower controls must fit."
                );
            }
            assert!(
                (eq.top() - mute.top()).abs() <= 1.0
                    && eq.right() <= mute.left()
                    && eq.bottom() <= polarity.top()
                    && (eq.center().x - polarity.center().x).abs() <= 1.0,
                "EQ starts the row of Mute and Solo, above polarity."
            );
            for rect in [mute, solo] {
                assert!(
                    rect.top() >= center.bottom() && rect.bottom() <= left.top(),
                    "Mute and Solo sit in their own row between Center and L/R."
                );
            }
            let cap = caps.iter().find(|(name, _)| *name == track).unwrap().1;
            for bus in 1..=4 {
                let send = screen(&output)
                    .node(&format!("{track} send FX {bus}"))
                    .rect();
                assert!(
                    !send.intersects(cap),
                    "{track} send FX {bus} must clear the fader cap."
                );
                assert!(
                    !send.intersects(pan),
                    "{track} send FX {bus} must clear pan."
                );
                let gain = screen(&output).node(&format!("{track} gain")).rect();
                assert!(
                    !send.intersects(gain),
                    "{track} send FX {bus} must clear the gain hit area."
                );
            }
            assert!(
                pan.top() - cap.bottom() >= 3.0,
                "The fader cap must clear pan even at silence."
            );
            if theme == theme::Theme::Studio {
                assert!(
                    center.left() >= pan.right()
                        && (pan.center().y - center.center().y).abs() <= 1.0,
                    "Center key must sit beside its pan rail in Studio."
                );
            } else {
                assert!(
                    center.top() >= pan.bottom() - 1.0 && center.top() <= pan.bottom() + 4.0,
                    "Center must attach just below its pan rail without covering the slider."
                );
                assert!(
                    (pan.center().x - center.center().x).abs() <= 1.0,
                    "Center must mark the center of the pan rail."
                );
            }
            assert!(center.width() <= 44.0 && center.height() <= 18.0);
            assert!(!polarity.intersects(pan) && !polarity.intersects(center));
            assert!(!polarity.intersects(left) && !polarity.intersects(right));
            assert_eq!(
                accessible_node(&output, &format!("{track} polarity invert"))
                    .1
                    .role(),
                egui::accesskit::Role::CheckBox
            );
        }
        let bypass = screen(&output).node("Master bypass").rect();
        let master = screen(&output).node("Master gain").rect();
        assert!(
            viewport.contains_rect(bypass)
                && bypass.top() > master.bottom()
                && bypass.width() <= 108.0,
            "Master bypass must fit under the master rail."
        );
    });
}

#[test]
fn empty_mixer_keeps_guidance_master_and_action_errors_visible() {
    let (ctx, mut app) = fixture();
    app.new_mix();
    app.boards.module = BottomModule::Mixer;
    assert!(DEFAULT_STATUS.starts_with("Space plays the song."));
    let (status, status_error) = startup_status(&mut app.session);
    assert_eq!((status.as_str(), status_error), (DEFAULT_STATUS, false));
    app.status = status;
    app.status_error = status_error;
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    text_rect(&output, "NO TRACKS");
    text_rect(&output, "Place a sound in the arrangement.");
    text_rect(&output, "Master");
    text_rect(&output, DEFAULT_STATUS);
    app.error("Cannot open the selected sample.");
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    text_rect(&output, "Cannot open the selected sample.");
    assert!(app.status_error);
    assert_eq!(app.status, "Cannot open the selected sample.");
}

#[test]
fn mixer_wheel_moves_the_fader_and_send_under_the_pointer_once_and_never_the_pan() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    app.boards.module = BottomModule::Mixer;
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let wheel = |ctx: &egui::Context, app: &mut MixJamApp, at: Pos2, up: bool| {
        frame(
            ctx,
            app,
            vec![egui::Event::PointerMoved(at)],
            egui::Modifiers::NONE,
        );
        frame(
            ctx,
            app,
            vec![egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Line,
                delta: Vec2::new(0.0, if up { 1.0 } else { -1.0 }),
                modifiers: egui::Modifiers::NONE,
            }],
            egui::Modifiers::NONE,
        );
        for _ in 0..10 {
            frame(ctx, app, vec![], egui::Modifiers::NONE);
        }
    };
    let rail = screen(&output).node("Track 1 gain").rect();
    wheel(&ctx, &mut app, rail.center(), true);
    let db = amplitude_to_db(app.session.project().tracks[0].gain);
    assert!((db - 0.5).abs() < 0.001, "One notch is 0.5 dB, once: {db}");
    let send = screen(&output).node("Track 1 send FX 1").rect();
    wheel(&ctx, &mut app, send.center(), true);
    assert!((app.session.project().tracks[0].sends[0] - 0.05).abs() < 0.0001);
    let pan = screen(&output).node("Track 1 pan").rect();
    wheel(&ctx, &mut app, pan.center(), false);
    assert_eq!(
        app.session.project().tracks[0].pan,
        0.0,
        "The pan leaves the wheel to the view, so a scroll never moves it."
    );
    let master = screen(&output).node("Master gain").rect();
    let before = app.session.project().master_gain;
    wheel(&ctx, &mut app, master.center(), false);
    assert!(
        app.session.project().master_gain < before,
        "The master fader takes the wheel."
    );
}

#[test]
fn mixer_preserves_unedited_send_and_return_precision() {
    let (ctx, mut app) = fixture();
    let mut project = app.session.project().clone();
    project.tracks[0].sends[0] = 0.12345;
    project.fx.buses[0].return_level = 0.76543;
    app.session = Session::headless(Arc::new(Library::fixture(vec![])), project.clone()).unwrap();
    app.boards.module = BottomModule::Mixer;
    for _ in 0..3 {
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    }
    assert_eq!(
        app.session.project().tracks[0].sends,
        project.tracks[0].sends
    );
    assert_eq!(app.session.project().fx, project.fx);
}

#[test]
fn track_switch_labels_and_accessible_names_match_the_controls() {
    for (switch, letter, name) in [
        (TrackSwitch::Left, "L", "left output"),
        (TrackSwitch::Right, "R", "right output"),
        (TrackSwitch::Mute, "M", "mute"),
        (TrackSwitch::Solo, "S", "solo"),
    ] {
        assert_eq!((switch.letter(), switch.name()), (letter, name));
    }
}
