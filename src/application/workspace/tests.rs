use super::*;
use crate::{
    audio::{self, Pcm},
    engine::Project,
    test_folder::TestFolder,
};
use std::fs;

fn sample_folder() -> TestFolder {
    let root = TestFolder::new("mixjam-workspace");
    Pcm {
        sample_rate: 44_100,
        channels: 1,
        samples: vec![0.25; 4410],
    }
    .write_wav(&root.join("sample.wav"))
    .unwrap();
    root
}

#[test]
fn player_library_one_replacement_survives_editor_load() {
    let old = sample_folder();
    let second = sample_folder();
    let replacement = sample_folder();
    let settings = old.join("settings");
    let folders = [old.to_path_buf(), second.to_path_buf()];
    let sources = Sources {
        samples: &folders,
        ..Default::default()
    };
    let workspace = Workspace::load_in(sources, Startup::Player, &settings, |_| {}).unwrap();
    let mut session = headless_from_workspace(workspace, settings.clone());
    session
        .prepare_library_one_folder(replacement.to_path_buf(), 135.0)
        .unwrap();
    let (bpm, _) = session.enter_editor().unwrap();
    wait_for_scan(&mut session);
    let expected = [
        fs::canonicalize(&replacement).unwrap(),
        fs::canonicalize(&second).unwrap(),
    ];
    assert_eq!(session.library().wav_roots(), expected);
    let saved = project_io::load_wave_config_in(&settings).unwrap().unwrap();
    assert_eq!(saved.roots, expected);
    assert_eq!(bpm, 135.0);
}

#[test]
fn player_library_one_keeps_unreadable_settings() {
    let root = sample_folder();
    let settings = root.join("settings");
    fs::create_dir(&settings).unwrap();
    let path = settings.join("sample-folder.json");
    fs::write(&path, "invalid").unwrap();
    let workspace =
        Workspace::load_in(Sources::default(), Startup::Player, &settings, |_| {}).unwrap();
    let mut session = headless_from_workspace(workspace, settings);
    assert!(
        session
            .prepare_library_one_folder(root.to_path_buf(), 140.0)
            .is_err()
    );
    assert_eq!(fs::read(path).unwrap(), b"invalid");
}

#[test]
fn player_defers_saved_folders_and_explicit_providers() {
    let folder = sample_folder();
    let settings = folder.join("settings");
    let roots = [folder.to_path_buf()];
    project_io::save_wave_config_in(&settings, &roots, 125.0).unwrap();
    let missing = folder.join("unavailable");
    let workspace = Workspace::load_in(
        Sources {
            development_root: Some(&missing),
            ..Default::default()
        },
        Startup::Player,
        &settings,
        |warning| panic!("{warning}"),
    )
    .unwrap();
    assert!(workspace.is_player());
    assert_eq!(workspace.source_bpm(), 125.0);
    assert!(workspace.library.samples.is_empty());
    assert!(workspace.pending_folders.is_empty());
    assert_eq!(workspace.window.roots, [fs::canonicalize(&folder).unwrap()]);
    assert_eq!(workspace.window.development_root, Some(missing));
}

#[test]
fn player_loads_one_sample_then_edit_scans_and_return_reloads_the_saved_song() {
    let folder = sample_folder();
    let settings = folder.join("settings");
    let source = folder.join("sample.wav");
    let song = folder.join("song.mixjam");
    let other = sample_folder();
    Pcm {
        sample_rate: 44_100,
        channels: 1,
        samples: vec![-0.5; 4410],
    }
    .write_wav(&other.join("sample.wav"))
    .unwrap();
    let roots = [other.to_path_buf()];
    project_io::save_wave_config_in(&settings, &roots, 125.0).unwrap();
    let mut session = Session::headless(Arc::new(Library::empty()), Project::default())
        .unwrap()
        .with_settings_root(settings);
    let id = session.register_file(&source, "Sample", 140.0).unwrap();
    session.place(id, 3, 0).unwrap();
    session.save(&song).unwrap();
    let original = fs::read(&song).unwrap();
    session.enter_player().unwrap();
    assert_eq!(session.song_source(), Some(song.as_path()));
    assert!(session.wave_scan().is_none());
    assert!(!session.wants_playback());
    assert!(session.library().wav_roots().is_empty());
    assert_eq!(session.library().samples.len(), 1);
    assert!(session.save(&song).is_err());
    let change = || super::super::EditCommand::SetTempo(160.0);
    assert!(session.edit(change()).is_err());
    assert!(session.start_wave_scan(&roots, 140.0).is_err());
    session.set_player_gain_db(-12.0);
    let (bpm, errors) = session.enter_editor().unwrap();
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(bpm, 125.0);
    assert_eq!(session.limiter_gain_db(), -12.0);
    assert!(session.wave_scan().is_some());
    wait_for_scan(&mut session);
    assert_eq!(
        session.library().sample_by_id(id).unwrap().wav_path,
        Some(fs::canonicalize(&source).unwrap())
    );
    assert_eq!(session.project().clips.len(), 1);
    assert_eq!(session.file(), Some(song.as_path()));
    assert!(!session.library().wav_roots().is_empty());
    session.edit(change()).unwrap();
    session.enter_player().unwrap();
    assert!(!session.unsaved());
    assert_eq!(session.project().bpm, 140.0);
    assert_eq!(fs::read(&song).unwrap(), original);

    // The full library can disappear while Player still has the song.
    drop(other);
    session.enter_editor().unwrap();
    wait_for_scan(&mut session);
    assert_eq!(session.file(), Some(song.as_path()));
    assert_eq!(session.project().clips.len(), 1);
    assert!(session.project().missing_samples.is_empty());
}

