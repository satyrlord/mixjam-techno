//! Workspace layout: maximised score, panel switches, divider and starting panels.

use super::*;

#[test]
fn lower_panel_divider_resizes_retains_height_and_preserves_arrangement() {
    let (ctx, mut app) = fixture();
    for track in 2..TRACK_COUNT {
        app.session.place(1, track, 0).unwrap();
    }
    let base = app.session.library().samples[0].clone();
    let samples = (1..=128)
        .map(|id| {
            let mut sample = base.clone();
            sample.id = id;
            sample.name = format!("Resizable sound {id}");
            sample
        })
        .collect();
    app.session = Session::headless(
        Arc::new(Library::fixture(samples)),
        app.session.project().clone(),
    )
    .unwrap();
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let panel = || {
        egui::containers::panel::PanelState::load(&ctx, egui::Id::new("sounds"))
            .unwrap()
            .rect
    };
    let before = panel();
    let arrangement_before = app.score.drop_rect.unwrap().height();
    let start = Pos2::new(before.center().x, before.top() + 1.0);
    let target = start - Vec2::new(0.0, 150.0);
    pointer(&ctx, &mut app, start, true, egui::Modifiers::NONE);
    for _ in 0..2 {
        frame(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(target)],
            egui::Modifiers::NONE,
        );
    }
    pointer(&ctx, &mut app, target, false, egui::Modifiers::NONE);
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let expanded = panel();
    assert!(
        expanded.height() > before.height() + 100.0,
        "{before:?} -> {expanded:?}"
    );
    assert!(app.score.drop_rect.unwrap().height() < arrangement_before);
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert_eq!(
        panel(),
        expanded,
        "The divider must keep its height after release."
    );
    // Shrinking the window clamps a previous large panel to preserve the lanes.
    for _ in 0..2 {
        frame_at_size(
            &ctx,
            &mut app,
            vec![],
            egui::Modifiers::NONE,
            Vec2::new(960.0, 720.0),
        );
    }
    // The largest minimum any window size gives a module.
    let shared_minimum = BottomModule::ALL
        .into_iter()
        .map(|module| module.minimum_height(f32::INFINITY))
        .fold(0.0_f32, f32::max);
    assert!(
        panel().height() <= shared_minimum,
        "The minimum viewport must clamp to the shared module height limit."
    );
    assert!(app.score.drop_rect.unwrap().height() >= 80.0);
    assert!(!app.session.unsaved());
}

#[test]
fn the_divider_stops_where_the_sounds_panel_keeps_its_height() {
    let (ctx, mut app) = fixture();
    app.open_sounds_panel();
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert!(app.panels.room.sounds && app.panels.room.boards);
    let panel = || {
        egui::containers::panel::PanelState::load(&ctx, egui::Id::new("sounds"))
            .unwrap()
            .rect
    };
    let before = panel();
    let start = Pos2::new(before.center().x, before.top() + 1.0);
    let target = start - Vec2::new(0.0, 500.0);
    pointer(&ctx, &mut app, start, true, egui::Modifiers::NONE);
    for _ in 0..3 {
        frame(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(target)],
            egui::Modifiers::NONE,
        );
        assert!(app.panels.room.sounds && app.panels.room.boards, "mid-drag");
    }
    pointer(&ctx, &mut app, target, false, egui::Modifiers::NONE);
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert!(app.panels.room.sounds && app.panels.room.boards);
    assert!(panel().height() > before.height() + 40.0, "{:?}", panel());
    let id = egui::Id::new("sounds-panel");
    let sounds = egui::containers::panel::PanelState::load(&ctx, id)
        .unwrap()
        .rect;
    assert!(sounds.height() >= room::SOUNDS_MIN_HEIGHT, "{sounds:?}");
}

