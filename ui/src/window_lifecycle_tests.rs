use super::*;
use mixjam_techno::library::Library;

fn fixture() -> (egui::Context, MixJamApp) {
    let ctx = egui::Context::default();
    configure_style(&ctx);
    let mut app = MixJamApp::from_session(
        Session::headless(Arc::new(Library::empty()), Project::default()).unwrap(),
        "Printed panel lifecycle".into(),
        false,
    );
    app.capture.path = None;
    // This fixture tests workspace input, not the empty-library startup page.
    app.options = None;
    (ctx, app)
}

fn frame(ctx: &egui::Context, app: &mut MixJamApp, events: Vec<egui::Event>) {
    let _ = ctx.run(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1440.0, 1000.0))),
            focused: true,
            events,
            ..Default::default()
        },
        |ctx| app.draw(ctx),
    );
}

fn prompt() -> PathPrompt {
    PathPrompt {
        request: FileRequest::Song(SongFile::Save),
        open_token: None,
        text: "C:\\Draft\\song.mixjam".into(),
        error: Some("Keep this draft error.".into()),
        focused: false,
    }
}

#[test]
fn collapsed_dialogs_release_workspace_keyboard_without_cancelling_tasks() {
    for identity in ["Save your changes?", "Import sound", "Choose path"] {
        let (ctx, mut app) = fixture();
        match identity {
            "Save your changes?" => app.files.pending_action = Some(PendingAction::New),
            "Import sound" => app.sample_import.path = Some(PathBuf::from("unread.wav")),
            _ => app.files.path_prompt = Some(prompt()),
        }
        assert_eq!(app.blocking_modal(&ctx), Some(identity));
        dialog::set_collapsed(&ctx, identity, true);
        for _ in 0..3 {
            frame(&ctx, &mut app, vec![]);
        }
        assert_eq!(app.blocking_modal(&ctx), None);
        assert!(ctx.memory(|memory| memory.top_modal_layer().is_none()));
        app.score_tools.erase = true;
        frame(
            &ctx,
            &mut app,
            vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        assert!(
            !app.score_tools.erase,
            "Workspace Escape must work while {identity} is collapsed."
        );
        dialog::set_collapsed(&ctx, identity, false);
        assert_eq!(
            app.blocking_modal(&ctx),
            Some(identity),
            "Collapse must retain the pending task."
        );
    }
}

#[test]
fn collapsed_nested_path_suspends_parent_confirmation_and_preserves_path_draft() {
    let (ctx, mut app) = fixture();
    app.files.pending_action = Some(PendingAction::New);
    app.files.path_prompt = Some(prompt());
    dialog::set_collapsed(&ctx, "Choose path", true);
    for _ in 0..3 {
        frame(&ctx, &mut app, vec![]);
    }
    assert_eq!(app.blocking_modal(&ctx), None);
    assert!(
        ctx.memory(|memory| memory.top_modal_layer().is_none()),
        "The parent must not retain a hidden modal blocker."
    );
    assert!(matches!(app.files.pending_action, Some(PendingAction::New)));
    assert_eq!(
        app.files.path_prompt.as_ref().unwrap().text,
        "C:\\Draft\\song.mixjam"
    );
    assert_eq!(
        app.files.path_prompt.as_ref().unwrap().error.as_deref(),
        Some("Keep this draft error.")
    );
    assert!(
        !app.files.path_prompt.as_ref().unwrap().focused,
        "Collapsed contents must not take text focus."
    );
}

#[test]
fn resumed_save_waits_for_expansion_before_running_pending_action() {
    let (ctx, mut app) = fixture();
    app.files.pending_action = Some(PendingAction::Close);
    app.files.resume_save_changes = true;
    dialog::set_collapsed(&ctx, "Save your changes?", true);
    frame(&ctx, &mut app, vec![]);
    assert!(!app.files.allow_close);
    assert!(app.files.resume_save_changes);
    assert!(matches!(
        app.files.pending_action,
        Some(PendingAction::Close)
    ));
    dialog::set_collapsed(&ctx, "Save your changes?", false);
    frame(&ctx, &mut app, vec![]);
    assert!(app.files.allow_close);
    assert!(!app.files.resume_save_changes);
    assert!(app.files.pending_action.is_none());
}

#[test]
fn deferred_close_preserves_recording_started_while_confirmation_was_collapsed() {
    for save in [false, true] {
        let (ctx, mut app) = fixture();
        let folder = mixjam_techno::test_folder::TestFolder::new("mixjam-deferred-close");
        app.session = app.session.with_settings_root(folder.join("settings"));
        app.session.save(&folder.join("song.mixjam")).unwrap();
        app.session.edit(EditCommand::SetTempo(160.0)).unwrap();
        app.request_action(PendingAction::Close, &ctx);
        assert!(matches!(
            app.files.pending_action,
            Some(PendingAction::Close)
        ));
        dialog::set_collapsed(&ctx, "Save your changes?", true);
        assert_eq!(app.blocking_modal(&ctx), None);
        app.session.start_recording_fixture();
        dialog::set_collapsed(&ctx, "Save your changes?", false);
        if save {
            app.save_changes(PendingAction::Close, &ctx);
        } else {
            app.run_action(PendingAction::Close, &ctx);
        }
        assert!(
            !app.files.allow_close,
            "A deferred close must keep the recording alive."
        );
        assert!(app.session.is_recording());
        assert!(matches!(
            app.files.pending_action,
            Some(PendingAction::Close)
        ));
        assert!(app.status_error);
        assert!(app.status.contains("Stop recording"));
        app.session.stop();
        assert!(app.session.has_recorded_take());
        assert!(matches!(
            app.files.pending_action,
            Some(PendingAction::Close)
        ));
    }
}

#[test]
fn workspace_file_requests_cannot_replace_paused_tasks() {
    let (ctx, mut app) = fixture();
    app.files.pending_action = Some(PendingAction::New);
    dialog::set_collapsed(&ctx, "Save your changes?", true);
    app.request_action(PendingAction::Close, &ctx);
    assert!(matches!(app.files.pending_action, Some(PendingAction::New)));
    assert!(!dialog::is_collapsed(&ctx, "Save your changes?"));
    assert!(!app.files.allow_close);

    app.files.pending_action = None;
    app.files.path_prompt = Some(prompt());
    dialog::set_collapsed(&ctx, "Choose path", true);
    app.request_action(PendingAction::New, &ctx);
    assert!(app.files.pending_action.is_none());
    assert!(!dialog::is_collapsed(&ctx, "Choose path"));

    app.files.path_prompt = None;
    app.sample_import.path = Some(PathBuf::from("first.wav"));
    app.sample_import.bpm = 127.0;
    app.finish_path(FileRequest::ImportSound, Some(PathBuf::from("second.wav")));
    assert_eq!(app.sample_import.path, Some(PathBuf::from("first.wav")));
    assert_eq!(app.sample_import.bpm, 127.0);
}

/// A frame in which `paths` are dropped on the window.
fn drop_frame(ctx: &egui::Context, app: &mut MixJamApp, paths: &[PathBuf]) {
    let _ = ctx.run(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1440.0, 1000.0))),
            focused: true,
            dropped_files: paths
                .iter()
                .map(|path| egui::DroppedFile {
                    path: Some(path.clone()),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        },
        |ctx| app.draw(ctx),
    );
}

