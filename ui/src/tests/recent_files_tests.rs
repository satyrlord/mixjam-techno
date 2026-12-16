//! The Recent files button of the status bar and its list.
use super::*;

#[test]
fn player_deck_and_spectrum_grow_while_transport_keys_stay_aligned() {
    let (ctx, mut app, _root, _) = two_songs();
    click_named(&ctx, &mut app, "Player");
    let mut previous = Vec2::ZERO;
    for size in [
        PLAYER_SIZE.into(),
        Vec2::new(960.0, 720.0),
        Vec2::new(1440.0, 1000.0),
    ] {
        let output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
        let view = screen(&output);
        let seek = view.node("Seek").rect();
        let plot = view.node("Live frequency spectrum, 20 Hz to 16 kHz").rect();
        assert!(seek.width() >= size.x - 42.0);
        assert!(plot.right() >= size.x - 20.0 && plot.bottom() >= size.y - 20.0);
        assert!(plot.left() <= 448.0 && plot.width() > previous.x && plot.height() > previous.y);
        previous = plot.size();
        let play = view.node("Play / pause (Space)").rect();
        assert_eq!(play.size(), Vec2::splat(42.0));
        for label in ["Back one bar (Left arrow)", "Forward one bar (Right arrow)"] {
            let key = view.node(label).rect();
            assert_eq!(key.center().y, play.center().y);
            assert!(view.within(key).shows("1 bar"));
        }
        let volume = view.node("Limiter gain").rect();
        assert!(volume.left() > view.node("Next song (Page Down)").rect().right());
        assert!(volume.width() >= 80.0 && volume.width() < 400.0);
        assert!(view.text("+0.0 dB").rect().right() <= size.x - 10.0);
        assert!(view.shows("second"));
        assert!(!view.shows("File  second.mixjam"));
    }
}

#[test]
fn player_shows_the_source_file_when_the_project_title_differs() {
    let (ctx, mut app, root, [_, original]) = two_songs();
    let renamed = root.join("Final.mixjam");
    std::fs::copy(original, &renamed).unwrap();
    app.session.open(&renamed).unwrap();
    let output = click_named(&ctx, &mut app, "Player");
    let view = screen(&output);
    assert!(view.shows("second"));
    assert!(view.shows("File  Final.mixjam"));
}

#[test]
fn displaying_saved_limiter_gain_does_not_round_it_into_an_edit() {
    let (ctx, mut app, _root, [_, path]) = two_songs();
    let mut chain = app.session.project().master;
    chain.bypass = true;
    chain.limiter.gain = -7.34;
    app.session.edit(EditCommand::SetMaster(chain)).unwrap();
    app.session.save(&path).unwrap();
    click_named(&ctx, &mut app, "Player");
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert_eq!(app.session.limiter_gain_db(), -7.34);
    click_named(&ctx, &mut app, "Edit");
    assert_eq!(app.session.project().master, chain);
    assert!(!app.session.unsaved());
}

#[test]
fn player_gain_becomes_one_edit_on_the_existing_limiter() {
    let (ctx, mut app, _root, _) = two_songs();
    click_named(&ctx, &mut app, "Player");
    app.session.seek(63);
    let output = press(&ctx, &mut app, egui::Key::ArrowDown, egui::Modifiers::NONE);
    let (_, gain) = accessible_node(&output, "Limiter gain");
    assert_eq!(gain.min_numeric_value(), Some(-60.0));
    assert_eq!(gain.max_numeric_value(), Some(12.0));
    assert_eq!(app.session.limiter_gain_db(), -1.0);
    focus_control(&ctx, &mut app, &output, "Limiter gain");
    press(&ctx, &mut app, egui::Key::ArrowUp, egui::Modifiers::NONE);
    assert_eq!(app.session.limiter_gain_db(), 0.0);
    press(&ctx, &mut app, egui::Key::ArrowDown, egui::Modifiers::NONE);
    assert_eq!(app.session.limiter_gain_db(), -1.0);
    app.session.set_player_gain_db(-60.0);
    let output = press(&ctx, &mut app, egui::Key::ArrowDown, egui::Modifiers::NONE);
    assert!(screen(&output).shows("Mute"));
    app.session.set_player_gain_db(-8.5);
    assert!(!app.session.unsaved());
    click_named(&ctx, &mut app, "Edit");
    assert_eq!(app.session.cursor_tick(), 63);
    assert_eq!(app.session.project().master.limiter.gain, -8.5);
    assert!(app.session.unsaved());
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert!(screen(&output).find("Monitor volume").is_none());
    assert!(app.session.history_step(false).unwrap());
    assert_eq!(app.session.project().master.limiter.gain, 0.0);
    assert!(!app.session.has_history_step(false));
}