#[test]
fn the_sounds_panel_spans_the_window_and_takes_a_new_height_back_after_a_board() {
    let (ctx, mut app) = fixture();
    with_more_sounds(&mut app);
    app.set_layout(|layout| {
        layout.boards = false;
        layout.inspector = true;
    });
    app.open_sounds_panel();
    ctx.enable_accesskit();
    let size = Vec2::new(1440.0, 1000.0);
    // The default height holds four tiles in each column.
    for _ in 0..2 {
        frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
    }
    let output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
    let (order, _) = app.palette_view();
    let tile = |row: usize| {
        let name = app.session.library().samples[order[row]].name.clone();
        screen(&output).node(&name).rect()
    };
    assert_eq!(tile(0).left(), tile(3).left());
    assert!(tile(4).left() > tile(0).right());
    let draw = |app: &mut MixJamApp| {
        for _ in 0..3 {
            frame_at_size(&ctx, app, vec![], egui::Modifiers::NONE, size);
        }
        egui::containers::panel::PanelState::load(&ctx, egui::Id::new("sounds-panel"))
            .unwrap()
            .rect
    };
    let alone = draw(&mut app);
    // From the rail to the right edge of the window, under the Inspector too.
    assert!(alone.left() < 100.0, "{alone:?}");
    assert!((alone.right() - size.x).abs() < 1.0, "{alone:?}");
    // Drag the Sounds divider upward to give the tile list more rows.
    let start = Pos2::new(alone.center().x, alone.top() + 1.0);
    let target = start - Vec2::new(0.0, 60.0);
    drag(&ctx, &mut app, start, target, egui::Modifiers::NONE);
    let resized = draw(&mut app);
    assert!(
        resized.height() > alone.height() + 40.0,
        "{resized:?} -> {alone:?}"
    );
    app.toggle_board(BottomModule::Mixer);
    let squeezed = draw(&mut app);
    assert!(app.panels.room.sounds && app.panels.room.boards);
    assert!(
        squeezed.height() < resized.height(),
        "{squeezed:?} {resized:?}"
    );
    app.toggle_board(BottomModule::Mixer);
    let restored = draw(&mut app);
    assert!(
        (restored.height() - resized.height()).abs() < 1.0,
        "{restored:?} should restore {resized:?}"
    );
}

