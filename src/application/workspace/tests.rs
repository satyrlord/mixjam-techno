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
    session.set_player_volume(0.25);
    let (bpm, errors) = session.enter_editor().unwrap();
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(bpm, 125.0);
    assert_eq!(session.player_volume(), 1.0);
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