#[test]
fn player_restores_its_size_after_editing() {
    let (ctx, mut app, _root, _) = two_songs();
    click_named(&ctx, &mut app, "Player");
    let size = Vec2::new(1072.0, 682.0);
    let output = frame_at_size(&ctx, &mut app, vec![], egui::Modifiers::NONE, size);
    let edit = screen(&output).node("Edit").id();
    let click = egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
        action: egui::accesskit::Action::Click,
        target: edit,
        data: None,
    });
    frame_at_size(&ctx, &mut app, vec![click], egui::Modifiers::NONE, size);
    assert!(!app.session.is_player_mode());
    let output = ctx.run(egui::RawInput::default(), |ctx| app.return_to_player(ctx));
    let commands = &output.viewport_output[&egui::ViewportId::ROOT].commands;
    assert!(
        commands
            .iter()
            .any(|cmd| matches!(cmd, egui::ViewportCommand::InnerSize(s) if *s == size))
    );
}

fn wait_for_row(ctx: &egui::Context, app: &mut MixJamApp, path: &Path) -> egui::FullOutput {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        let output = frame(ctx, app, vec![], egui::Modifiers::NONE);
        if screen(&output).find_node(&row(path)).is_some() {
            return output;
        }
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

fn selected(output: &egui::FullOutput, path: &Path) -> bool {
    screen(output)
        .node(&row(path))
        .node()
        .is_selected()
        .unwrap()
}

#[test]
fn player_playlist_selects_once_and_only_opens_on_a_double_click_of_the_same_row() {
    let (ctx, mut app, _root, [first, second]) = two_songs();
    click_named(&ctx, &mut app, "Player");
    let output = wait_for_row(&ctx, &mut app, &first);
    let at = |path: &Path| screen(&output).node(&row(path)).rect().center();
    let before = app.session.recent_files().to_vec();
    app.session.seek(63);
    click(&ctx, &mut app, at(&second), egui::Modifiers::NONE);
    click(&ctx, &mut app, at(&first), egui::Modifiers::NONE);
    let shown = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert!(selected(&shown, &first));
    assert!(!selected(&shown, &second));
    assert_eq!(app.session.cursor_tick(), 63);
    assert_eq!(app.session.recent_files(), before);
    assert_eq!(app.session.song_source(), Some(second.as_path()));
    click(&ctx, &mut app, at(&first), egui::Modifiers::NONE);
    assert_eq!(app.session.song_source(), Some(first.as_path()));
    assert_eq!(app.session.cursor_tick(), 0);
    assert!(!app.session.wants_playback());
}

#[test]
fn player_double_click_requests_play_and_restarts_the_same_song_without_reopening() {
    let (ctx, mut app, root, [first, second]) = two_songs();
    let wav = root.join("beat.wav");
    Pcm {
        sample_rate: 44_100,
        channels: 1,
        samples: vec![0.1; 44100],
    }
    .write_wav(&wav)
    .unwrap();
    let id = app.session.register_file(&wav, "Drum", 140.0).unwrap();
    app.session.place(id, 0, 0).unwrap();
    app.session.save(&first).unwrap();
    app.session.open(&second).unwrap();
    click_named(&ctx, &mut app, "Player");
    let output = wait_for_row(&ctx, &mut app, &first);
    let at = screen(&output).node(&row(&first)).rect().center();
    let double_click = |app: &mut MixJamApp| {
        click(&ctx, app, at, egui::Modifiers::NONE);
        click(&ctx, app, at, egui::Modifiers::NONE);
        // A headless fixture reports the playback request without opening a device.
        assert!(
            app.status.contains("Audio output is unavailable"),
            "{}",
            app.status
        );
        assert_eq!(app.session.cursor_tick(), 0);
    };
    double_click(&mut app);
    assert_eq!(app.session.song_source(), Some(first.as_path()));
    let catalog = app.session.catalog_revision();
    let token = app.session.project_change_token();
    app.session.seek(63);
    app.message("Paused.");
    std::fs::write(&first, b"Reopening this file would fail.").unwrap();
    double_click(&mut app);
    assert_eq!(app.session.catalog_revision(), catalog);
    assert_eq!(app.session.project_change_token(), token);
}

#[test]
fn enter_opens_a_keyboard_focused_player_row() {
    let (ctx, mut app, _root, [first, second]) = two_songs();
    click_named(&ctx, &mut app, "Player");
    let output = wait_for_row(&ctx, &mut app, &first);
    focus_control(&ctx, &mut app, &output, &row(&first));
    assert_eq!(app.session.song_source(), Some(second.as_path()));
    press(&ctx, &mut app, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(app.session.song_source(), Some(first.as_path()));
}

#[test]
fn player_playlist_controls_leave_the_loaded_song_alone() {
    let (ctx, mut app, _root, [first, second]) = two_songs();
    click_named(&ctx, &mut app, "Player");
    let output = wait_for_row(&ctx, &mut app, &first);
    assert!(!selected(&output, &second));
    let status = app.status.clone();
    let before = app.session.recent_files().to_vec();
    click_named(&ctx, &mut app, "Remove");
    assert_eq!(app.session.recent_files(), before);
    assert_eq!(app.status, status);
    let output = click_named(&ctx, &mut app, &row(&first));
    assert!(selected(&output, &first));
    click_named(&ctx, &mut app, "Remove");
    assert_eq!(app.session.recent_files(), std::slice::from_ref(&second));
    click_named(&ctx, &mut app, "Remove");
    assert_eq!(app.session.recent_files(), std::slice::from_ref(&second));
    click_named(&ctx, &mut app, "Undo");
    assert_eq!(app.session.recent_files(), before);
    click_named(&ctx, &mut app, &row(&second));
    click_named(&ctx, &mut app, "Remove");
    assert_eq!(app.session.recent_files(), std::slice::from_ref(&first));
    assert_eq!(app.session.song_source(), Some(second.as_path()));
    assert!(first.is_file() && second.is_file());
    click_named(&ctx, &mut app, "Clear");
    assert!(app.session.recent_files().is_empty());
    app.finish_path(FileRequest::Song(SongFile::AddRecent), Some(first.clone()));
    assert_eq!(app.session.recent_files(), [first]);
    assert_eq!(app.session.song_source(), Some(second.as_path()));
    assert!(!app.session.unsaved());
}

#[test]
fn player_song_keys_follow_its_rows_and_undo_puts_back_a_clear() {
    let (ctx, mut app, _root, [first, second]) = two_songs();
    click_named(&ctx, &mut app, "Player");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while app.player.songs() != [second.clone(), first.clone()] {
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(5));
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    }
    // The song has no clips, so the keys stand in for the disabled transport.
    // Opening the next song moves it to the top of the record, but the rows
    // stay, so Previous returns to the song before it.
    press(&ctx, &mut app, egui::Key::PageDown, egui::Modifiers::NONE);
    assert_eq!(app.session.song_source(), Some(first.as_path()));
    assert_eq!(app.session.recent_files(), [first.clone(), second.clone()]);
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert_eq!(app.player.songs()[0], second);
    press(&ctx, &mut app, egui::Key::PageUp, egui::Modifiers::NONE);
    assert_eq!(app.session.song_source(), Some(second.as_path()));

    let before = app.session.recent_files().to_vec();
    click_named(&ctx, &mut app, "Clear");
    assert!(app.session.recent_files().is_empty());
    press(&ctx, &mut app, egui::Key::Z, egui::Modifiers::COMMAND);
    assert_eq!(app.session.recent_files(), before);
    press(&ctx, &mut app, egui::Key::Z, egui::Modifiers::COMMAND);
    assert_eq!(app.session.recent_files(), before, "Undo runs once.");
}

#[test]
fn player_opens_the_next_row_when_a_song_ends_and_stops_after_the_last() {
    let (ctx, mut app, _root, [first, second]) = two_songs();
    click_named(&ctx, &mut app, "Player");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while app.player.songs() != [second.clone(), first.clone()] {
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(5));
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    }
    app.session.end_song_fixture();
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert_eq!(app.session.song_source(), Some(first.as_path()));
    // The last row has no song after it: the Player stays on it.
    app.session.end_song_fixture();
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert_eq!(app.session.song_source(), Some(first.as_path()));
    assert!(!app.session.take_song_end(), "The end is taken once.");
}

