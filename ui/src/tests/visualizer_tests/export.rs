use super::*;

#[test]
fn export_filter_and_starting_scene_can_return_to_semantic_selection() {
    let (ctx, mut app, _root) = isolated_fixture();
    let options = VisualizerOptions::default();
    app.session
        .remember_visualizer_options(options.clone())
        .unwrap();
    app.open_video_export_dialog(&ctx);
    for _ in 0..3 {
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    }
    assert!(app.visualizer.export_dialog.uses_semantic_start(&options));
    choose(&ctx, &mut app, "Starting scene", "Mandala Engine");
    assert_eq!(app.visualizer.export_dialog.start_preset, 1);
    assert!(!app.visualizer.export_dialog.uses_semantic_start(&options));
    choose(&ctx, &mut app, "Starting scene", "Auto (Semantic)");
    assert!(app.visualizer.export_dialog.uses_semantic_start(&options));

    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let filter = screen(&output)
        .nodes()
        .filter_map(|node| node.node().label().map(str::to_owned))
        .find(|label| label.starts_with("Filter auto-advance scenes"))
        .unwrap();
    click_named(&ctx, &mut app, &filter);
    click_named(&ctx, &mut app, "Blue Shoal");
    assert!(app.visualizer.export_dialog.is_excluded(94));
    click_named(&ctx, &mut app, "Water Dragon");
    assert!(app.visualizer.export_dialog.is_excluded(102));
    click_named(&ctx, &mut app, "Aurora");
    assert!(app.visualizer.export_dialog.is_excluded(6));
    click_named(&ctx, &mut app, "Include all");
    assert_eq!(app.visualizer.export_dialog.excluded_mask, 0);
    click_named(&ctx, &mut app, "Semantic matching");
    assert!(!app.visualizer.export_dialog.semantic);
    let unlinked = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert!(!has_control(&unlinked, "Blue Shoal"));
    assert!(has_control(&unlinked, "Water Dragon"));
    assert_eq!(stored(&app), &options);
}

#[test]
fn export_replacement_confirmation_keeps_the_file_on_audio_failure() {
    let (ctx, mut app, port) = agent_fixture();
    ctx.enable_accesskit();
    let root = reserve_settings_folder();
    app.session = app.session.with_settings_root(root.to_path_buf());
    let wav = root.join("invalid.wav");
    let output = root.join("existing.mp4");
    std::fs::write(&wav, b"truncated").unwrap();
    std::fs::write(&output, b"original").unwrap();
    app.open_video_export_dialog(&ctx);
    let draft = &mut app.visualizer.export_dialog;
    draft.audio_source = visualizer::export_dialog::VideoAudioSource::ExternalWav;
    draft.external_wav_path = wav.display().to_string();
    draft.output_path = output.display().to_string();
    for label in ["Export MP4", "Replace existing MP4"] {
        // The first sizing pass disables input. Wait for the button to
        // become interactive before posting the request to the agent.
        let mut ready = false;
        for _ in 0..10 {
            let tree = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
            ready = screen(&tree).nodes().any(|node| {
                node.role() == egui::accesskit::Role::Button
                    && node.node().label() == Some(label)
                    && !node.node().is_disabled()
            });
            if ready {
                break;
            }
        }
        assert!(ready, "The {label} button did not become available.");
        let reply = agent(
            &ctx,
            &mut app,
            &port,
            &["click", "window=Export MP4", &format!("target={label}")],
        );
        assert_eq!(reply["ok"], true, "{reply}");
    }
    let deadline = std::time::Instant::now() + Duration::from_secs(30);
    while app.is_video_exporting() {
        assert!(std::time::Instant::now() < deadline);
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    }
    let (text, error) = app.visualizer.export_dialog.feedback.as_ref().unwrap();
    assert!(*error && text.contains("Cannot export video"), "{text}");
    assert_eq!(std::fs::read(output).unwrap(), b"original");
}

