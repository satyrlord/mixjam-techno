//! Replay the actual picker and sequencer without a window or an inference runtime.
//! Each catalog owns its recorder, so concurrent tests cannot share evidence.

use super::*;
use crate::visualizer::sequencer::{AutoAdvanceConfig, PartySequencer};
use mixjam_techno::application::analysis::BeatClock;
use mixjam_techno::application::options::PartyCadence;
use serde_json::{Value, json};
use std::sync::Mutex;

#[path = "semantic_fusion_tests.rs"]
mod fusion;

#[path = "director_replay_tests.rs"]
mod director;

#[derive(Clone, Debug)]
struct Evidence {
    source: &'static str,
    index: usize,
    bars: [f32; 2],
    // Only calibrated test weights can enter the picker. Never add cosine scores directly.
    weights: Vec<(usize, f32)>,
}

#[derive(Debug, Default)]
pub(super) struct Recorder {
    evidence: Vec<Evidence>,
    rows: Mutex<Vec<Value>>,
}

impl Recorder {
    pub(super) fn forced(
        &self,
        bars: [f32; 2],
        recent: &[usize],
        mask: u128,
        mixed: bool,
        id: usize,
        narrative: usize,
    ) {
        self.rows.lock().unwrap().push(json!({
            "bars": bars, "recent": recent, "excluded": mask.to_string(),
            "mixed": mixed, "inputs": [],
            "narrative": narrative,
            "evidence": "no choice", "candidates": {}, "winner": PRESETS[id].name,
        }));
    }
}

#[derive(Default)]
pub(super) struct Trace<'a> {
    recorder: Option<&'a Recorder>,
    row: Value,
}

pub(super) fn begin<'a>(
    ctx: &SemanticContext<'a>,
    bars: [f32; 2],
    mut scores: WindowScores,
    recent: &[usize],
    mask: u128,
    mixed: bool,
    narrative: usize,
) -> (WindowScores, Trace<'a>) {
    let Some(recorder) = ctx.catalog.replay.as_deref() else {
        return (scores, Trace::default());
    };
    let (inputs, mut delta) = fusion::aggregate(ctx.catalog, bars, &recorder.evidence);
    let reason = if inputs.is_empty() {
        "no overlapping evidence"
    } else if delta.iter().all(|w| *w == 0.0) {
        "zero weights"
    } else if fusion::protected(ctx, bars) {
        delta.fill(0.0);
        "explicit text"
    } else {
        "applied"
    };
    let row = json!({
        "bars": bars, "recent": recent, "excluded": mask.to_string(), "mixed": mixed,
        "inputs": inputs, "narrative": narrative,
        "evidence": reason, "text": scores.tag_weights, "delta": delta,
        "mood": [scores.mood.energy, scores.mood.brightness], "candidates": {}
    });
    for (weight, add) in scores.tag_weights.iter_mut().zip(delta) {
        *weight += add;
    }
    (
        scores,
        Trace {
            recorder: Some(recorder),
            row,
        },
    )
}