#[test]
fn player_save_before_return_keeps_the_saved_song_and_cannot_edit_it() {
    let (ctx, mut app, _root, [_, path]) = two_songs();
    app.session.seek(63);
    app.session.edit(EditCommand::SetTempo(160.0)).unwrap();
    click_named(&ctx, &mut app, "Player");
    click_named(&ctx, &mut app, "Cancel");
    assert_eq!(app.session.cursor_tick(), 63);
    assert!(app.session.unsaved());
    click_named(&ctx, &mut app, "Player");
    click_named(&ctx, &mut app, "Save changes");
    assert!(app.session.is_player_mode());
    assert_eq!(app.session.cursor_tick(), 63);
    assert_eq!(app.session.song_source(), Some(path.as_path()));
    assert_eq!(app.session.project().bpm, 160.0);
    assert!(!app.session.unsaved());
    press(&ctx, &mut app, egui::Key::N, egui::Modifiers::COMMAND);
    assert_eq!(app.session.song_source(), Some(path.as_path()));
    click_named(&ctx, &mut app, "Edit");
    assert_eq!(app.session.file(), Some(path.as_path()));
    assert_eq!(app.session.project().bpm, 160.0);
}

#[test]
fn player_discard_keeps_position_and_reports_a_missing_file_in_the_editor() {
    let (ctx, mut app, root, [_, path]) = two_songs();
    app.session.seek(52);
    app.session.edit(EditCommand::SetTempo(160.0)).unwrap();
    let moved = root.join("moved.mixjam");
    std::fs::rename(&path, &moved).unwrap();
    click_named(&ctx, &mut app, "Player");
    click_named(&ctx, &mut app, "Discard changes");
    assert!(app.status_error && app.session.unsaved());
    assert!(!app.session.is_player_mode());
    std::fs::rename(moved, path).unwrap();
    click_named(&ctx, &mut app, "Player");
    click_named(&ctx, &mut app, "Discard changes");
    assert!(app.session.is_player_mode());
    assert_eq!(app.session.cursor_tick(), 52);
    assert!(!app.session.unsaved());
}