#[test]
fn export_mp4_dialog_opens_from_visualizer_request_and_browses_paths() {
    let (ctx, mut app, port) = agent_fixture();
    let temp = reserve_settings_folder();
    let wav_path = temp.join("master.wav");
    std::fs::write(&wav_path, b"RIFF").unwrap();
    let out_path = temp.join("clip.mp4");
    separate_windows(&ctx);
    app.toggle_visualizer_window(&ctx);
    shared(&app).request_open_export_video = true;
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert!(app.visualizer.export_dialog.open);
    let reply = agent(&ctx, &mut app, &port, &["state"]);
    assert!(
        reply["windows"]
            .as_array()
            .is_some_and(|w| w.iter().any(|name| name == "Export MP4")),
        "state.windows must include Export MP4: {reply}"
    );

    let reply = agent(
        &ctx,
        &mut app,
        &port,
        &["click", "window=Export MP4", "target=Browse MP4…"],
    );
    assert_eq!(reply["modal"], "Choose path", "{reply}");
    let reply = agent(
        &ctx,
        &mut app,
        &port,
        &[
            "set",
            "target=Path",
            &format!("value={}", out_path.display()),
        ],
    );
    assert_eq!(reply["ok"], true, "{reply}");
    let reply = agent(&ctx, &mut app, &port, &["click", "target=Confirm path"]);
    assert_eq!(reply["modal"], serde_json::Value::Null, "{reply}");
    assert_eq!(
        app.visualizer.export_dialog.output_path,
        out_path.display().to_string()
    );

    std::fs::write(&out_path, b"existing output").unwrap();
    let reply = agent(
        &ctx,
        &mut app,
        &port,
        &["click", "window=Export MP4", "target=Export MP4"],
    );
    assert_eq!(reply["ok"], true, "{reply}");
    assert!(!app.is_video_exporting());
    let reply = agent(
        &ctx,
        &mut app,
        &port,
        &["click", "window=Export MP4", "target=Keep existing file"],
    );
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(std::fs::read(&out_path).unwrap(), b"existing output");

    let reply = agent(
        &ctx,
        &mut app,
        &port,
        &["click", "window=Export MP4", "target=External WAV file"],
    );
    assert_eq!(reply["ok"], true, "{reply}");
    let reply = agent(
        &ctx,
        &mut app,
        &port,
        &["click", "window=Export MP4", "target=Browse WAV…"],
    );
    assert_eq!(reply["modal"], "Choose path", "{reply}");
    let _ = agent(
        &ctx,
        &mut app,
        &port,
        &[
            "set",
            "target=Path",
            &format!("value={}", wav_path.display()),
        ],
    );
    let reply = agent(&ctx, &mut app, &port, &["click", "target=Confirm path"]);
    assert_eq!(reply["modal"], serde_json::Value::Null, "{reply}");
    assert_eq!(
        app.visualizer.export_dialog.external_wav_path,
        wav_path.display().to_string()
    );
}

#[test]
fn export_mp4_dialog_excludes_scenes_safely_and_validates_inputs() {
    let mut dlg = visualizer::export_dialog::VideoExportDialog::default();
    dlg.open_with_defaults(&VisualizerOptions::default(), None);
    dlg.start_preset = 8; // New Town
    dlg.set_excluded(8, true);
    assert!(dlg.is_excluded(8));
    assert_ne!(
        dlg.start_preset, 8,
        "starting scene moves off excluded scene"
    );

    // Attempting to exclude every landscape leaves the final remaining one enabled.
    let cycle: Vec<usize> = (6..=9).chain(14..54).chain(76..92).collect();
    for &id in &cycle {
        dlg.set_excluded(id, true);
    }
    assert_eq!(cycle.iter().filter(|&&id| !dlg.is_excluded(id)).count(), 1);

    // High expansion and 3D preset IDs work in the 128-bit exclusion mask.
    for high_id in [
        53,
        75,
        mixjam_techno::application::options::VISUALIZER_PRESETS - 1,
    ] {
        dlg.excluded_mask = 0;
        dlg.set_excluded(high_id, true);
        assert!(dlg.is_excluded(high_id));
        dlg.set_excluded(high_id, false);
        assert!(!dlg.is_excluded(high_id));
    }

    dlg.output_path.clear();
    assert!(dlg.build_config().unwrap_err().contains("output MP4"));
    dlg.output_path = "relative.mp4".into();
    assert!(dlg.build_config().unwrap_err().contains("full output"));
    let temp = reserve_settings_folder();
    let output_folder = temp.join("existing-folder");
    std::fs::create_dir(&output_folder).unwrap();
    dlg.output_path = output_folder.display().to_string();
    assert!(dlg.build_config().unwrap_err().contains("is a folder"));
    dlg.output_path = temp.join("ok").display().to_string();
    let cfg = dlg.build_config().unwrap();
    assert_eq!(cfg.output.extension().and_then(|s| s.to_str()), Some("mp4"));
    assert_eq!((cfg.width, cfg.height, cfg.fps), (2560, 1440, 60));

    dlg.audio_source = visualizer::export_dialog::VideoAudioSource::ExternalWav;
    dlg.external_wav_path = temp.join("missing.wav").display().to_string();
    assert!(dlg.build_config().unwrap_err().contains("does not exist"));
}