#[test]
fn f_maximises_the_score_and_f_again_restores_the_rail_and_the_lower_panel() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    app.set_layout(|layout| layout.sounds = true);
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert!(has_control(&output, "New") && screen(&output).shows("MIXER"));
    let press = |app: &mut MixJamApp| {
        frame(
            &ctx,
            app,
            vec![
                key_event(egui::Key::F, egui::Modifiers::NONE),
                egui::Event::Text("f".into()),
            ],
            egui::Modifiers::NONE,
        );
        // Release it, or the next press reads as a held key's repeat.
        frame(
            &ctx,
            app,
            vec![egui::Event::Key {
                key: egui::Key::F,
                physical_key: None,
                pressed: false,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            egui::Modifiers::NONE,
        )
    };
    let output = press(&mut app);
    assert!(app.session.layout().maximised);
    assert!(!has_control(&output, "New"), "The rail hides.");
    assert!(!screen(&output).shows("MIXER"), "The lower panel hides.");
    // The top bar, the score toolbar and the status bar stay.
    for name in ["Play / pause (Space)", "Help", "Follow", "Tools", "Boards"] {
        assert!(has_control(&output, name), "{name} stays.");
    }
    assert_eq!(
        accessible_node(&output, "Maximise the score").1.toggled(),
        Some(egui::accesskit::Toggled::True)
    );
    // The panels' own settings are kept for the restore.
    assert!(app.session.layout().tool_names && app.session.layout().boards);
    let output = press(&mut app);
    assert!(!app.session.layout().maximised);
    assert!(has_control(&output, "New") && screen(&output).shows("MIXER"));

    // Typing keeps the letter.
    focus_control(&ctx, &mut app, &output, "Find a sound");
    press(&mut app);
    assert!(
        !app.session.layout().maximised,
        "F in a text field is typing."
    );
}

#[test]
fn maximise_button_and_either_panel_switch_restore_the_layout() {
    for (switch, tool_names, boards) in ["Tools", "Boards"].into_iter().flat_map(|switch| {
        [false, true].into_iter().flat_map(move |tool_names| {
            [false, true].map(move |boards| (switch, tool_names, boards))
        })
    }) {
        let (ctx, mut app) = fixture();
        ctx.enable_accesskit();
        let original = mixjam_techno::application::options::WorkspaceLayout {
            tool_names,
            boards,
            maximised: false,
            sounds: false,
            overview: true,
            inspector: false,
        };
        app.session.set_layout(original).unwrap();
        let output = click_named(&ctx, &mut app, "Maximise the score");
        assert!(app.session.layout().maximised);
        for name in ["Tools", "Boards"] {
            assert_eq!(
                accessible_node(&output, name).1.toggled(),
                Some(egui::accesskit::Toggled::False),
                "{name} reads off while the score fills the window."
            );
        }
        let output = click_named(&ctx, &mut app, switch);
        let layout = app.session.layout();
        assert!(!layout.maximised, "{switch} restores the layout.");
        assert_eq!(
            layout, original,
            "{switch} keeps the previous panel choices."
        );
        assert!(has_control(&output, "New") && screen(&output).shows("MIXER") == boards);
        click_named(&ctx, &mut app, "Maximise the score");
        click_named(&ctx, &mut app, "Maximise the score");
        assert!(!app.session.layout().maximised, "The button toggles.");
    }
}

#[test]
fn the_sounds_switch_restores_a_maximised_layout_without_changing_its_panels() {
    for sounds in [false, true] {
        for module in [BottomModule::Mixer, BottomModule::Mastering] {
            let (ctx, mut app) = fixture();
            ctx.enable_accesskit();
            app.boards.module = module;
            app.set_layout(|layout| layout.sounds = sounds);
            let original = app.session.layout();
            click_named(&ctx, &mut app, "Maximise the score");
            assert!(app.session.layout().maximised);
            click_named(&ctx, &mut app, "Sounds");
            assert_eq!(app.session.layout(), original);
            assert_eq!(app.boards.module, module);
        }
    }
}

#[test]
fn the_sounds_panel_opens_folds_and_hides_in_a_maximised_score() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert!(
        has_control(&output, "Show the Sounds panel"),
        "Folded by default."
    );
    assert_eq!(
        accessible_node(&output, "Sounds").1.toggled(),
        Some(egui::accesskit::Toggled::False)
    );
    click_named(&ctx, &mut app, "Sounds");
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert!(app.session.layout().sounds);
    assert!(has_control(&output, "Fold the Sounds panel"));
    assert!(!has_control(&output, "Show the Sounds panel"));
    for name in [
        "Find a sound",
        "Library filter",
        "Category filter",
        "Sort order",
        "Sort direction",
        "Show All sounds",
        "Show Loop sounds",
        "warm pulse 2",
        "Sounds",
    ] {
        assert_eq!(screen(&output).named_count(name), 1, "{name} has one home.");
    }
    // The fold button folds it, and the strip opens it again.
    click_named(&ctx, &mut app, "Fold the Sounds panel");
    assert!(!app.session.layout().sounds);
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert!(has_control(&output, "Show the Sounds panel"));
    assert!(!has_control(&output, "Find a sound"));
    click_named(&ctx, &mut app, "Show the Sounds panel");
    assert!(app.session.layout().sounds);
    click_named(&ctx, &mut app, "Fold the Sounds panel");
    // A maximised score hides the panel and its strip; the switch restores them.
    click_named(&ctx, &mut app, "Sounds");
    click_named(&ctx, &mut app, "Maximise the score");
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    for name in [
        "Fold the Sounds panel",
        "Show the Sounds panel",
        "Find a sound",
    ] {
        assert!(
            !has_control(&output, name),
            "{name} hides in a maximised score."
        );
    }
    assert_eq!(
        accessible_node(&output, "Sounds").1.toggled(),
        Some(egui::accesskit::Toggled::False)
    );
    click_named(&ctx, &mut app, "Sounds");
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert!(
        !app.session.layout().maximised,
        "The Sounds switch restores the score."
    );
    assert!(has_control(&output, "Fold the Sounds panel"));
}

