//! The record of the songs opened or saved most recently.
use super::*;

fn session() -> Session {
    Session::headless(Arc::new(Library::empty()), Project::default()).unwrap()
}

fn names(session: &Session) -> Vec<String> {
    session
        .recent_files()
        .iter()
        .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
        .collect()
}

#[test]
#[cfg(windows)]
fn player_playlist_unifies_windows_separators_across_add_open_and_remove() {
    let root = crate::test_folder::TestFolder::new("player-paths");
    let mut app = session().with_settings_root(root.join("settings"));
    let song = root.join("night.mixjam");
    app.save(&song).unwrap();
    app.enter_player().unwrap();
    let alternate = PathBuf::from(song.to_string_lossy().replace('\\', "/"));
    app.add_recent_files(std::slice::from_ref(&alternate))
        .unwrap();
    assert_eq!(app.recent_files().len(), 1);
    app.open(&song).unwrap();
    assert_eq!(app.recent_files().len(), 1);
    app.remove_recent_file(&alternate).unwrap();
    assert!(app.recent_files().is_empty());
}

#[test]
fn player_playlist_changes_merge_without_replacing_the_open_song() {
    let root = manual_fixture_dir();
    let mut first = session().with_settings_root(root.clone());
    let mut second = session().with_settings_root(root.clone());
    let playing = root.join("original.mixjam");
    first.save(&playing).unwrap();
    first.enter_player().unwrap();
    first.seek(32);
    let token = first.project_change_token();
    let added = [root.join("one.mix"), root.join("two.MIXJAM")];
    for path in &added {
        std::fs::write(path, b"List entries do not need a song decode").unwrap();
    }
    first.add_recent_files(&added).unwrap();
    assert_eq!(names(&first), ["one.mix", "two.MIXJAM", "original.mixjam"]);
    second.save(&root.join("other.mixjam")).unwrap();
    first.remove_recent_file(&root.join("ONE.MIX")).unwrap();
    assert_eq!(
        names(&first),
        ["other.mixjam", "two.MIXJAM", "original.mixjam"]
    );
    assert_eq!(
        crate::project_io::load_recent_files(&root),
        first.recent_files()
    );
    first.clear_recent_files().unwrap();
    assert!(first.recent_files().is_empty());
    assert!(added.iter().all(|path| path.is_file()));
    assert!(playing.is_file());
    assert_eq!(first.song_source(), Some(playing.as_path()));
    assert_eq!(first.cursor_tick(), 32);
    assert_eq!(first.project_change_token(), token);
    first.enter_editor().unwrap();
    assert!(first.recent_files().is_empty());
    first.enter_player().unwrap();
    assert!(first.recent_files().is_empty());
    assert_eq!(first.song_source(), Some(playing.as_path()));
    first.open(&playing).unwrap();
    assert_eq!(first.recent_files(), [playing]);
}

#[test]
fn restoring_the_record_puts_back_a_clear_and_keeps_songs_recorded_since() {
    let root = manual_fixture_dir();
    let mut session = session().with_settings_root(root.clone());
    for name in ["one.mixjam", "two.mixjam", "three.mixjam"] {
        session.save(&root.join(name)).unwrap();
    }
    let earlier = session.recent_files().to_vec();
    session.clear_recent_files().unwrap();
    session.save(&root.join("four.mixjam")).unwrap();
    session.restore_recent_files(&earlier).unwrap();
    assert_eq!(
        names(&session),
        ["four.mixjam", "three.mixjam", "two.mixjam", "one.mixjam"]
    );
    assert_eq!(
        crate::project_io::load_recent_files(&root),
        session.recent_files()
    );

    // A full earlier record loses its oldest song to the newer one.
    let mut full: Vec<_> = (0..crate::project_io::RECENT_FILES_LIMIT)
        .map(|n| root.join(format!("{n}.mixjam")))
        .collect();
    session.clear_recent_files().unwrap();
    session.save(&root.join("four.mixjam")).unwrap();
    session.restore_recent_files(&full).unwrap();
    assert_eq!(names(&session)[0], "four.mixjam");
    assert_eq!(
        session.recent_files().len(),
        crate::project_io::RECENT_FILES_LIMIT
    );
    full.truncate(crate::project_io::RECENT_FILES_LIMIT - 1);
    assert_eq!(session.recent_files()[1..], full);

    // Re-recording a song under alternate Windows case or verbatim prefix does not duplicate it on Undo.
    session.clear_recent_files().unwrap();
    let upper = root.join("ONE.MIXJAM");
    session.save(&upper).unwrap();
    session.restore_recent_files(&earlier).unwrap();
    assert_eq!(
        names(&session),
        ["three.mixjam", "two.mixjam", "one.mixjam"]
    );
    assert!(crate::project_io::same_recent_file(
        Path::new(r"\\?\C:\Songs\Night.mixjam"),
        Path::new("c:/songs/NIGHT.MIXJAM")
    ));
    assert!(crate::project_io::same_recent_file(
        Path::new(r"\\?\UNC\server\share\Night.mix"),
        Path::new(r"\\SERVER\SHARE\night.MIX")
    ));
}

