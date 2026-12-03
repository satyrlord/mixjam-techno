//! The Recent files button of the status bar and its list.
use super::*;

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
fn the_command_list_offers_recent_files() {
    let commands: Vec<_> = commands::matching("recent");
    assert_eq!(commands, [commands::Command::RecentFiles]);
    assert_eq!(commands[0].group(), "File");
    assert_eq!(commands[0].shortcut(), Some("Ctrl+Shift+O"));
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