#[test]
fn player_return_prompts_before_discard_and_edit_opens_an_empty_editor() {
    let (ctx, mut app, _root) = isolated_fixture();
    app.session.edit(EditCommand::SetTempo(160.0)).unwrap();
    click_named(&ctx, &mut app, "Player");
    assert_eq!(app.blocking_modal(&ctx), Some("Save your changes?"));
    click_named(&ctx, &mut app, "Cancel");
    assert!(!app.session.is_player_mode());
    assert!(app.session.unsaved());
    click_named(&ctx, &mut app, "Player");
    click_named(&ctx, &mut app, "Discard changes");
    assert!(app.session.is_player_mode());
    assert!(!app.session.unsaved());
    assert!(app.session.song_source().is_none());
    press(&ctx, &mut app, egui::Key::S, egui::Modifiers::COMMAND);
    assert!(app.files.path_prompt.is_none());
    click_named(&ctx, &mut app, "Edit");
    assert!(!app.session.is_player_mode());
    assert!(app.session.project().clips.is_empty());
    super::libraries_tests::finish_scan(&ctx, &mut app);
    assert!(app.sample_libraries_open());
}

/// An isolated app that saved `first.mixjam` and then `second.mixjam`, which
/// stays open.
fn two_songs() -> (egui::Context, MixJamApp, TestFolder, [PathBuf; 2]) {
    let (ctx, mut app, root) = isolated_fixture();
    let paths = ["first.mixjam", "second.mixjam"].map(|name| root.join(name));
    for path in &paths {
        app.session.save(path).unwrap();
    }
    (ctx, app, root, paths)
}

