//! Private recording and project evaluation. Only completed arrivals count.
use super::*;
use mixjam_techno::application::replay_fixture;
use std::path::Path;

const FPS: u32 = 30;

#[test]
#[ignore = "Set MIXJAM_DIRECTOR_INPUT to a project or WAV. WAV also requires MIXJAM_DIRECTOR_BPM."]
fn replay_director_song() {
    let path = std::env::var_os("MIXJAM_DIRECTOR_INPUT").unwrap();
    let path = Path::new(&path);
    if path
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("wav"))
    {
        let bpm: f64 = std::env::var("MIXJAM_DIRECTOR_BPM")
            .unwrap()
            .parse()
            .unwrap();
        assert!(bpm.is_finite() && (1.0..=500.0).contains(&bpm));
        let project = std::env::var_os("MIXJAM_DIRECTOR_REFERENCE");
        let input =
            replay_fixture::director_recording(path, bpm, FPS, project.as_deref().map(Path::new))
                .unwrap();
        let song = Song {
            map: input.map,
            bpm,
            end: input.end,
            audio: bar_moods_from_frames(&input.frames, FPS, bpm),
            live: Vec::new(),
            measured_project: false,
        };
        report(
            &song,
            Metadata::Recording,
            PartyCadence::Semantic,
            input.missing,
            input.source_notices,
        );
    } else {
        let library = std::env::var("MIXJAM_DIRECTOR_LIBRARY").ok();
        let render = std::env::var("MIXJAM_DIRECTOR_RENDER").is_ok_and(|s| s == "1");
        let input =
            replay_fixture::director_project(path, library.as_deref(), render.then_some(FPS))
                .unwrap();
        let live = std::env::var_os("MIXJAM_DIRECTOR_LIVE_WAV").map_or_else(Vec::new, |wav| {
            assert!(!render, "Choose live bands or export lookahead.");
            let (frames, seconds) = replay_fixture::wav(Path::new(&wav), FPS).unwrap();
            assert!(
                seconds * input.bpm / 240.0 >= f64::from(input.end),
                "The live WAV ends before the project."
            );
            let stride = f64::from(FPS) * 240.0 / input.bpm / 16.0;
            (0..(input.end * 16.0).ceil() as usize)
                .map(|step| WindowMood::from_bands(&frames[(step as f64 * stride) as usize]))
                .collect()
        });
        let song = Song {
            map: input.map,
            bpm: input.bpm,
            end: input.end,
            audio: bar_moods_from_frames(&input.frames, FPS, input.bpm),
            live,
            measured_project: render,
        };
        song.map.wait_for_director_audio();
        for mode in [Metadata::Project, Metadata::Opaque] {
            for cadence in [PartyCadence::Sections, PartyCadence::Semantic] {
                report(&song, mode, cadence, input.missing, input.source_notices);
            }
        }
    }
}

fn report(song: &Song, mode: Metadata, cadence: PartyCadence, missing: usize, notices: usize) {
    let auto = AutoAdvanceConfig {
        cadence,
        ..timing(0)
    };
    let (frames, rows) = record(song, mode, auto, vec![]);
    let arrivals = completed(song, mode, &frames, &rows);
    assert!(!arrivals.is_empty(), "No confirmed arrivals.");
    let measured = matches!(mode, Metadata::Recording);
    let name = if measured {
        "External".to_owned()
    } else {
        format!("{mode:?}")
    };
    let result = json!({
        "mode": name, "cadence": format!("{cadence:?}"), "bpm": song.bpm,
        "crops": song.map.director_audio_revision(),
        "clips": song.map.tracks.iter().map(Vec::len).sum::<usize>(),
        "missing": missing, "source_notices": notices, "end_bar": song.end,
        "measured_mix": measured || song.measured_project, "live_bands": !song.live.is_empty(),
        "arrivals": arrivals,
    });
    println!("DIRECTOR {result}");
}

fn confirmed_plans<'a>(
    frames: &[Frame],
    rows: &'a [Value],
) -> std::collections::BTreeMap<usize, &'a Value> {
    let mut confirmed = std::collections::BTreeMap::new();
    for row in rows {
        let bar = row["bars"][0].as_f64().unwrap();
        let step = (bar * 16.).ceil() as usize;
        if step >= frames.len() || row["arrival"] != row["winner"] {
            continue;
        }
        // A replan can reach the same landscape earlier. A scene that was
        // already showing before the longest dissolve is not a new arrival.
        let before = step.saturating_sub(9);
        if step == 0
            || frames[before..step]
                .iter()
                .any(|f| f.current != frames[step].current)
        {
            confirmed.insert(step, row);
        }
    }
    confirmed
}

fn completed(song: &Song, mode: Metadata, frames: &[Frame], rows: &[Value]) -> Vec<Value> {
    let (_, map) = song.inputs(mode);
    let mut arrivals = Vec::new();
    let mut previous = 0;
    for (step, row) in confirmed_plans(frames, rows) {
        let [bar, end]: [f32; 2] = serde_json::from_value(row["bars"].clone()).unwrap();
        let id = frames[step].current;
        let gate = frames[previous..step]
            .iter()
            .rev()
            .map(|f| f.current)
            .find(|p| voyage::PASSAGES.contains(p))
            .map(|p| PRESETS[p].name);
        let sound = map
            .as_ref()
            .map_or_else(SoundEvidence::default, |map| arrival_sound(map, bar, end));
        arrivals.push(json!({
            "bar":bar, "end_bar":end.min(song.end), "id":id, "name":PRESETS[id].name,
            "host":PRESETS[voyage::host(id)].name, "text":row["text"],
            "energy":row["mood"][0], "brightness":row["mood"][1],
            "events":sound.events, "music":sound.music, "gate":gate,
        }));
        previous = step;
    }
    arrivals
}

