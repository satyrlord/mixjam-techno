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
