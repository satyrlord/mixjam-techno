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
        let input = replay_fixture::director_recording(path, bpm, FPS).unwrap();
        let song = Song {
            map: input.map,
            bpm,
            end: input.end,
            audio: bar_moods_from_frames(&input.frames, FPS, bpm),
            measured_project: false,
        };
        report(&song, Metadata::Recording, PartyCadence::Semantic, 0, 0);
    } else {
        let library = std::env::var("MIXJAM_DIRECTOR_LIBRARY").ok();
        let render = std::env::var("MIXJAM_DIRECTOR_RENDER").is_ok_and(|s| s == "1");
        let input =
            replay_fixture::director_project(path, library.as_deref(), render.then_some(FPS))
                .unwrap();
        let song = Song {
            map: input.map,
            bpm: input.bpm,
            end: input.end,
            audio: bar_moods_from_frames(&input.frames, FPS, input.bpm),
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
    let arrivals = completed(song, &frames, &rows);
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
        "measured_mix": measured || song.measured_project, "arrivals": arrivals,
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

fn completed(song: &Song, frames: &[Frame], rows: &[Value]) -> Vec<Value> {
    let mut arrivals = Vec::new();
    let mut previous = 0;
    for (step, row) in confirmed_plans(frames, rows) {
        let [bar, end]: [f32; 2] = serde_json::from_value(row["bars"].clone()).unwrap();
        let id = frames[step].current;
        let gate = frames[previous..step]
            .iter()
            .rev()
            .map(|f| f.current)
            .find(|&p| PRESETS[p].kind == PresetKind::Gate)
            .map(|p| PRESETS[p].name);
        let sound = arrival_sound(&song.map, bar, end);
        arrivals.push(json!({
            "bar":bar, "end_bar":end.min(song.end), "id":id, "name":PRESETS[id].name,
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
    let visits = completed(&song, &frames, &rows);
    assert_eq!(visits.len(), 3);
    assert!(visits[0]["gate"].is_null() && visits[1]["gate"].is_null());
    assert!(visits[2]["gate"].is_string());
    let (frames, rows) = record(&song, Metadata::Opaque, timing(8), vec![]);
    assert!(rows.last().unwrap()["arrival"].is_null());
    assert_eq!(completed(&song, &frames, &rows).len(), rows.len() - 1);
    let mut stale = rows[1].clone();
    stale["bars"] = json!([14.0, 22.0]);
    let mut plans = rows.clone();
    plans.insert(1, stale);
    assert_eq!(
        completed(&song, &frames, &plans),
        completed(&song, &frames, &rows)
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