#[test]
fn director_reports_only_arrivals_and_separates_morphs_from_tunnels() {
    let song = fixture();
    let (frames, rows) = record(&song, Metadata::Opaque, timing(0), vec![]);
    let visits = completed(&song, Metadata::Opaque, &frames, &rows);
    assert_eq!(visits.len(), 3);
    assert!(visits[0]["gate"].is_null() && visits[1]["gate"].is_null());
    assert!(visits[2]["gate"].is_string());
    let (frames, rows) = record(&song, Metadata::Opaque, timing(8), vec![]);
    assert!(rows.last().unwrap()["arrival"].is_null());
    assert_eq!(
        completed(&song, Metadata::Opaque, &frames, &rows).len(),
        rows.len() - 1
    );
    let mut stale = rows[1].clone();
    stale["bars"] = json!([14.0, 22.0]);
    let mut plans = rows.clone();
    plans.insert(1, stale);
    assert_eq!(
        completed(&song, Metadata::Opaque, &frames, &plans),
        completed(&song, Metadata::Opaque, &frames, &rows)
    );
}

#[test]
fn empty_or_padded_library_list_opens_a_mixjam_project() {
    let folder = mixjam_techno::test_folder::TestFolder::new("director-empty-provider");
    let path = folder.join("empty.mixjam");
    let mut session = mixjam_techno::application::Session::headless(
        Arc::new(mixjam_techno::library::Library::empty()),
        mixjam_techno::application::Project::default(),
    )
    .unwrap()
    .with_settings_root(folder.join("settings"));
    session.save(&path).unwrap();
    for provider in [Some(""), Some(" ; ")] {
        let loaded = replay_fixture::director_project(&path, provider, None).unwrap();
        assert_eq!(loaded.missing, 0);
    }
}

#[test]
fn reference_recording_replay_verifies_sources_keeps_bookmarks_and_counts_missing_files() {
    use mixjam_techno::application::{EditCommand, Pcm, Project, Section, Session};
    let folder = mixjam_techno::test_folder::TestFolder::new("director-reference-recording");
    let source_path = folder.join("forest.wav");
    let master_path = folder.join("master.wav");
    let song_path = folder.join("song.mixjam");
    let synth = |seed: u32| -> Vec<f32> {
        let mut state = seed;
        (0..4 * 48_000)
            .map(|_| {
                state = state.wrapping_mul(1664525).wrapping_add(1013904223);
                (state as f32 / (1_u64 << 32) as f32 - 0.5) * 0.1
            })
            .collect()
    };
    let mut dry = synth(42);
    let mut music = synth(93);
    for (i, (x, y)) in dry.iter_mut().zip(&mut music).enumerate() {
        let t = i as f64 / 48_000.0;
        let tone = |hz: f64| (std::f64::consts::TAU * hz * t).sin();
        *x += (0.1 * tone(5200.0) * (0.75 + 0.25 * (t * 90.0).sin())) as f32;
        *y += (1..=10)
            .map(|k| 0.15 * tone(440.0 * f64::from(k)) / f64::from(k))
            .sum::<f64>() as f32;
    }
    let mix: Vec<f32> = music.iter().zip(&dry).map(|(y, x)| y + 0.15 * x).collect();
    for (path, samples) in [(&source_path, dry), (&master_path, mix)] {
        Pcm {
            sample_rate: 48_000,
            channels: 1,
            samples,
        }
        .write_wav(path)
        .unwrap();
    }
    let mut session = Session::headless(
        Arc::new(mixjam_techno::library::Library::empty()),
        Project {
            bpm: 120.0,
            title: "Cyberpunk Tower".into(),
            ..Project::default()
        },
    )
    .unwrap()
    .with_settings_root(folder.join("settings"));
    let sample_id = session.register_file(&source_path, "Field", 120.0).unwrap();
    session.place(sample_id, 0, 0).unwrap();
    let sections = vec![Section {
        start_tick: 0,
        name: "Forest Arrival".into(),
    }];
    session
        .edit(EditCommand::SetSections(sections.clone()))
        .unwrap();
    session.save(&song_path).unwrap();

    let standalone = replay_fixture::director_recording(&master_path, 120.0, FPS, None).unwrap();
    assert!(standalone.map.sections.is_empty());
    assert_eq!((standalone.missing, standalone.source_notices), (0, 0));
    assert!(
        standalone.map.director_events(0, 2 * TICKS_PER_BAR)[0]
            .0
            .events[0]
            < 0.5
    );

    assert!(
        replay_fixture::director_recording(&master_path, 140.0, FPS, Some(&song_path)).is_err()
    );

    let verified =
        replay_fixture::director_recording(&master_path, 120.0, FPS, Some(&song_path)).unwrap();
    assert_eq!(&*verified.map.sections, sections);
    assert!(verified.map.title.is_empty() && verified.map.tracks.is_empty());
    assert_eq!((verified.missing, verified.source_notices), (0, 0));
    assert!(
        verified.map.director_events(0, 2 * TICKS_PER_BAR)[0]
            .0
            .events[0]
            >= 0.85
    );

    std::fs::remove_file(&source_path).unwrap();
    let missing =
        replay_fixture::director_recording(&master_path, 120.0, FPS, Some(&song_path)).unwrap();
    assert_eq!(missing.missing, 1);
    assert!(
        missing.map.director_events(0, 2 * TICKS_PER_BAR)[0]
            .0
            .events[0]
            < 0.5
    );
}
