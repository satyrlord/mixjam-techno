//! Experimental audio evidence. The release matcher does not load this module.

use super::*;
use std::collections::BTreeMap;

fn has_intent(catalog: &SceneTagCatalog, name: &str) -> bool {
    let mut hits = HashMap::new();
    catalog.match_text(name, &mut hits);
    if hits.keys().any(|&tag| catalog.tag_scales[tag] == 1.0) {
        return true;
    }
    // A recognized negated phrase must not come back through the audio pass.
    let tokens = tokenize(name);
    tokens
        .iter()
        .enumerate()
        .any(|(i, token)| is_negation(token) && negated_tag(catalog, &tokens[i + 1..]))
}

fn negated_tag(catalog: &SceneTagCatalog, tail: &[String]) -> bool {
    tail.first()
        .is_some_and(|word| catalog.single_triggers.contains_key(word))
        || catalog
            .phrase_triggers
            .iter()
            .any(|(phrase, _)| tail.starts_with(phrase))
}

pub(super) fn protected(ctx: &SemanticContext<'_>, bars: [f32; 2]) -> bool {
    let start = ticks_at_bar(bars[0]);
    let end = ticks_at_bar(bars[1]).max(start.saturating_add(1));
    if section_name_at(ctx.active_sections(), start).is_some_and(|s| has_intent(ctx.catalog, s)) {
        return true;
    }
    let Some(map) = ctx.sample_map else {
        return false;
    };
    map.tracks.iter().zip(&map.audible).any(|(clips, audible)| {
        *audible
            && clips
                .iter()
                .any(|c| overlaps(c, start, end) && has_intent(ctx.catalog, &c.name))
    })
}

fn union_length(spans: &mut [[f32; 2]]) -> f32 {
    spans.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let mut right = 0.0_f32;
    let mut length = 0.0;
    for &[start, end] in spans.iter() {
        length += (end - right.max(start)).max(0.0);
        right = right.max(end);
    }
    length
}

fn limit_tags(weights: &mut [f32], scales: &[f32]) {
    let mut indices: Vec<_> = (0..weights.len()).collect();
    indices.sort_by(|&a, &b| weights[b].total_cmp(&weights[a]));
    let mut remaining = [2_usize, 1];
    let mut total = 0.0_f32;
    for i in indices {
        let slots = &mut remaining[usize::from(scales[i] == MOOD_TAG_SCALE)];
        if *slots == 0 {
            weights[i] = 0.0;
        } else {
            *slots -= 1;
            total += weights[i];
        }
    }
    if total > 1.5 {
        for weight in weights {
            *weight *= 1.5 / total;
        }
    }
}