impl Trace<'_> {
    pub(super) fn candidate(&mut self, id: usize, score: f32) {
        if self.recorder.is_some() {
            self.row["candidates"][PRESETS[id].name] = json!(score);
        }
    }

    pub(super) fn finish(mut self, id: usize) {
        if let Some(recorder) = self.recorder {
            self.row["winner"] = json!(PRESETS[id].name);
            recorder.rows.lock().unwrap().push(self.row);
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum Metadata {
    Project,
    Opaque,
    Recording,
    External,
    Blind,
}

struct Song {
    map: Arc<SampleTrackMap>,
    bpm: f64,
    end: f32,
    audio: Vec<WindowMood>,
    live: Vec<WindowMood>,
    measured_project: bool,
}

impl Song {
    fn inputs(&self, mode: Metadata) -> (Vec<Section>, Option<Arc<SampleTrackMap>>) {
        let mut sections = self.map.sections.to_vec();
        if matches!(mode, Metadata::Opaque | Metadata::Blind) {
            for section in &mut sections {
                section.name.clear();
            }
        }
        let map = match mode {
            Metadata::Project | Metadata::Recording => Some(self.map.clone()),
            Metadata::External | Metadata::Blind => None,
            Metadata::Opaque => {
                let mut map = (*self.map).clone();
                map.audio.hide_instrument_groups();
                map.title.clear();
                map.sections = sections.clone().into();
                for clip in map.tracks.iter_mut().flatten() {
                    clip.name.clear();
                    clip.group.clear();
                    clip.pack.clear();
                    clip.category = ['T', 'R'];
                }
                Some(Arc::new(map))
            }
        };
        (sections, map)
    }

    fn play(
        &self,
        catalog: &SceneTagCatalog,
        mode: Metadata,
        auto: AutoAdvanceConfig,
    ) -> Vec<Frame> {
        let (sections, map) = self.inputs(mode);
        let mut ctx = SemanticContext {
            catalog,
            sample_map: map.as_ref(),
            sections: &sections,
            audio_bars: (map.is_none()
                || self.measured_project
                || matches!(mode, Metadata::Recording))
            .then_some(self.audio.as_slice()),
            bpm: self.bpm,
            live_mood: WindowMood::from_bands(&BandFeatures::default()),
        };
        let mut seq = PartySequencer::default();
        let mut preset = LANDSCAPE_CYCLE[0];
        seq.jump_to(preset);
        let mut frames = Vec::new();
        for step in 0..(self.end * 16.0).ceil() as u32 {
            if let Some(mood) = self.live.get(step as usize) {
                ctx.live_mood = *mood;
            }
            let ticks = f64::from(step) * f64::from(TICKS_PER_BAR) / 16.0;
            let beat = BeatClock::from_ticks(ticks, self.bpm, &sections).with_song_bounds(
                Some(self.end),
                0.0,
                0.0,
            );
            seq.update_beat(&mut preset, auto, &mut false, &beat, true, Some(ctx));
            frames.push(Frame {
                current: seq.current,
                upcoming: seq.upcoming(),
                // Compare at the same shader clock (zero) on both paths.
                tint: seq.tunnel_tint(|id| crate::visualizer::party::gate_color(id, 0.0)),
            });
        }
        frames
    }
}

#[derive(Debug, PartialEq)]
struct Frame {
    current: usize,
    upcoming: Option<usize>,
    tint: [f32; 3],
}

#[test]
#[ignore = "Set MIXJAM_DIRECTOR_PROJECT to a local song and optionally MIXJAM_NATURE_BARS."]
fn replay_director_project() {
    use mixjam_techno::application::replay_fixture;
    let path = std::env::var_os("MIXJAM_DIRECTOR_PROJECT").unwrap();
    let (map, bpm, end) = replay_fixture::project(std::path::Path::new(&path)).unwrap();
    let catalog = SceneTagCatalog::load_runtime();
    let start = std::time::Instant::now();
    let song = Song {
        map,
        bpm,
        end,
        audio: vec![],
        live: Vec::new(),
        measured_project: false,
    };
    let initial = SemanticContext {
        catalog: &catalog,
        sample_map: Some(&song.map),
        sections: &song.map.sections,
        audio_bars: None,
        bpm,
        live_mood: WindowMood::default(),
    };
    let first = initial.pick_destination(
        [0., initial.next_bookmark_after(0.).unwrap_or(16.)],
        0,
        true,
        &[],
        LANDSCAPE_CYCLE[0],
    );
    let request = start.elapsed();
    song.map.wait_for_director_audio();
    let count = song.map.director_audio_revision();
    assert!(count > 0);
    eprintln!(
        "Initial request {request:?} ({}), {count} crops in {:?}",
        PRESETS[first].name,
        start.elapsed()
    );
    let checks = std::env::var("MIXJAM_NATURE_BARS").unwrap_or_default();
    let mut misses = Vec::new();
    for mode in [Metadata::Project, Metadata::Opaque] {
        let start = std::time::Instant::now();
        let frames = song.play(&catalog, mode, timing(0));
        eprintln!(
            "{mode:?}, {:?} for {} frames",
            start.elapsed(),
            frames.len()
        );
        let mut last = None;
        for (i, frame) in frames.iter().enumerate() {
            if last.replace(frame.current) != Some(frame.current) {
                eprintln!("{:.2} {}", i as f32 / 16., PRESETS[frame.current].name);
            }
        }
        for bar in checks.split(',').filter(|s| !s.is_empty()) {
            let id = frames[bar.parse::<usize>().unwrap() * 16].current;
            let nature = catalog.single_triggers["nature"][0];
            if !catalog
                .scene_profile(id)
                .is_some_and(|s| s.tags.contains(&nature))
            {
                misses.push((mode, bar, PRESETS[id].name));
            }
        }
    }
    assert!(misses.is_empty(), "Expected nature at {misses:?}");
}

fn timing(bars: u32) -> AutoAdvanceConfig {
    AutoAdvanceConfig {
        enabled: true,
        cadence: if bars == 0 {
            PartyCadence::Sections
        } else {
            PartyCadence::Fixed(bars.max(8))
        },
        excluded_mask: 0,
        semantic: true,
    }
}

fn record(
    song: &Song,
    mode: Metadata,
    auto: AutoAdvanceConfig,
    evidence: Vec<Evidence>,
) -> (Vec<Frame>, Vec<Value>) {
    let mut catalog = SceneTagCatalog::from_file(read_visualizer_scene_tags().unwrap());
    let recorder = Arc::new(Recorder {
        evidence,
        ..Default::default()
    });
    catalog.replay = Some(recorder.clone());
    let frames = song.play(&catalog, mode, auto);
    let mut rows = std::mem::take(&mut *recorder.rows.lock().unwrap());
    // A final lookahead can target a downbeat beyond the end of the song.
    // Count only destinations seen at their scheduled arrival.
    for row in &mut rows {
        let step = (row["bars"][0].as_f64().unwrap() * 16.0).ceil() as usize;
        let arrival = frames.get(step).map(|f| PRESETS[f.current].name);
        row["arrival"] = json!(arrival);
    }
    (frames, rows)
}

fn assert_same_frames(actual: &[Frame], baseline: &[Frame]) {
    assert_eq!(actual.len(), baseline.len());
    for (step, (a, b)) in actual.iter().zip(baseline).enumerate() {
        assert_eq!(a, b, "different scene, preview or tint at step {step}");
    }
}

fn compare(
    song: &Song,
    mode: Metadata,
    auto: AutoAdvanceConfig,
    evidence: Vec<Evidence>,
) -> Vec<Value> {
    let baseline = song.play(&SceneTagCatalog::load_runtime(), mode, auto);
    let (absent, control) = record(song, mode, auto, vec![]);
    let (zero, rows) = record(song, mode, auto, evidence);
    assert_same_frames(&absent, &baseline);
    assert_same_frames(&zero, &baseline);
    assert_eq!(control.len(), rows.len());
    for (a, b) in control.iter().zip(&rows) {
        assert_eq!(a["bars"], b["bars"]);
        assert_eq!(a["candidates"], b["candidates"]);
        assert_eq!(a["winner"], b["winner"]);
        if !b["arrival"].is_null() {
            assert_eq!(b["arrival"], b["winner"]);
        }
    }
    rows
}

fn fixture() -> Song {
    let sections =
        [(0, "Forest"), (4, "Neon highway"), (20, "Sunset Drive")].map(|(bar, name)| Section {
            start_tick: bar * TICKS_PER_BAR,
            name: name.into(),
        });
    Song {
        map: Arc::new(SampleTrackMap {
            audio: Default::default(),
            title: "Ocean".into(),
            sections: sections.into(),
            tracks: vec![vec![SampleClipTag {
                sample_id: 1,
                start_tick: 0,
                end_tick: 96 * TICKS_PER_BAR,
                name: "Bird".into(),
                group: "Beach".into(),
                pack: "Cove".into(),
                category: ['D', 'R'],
            }]],
            audible: vec![true],
        }),
        end: 96.0,
        live: Vec::new(),
        measured_project: false,
        bpm: 160.0,
        audio: vec![
            WindowMood {
                energy: 0.7,
                brightness: 0.2
            };
            96
        ],
    }
}

#[test]
fn replay_zero_preserves_openings_short_sections_tunnels_and_holds() {
    let song = fixture();
    for bars in [0, 8, 16, 32] {
        let mut auto = timing(bars);
        auto.excluded_mask = 1 << LANDSCAPE_CYCLE[0];
        let silent = Evidence {
            bars: [0.0, 96.0],
            weights: vec![(0, 0.0)],
            source: "mix",
            index: 0,
        };
        let rows = compare(&song, Metadata::Project, auto, vec![silent]);
        assert_eq!(rows[0]["bars"][0], 0.0);
        assert_eq!(rows[0]["evidence"], "zero weights");
        if bars == 8 {
            assert_eq!(rows.last().unwrap()["bars"][0], 96.0);
            assert!(rows.last().unwrap()["arrival"].is_null());
        }
        for row in &rows {
            let scores = row["candidates"].as_object().unwrap();
            assert!(!scores.contains_key(PRESETS[LANDSCAPE_CYCLE[0]].name));
            assert!(scores.contains_key(row["winner"].as_str().unwrap()));
        }
        if bars == 0 {
            assert_eq!(rows.len(), 3);
            assert_eq!(rows[1]["bars"], json!([4.0, 20.0]));
            assert_eq!(rows[2]["bars"], json!([20.0, 96.0]));
        } else {
            assert_eq!(rows[1]["bars"][0], f64::from(bars) * 1.5);
        }
    }
}

#[test]
fn replay_preserves_exclusions_above_scene_63() {
    let song = fixture();
    let mut auto = timing(0);
    for landscapes in [0, super::super::shaders::LANDSCAPE_MASK & !(1 << 8)] {
        auto.excluded_mask = landscapes | (1 << 75);
        let (_, rows) = record(&song, Metadata::Project, auto, vec![]);
        let fixed = fusion::fixed_history(&song, Metadata::Project, &rows, vec![]);
        for row in [&rows[0], &fixed[0]] {
            assert_eq!(row["excluded"], auto.excluded_mask.to_string());
        }
    }
}

#[test]
fn replay_records_forced_opening_without_inventing_scores() {
    let mut auto = timing(0);
    auto.excluded_mask = LANDSCAPE_CYCLE[1..]
        .iter()
        .fold(0, |mask, id| mask | (1 << id));
    let rows = compare(&fixture(), Metadata::Project, auto, vec![]);
    assert_eq!(rows[0]["evidence"], "no choice");
    assert_eq!(rows[0]["arrival"], PRESETS[LANDSCAPE_CYCLE[0]].name);
    assert_eq!(rows[0]["candidates"], json!({}));
    let fixed = fusion::fixed_history(&fixture(), Metadata::Project, &rows, vec![]);
    assert_eq!(fixed.len(), rows.len());
    assert_eq!(fixed[0]["winner"], rows[0]["winner"]);
}

#[test]
fn replay_separates_bookmarks_clip_metadata_and_timing() {
    let song = fixture();
    for mode in [
        Metadata::Project,
        Metadata::Opaque,
        Metadata::External,
        Metadata::Blind,
    ] {
        let (sections, map) = song.inputs(mode);
        assert_eq!(sections[2].start_tick, 20 * TICKS_PER_BAR);
        assert_eq!(
            map.is_none(),
            matches!(mode, Metadata::External | Metadata::Blind)
        );
        let (_, rows) = record(&song, mode, timing(0), vec![]);
        let hidden = matches!(mode, Metadata::Opaque | Metadata::Blind);
        let text = rows[0]["text"].as_array().unwrap();
        assert_eq!(text.iter().all(|w| *w == 0.0), hidden);
        assert_eq!(rows[1]["bars"], json!([4.0, 20.0]));
    }
}

#[test]
fn replay_uses_only_the_arrival_interval_for_injected_evidence() {
    let song = fixture();
    let (_, control) = record(&song, Metadata::Blind, timing(0), vec![]);
    let tag = if control[1]["winner"] == "Sunset Drive" {
        "water"
    } else {
        "fire"
    };
    let mut tags: Vec<_> = read_visualizer_scene_tags()
        .unwrap()
        .tags
        .into_keys()
        .collect();
    tags.sort();
    let id = tags.iter().position(|name| name == tag).unwrap();
    let cue = Evidence {
        bars: [4.0, 12.0],
        weights: vec![(id, 1.0)],
        source: "mix",
        index: 0,
    };
    let (frames, rows) = record(&song, Metadata::Blind, timing(0), vec![cue]);
    assert_eq!(rows[0], control[0]);
    assert_eq!(rows[1]["delta"][id], 0.375);
    assert_ne!(rows[1]["winner"], control[1]["winner"]);
    assert_eq!(rows[2]["evidence"], "no overlapping evidence");
    assert!(frames.iter().any(|f| voyage::PASSAGES.contains(&f.current)));
}

#[test]
#[should_panic(expected = "absent-fixture.mixjam")]
fn replay_fixture_file_hash_hashes_bytes_and_names_missing_path() {
    use mixjam_techno::application::replay_fixture;
    let folder = mixjam_techno::test_folder::TestFolder::new("replay-hash");
    let present = folder.join("present.bin");
    std::fs::write(&present, b"abc").unwrap();
    assert_eq!(
        replay_fixture::file_hash(&present),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    let _ = replay_fixture::file_hash(&folder.join("absent-fixture.mixjam"));
}

// The normal test suite uses only generated inputs. The opt-in run reads
// private recordings and emits one machine-readable line per scenario.
fn frozen_song(data: &Value) -> (Song, f32) {
    use mixjam_techno::application::replay_fixture;
    use std::path::Path;
    let project = Path::new(data["project"].as_str().unwrap());
    let wav = Path::new(data["wav"].as_str().unwrap());
    assert_eq!(data["project_sha256"], replay_fixture::file_hash(project));
    assert_eq!(data["wav_sha256"], replay_fixture::file_hash(wav));
    let (map, bpm, end) = replay_fixture::project(project).unwrap();
    map.wait_for_director_audio();
    assert_eq!(data["bpm"].as_f64(), Some(bpm));
    let (features, seconds) = replay_fixture::wav(wav, 30).unwrap();
    let audio = bar_moods_from_frames(&features, 30, bpm);
    let wav_end = (seconds * bpm / 240.0) as f32;
    (
        Song {
            map,
            bpm,
            end,
            audio,
            live: Vec::new(),
            measured_project: false,
        },
        wav_end,
    )
}

fn zero_windows(data: &Value, source: &'static str, tags: &[String]) -> Vec<Evidence> {
    let rows = data[source].as_array().unwrap();
    assert!(!rows.is_empty(), "Missing {source} windows.");
    rows.iter()
        .enumerate()
        .map(|(index, row)| {
            let start = row["start"].as_f64().unwrap() as f32;
            let end = row["end"].as_f64().unwrap() as f32;
            assert!(start >= 0.0 && end.is_finite() && end > start);
            let scores = row["scores"].as_object().unwrap();
            let mut weights = Vec::new();
            for (name, value) in scores {
                let cosine = value.as_f64().unwrap();
                assert!((-1.0..=1.0).contains(&cosine));
                if let Ok(id) = tags.binary_search(name) {
                    weights.push((id, 0.0));
                }
            }
            assert!(!weights.is_empty());
            Evidence {
                source,
                index,
                bars: [start, end],
                weights,
            }
        })
        .collect()
}

#[test]
#[ignore = "requires MIXJAM_REPLAY_FIXTURE and local project and WAV files"]
fn replay_private_recording() {
    let path = std::env::var_os("MIXJAM_REPLAY_FIXTURE").expect("Give the fixture JSON path.");
    let data: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let (mut song, wav_end) = frozen_song(&data);
    let project_end = song.end;
    let mut tags: Vec<_> = read_visualizer_scene_tags()
        .unwrap()
        .tags
        .into_keys()
        .collect();
    tags.sort();
    for mode in [
        Metadata::Project,
        Metadata::Opaque,
        Metadata::External,
        Metadata::Blind,
    ] {
        let project = matches!(mode, Metadata::Project | Metadata::Opaque);
        song.end = if project { project_end } else { wav_end };
        for bars in [0, 8, 16, 32] {
            let mut cues = zero_windows(&data, "mix", &tags);
            if project {
                cues.extend(zero_windows(&data, "samples", &tags));
            }
            let rows = compare(&song, mode, timing(bars), cues);
            assert_eq!(rows[0]["evidence"], "zero weights");
            let result = json!({
                "metadata": format!("{mode:?}"), "cadence": bars, "tags": tags,
                "end": song.end, "decisions": rows,
            });
            println!("REPLAY {result}");
        }
    }
}