fn row(path: &Path) -> String {
    format!(
        "{} in {}",
        path.file_name().unwrap().to_string_lossy(),
        display_paths(&path.parent().unwrap().to_string_lossy())
    )
}

fn shows_list(app: &MixJamApp, ctx: &egui::Context) -> bool {
    app.blocking_modal(ctx) == Some(recent_files::TITLE)
}

#[test]
fn the_status_button_and_the_shortcut_open_the_list() {
    let (ctx, mut app, _root) = isolated_fixture();
    let output = click_named(&ctx, &mut app, "Recent files");
    assert!(shows_list(&app, &ctx));
    screen(&output).label(recent_files::EMPTY);
    assert!(
        accessible_node(&output, recent_files::CLEAR)
            .1
            .is_disabled()
    );
    press(&ctx, &mut app, egui::Key::Escape, egui::Modifiers::NONE);
    assert!(!shows_list(&app, &ctx));

    let modifiers = egui::Modifiers::COMMAND | egui::Modifiers::SHIFT;
    let shortcut = vec![key_event(egui::Key::O, modifiers)];
    frame(&ctx, &mut app, shortcut, modifiers);
    assert!(shows_list(&app, &ctx));
    assert!(app.files.path_prompt.is_none(), "Ctrl+Shift+O is not Open.");
    click_named(&ctx, &mut app, "Cancel");
    assert!(!shows_list(&app, &ctx));
}

#[test]
fn the_status_button_expands_a_collapsed_list_and_refreshes_it() {
    let (ctx, mut app, root, _) = two_songs();
    click_named(&ctx, &mut app, "Recent files");
    click_named(&ctx, &mut app, "Collapse Recent files");
    assert!(dialog::is_collapsed(&ctx, recent_files::TITLE));
    assert!(!shows_list(&app, &ctx));
    let third = root.join("third.mixjam");
    app.session.save(&third).unwrap();

    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let button = screen(&output)
        .nodes()
        .find(|node| {
            node.role() == egui::accesskit::Role::Button
                && node.node().label() == Some("Recent files")
        })
        .unwrap()
        .rect();
    click(&ctx, &mut app, button.center(), egui::Modifiers::NONE);
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert!(shows_list(&app, &ctx));
    assert!(!dialog::is_collapsed(&ctx, recent_files::TITLE));
    screen(&output).node(&row(&third));
}

#[test]
fn a_row_opens_its_song_and_moves_it_to_the_top() {
    let (ctx, mut app, _root, [first, second]) = two_songs();
    let output = click_named(&ctx, &mut app, "Recent files");
    let top = accessible_node(&output, &row(&second)).0;
    let rows = screen(&output);
    assert!(
        rows.node(&row(&second)).rect().bottom() <= rows.node(&row(&first)).rect().top(),
        "The newest song leads the list."
    );
    assert_ne!(top, accessible_node(&output, &row(&first)).0);

    click_named(&ctx, &mut app, &row(&first));
    assert!(!shows_list(&app, &ctx));
    assert_eq!(app.session.file(), Some(first.as_path()));
    assert_eq!(app.session.recent_files(), [first, second]);
}