type Sources = Vec<(&'static str, usize)>;

pub(super) fn aggregate(
    catalog: &SceneTagCatalog,
    bars: [f32; 2],
    evidence: &[Evidence],
) -> (Sources, Vec<f32>) {
    let length = bars[1] - bars[0];
    let mut inputs = Vec::new();
    let mut mix = vec![0.0_f32; catalog.tag_scales.len()];
    let mut samples = BTreeMap::new();
    for cue in evidence {
        let lo = bars[0].max(cue.bars[0]);
        let hi = bars[1].min(cue.bars[1]);
        if hi <= lo {
            continue;
        }
        inputs.push((cue.source, cue.index));
        if cue.source == "mix" {
            for &(id, weight) in &cue.weights {
                mix[id] += weight * ((hi - lo) / length);
            }
        } else {
            // The index identifies the same PCM crop across all its placements.
            let (weights, spans) = samples
                .entry(cue.index)
                .or_insert((&cue.weights, Vec::new()));
            assert_eq!(*weights, &cue.weights);
            spans.push([lo, hi]);
        }
    }
    for (weight, scale) in mix.iter_mut().zip(&catalog.tag_scales) {
        *weight *= if *scale == MOOD_TAG_SCALE { 0.35 } else { 0.75 };
    }
    for (_, (weights, mut spans)) in samples {
        let coverage = (union_length(&mut spans) / length).min(1.0);
        for &(id, weight) in weights {
            if catalog.tag_scales[id] != MOOD_TAG_SCALE {
                mix[id] = mix[id].max(coverage * weight);
            }
        }
    }
    limit_tags(&mut mix, &catalog.tag_scales);
    (inputs, mix)
}

fn calibrated_weights(row: &Value, tags: &[String]) -> Vec<(usize, f32)> {
    let mut weights = Vec::new();
    for (name, value) in row["confidence"].as_object().unwrap() {
        let weight = value.as_f64().unwrap();
        assert!((0.0..=1.0).contains(&weight));
        if matches!(name.as_str(), "nature" | "urban" | "calm" | "drive")
            && let Ok(id) = tags.binary_search(name)
        {
            weights.push((id, weight as f32));
        }
    }
    weights
}

fn read_cues(data: &Value, source: &'static str, tags: &[String]) -> Vec<Evidence> {
    let mut last_end = 0.0;
    let mut keys = BTreeMap::new();
    data[source]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
        .map(|(index, row)| {
            let start = row["start"].as_f64().unwrap() as f32;
            let end = row["end"].as_f64().unwrap() as f32;
            assert!(start >= 0.0 && end.is_finite() && end > start);
            let index = if source == "mix" {
                assert!(start >= last_end, "mix windows overlap");
                last_end = end;
                index
            } else {
                *keys.entry(row["key"].as_str().unwrap()).or_insert(index)
            };
            Evidence {
                source,
                index,
                bars: [start, end],
                weights: calibrated_weights(row, tags),
            }
        })
        .collect()
}

// Replay each candidate set with exactly the original history and tie break.
// Separately run the sequencer with each variant's own feedback into recency.
pub(super) fn fixed_history(
    song: &Song,
    mode: Metadata,
    baseline: &[Value],
    evidence: Vec<Evidence>,
) -> Vec<Value> {
    let (sections, map) = song.inputs(mode);
    let mut catalog = SceneTagCatalog::from_file(read_visualizer_scene_tags().unwrap());
    let recorder = Arc::new(Recorder {
        evidence,
        ..Default::default()
    });
    catalog.replay = Some(recorder.clone());
    let ctx = SemanticContext {
        catalog: &catalog,
        sample_map: map.as_ref(),
        sections: &sections,
        audio_bars: map.is_none().then_some(song.audio.as_slice()),
        bpm: song.bpm,
        live_mood: WindowMood::from_bands(&BandFeatures::default()),
    };
    for row in baseline {
        let recent: Vec<usize> = serde_json::from_value(row["recent"].clone()).unwrap();
        let [start, end]: [f32; 2] = serde_json::from_value(row["bars"].clone()).unwrap();
        ctx.pick_landscape(
            start,
            end,
            row["excluded"].as_str().unwrap().parse().unwrap(),
            recent.last().copied(),
            &recent,
            row["narrative"].as_u64().unwrap() as usize,
        );
    }
    std::mem::take(&mut *recorder.rows.lock().unwrap())
}

fn compare_variants(
    song: &Song,
    mode: Metadata,
    auto: AutoAdvanceConfig,
    data: &Value,
    tags: &[String],
) {
    let mix = read_cues(data, "mix", tags);
    let samples = if matches!(mode, Metadata::Project | Metadata::Opaque) {
        read_cues(data, "samples", tags)
    } else {
        Vec::new()
    };
    let combined = [mix.as_slice(), samples.as_slice()].concat();
    let (_, baseline) = record(song, mode, auto, vec![]);
    let mut runs = json!({});
    for (name, cues) in [
        ("baseline", vec![]),
        ("mix", mix),
        ("sample", samples),
        ("both", combined),
    ] {
        let fixed = fixed_history(song, mode, &baseline, cues.clone());
        let (_, full) = record(song, mode, auto, cues);
        assert_eq!(fixed.len(), baseline.len());
        assert_eq!(full.len(), baseline.len());
        for ((control, paired), actual) in baseline.iter().zip(&fixed).zip(&full) {
            assert_eq!(actual["bars"], control["bars"]);
            assert_eq!(paired["bars"], control["bars"]);
            assert_eq!(actual["arrival"].is_null(), control["arrival"].is_null());
            assert_eq!(paired["recent"], control["recent"]);
            if !actual["arrival"].is_null() {
                assert_eq!(actual["arrival"], actual["winner"]);
            }
            if paired["evidence"] != "applied" {
                assert_eq!(paired["candidates"], control["candidates"]);
                assert_eq!(paired["winner"], control["winner"]);
            }
        }
        runs[name] = json!({"fixed": fixed, "full": full});
    }
    let out = json!({"mode":format!("{mode:?}"), "tags":tags, "runs":runs});
    println!("COMPARE {out}");
}

#[test]
#[ignore = "requires MIXJAM_COMPARISON_FIXTURE with calibrated audio evidence"]
fn compare_private_recording() {
    let path = std::env::var_os("MIXJAM_COMPARISON_FIXTURE").unwrap();
    let data: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let (mut song, wav_end) = frozen_song(&data);
    let project_end = song.end;
    let mut tags: Vec<_> = read_visualizer_scene_tags()
        .unwrap()
        .tags
        .into_keys()
        .collect();
    tags.sort();
    let auto = timing(data["cadence"].as_u64().unwrap() as u32);
    for mode in [
        Metadata::Project,
        Metadata::Opaque,
        Metadata::External,
        Metadata::Blind,
    ] {
        song.end = if matches!(mode, Metadata::Project | Metadata::Opaque) {
            project_end
        } else {
            wav_end
        };
        compare_variants(&song, mode, auto, &data, &tags);
    }
}

#[test]
fn repeated_pads_cannot_outvote_crickets_or_double_count_a_crop() {
    let catalog = SceneTagCatalog::load_runtime();
    let mut names: Vec<_> = read_visualizer_scene_tags()
        .unwrap()
        .tags
        .into_keys()
        .collect();
    names.sort();
    let nature = names.binary_search(&"nature".to_owned()).unwrap();
    let calm = names.binary_search(&"calm".to_owned()).unwrap();
    let mut cues = vec![Evidence {
        source: "samples",
        index: 1,
        bars: [0., 8.],
        weights: vec![(nature, 0.8)],
    }];
    cues.push(cues[0].clone());
    cues.push(Evidence {
        bars: [4., 12.],
        ..cues[0].clone()
    });
    for index in 2..12 {
        cues.push(Evidence {
            source: "samples",
            index,
            bars: [0., 16.],
            weights: vec![(calm, 1.0)],
        });
    }
    let (_, delta) = aggregate(&catalog, [0., 16.], &cues);
    assert!((delta[nature] - 0.6).abs() < 1e-6);
    assert_eq!(delta[calm], 0.);
    let (_, rows) = record(&fixture(), Metadata::Opaque, timing(16), cues);
    assert!(matches!(
        rows[0]["winner"].as_str().unwrap(),
        "Emerald Falls"
            | "Zen Village"
            | "Azure Cliffs"
            | "Cloud Citadel"
            | "Citadel"
            | "Aurora Canyon"
            | "Neon Grove"
    ));
}

#[test]
fn empty_and_unmapped_audio_abstains_and_text_is_protected() {
    let catalog = SceneTagCatalog::load_runtime();
    for text in ["Castle", "forest", "train", "without forest", "no ocean"] {
        assert!(has_intent(&catalog, text), "{text}");
    }
    assert!(!has_intent(&catalog, "Loop_04.wav"));
    let unknown = json!({"confidence":{"custom": 1.0, "nature": 0.5}});
    assert!(calibrated_weights(&unknown, &["custom".into()]).is_empty());
    let (_, rows) = record(
        &fixture(),
        Metadata::Project,
        timing(0),
        vec![Evidence {
            source: "mix",
            index: 0,
            bars: [0., 16.],
            weights: vec![(0, 1.0)],
        }],
    );
    assert_eq!(rows[0]["evidence"], "explicit text");
    assert_eq!(
        rows[0]["winner"],
        record(&fixture(), Metadata::Project, timing(0), vec![]).1[0]["winner"]
    );

    let sub_tick_map = Arc::new(SampleTrackMap {
        tracks: vec![vec![SampleClipTag {
            sample_id: 1,
            start_tick: 0,
            end_tick: 4,
            name: "Forest".into(),
            group: String::new(),
            pack: String::new(),
            category: ['F', 'X'],
        }]],
        audible: vec![true],
        ..SampleTrackMap::default()
    });
    let sub_tick_ctx = SemanticContext {
        catalog: &catalog,
        sample_map: Some(&sub_tick_map),
        sections: &[],
        audio_bars: None,
        bpm: 120.0,
        live_mood: WindowMood::default(),
    };
    assert!(protected(&sub_tick_ctx, [0.0, 0.001]));
}

#[test]
fn cap_keeps_two_concrete_tags_and_one_mood() {
    let mut delta = [0.8, 0.8, 0.7, 0.35, 0.25];
    limit_tags(&mut delta, &[1., 1., 1., MOOD_TAG_SCALE, MOOD_TAG_SCALE]);
    assert_eq!(delta[2], 0.0);
    assert_eq!(delta[4], 0.0);
    assert!((delta.iter().sum::<f32>() - 1.5).abs() < 1e-6);
}