#[test]
fn player_playlist_rejects_an_invalid_batch_and_preserves_a_failed_update() {
    let root = manual_fixture_dir();
    let mut first = session().with_settings_root(root.clone());
    let song = root.join("valid.mixjam");
    first.save(&song).unwrap();
    let before = first.recent_files().to_vec();
    let extra = root.join("extra.mix");
    std::fs::write(&extra, []).unwrap();
    for bad in [root.join("missing.mix"), root.join("recent-files.json")] {
        assert!(first.add_recent_files(&[extra.clone(), bad]).is_err());
        assert_eq!(first.recent_files(), before);
    }
    std::fs::remove_file(root.join("recent-files.json")).unwrap();
    std::fs::create_dir(root.join("recent-files.json")).unwrap();
    assert!(first.remove_recent_file(&song).is_err());
    assert!(first.add_recent_files(&[extra]).is_err());
    assert_eq!(first.recent_files(), before);
}

#[test]
fn opening_songs_records_the_latest_ten_for_the_next_session() {
    let root = manual_fixture_dir();
    let mut session = session().with_settings_root(root.clone());
    let paths: Vec<_> = (0..12).map(|n| root.join(format!("{n}.mixjam"))).collect();
    // The files come from a session that writes no record.
    let mut writer = self::session();
    for path in &paths {
        writer.save(path).unwrap();
    }
    for path in &paths {
        session.open(path).unwrap();
    }
    let newest: Vec<_> = (2..12).rev().map(|n| format!("{n}.mixjam")).collect();
    assert_eq!(names(&session), newest);

    // A song opened again moves to the top and is listed once.
    session.open(&paths[5]).unwrap();
    assert_eq!(names(&session).len(), 10);
    assert_eq!(names(&session)[..2], ["5.mixjam", "11.mixjam"]);

    let next = self::session().with_settings_root(root.clone());
    assert_eq!(next.recent_files(), session.recent_files());

    session.clear_recent_files().unwrap();
    assert!(session.recent_files().is_empty());
    let next = self::session().with_settings_root(root.clone());
    assert!(next.recent_files().is_empty());
    assert!(paths[5].is_file());
}

#[test]
fn save_and_save_as_record_the_song() {
    let root = manual_fixture_dir();
    let mut session = session().with_settings_root(root.clone());
    session.save(&root.join("first.mixjam")).unwrap();
    session.save(&root.join("second.mixjam")).unwrap();
    assert_eq!(names(&session), ["second.mixjam", "first.mixjam"]);

    // Save again moves the song to the top and lists it once.
    session.save(&root.join("first.mixjam")).unwrap();
    assert_eq!(names(&session), ["first.mixjam", "second.mixjam"]);
    let next = self::session().with_settings_root(root.clone());
    assert_eq!(next.recent_files(), session.recent_files());

    // A save that fails records nothing.
    let unreachable = root.join("absent folder").join("third.mixjam");
    assert!(session.save(&unreachable).is_err());
    assert_eq!(names(&session), ["first.mixjam", "second.mixjam"]);
}

#[test]
fn a_failed_open_leaves_the_record() {
    let root = manual_fixture_dir();
    let mut session = session().with_settings_root(root.clone());
    let broken = root.join("broken.mixjam");
    std::fs::write(&broken, b"not a song").unwrap();
    assert!(session.open(&broken).is_err());
    assert!(session.open(&root.join("absent.mix")).is_err());
    assert!(session.recent_files().is_empty());
}