#[test]
fn a_missing_song_cannot_be_chosen_and_the_list_can_be_cleared() {
    let (ctx, mut app, _root, [first, second]) = two_songs();
    std::fs::remove_file(&first).unwrap();
    let output = click_named(&ctx, &mut app, "Recent files");
    assert!(accessible_node(&output, &row(&first)).1.is_disabled());
    assert!(!accessible_node(&output, &row(&second)).1.is_disabled());

    let output = click_named(&ctx, &mut app, recent_files::CLEAR);
    assert!(shows_list(&app, &ctx));
    screen(&output).label(recent_files::EMPTY);
    assert!(app.session.recent_files().is_empty());
    assert!(second.is_file(), "Clearing the list keeps the files.");
}

#[test]
fn a_failed_clear_keeps_the_list_visible() {
    let (ctx, mut app, root, [first, second]) = two_songs();
    let record = root.join("recent-files.json");
    std::fs::remove_file(&record).unwrap();
    std::fs::create_dir(&record).unwrap();

    click_named(&ctx, &mut app, "Recent files");
    let output = click_named(&ctx, &mut app, recent_files::CLEAR);
    assert!(shows_list(&app, &ctx));
    screen(&output).node(&row(&first));
    screen(&output).node(&row(&second));
    assert_eq!(app.session.recent_files(), [second, first]);

    std::fs::remove_dir(&record).unwrap();
    let output = click_named(&ctx, &mut app, recent_files::CLEAR);
    screen(&output).label(recent_files::EMPTY);
    assert!(app.session.recent_files().is_empty());
}

#[test]
fn unsaved_work_is_confirmed_before_a_recent_song_opens() {
    let (ctx, mut app, _root, [first, second]) = two_songs();
    app.session.edit(EditCommand::SetTempo(180.0)).unwrap();
    click_named(&ctx, &mut app, "Recent files");
    click_named(&ctx, &mut app, &row(&first));
    assert_eq!(app.blocking_modal(&ctx), Some("Save your changes?"));
    assert_eq!(app.session.file(), Some(second.as_path()));
    click_named(&ctx, &mut app, "Discard changes");
    assert_eq!(app.session.file(), Some(first.as_path()));
}

#[test]
fn the_command_list_offers_recent_files_and_player() {
    let commands: Vec<_> = commands::matching("recent");
    assert_eq!(commands, [commands::Command::RecentFiles]);
    assert_eq!(commands[0].group(), "File");
    assert_eq!(commands[0].shortcut(), Some("Ctrl+Shift+O"));

    let player: Vec<_> = commands::matching("player");
    assert_eq!(player, [commands::Command::Player]);
    assert_eq!(player[0].group(), "Application");
    assert_eq!(player[0].name(), "Player");
}

#[test]
fn player_respects_tooltip_option_and_yields_escape_to_open_modals() {
    let (ctx, mut app, _root, [first, _]) = two_songs();
    let mut options = app.session.options().clone();
    options.show_tooltips = false;
    app.session
        .apply_options(options, app.session.options_revision(), false)
        .unwrap();
    click_named(&ctx, &mut app, "Player");
    wait_for_row(&ctx, &mut app, &first);
    assert_eq!(
        ctx.data(|data| data.get_temp::<bool>(egui::Id::new("show-hover-hints"))),
        Some(false)
    );
    click_named(&ctx, &mut app, &row(&first));
    app.files.path_prompt = Some(PathPrompt {
        request: FileRequest::Song(SongFile::Open),
        open_token: None,
        text: String::new(),
        error: None,
        focused: false,
    });
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert_eq!(app.blocking_modal(&ctx), Some("Choose path"));
    assert!(selected(&output, &first));
    press(&ctx, &mut app, egui::Key::Escape, egui::Modifiers::NONE);
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert!(app.files.path_prompt.is_none());
    assert!(selected(&output, &first));
    press(&ctx, &mut app, egui::Key::Escape, egui::Modifiers::NONE);
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert!(!selected(&output, &first));
}