#[test]
fn dropped_song_opens_and_asks_before_replacing_unsaved_work() {
    let folder = mixjam_techno::test_folder::TestFolder::new("mixjam-ui-drop");
    let (ctx, mut app) = fixture();
    app.session = app.session.with_settings_root(folder.clone());
    let song = folder.join("Dropped.MIXJAM");
    app.session.edit(EditCommand::SetTempo(135.0)).unwrap();
    app.session.save(&song).unwrap();
    app.new_mix();

    // A file that is not a song is refused and leaves the mix alone.
    drop_frame(&ctx, &mut app, &[folder.join("loop.wav")]);
    assert!(app.status_error && app.status.contains(".mixjam"));
    assert!(app.session.file().is_none());

    // The first song among the dropped files opens.
    drop_frame(&ctx, &mut app, &[folder.join("loop.wav"), song.clone()]);
    assert_eq!(app.session.file(), Some(song.as_path()));
    assert_eq!(app.session.project().bpm, 135.0);

    // Unsaved work asks first; Discard changes then opens the dropped song.
    app.session.edit(EditCommand::SetTempo(160.0)).unwrap();
    drop_frame(&ctx, &mut app, std::slice::from_ref(&song));
    assert!(
        matches!(app.files.pending_action, Some(PendingAction::OpenPath(ref path)) if *path == song)
    );
    assert_eq!(app.session.project().bpm, 160.0);
    app.run_action(app.files.pending_action.clone().unwrap(), &ctx);
    assert!(app.files.pending_action.is_none());
    assert_eq!(app.session.project().bpm, 135.0);
    assert!(!app.session.unsaved());
}