#[test]
fn asynchronous_open_discards_a_result_after_the_project_changes() {
    let root = manual_fixture_dir();
    let song = root.join("replacement.json");
    Project {
        title: "Replacement".into(),
        ..Project::default()
    }
    .save(&song)
    .unwrap();

    let mut session = session();
    // Exercise the GUI's background-open path without requiring an audio device.
    session.prepares_ahead = true;
    assert!(!session.start_open(&song).unwrap());
    session.edit(EditCommand::SetTempo(160.0)).unwrap();

    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    while session.is_opening_song() && std::time::Instant::now() < deadline {
        session.poll();
        std::thread::sleep(std::time::Duration::from_millis(1));
    }

    assert!(!session.is_opening_song(), "open worker did not finish");
    assert_eq!(session.project().title, crate::engine::DEFAULT_TITLE);
    assert_eq!(session.project().bpm, 160.0);
    assert_eq!(session.take_opened_song(), None);
    let (notice, error) = session.take_notice().unwrap();
    assert!(error && notice.contains("current mix changed"), "{notice}");
}

#[test]
fn asynchronous_open_discards_a_result_after_library_replacement() {
    let root = manual_fixture_dir();
    let song = root.join("replacement.json");
    Project {
        title: "Replacement".into(),
        ..Project::default()
    }
    .save(&song)
    .unwrap();

    let mut session = session();
    session.prepares_ahead = true;
    let token = session.project_change_token();
    assert!(!session.start_open(&song).unwrap());
    session.set_library(Library::empty());
    assert_eq!(session.project_change_token(), token);

    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    while session.is_opening_song() && std::time::Instant::now() < deadline {
        session.poll();
        std::thread::sleep(std::time::Duration::from_millis(1));
    }

    assert!(!session.is_opening_song(), "open worker did not finish");
    assert_eq!(session.project().title, crate::engine::DEFAULT_TITLE);
    assert_eq!(session.take_opened_song(), None);
    let (notice, error) = session.take_notice().unwrap();
    assert!(error && notice.contains("current mix changed"), "{notice}");
}

#[test]
fn only_song_files_are_recorded_and_file_name_case_is_one_song() {
    let root = manual_fixture_dir();
    let mut session = session().with_settings_root(root.clone());
    session.record_recent_file(&root.join("project.json"));
    session.record_recent_file(&root.join("take.wav"));
    session.record_recent_file(&root.join("old.mix"));
    session.record_recent_file(&root.join("new.MixJam"));
    session.record_recent_file(&root.join("OLD.MIX"));
    assert_eq!(names(&session), ["OLD.MIX", "new.MixJam"]);

    session.record_recent_file(Path::new("relative.mix"));
    assert!(session.recent_files()[0].is_absolute());
}

#[test]
fn a_headless_session_never_writes_the_record() {
    let root = manual_fixture_dir();
    let song = root.join("song.mixjam");
    let mut session = session();
    session.save(&song).unwrap();
    session.open(&song).unwrap();
    assert_eq!(names(&session), ["song.mixjam"]);
    assert!(
        !crate::project_io::data_root()
            .join("recent-files.json")
            .exists()
    );
}

#[test]
fn an_unreadable_record_is_empty() {
    let root = manual_fixture_dir();
    std::fs::write(root.join("recent-files.json"), b"{ not a list").unwrap();
    assert!(
        session()
            .with_settings_root(root.clone())
            .recent_files()
            .is_empty()
    );
}

#[test]
fn a_failed_clear_keeps_the_recent_list_available_for_retry() {
    let root = manual_fixture_dir();
    let mut session = session().with_settings_root(root.clone());
    let song = root.join("song.mixjam");
    session.save(&song).unwrap();
    let before = session.recent_files().to_vec();

    // A directory at the record path makes the atomic replacement fail.
    std::fs::remove_file(root.join("recent-files.json")).unwrap();
    std::fs::create_dir(root.join("recent-files.json")).unwrap();
    assert!(session.clear_recent_files().is_err());
    assert_eq!(session.recent_files(), before);
}

#[test]
fn separate_sessions_merge_recent_files_without_resurrecting_a_cleared_list() {
    let root = manual_fixture_dir();
    let mut first = session().with_settings_root(root.clone());
    let mut second = session().with_settings_root(root.clone());

    first.save(&root.join("first.mixjam")).unwrap();
    second.save(&root.join("second.mixjam")).unwrap();
    assert_eq!(names(&second), ["second.mixjam", "first.mixjam"]);

    second.clear_recent_files().unwrap();
    first.save(&root.join("third.mixjam")).unwrap();
    assert_eq!(names(&first), ["third.mixjam"]);
    assert_eq!(
        crate::project_io::load_recent_files(&root),
        first.recent_files()
    );
}