#[test]
fn player_blocks_return_during_video_export_and_disables_header_during_prompt() {
    let (ctx, mut app, root, [first, second]) = two_songs();
    let wav = root.join("clip.wav");
    Pcm {
        sample_rate: 44_100,
        channels: 2,
        samples: vec![0.1; 8820],
    }
    .write_wav(&wav)
    .unwrap();
    app.start_video_export_with_exclusions(
        &ctx,
        mixjam_techno::application::VideoExportConfig {
            output: root.join("clip.mp4"),
            audio: Some(wav),
            width: 64,
            height: 64,
            fps: 30,
        },
        Some(0),
        0,
    )
    .unwrap();
    assert!(app.is_video_exporting());
    app.return_to_player(&ctx);
    assert!(!app.session.is_player_mode());
    assert!(app.status_error);
    app.cancel_video_export(&ctx);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while app.is_video_exporting() {
        assert!(std::time::Instant::now() < deadline);
        app.poll_video_export(&ctx);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }

    click_named(&ctx, &mut app, "Player");
    assert!(app.session.is_player_mode());
    // Next needs the asynchronous file-existence check to have supplied a row.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while app.next_song_path().is_none() {
        assert!(std::time::Instant::now() < deadline);
        frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    }
    app.files.path_prompt = Some(PathPrompt {
        request: FileRequest::Song(SongFile::Open),
        open_token: None,
        text: String::new(),
        error: None,
        focused: false,
    });
    dialog::set_collapsed(&ctx, "Choose path", true);
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert!(screen(&output).node("Load").node().is_disabled());
    assert!(screen(&output).node("Edit").node().is_disabled());
    app.player.set_resume(Some(second.clone()));
    app.next_song(&ctx);
    assert!(app.status_error);
    assert_eq!(app.player.resume(), Some(second.as_path()));
    let _ = first;
}

#[test]
fn recent_files_blocks_workspace_keys_above_a_collapsed_path_prompt() {
    let (ctx, mut app, _root) = isolated_fixture();
    app.files.path_prompt = Some(PathPrompt {
        request: FileRequest::Song(SongFile::Save),
        open_token: None,
        text: "draft.mixjam".into(),
        error: None,
        focused: false,
    });
    dialog::set_collapsed(&ctx, "Choose path", true);
    app.show_recent_files(&ctx);
    assert!(shows_list(&app, &ctx));
    press(&ctx, &mut app, egui::Key::N, egui::Modifiers::COMMAND);
    assert!(shows_list(&app, &ctx));
    assert!(dialog::is_collapsed(&ctx, "Choose path"));
}

#[test]
fn a_new_save_confirmation_takes_input_from_recent_files() {
    let (ctx, mut app, _root) = isolated_fixture();
    click_named(&ctx, &mut app, "Recent files");
    app.session.edit(EditCommand::SetTempo(180.0)).unwrap();
    app.request_action(PendingAction::Close, &ctx);
    frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    assert!(app.recent_files.is_none());
    assert_eq!(app.blocking_modal(&ctx), Some("Save your changes?"));
    click_named(&ctx, &mut app, "Cancel");
    assert!(app.session.unsaved());
}

#[test]
fn recent_rows_fit_a_resized_dialog() {
    let (ctx, mut app, _root, [first, _]) = two_songs();
    click_named(&ctx, &mut app, "Recent files");
    let before = dialog::window_rect(&ctx, recent_files::TITLE).unwrap();
    let grip = before.right_center() - Vec2::new(3.0, 0.0);
    drag(
        &ctx,
        &mut app,
        grip,
        grip - Vec2::new(160.0, 0.0),
        egui::Modifiers::NONE,
    );
    let output = frame(&ctx, &mut app, vec![], egui::Modifiers::NONE);
    let resized = dialog::window_rect(&ctx, recent_files::TITLE).unwrap();
    assert!(resized.width() < before.width() - 100.0);
    assert!(resized.contains_rect(screen(&output).node(&row(&first)).rect()));
    assert!(!has_control(&output, "Recent files horizontal scroll bar"));
}