fn click_labeled_button(ctx: &egui::Context, app: &mut MixJamApp, label: &str) {
    let output = ctx.run(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1440.0, 1000.0))),
            focused: true,
            ..Default::default()
        },
        |ctx| app.draw(ctx),
    );
    let update = output
        .platform_output
        .accesskit_update
        .expect("accesskit tree");
    let button = agent::nodes(&update)
        .into_iter()
        .find(|node| node.label == label)
        .unwrap_or_else(|| panic!("missing button {label}"));
    let center = Pos2::new(
        button.rect[0] + button.rect[2] * 0.5,
        button.rect[1] + button.rect[3] * 0.5,
    );
    frame(
        ctx,
        app,
        vec![
            egui::Event::PointerMoved(center),
            egui::Event::PointerButton {
                pos: center,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
            egui::Event::PointerButton {
                pos: center,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
}

#[test]
fn collapsed_sample_libraries_expands_for_player_find_samples_and_empty_edit_offer() {
    let folder = mixjam_techno::test_folder::TestFolder::new("mixjam-collapsed-libraries");
    let settings = folder.join("settings");
    let (ctx, mut app) = fixture();
    ctx.enable_accesskit();
    app.session = app.session.with_settings_root(settings);

    // 1. Empty-library startup offer after Edit expands a previously collapsed Options window.
    dialog::set_collapsed(&ctx, options::labels::WINDOW, true);
    app.session.enter_player().unwrap();
    app.show_player(&ctx);
    click_labeled_button(&ctx, &mut app, "Edit");
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while app.session.editor_loading() {
        assert!(std::time::Instant::now() < deadline);
        frame(&ctx, &mut app, vec![]);
        std::thread::sleep(Duration::from_millis(2));
    }
    frame(&ctx, &mut app, vec![]);
    assert!(app.sample_libraries_open());
    assert!(!dialog::is_collapsed(&ctx, options::labels::WINDOW));

    // 2. Find samples in Player expands a previously collapsed Options window onto Libraries.
    let origin = mixjam_techno::test_folder::TestFolder::new("mixjam-missing-find");
    let wav = origin.join("missing.wav");
    Pcm {
        sample_rate: 44_100,
        channels: 1,
        samples: vec![0.1; 4410],
    }
    .write_wav(&wav)
    .unwrap();
    let song = folder.join("missing.mixjam");
    let id = app.session.register_file(&wav, "Missing", 140.0).unwrap();
    app.session.place(id, 0, 0).unwrap();
    app.session.save(&song).unwrap();
    drop(origin);

    dialog::set_collapsed(&ctx, options::labels::WINDOW, true);
    app.session.enter_player().unwrap();
    app.show_player(&ctx);
    app.session.open(&song).unwrap();
    assert_eq!(app.session.missing_samples().len(), 1);

    click_labeled_button(&ctx, &mut app, "Find samples");
    assert!(!app.session.is_player_mode());
    assert!(app.sample_libraries_open());
    assert!(!dialog::is_collapsed(&ctx, options::labels::WINDOW));
}