#[test]
fn starting_with_sounds_opens_the_sounds_panel_and_folds_the_lower_panel() {
    let (_, app) = fixture();
    let library = Arc::new(Library::fixture(app.session.library().samples.to_vec()));
    let session = Session::headless(library, app.session.project().clone()).unwrap();
    assert_eq!(
        session.options().starting_module,
        mixjam_techno::application::options::StartingModule::Sounds
    );
    let app = MixJamApp::from_session(session, "UI fixture".into(), false);
    let layout = app.session.layout();
    assert!(layout.sounds && !layout.boards, "{layout:?}");
    assert_eq!(
        app.boards.module,
        BottomModule::Mixer,
        "Mixer shows when it opens."
    );
}

#[test]
fn starting_with_a_board_opens_the_lower_panel_on_its_tab() {
    use mixjam_techno::application::options::StartingModule;
    let (_, app) = fixture();
    for (start, module) in [
        (StartingModule::Mixer, BottomModule::Mixer),
        (StartingModule::Mastering, BottomModule::Mastering),
        (StartingModule::Effects, BottomModule::FxReturns),
    ] {
        let root =
            mixjam_techno::test_folder::TestFolder::new(&format!("mixjam-ui-start-{module:?}"));
        let mut session = Session::headless(
            Arc::new(Library::fixture(app.session.library().samples.to_vec())),
            app.session.project().clone(),
        )
        .unwrap()
        .with_settings_root(root.join("settings"));
        // The last session folded the lower panel.
        let mut layout = session.layout();
        layout.boards = false;
        session.set_layout(layout).unwrap();
        let mut options = session.options().clone();
        options.starting_module = start;
        session
            .apply_options(options, session.options_revision(), false)
            .unwrap();
        let app = MixJamApp::from_session(session, "UI fixture".into(), false);
        assert_eq!(app.boards.module, module);
        assert!(
            app.session.layout().boards,
            "{module:?} must open the lower panel."
        );
    }
}

#[test]
fn small_windows_give_the_sounds_list_room_and_the_panel_opened_last_wins() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    for size in [Vec2::new(960.0, 720.0), Vec2::new(1024.0, 768.0)] {
        app.set_layout(|layout| {
            layout.sounds = false;
            layout.inspector = false;
            layout.boards = true;
        });
        frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
        // Opening the Sounds panel folds the Mixer board to its toolbar
        // row, so the list keeps more than three rows.
        app.open_sounds_panel();
        frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
        let output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
        assert!(
            app.sounds_panel_open() && !app.panels.room.boards,
            "{size:?}"
        );
        assert!(app.session.layout().boards, "the layout keeps the board");
        let panel = egui::containers::panel::PanelState::load(&ctx, egui::Id::new("sounds-panel"))
            .unwrap()
            .rect;
        assert!(
            panel.height() >= room::SOUNDS_MIN_HEIGHT,
            "{size:?} {panel:?}"
        );
        assert!(!screen(&output).shows("MIXER"));
        // A board button in the rail takes the height back. Click it at this
        // size: in a larger window both panels fit and it would fold.
        frame_at_size(
            &ctx,
            &mut app,
            vec![egui::Event::AccessKitActionRequest(
                egui::accesskit::ActionRequest {
                    action: egui::accesskit::Action::Click,
                    target: accessible_node(&output, "Mixer").0,
                    data: None,
                },
            )],
            egui::Modifiers::NONE,
            size,
        );
        frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
        assert!(
            app.panels.room.boards && !app.sounds_panel_open(),
            "{size:?}"
        );
        // The Inspector shares no room, so it shows beside the Sounds panel.
        app.open_sounds_panel();
        app.open_inspector();
        frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
        assert!(
            app.panels.room.inspector && app.sounds_panel_open(),
            "{size:?}"
        );
    }
    // A large window shows them all.
    app.open_inspector();
    app.set_layout(|layout| layout.boards = true);
    let size = Vec2::new(1600.0, 1200.0);
    frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
    frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
    assert!(app.panels.room.inspector && app.panels.room.sounds && app.panels.room.boards);
}