#[test]
fn export_mp4_dialog_path_controls_fit_at_minimum_window_size() {
    each_theme(|theme| {
        let (ctx, mut app, _root) = isolated_fixture();
        app.session.set_theme_fixture(theme);
        app.open_video_export_dialog(&ctx);
        app.visualizer.export_dialog.audio_source =
            visualizer::export_dialog::VideoAudioSource::ExternalWav;
        let draw = |app: &mut MixJamApp| {
            frame_at_size(
                &ctx,
                app,
                vec![],
                egui::Modifiers::NONE,
                Vec2::new(960.0, 720.0),
            )
        };
        for _ in 0..12 {
            draw(&mut app);
        }
        let output = draw(&mut app);
        let window = dialog::window_rect(&ctx, "Export MP4").unwrap();
        assert!(window.height() < 600.0, "{theme:?}: {window:?}");
        for label in [
            "Mastered WAV path",
            "Browse WAV…",
            "Output MP4 path",
            "Browse MP4…",
            "Close",
        ] {
            let bounds = screen(&output).node(label).rect();
            assert!(
                window.contains_rect(bounds),
                "{theme:?}: {label} at {bounds:?} outside {window:?}"
            );
        }
        assert!(
            !has_control(&output, "Export MP4 horizontal scroll bar"),
            "{theme:?}"
        );
        assert!(
            !has_control(&output, "Export MP4 vertical scroll bar"),
            "{theme:?}: collapsed filter in {window:?} should fit without scrolling"
        );
    });
}

#[test]
fn export_mp4_suggests_a_safe_filename_and_resets_paths_on_song_open() {
    let (ctx, mut app, root) = isolated_fixture();
    let first = root.join("first.mixjam");
    let second = root.join("second.mixjam");
    for (file, title) in [(&first, r"..\Other\Song:A"), (&second, "Song B")] {
        let project = Project {
            title: title.into(),
            ..Project::default()
        };
        let mut session = Session::headless(Arc::new(Library::empty()), project)
            .unwrap()
            .with_settings_root(root.to_path_buf());
        session.save(file).unwrap();
    }

    open_export_test_song(&ctx, &mut app, &first);
    app.open_video_export_dialog(&ctx);
    let dlg = &mut app.visualizer.export_dialog;
    assert_eq!(
        PathBuf::from(&dlg.output_path),
        root.join("Visualizer - .._Other_Song_A.mp4")
    );
    dlg.set_output_path(&root.join("custom.mp4"));
    dlg.set_external_wav_path(&root.join("first.wav"));

    open_export_test_song(&ctx, &mut app, &second);
    let dlg = &app.visualizer.export_dialog;
    assert_eq!(
        PathBuf::from(&dlg.output_path),
        root.join("Visualizer - Song B.mp4")
    );
    assert!(dlg.external_wav_path.is_empty());
    assert_eq!(
        dlg.audio_source,
        visualizer::export_dialog::VideoAudioSource::SongMix
    );
}

fn open_export_test_song(ctx: &egui::Context, app: &mut MixJamApp, path: &Path) {
    app.open_path(path);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while app.session.file() != Some(path) {
        assert!(
            std::time::Instant::now() < deadline,
            "Could not open {path:?}"
        );
        frame(ctx, app, vec![], egui::Modifiers::NONE);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}