fn wait_for_scan(session: &mut Session) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while session.wave_scan().is_some() {
        assert!(std::time::Instant::now() < deadline);
        session.poll();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

fn prepared_player(folder: &Path) -> Session {
    let settings = folder.join("settings");
    project_io::save_wave_config_in(&settings, &[folder.to_owned()], 140.0).unwrap();
    let mut session = Session::headless(Arc::new(Library::empty()), Project::default())
        .unwrap()
        .with_settings_root(settings);
    let id = session
        .register_file(&folder.join("sample.wav"), "Sample", 140.0)
        .unwrap();
    session.place(id, 1, 0).unwrap();
    session
        .edit(super::super::EditCommand::SetLoop(Some([0, 4])))
        .unwrap();
    session.save(&folder.join("mix.mixjam")).unwrap();
    session.enter_player().unwrap();
    session.seek(7);
    session.render = Some(Arc::new(
        audio::prepare_project(session.project(), &session.library).unwrap(),
    ));
    session.render_dirty = false;
    session
}

#[test]
fn player_gain_carries_to_edit_once_and_loading_replaces_the_preview() {
    let folder = sample_folder();
    let mut session = prepared_player(&folder);
    let original = folder.join("mix.mixjam");
    let bytes = fs::read(&original).unwrap();
    let token = session.project_change_token();
    session.set_player_gain_db(20.0);
    assert_eq!(session.limiter_gain_db(), 12.0);
    session.set_player_gain_db(-10.5);
    session.set_player_gain_db(f32::NAN);
    assert_eq!(session.limiter_gain_db(), -10.5);
    assert_eq!(session.project_change_token(), token);
    assert!(!session.unsaved() && !session.has_history_step(false));
    session.enter_editor().unwrap();
    wait_for_scan(&mut session);
    assert_eq!(session.project().master.limiter.gain, -10.5);
    assert!(session.unsaved());
    assert_eq!(fs::read(&original).unwrap(), bytes);
    assert!(session.history_step(false).unwrap());
    assert!(!session.has_history_step(false));
    assert_eq!(session.limiter_gain_db(), 0.0);
    assert!(session.history_step(true).unwrap());
    let saved = folder.join("quiet.mixjam");
    session.save(&saved).unwrap();
    session.enter_player().unwrap();
    assert_eq!(session.limiter_gain_db(), -10.5);
    session.set_player_gain_db(-60.0);
    session.open(&original).unwrap();
    assert_eq!(session.limiter_gain_db(), 0.0);
    session.open(&saved).unwrap();
    assert_eq!(session.limiter_gain_db(), -10.5);
    session.set_player_gain_db(3.0);
    session.set_player_gain_db(-10.5);
    session.enter_editor().unwrap();
    assert!(!session.unsaved() && !session.has_history_step(false));
}

#[test]
fn returning_an_unchanged_or_saved_song_keeps_the_device_and_drops_the_palette() {
    for save in [false, true] {
        let folder = sample_folder();
        let mut session = prepared_player(&folder);
        fs::copy(folder.join("sample.wav"), folder.join("other.wav")).unwrap();
        session.enter_editor().unwrap();
        wait_for_scan(&mut session);
        assert!(session.library().samples.len() > 1);
        if save {
            session
                .edit(super::super::EditCommand::SetTempo(160.0))
                .unwrap();
            session.save(&folder.join("renamed.mixjam")).unwrap();
            assert!(session.has_history_step(false));
        }
        let song = session.song_source().unwrap().to_owned();
        fs::rename(&song, folder.join("moved.mixjam")).unwrap();
        let mix = Arc::new(audio::prepare_project(session.project(), &session.library).unwrap());
        session.render = Some(mix.clone());
        session.render_dirty = false;
        session.wants_playback = true;
        session.prepares_ahead = true;
        let revision = session.revision;
        let epoch = session.master.compressor_epoch();
        let old_library = Arc::downgrade(&session.library);
        let id = session.project().clips[0].sample_id;
        session.sample_peaks(id);
        let map = session.sample_track_map();
        session.toggle_fx_solo(0);
        session.enter_player().unwrap();
        assert!(session.is_player_mode() && session.wants_playback());
        assert!(!session.is_opening_song());
        assert_eq!(session.song_source(), Some(song.as_path()));
        assert_eq!(session.file(), Some(song.as_path()));
        assert_eq!(session.cursor_tick(), 7);
        assert_eq!(session.limiter_gain_db(), 0.0);
        assert!(Arc::ptr_eq(&map, &session.sample_track_map()));
        assert_eq!(session.revision, revision);
        assert_eq!(session.master.compressor_epoch(), epoch);
        assert!(Arc::ptr_eq(&mix, session.render.as_ref().unwrap()));
        assert!(!session.fx_solo(0));
        assert!(!session.has_history_step(false));
        assert_eq!(session.library().samples.len(), 1);
        assert!(session.library().wav_roots().is_empty());
        assert_eq!(session.project().imported_samples.len(), 1);
        assert_eq!(session.library.read_pcm(id).unwrap().frames(), 4410);
        assert_eq!(session.project().bpm, if save { 160.0 } else { 140.0 });
        for worker in session.editor_workers.drain(..) {
            worker.join().unwrap();
        }
        assert!(old_library.upgrade().is_none());
    }
}

#[test]
fn async_discard_restores_the_saved_mix_at_the_paused_position_or_keeps_edits_on_error() {
    for missing in [false, true] {
        let folder = sample_folder();
        let mut session = prepared_player(&folder);
        session.enter_editor().unwrap();
        wait_for_scan(&mut session);
        session
            .edit(super::super::EditCommand::SetTempo(160.0))
            .unwrap();
        if missing {
            fs::rename(folder.join("mix.mixjam"), folder.join("moved.mixjam")).unwrap();
        }
        session.recorded_take = Some(Arc::new(Pcm {
            sample_rate: 44_100,
            channels: 1,
            samples: vec![0.1; 4410],
        }));
        session.prepares_ahead = true;
        session.enter_player().unwrap();
        assert!(!session.is_player_mode());
        assert!(session.is_opening_song());
        assert_eq!(session.project().bpm, 160.0);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while session.is_opening_song() {
            assert!(std::time::Instant::now() < deadline);
            session.poll();
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert_eq!(session.is_player_mode(), !missing);
        assert_eq!(session.unsaved(), missing);
        assert_eq!(session.has_recorded_take(), missing);
        assert_eq!(session.has_history_step(false), missing);
        assert_eq!(session.project().bpm, if missing { 160.0 } else { 140.0 });
        assert_eq!(session.cursor_tick(), 7);
        assert!(!session.wants_playback());
        if missing {
            assert!(session.take_notice().unwrap().1);
        }
    }
}

#[test]
fn failed_discard_cannot_open_an_earlier_request_queued_during_editor_setup() {
    let folder = sample_folder();
    let mut session = prepared_player(&folder);
    session.enter_editor().unwrap();
    session
        .edit(super::super::EditCommand::SetTempo(160.0))
        .unwrap();
    let other = folder.join("other.mixjam");
    fs::rename(folder.join("mix.mixjam"), &other).unwrap();
    session.open_after_scan(&other).unwrap();
    assert!(session.pending_open.is_some());
    session.prepares_ahead = true;
    session.enter_player().unwrap();
    assert!(session.pending_open.is_none());
    wait_for_scan(&mut session);
    assert!(session.unsaved() && !session.is_player_mode());
    assert!(!session.is_opening_song());
    assert_eq!(session.project().bpm, 160.0);
    assert_eq!(session.cursor_tick(), 7);
}

#[test]
fn edit_keeps_the_device_run_through_scan_and_background_resolution() {
    for cancel in [false, true] {
        let folder = sample_folder();
        let mut session = prepared_player(&folder);
        let catalog = session.catalog_revision;
        let epoch = session.master.compressor_epoch();
        let preview = session.preview_revision();
        session.prepares_ahead = true;
        session.wants_playback = true;
        // Poll only the workers. There is no physical device in this test.
        session.enter_editor().unwrap();
        assert_eq!(session.catalog_revision, catalog);
        assert_eq!(session.project().clips.len(), 1);
        assert_eq!(session.cursor_tick(), 7);
        assert!(session.wants_playback());
        if cancel {
            session.cancel_wave_scan();
        }
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while session.editor_loading() {
            assert!(std::time::Instant::now() < deadline);
            session.poll_wave_scan();
            session.poll_open_job();
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert_eq!(session.library().wav_roots().is_empty(), cancel);
        assert_eq!(session.catalog_revision, catalog + u64::from(!cancel));
        assert_eq!(session.render.is_some(), cancel);
        assert!(session.loading_state().is_none());
        assert!(session.requested_revision.is_none());
        assert_eq!(session.master.compressor_epoch(), epoch);
        assert_eq!(session.preview_revision(), preview);
        assert_eq!(session.cursor_tick(), 7);
        assert_eq!(session.limiter_gain_db(), 0.0);
        assert!(session.wants_playback());
        assert!(!session.unsaved());
        assert_eq!(session.take_opened_song(), None);
        assert_eq!(session.playback_loop(), None);
        session.pause();
        assert_eq!(session.playback_loop(), None);
        session.stop();
        assert_eq!(session.playback_loop(), Some([0, 4]));
    }
}

#[test]
fn edit_keeps_a_paused_position_when_the_source_changes() {
    let folder = sample_folder();
    let mut session = prepared_player(&folder);
    let epoch = session.master.compressor_epoch();
    Pcm {
        sample_rate: 44_100,
        channels: 1,
        // The size, sample count and catalog digest stay the same.
        samples: vec![0.4; 4410],
    }
    .write_wav(&folder.join("sample.wav"))
    .unwrap();
    session.enter_editor().unwrap();
    wait_for_scan(&mut session);
    assert!(
        session.render.is_none(),
        "Next Play must use the new source."
    );
    assert_eq!(session.cursor_tick(), 7);
    assert_eq!(session.master.compressor_epoch(), epoch);
    assert!(!session.wants_playback());
    assert_eq!(session.playback_loop(), None);
    session
        .edit(super::super::EditCommand::SetLoop(Some([0, 4])))
        .unwrap();
    assert_eq!(session.playback_loop(), Some([0, 4]));
    assert!(!session.unsaved());
}

#[test]
fn a_paused_player_run_at_home_stays_outside_the_saved_loop() {
    let folder = sample_folder();
    let mut session = prepared_player(&folder);
    session.wants_playback = true;
    session.pause();
    session.seek(0);
    session.enter_editor().unwrap();
    wait_for_scan(&mut session);
    assert_eq!(session.playback_loop(), None);
    session.enter_player().unwrap();
    session.enter_editor().unwrap();
    wait_for_scan(&mut session);
    assert_eq!(session.playback_loop(), None);
    session.stop();
    assert_eq!(session.playback_loop(), Some([0, 4]));
}

#[test]
fn edit_keeps_a_save_as_during_the_scan() {
    let folder = sample_folder();
    let mut session = prepared_player(&folder);
    session.enter_editor().unwrap();
    let saved = folder.join("new name.mixjam");
    session.save(&saved).unwrap();
    wait_for_scan(&mut session);
    assert_eq!(session.file(), Some(saved.as_path()));
    assert_eq!(session.song_source(), Some(saved.as_path()));
    assert_eq!(session.project().title, "new name");
    assert!(!session.unsaved());
    assert!(!session.library().wav_roots().is_empty());
}

#[test]
fn edit_scan_resolves_the_latest_project_without_losing_undo() {
    use super::super::EditCommand;
    let folder = sample_folder();
    let mut session = prepared_player(&folder);
    session.enter_editor().unwrap();
    assert!(session.editor_loading());
    assert!(session.loading_state().is_none());
    assert!(session.start_wave_scan(&[], 140.0).is_err());
    session.edit(EditCommand::SetTempo(160.0)).unwrap();
    // Wait until a snapshot is with the worker, then invalidate it.
    wait_for_resolution(&mut session);
    session.edit_discrete(EditCommand::SetTempo(180.0)).unwrap();
    wait_for_scan(&mut session);
    assert_eq!(session.project().bpm, 180.0);
    assert!(session.unsaved());
    assert!(!session.library().wav_roots().is_empty());
    assert!(session.history_step(false).unwrap());
    assert_eq!(session.project().bpm, 160.0);
    assert!(session.history_step(true).unwrap());
    assert_eq!(session.project().bpm, 180.0);
}

fn wait_for_resolution(session: &mut Session) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while session.editor_progress().unwrap().detail != "Resolving song samples…" {
        assert!(std::time::Instant::now() < deadline);
        session.poll();
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

#[test]
fn import_and_undo_during_loading_keep_their_ids_and_the_expanded_palette() {
    for undo_first in [false, true] {
        let folder = sample_folder();
        let extra = sample_folder();
        let palette_wav = folder.join("extra.wav");
        fs::copy(folder.join("sample.wav"), &palette_wav).unwrap();
        let mut session = prepared_player(&folder);
        session.enter_editor().unwrap();
        wait_for_resolution(&mut session);
        let id = session
            .register_file(&extra.join("sample.wav"), "User", 140.0)
            .unwrap();
        if undo_first {
            assert!(session.history_step(false).unwrap());
        }
        wait_for_scan(&mut session);
        let palette_wav = fs::canonicalize(palette_wav).unwrap();
        let palette_id = session
            .library()
            .samples
            .iter()
            .find(|sample| sample.wav_path.as_ref() == Some(&palette_wav))
            .unwrap()
            .id;
        assert_ne!(id, palette_id);
        assert_eq!(session.library().sample_by_id(id).is_none(), undo_first);
        assert!(session.history_step(undo_first).unwrap());
        assert_eq!(session.library().sample_by_id(id).is_some(), undo_first);
        assert!(session.library().sample_by_id(palette_id).is_some());
        assert!(session.history_step(!undo_first).unwrap());
        assert_eq!(session.library().sample_by_id(id).is_none(), undo_first);
    }
}

#[test]
fn cancelling_after_scan_does_not_publish_new_library_folders() {
    let folder = sample_folder();
    let replacement = sample_folder();
    let mut session = prepared_player(&folder);
    let path = session.settings_root.join("sample-folder.json");
    let original = fs::read(&path).unwrap();
    session.window.roots = vec![replacement.to_path_buf()];
    session.enter_editor().unwrap();
    wait_for_resolution(&mut session);
    session.cancel_wave_scan();
    assert_eq!(fs::read(path).unwrap(), original);
    assert!(session.library().wav_roots().is_empty());
}

#[test]
fn undoing_an_edit_keeps_audio_repaired_by_the_worker() {
    let folder = sample_folder();
    let mut session = prepared_player(&folder);
    let mut project = session.project().clone();
    let imported = project.imported_samples.pop().unwrap();
    project
        .missing_samples
        .push(crate::engine::MissingSample::external(
            &imported,
            256,
            "Moved".to_owned(),
        ));
    project.missing_samples[0].sample_rate = 22050;
    project.clips[0].offset_frames = 10;
    session.replace_project(project);
    session.enter_editor().unwrap();
    session
        .edit(super::super::EditCommand::SetTempo(160.0))
        .unwrap();
    wait_for_scan(&mut session);
    assert!(session.project().missing_samples.is_empty());
    let offset = session.project().clips[0].offset_frames;
    assert!(session.history_step(false).unwrap());
    assert!(session.project().missing_samples.is_empty());
    assert_eq!(session.project().clips[0].offset_frames, offset);
    assert_eq!(session.project().bpm, 140.0);
    session.project().validate().unwrap();
}

#[test]
fn cancelled_editor_open_does_not_replace_the_active_file_or_its_sources() {
    let folder = sample_folder();
    let mut session = prepared_player(&folder);
    let library = session.library.clone();
    session.enter_editor().unwrap();
    session
        .open_after_scan(&folder.join("queued.mixjam"))
        .unwrap();
    session.cancel_wave_scan();
    assert!(session.take_notice().unwrap().0.contains("queued.mixjam"));
    assert!(session.pending_open.is_none());
    session.poll();
    assert!(Arc::ptr_eq(&session.library, &library));
    assert_eq!(session.file(), Some(folder.join("mix.mixjam").as_path()));
    assert!(session.loading_state().is_none());
}

#[test]
fn returning_to_player_discards_an_in_flight_editor_result() {
    let folder = sample_folder();
    let mut session = prepared_player(&folder);
    session.enter_editor().unwrap();
    wait_for_resolution(&mut session);
    session.enter_player().unwrap();
    assert!(!session.editor_loading());
    assert!(session.wave_scan().is_none());
    session.poll();
    assert!(session.is_player_mode());
    assert!(session.library().wav_roots().is_empty());
    assert_eq!(session.library().samples.len(), 1);
}

#[test]
fn editor_queues_an_open_and_checks_for_intervening_edits() {
    for changed in [false, true] {
        let folder = sample_folder();
        let mut session = prepared_player(&folder);
        let path = folder.join("next.mixjam");
        fs::copy(folder.join("mix.mixjam"), &path).unwrap();
        session.enter_editor().unwrap();
        assert!(session.refresh_catalogs());
        session.open_after_scan(&path).unwrap();
        assert_ne!(session.song_source(), Some(path.as_path()));
        if changed {
            session
                .edit(super::super::EditCommand::SetTempo(160.0))
                .unwrap();
        }
        wait_for_scan(&mut session);
        assert_eq!(session.song_source() == Some(path.as_path()), !changed);
        assert_eq!(session.unsaved(), changed);
        assert_eq!(session.project().bpm, if changed { 160.0 } else { 140.0 });
    }
}

#[test]
fn failed_provider_replacement_keeps_scanned_samples() {
    let root = sample_folder();
    let mut library = Library::empty();
    library.import_wav_folder(&root, 140.0).unwrap();
    library
        .register_wav_product(
            Product::T2,
            &root,
            &[crate::catalog::WaveMetadata {
                native_id: 174,
                code: "sample".into(),
                label_key: crate::catalog::label_key("Sample"),
                group_name: "Wave".into(),
                bars: 1,
                source_bpm: 140.0,
                frame_count: 4410,
                pcm_digest: None,
            }],
        )
        .unwrap();
    let before = library.bindings().to_vec();
    assert!(replace_provider(&mut library, Product::T2, &root.join("missing")).is_err());
    assert_eq!(library.bindings(), before);
    assert!(library.sample_by_id(174).is_some());
}

#[test]
fn only_window_startup_uses_saved_folders_and_explicit_tempo_wins() {
    let folder = sample_folder();
    let settings = folder.join("settings");
    let samples = [folder.to_path_buf()];
    project_io::save_wave_config_in(&settings, &samples, 125.0).unwrap();
    let headless =
        Workspace::load_in(Sources::default(), Startup::Headless, &settings, |_| {}).unwrap();
    assert_eq!(headless.inspect().samples, 0);
    assert_eq!(headless.source_bpm(), SOURCE_BPM);

    let window = Startup::Window { defer_scan: true };
    let deferred = Workspace::load_in(Sources::default(), window, &settings, |_| {}).unwrap();
    assert_eq!(deferred.source_bpm(), 125.0);
    assert_eq!(deferred.inspect().samples, 0);
    assert_eq!(deferred.pending_folders.len(), 1);
    let capture = Workspace::load_in(
        Sources {
            source_bpm: Some(135.0),
            ..Default::default()
        },
        Startup::Window { defer_scan: false },
        &settings,
        |_| {},
    )
    .unwrap();
    assert_eq!(capture.source_bpm(), 135.0);
    assert!(capture.pending_folders.is_empty());
    assert_eq!(capture.inspect().samples, 1);
    assert_eq!(
        super::super::files::empty_project(&capture.library)
            .imported_samples
            .len(),
        1
    );
}

#[test]
fn invalid_source_tempo_and_excess_folders_fail_across_startup_modes() {
    let folder = sample_folder();
    let settings = folder.join("settings");
    let samples = [folder.to_path_buf()];
    for bad_bpm in [0.0, -120.0, f64::NAN, f64::INFINITY] {
        for (paths, startup) in [
            (&[][..], Startup::Headless),
            (&samples[..], Startup::Window { defer_scan: true }),
            (&samples[..], Startup::Window { defer_scan: false }),
        ] {
            let sources = Sources {
                samples: paths,
                source_bpm: Some(bad_bpm),
                ..Default::default()
            };
            let mut warnings = Vec::new();
            let result = Workspace::load_in(sources, startup, &settings, |w| warnings.push(w));
            assert_eq!(
                result.err().as_deref(),
                Some("The source tempo must be finite and positive.")
            );
            assert!(warnings.is_empty());
        }
    }
    let too_many: Vec<PathBuf> = (0..=MAX_LIBRARY_FOLDERS)
        .map(|index| folder.join(format!("lib-{index}")))
        .collect();
    let sources = Sources {
        samples: &too_many,
        ..Default::default()
    };
    assert!(
        Workspace::load_in(
            sources,
            Startup::Window { defer_scan: true },
            &settings,
            |_| {},
        )
        .is_err()
    );
}

fn write_packed_provider(root: &Path, archive: &str, count: usize) {
    let packed = crate::library::packed_folder(root);
    fs::create_dir_all(&packed).unwrap();
    let meta = b"Sound\r\n1\r\n\r\n\r\n\r\n\r\n\r\n";
    let mut record = b"tPxD".to_vec();
    record.push(meta.len() as u8);
    record.extend_from_slice(meta);
    record.push(b'T');
    record.extend(5_u32.to_le_bytes());
    record.extend([0, 0, 0]);
    let mut bytes = Vec::new();
    let mut index = String::from("[SAMPLES]\n");
    for id in 1..=count {
        let offset = bytes.len();
        bytes.extend_from_slice(&record);
        index.push_str(&format!(
            "{id}\n6\n\"WAVE{id}\"\n{offset}\n{}\n\"Sound {id}\"\n\"1\"\n1\n18\n\"\"\n0\n\"\"\n",
            record.len()
        ));
    }
    fs::write(packed.join(archive), bytes).unwrap();
    fs::write(packed.join(format!("{archive}.inf")), index).unwrap();
}

#[test]
fn window_restores_saved_providers_and_explicit_library_overrides_development_root() {
    let root = TestFolder::new("mixjam-workspace-providers");
    let settings = root.join("settings");
    let house = root.join("house");
    let dev_t2 = root.join("dev-t2");
    let cli_t2 = root.join("cli-t2");
    write_packed_provider(&house, "\x68ouse10", 1);
    write_packed_provider(&dev_t2, "\x72ave20", 1);
    write_packed_provider(&cli_t2, "\x72ave20", 2);
    project_io::save_library_config(
        &settings,
        &[LibraryBinding {
            product: Product::H1,
            root: house,
        }],
    )
    .unwrap();

    let headless =
        Workspace::load_in(Sources::default(), Startup::Headless, &settings, |_| {}).unwrap();
    assert!(headless.inspect().providers.is_empty());

    let restored = Workspace::load_in(
        Sources::default(),
        Startup::Window { defer_scan: true },
        &settings,
        |_| {},
    )
    .unwrap();
    assert_eq!(restored.inspect().providers, vec![(Product::H1, 1)]);

    let override_bindings = [LibraryBinding {
        product: Product::T2,
        root: cli_t2.clone(),
    }];
    let overridden = Workspace::load_in(
        Sources {
            development_root: Some(&dev_t2),
            providers: &override_bindings,
            ..Default::default()
        },
        Startup::Window { defer_scan: true },
        &settings,
        |_| {},
    )
    .unwrap();
    assert_eq!(
        overridden.inspect().providers,
        vec![(Product::H1, 1), (Product::T2, 2)]
    );
    assert_eq!(
        overridden.library.source_root(Product::T2),
        Some(fs::canonicalize(&cli_t2).unwrap().as_path())
    );

    fs::write(settings.join("libraries.json"), b"not-json").unwrap();
    let mut warnings = Vec::new();
    let broken = Workspace::load_in(
        Sources::default(),
        Startup::Window { defer_scan: true },
        &settings,
        |line| warnings.push(line),
    )
    .unwrap();
    assert!(broken.inspect().providers.is_empty());
    assert_eq!(warnings.len(), 1);
}

#[test]
fn folder_warnings_precede_a_later_fatal_provider_error() {
    let folder = sample_folder();
    let absent = folder.with_extension("absent");
    let samples = [absent.clone(), folder.to_path_buf()];
    let mut warnings = Vec::new();
    let sources = Sources {
        samples: &samples,
        development_root: Some(&absent),
        ..Default::default()
    };
    let result = Workspace::load(sources, Startup::Headless, |line| warnings.push(line));
    assert!(result.err().unwrap().contains("T2"));
    assert!(
        warnings
            .iter()
            .any(|message| message.contains(&absent.display().to_string()))
    );

    let missing = Sources {
        samples: &samples[..1],
        ..Default::default()
    };
    assert!(Workspace::load(missing, Startup::Headless, |_| {}).is_err());
    let window = Workspace::load(missing, Startup::Window { defer_scan: false }, |_| {}).unwrap();
    assert_eq!(window.inspect().samples, 0);
}

#[test]
fn conversion_and_render_use_the_resolved_library_without_interactive_state() {
    let folder = sample_folder();
    let source = folder.join("source.mixjam");
    let mut session = Session::headless(Arc::new(Library::empty()), Project::default())
        .unwrap()
        .with_settings_root(folder.join("settings"));
    let id = session
        .register_file(&folder.join("sample.wav"), "Sample", 140.0)
        .unwrap();
    session.place(id, 3, 0).unwrap();
    session.save(&source).unwrap();
    let workspace = Workspace::load(Sources::default(), Startup::Headless, |_| {}).unwrap();
    let output = folder.join("converted.mixjam");
    let report = workspace.convert(&source, &output).unwrap();
    assert_eq!((report.tracks, report.clips, report.bpm), (64, 1, 140.0));
    assert_eq!(workspace.inspect().samples, 0);
    let mix = folder.join("mix.wav");
    let stems = folder.join("stems");
    let rendered = workspace
        .render(&output, RenderTarget::Mix(&mix), |_| {})
        .unwrap();
    assert!(rendered.stems.is_none());
    let pcm = crate::audio::read_wav(&mix).unwrap();
    assert_eq!(pcm.sample_rate, super::super::MIX_SAMPLE_RATE);
    assert!(pcm.samples.iter().any(|v| *v != 0.0));
    let rendered = workspace
        .render(&output, RenderTarget::Stems(&stems), |_| {})
        .unwrap();
    assert_eq!(rendered.stems.unwrap().tracks, 1);
    assert_eq!(fs::read_dir(stems).unwrap().count(), 1);
    assert_eq!(workspace.inspect().samples, 0);
}

#[test]
fn silent_stems_are_distinct_from_an_ordinary_open_error() {
    let folder = TestFolder::new("mixjam-silent-stems");
    let song = folder.join("empty.mixjam");
    let workspace = Workspace::load(Sources::default(), Startup::Headless, |_| {}).unwrap();
    let stems = folder.join("stems");
    let render = || workspace.render(&song, RenderTarget::Stems(&stems), |_| {});
    assert!(matches!(render(), Err(RenderError::Failed(_))));
    let project = Project {
        import_notices: vec![crate::engine::ImportNotice {
            source_bpm: 142.0,
            target_bpm: 140.0,
        }],
        ..Project::default()
    };
    project_io::save(&project, &song).unwrap();
    let mut notices = Vec::new();
    let error = workspace
        .render(&song, RenderTarget::Stems(&stems), |notice| {
            assert!(!stems.exists(), "Notices precede the export");
            notices.push(notice.clone());
        })
        .unwrap_err();
    assert_eq!(notices, project.import_notices);
    assert_eq!(
        error,
        RenderError::NoTrackSounds(audio::NO_TRACK_SOUNDS.into())
    );
}

fn headless_from_workspace(workspace: Workspace, settings: PathBuf) -> Session {
    let project = super::super::files::empty_project(&workspace.library);
    let mut session = Session::headless(Arc::new(workspace.library), project)
        .unwrap()
        .with_settings_root(settings);
    session.window = workspace.window;
    session.prefer_providers(&workspace.explicit_providers);
    session
}

#[test]
fn window_startup_preserves_saved_folders_across_player_return_with_explicit_tempo() {
    let folder = sample_folder();
    let settings = folder.join("settings");
    let roots = [folder.to_path_buf()];
    project_io::save_wave_config_in(&settings, &roots, 125.0).unwrap();

    let origin = TestFolder::new("mixjam-relocated-origin");
    let source = origin.join("sample.wav");
    fs::copy(folder.join("sample.wav"), &source).unwrap();
    let song = folder.join("relocated.mixjam");
    let mut author = Session::headless(Arc::new(Library::empty()), Project::default())
        .unwrap()
        .with_settings_root(settings.clone());
    let id = author.register_file(&source, "Sample", 125.0).unwrap();
    author.place(id, 0, 0).unwrap();
    author.save(&song).unwrap();
    drop(origin);

    let workspace = Workspace::load_in(
        Sources {
            source_bpm: Some(135.0),
            ..Default::default()
        },
        Startup::Window { defer_scan: false },
        &settings,
        |warning| panic!("{warning}"),
    )
    .unwrap();
    assert_eq!(workspace.window.roots, [fs::canonicalize(&folder).unwrap()]);
    assert_eq!(workspace.window.source_bpm, Some(135.0));

    let mut session = headless_from_workspace(workspace, settings);
    session.enter_player().unwrap();
    session.open(&song).unwrap();
    assert!(session.missing_samples().is_empty());
    assert_eq!(session.library().samples.len(), 1);
}

#[test]
fn editor_load_syncs_window_folders_without_rewriting_matching_canonical_settings() {
    let folder = sample_folder();
    let settings = folder.join("settings");
    let canonical = fs::canonicalize(&folder).unwrap();
    let roots = [folder.to_path_buf()];
    project_io::save_wave_config_in(&settings, &roots, 125.0).unwrap();
    let config_path = settings.join("sample-folder.json");
    let compact = serde_json::to_vec(&project_io::WaveFolderConfig {
        roots: vec![canonical.clone()],
        source_bpm: 125.0,
    })
    .unwrap();
    fs::write(&config_path, &compact).unwrap();

    let non_canonical = folder.join(".");
    let workspace = Workspace::load_in(
        Sources {
            samples: std::slice::from_ref(&non_canonical),
            source_bpm: Some(125.0),
            ..Default::default()
        },
        Startup::Player,
        &settings,
        |warning| panic!("{warning}"),
    )
    .unwrap();
    let mut session = headless_from_workspace(workspace, settings);
    session.enter_editor().unwrap();
    wait_for_scan(&mut session);
    assert_eq!(fs::read(&config_path).unwrap(), compact);
    assert_eq!(
        session.window.roots.as_slice(),
        std::slice::from_ref(&canonical)
    );

    // A Player session started before folders were configured adopts folders
    // saved later and retains them on return to Player.
    let late_settings = folder.join("late-settings");
    let late_workspace =
        Workspace::load_in(Sources::default(), Startup::Player, &late_settings, |_| {}).unwrap();
    let mut late = headless_from_workspace(late_workspace, late_settings.clone());
    assert!(late.window.roots.is_empty());
    project_io::save_wave_config_in(&late_settings, &roots, 130.0).unwrap();
    let (bpm, _) = late.enter_editor().unwrap();
    assert_eq!(bpm, 130.0);
    assert_eq!(
        late.wave_scan().unwrap().roots.as_slice(),
        std::slice::from_ref(&canonical),
        "Editor setup must report restored scan folders immediately."
    );
    wait_for_scan(&mut late);
    assert_eq!(
        late.window.roots.as_slice(),
        std::slice::from_ref(&canonical)
    );
    late.enter_player().unwrap();
    assert_eq!(late.window.roots, [canonical]);
}

#[test]
fn deleting_clips_during_editor_load_prunes_conflicts_and_repairs_saved_providers_on_undo() {
    use super::super::EditCommand;

    // 1. Saved fallback provider on a missing native clip deleted during setup.
    let root = sample_folder();
    let settings = root.join("settings");
    let roots = [root.to_path_buf()];
    project_io::save_wave_config_in(&settings, &roots, 140.0).unwrap();
    let techno = root.join("techno");
    let moved_techno = root.join("techno-moved");
    write_packed_provider(&techno, "\x72ave20", 1);
    let t2_id = Product::T2.global_sample_id(1).unwrap();
    let native_song = root.join("native.mixjam");

    let mut author = Session::headless(Arc::new(Library::empty()), Project::default())
        .unwrap()
        .with_settings_root(settings.clone());
    author.add_library(Product::T2, &techno).unwrap();
    author.place(t2_id, 0, 0).unwrap();
    author.save(&native_song).unwrap();
    drop(author);
    let _ = fs::remove_file(settings.join("libraries.json"));
    fs::rename(&techno, &moved_techno).unwrap();

    let player_workspace =
        Workspace::load_in(Sources::default(), Startup::Player, &settings, |_| {}).unwrap();
    let mut session = headless_from_workspace(player_workspace, settings);
    session.open(&native_song).unwrap();
    assert_eq!(session.missing_samples().len(), 1);
    fs::rename(&moved_techno, &techno).unwrap();

    session.enter_editor().unwrap();
    let clip_id = session.project().clips[0].id;
    session
        .edit_discrete(EditCommand::DeleteClips(vec![clip_id]))
        .unwrap();
    wait_for_scan(&mut session);
    assert!(session.history_step(false).unwrap());
    assert_eq!(session.project().clips.len(), 1);
    assert!(session.missing_samples().is_empty());
    assert!(session.library().sample_by_id(t2_id).is_some());

    // 2. Sample conflicts discovered during setup propagate to matching undo
    // steps and prune cleanly from clip-free redo steps.
    let first = sample_folder();
    let second = sample_folder();
    Pcm {
        sample_rate: 44_100,
        channels: 1,
        samples: vec![-0.5; 4410],
    }
    .write_wav(&second.join("sample.wav"))
    .unwrap();
    let conflict_settings = first.join("conflict-settings");
    let gone = TestFolder::new("mixjam-conflict-origin");
    let gone_wav = gone.join("sample.wav");
    fs::copy(first.join("sample.wav"), &gone_wav).unwrap();
    let conflict_song = first.join("conflict.mixjam");
    let mut writer = Session::headless(Arc::new(Library::empty()), Project::default())
        .unwrap()
        .with_settings_root(conflict_settings.clone());
    let ext_id = writer.register_file(&gone_wav, "Sample", 140.0).unwrap();
    writer.place(ext_id, 0, 0).unwrap();
    writer.save(&conflict_song).unwrap();
    drop(gone);

    let mut editor = Session::headless(Arc::new(Library::empty()), Project::default())
        .unwrap()
        .with_settings_root(conflict_settings.clone());
    editor.enter_player().unwrap();
    editor.open(&conflict_song).unwrap();
    assert_eq!(editor.missing_samples().len(), 1);
    assert!(editor.sample_conflicts().is_empty());

    project_io::save_wave_config_in(
        &conflict_settings,
        &[first.to_path_buf(), second.to_path_buf()],
        140.0,
    )
    .unwrap();
    editor.enter_editor().unwrap();
    let placed_id = editor.project().clips[0].id;
    editor.edit(EditCommand::SetTempo(160.0)).unwrap();
    editor
        .edit_discrete(EditCommand::DeleteClips(vec![placed_id]))
        .unwrap();
    assert!(editor.history_step(false).unwrap());
    wait_for_scan(&mut editor);
    assert_eq!(editor.sample_conflicts().len(), 1);
    assert!(editor.history_step(false).unwrap());
    assert_eq!(editor.sample_conflicts().len(), 1);
    assert!(editor.history_step(true).unwrap());
    assert!(editor.history_step(true).unwrap());
    assert!(editor.project().clips.is_empty());
    assert!(editor.sample_conflicts().is_empty());
}