#[test]
fn the_inspector_switch_shows_and_folds_it() {
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    click_named(&ctx, &mut app, "Inspector");
    assert!(app.panels.room.inspector);
    click_named(&ctx, &mut app, "Inspector");
    assert!(!app.panels.room.inspector && !app.session.layout().inspector);
    app.set_layout(|layout| layout.maximised = true);
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert!(!has_control(&output, "Show the Inspector"));
    click_named(&ctx, &mut app, "Inspector");
    assert!(!app.session.layout().maximised);
}

#[test]
fn capture_requires_the_requested_layout_but_interactive_start_can_report_a_save_error() {
    let root = mixjam_techno::test_folder::TestFolder::new("mixjam-ui-capture-layout");
    let blocked = root.join("file");
    std::fs::write(&blocked, b"file").unwrap();
    let session = || {
        Session::headless(Arc::new(Library::empty()), Project::default())
            .unwrap()
            .with_settings_root(blocked.clone())
    };
    for view in ["", "maximised"] {
        let result = MixJamApp::with_capture(
            session(),
            String::new(),
            false,
            (Some(root.join("view.bmp")), view.into()),
        );
        let error = result
            .err()
            .expect("An invalid capture layout must stop startup");
        assert!(
            error.contains("Cannot create the settings folder"),
            "{error}"
        );
    }
    let app = MixJamApp::from_session(session(), String::new(), false);
    assert!(app.status_error && app.status.contains("Cannot create the settings folder"));
}

#[test]
fn capture_waits_for_visible_waveforms_and_accepts_unavailable_audio() {
    use mixjam_techno::application::PeakState;

    let (ctx, mut app) = fixture();
    let folder = mixjam_techno::test_folder::TestFolder::new("mixjam-capture-peaks");
    app.capture.path = Some(folder.join("capture.bmp"));
    let draw_capture = |app: &mut MixJamApp| {
        let output = ctx.run(Default::default(), |ctx| app.capture(ctx));
        output.viewport_output.values().any(|viewport| {
            viewport
                .commands
                .iter()
                .any(|command| matches!(command, egui::ViewportCommand::Screenshot(_)))
        })
    };
    // Hold the worker queue until well past the first three frames.
    for _ in 0..5 {
        assert!(matches!(app.session.sample_peaks(999), PeakState::Pending));
        assert!(!draw_capture(&mut app));
    }
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    loop {
        app.session.poll();
        if matches!(app.session.sample_peaks(999), PeakState::Unavailable) {
            break;
        }
        assert!(std::time::Instant::now() < deadline);
        std::thread::yield_now();
    }
    assert!(draw_capture(&mut app));
}

#[test]
fn failed_screenshot_write_stops_the_capture() {
    let folder = TestFolder::new("mixjam-failed-capture-write");
    let (ctx, mut app) = fixture();
    let capture_error = Arc::new(std::sync::Mutex::new(None));
    app.set_capture_error_slot(Arc::clone(&capture_error));
    app.capture.path = Some(folder.to_path_buf());
    let event = egui::Event::Screenshot {
        viewport_id: egui::ViewportId::ROOT,
        user_data: egui::UserData::default(),
        image: Arc::new(egui::ColorImage::from_rgba_unmultiplied([1, 1], &[0; 4])),
    };
    let input = egui::RawInput {
        events: vec![event],
        ..Default::default()
    };
    let _ = ctx.run(input, |ctx| app.capture(ctx));
    assert!(app.capture.path.is_none());
    assert!(app.files.allow_close);
    let recorded = capture_error.lock().unwrap().clone().unwrap();
    assert!(recorded.contains("Cannot save UI capture"), "{recorded}");
}
