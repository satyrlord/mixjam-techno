use super::*;
use crate::visualizer::sequencer::{AutoAdvanceConfig, PartySequencer, Passage};
use crate::visualizer::shaders::{
    ARCTIC_CYCLE, LANDSCAPE_CYCLE, NEON_FUTURE_CYCLE, PRESETS, WILD_EARTH_CYCLE,
    voyage_excluded_mask,
};
use mixjam_techno::application::analysis::{BandFeatures, BeatClock};
use mixjam_techno::application::options::PartyCadence;
use mixjam_techno::application::options::PartyVoyage;
use mixjam_techno::application::{SampleClipTag, SampleTrackMap, Section, TICKS_PER_BAR};
use std::collections::HashMap;

fn clip(
    start_bar: u32,
    len_bars: u32,
    name: &str,
    group: &str,
    pack: &str,
    category: [char; 2],
) -> SampleClipTag {
    SampleClipTag {
        sample_id: 1,
        start_tick: start_bar * TICKS_PER_BAR,
        end_tick: (start_bar + len_bars) * TICKS_PER_BAR,
        name: name.into(),
        group: group.into(),
        pack: pack.into(),
        category,
    }
}

fn preset_by_name(name: &str) -> usize {
    PRESETS
        .iter()
        .position(|preset| preset.name == name)
        .unwrap_or_else(|| panic!("unknown preset {name}"))
}

fn scene_tags(catalog: &SceneTagCatalog, preset: usize) -> Vec<usize> {
    catalog
        .scene_profile(preset)
        .map_or_else(Vec::new, |p| p.tags.clone())
}

#[test]
fn runtime_scene_tags_cover_every_preset_with_known_attributes() {
    let catalog = SceneTagCatalog::load_runtime();
    assert!(!catalog.tag_scales.is_empty(), "catalog failed to load");
    let file = read_visualizer_scene_tags().unwrap();
    assert_eq!(file.scenes.len(), PRESET_COUNT);
    for (id, preset) in PRESETS.iter().enumerate() {
        let profile = catalog
            .scene_profile(id)
            .unwrap_or_else(|| panic!("missing scene-tags profile for {}", preset.name));
        assert!(
            !profile.tags.is_empty()
                && profile
                    .tags
                    .iter()
                    .all(|&tag| catalog.model_tags[tag].is_some()),
            "scene {} needs tags supported by the model",
            preset.name
        );
    }
}

#[test]
fn tokenizer_respects_whole_words_camelcase_digits_and_negation() {
    assert_eq!(
        tokenize("AMBTran_TrainInterior06"),
        vec!["ambtran", "train", "interior"]
    );
    assert_eq!(tokenize("Nightfall6"), vec!["nightfall"]);
    assert_eq!(tokenize("TB303_80s_Pad"), vec!["tb303", "80s", "pad"]);

    let catalog = SceneTagCatalog::load_runtime();
    let mut hits = HashMap::new();
    catalog.match_text("Voice Slice Grain Rewind Woodwind", &mut hits);
    assert!(
        hits.is_empty(),
        "substring false positives triggered: {hits:?}"
    );

    let mut negated = HashMap::new();
    catalog.match_text("Opening (no cellos, without fire)", &mut negated);
    let mut positive = HashMap::new();
    catalog.match_text("cellos fire", &mut positive);
    assert!(!positive.is_empty());
    for id in positive.keys() {
        assert!(
            !negated.contains_key(id),
            "negated token should not match tag {id}"
        );
    }

    let mut phrases = HashMap::new();
    catalog.match_text("without pipe organ, no late night", &mut phrases);
    assert!(phrases.is_empty(), "negated phrase leaked: {phrases:?}");

    let catalog = SceneTagCatalog::from_file(SceneTagFile {
        schema: 1,
        tags: HashMap::from([("water".into(), vec!["rivière".into(), "日本".into()])]),
        scenes: HashMap::new(),
    });
    let mut hits = HashMap::new();
    catalog.match_text("Rivière-日本, Rivières, 日本海", &mut hits);
    assert_eq!(hits, HashMap::from([(0, 2)]));
}

#[test]
fn opening_nature_section_starts_directly_on_a_nature_scene() {
    let catalog = SceneTagCatalog::load_runtime();
    let sections = vec![
        Section {
            start_tick: 0,
            name: "Opening (no cellos)".into(),
        },
        Section {
            start_tick: 16 * TICKS_PER_BAR,
            name: "Neon Chase".into(),
        },
    ];
    let map = Arc::new(SampleTrackMap {
        audio: Default::default(),
        title: "Postcards".into(),
        tracks: vec![
            vec![clip(
                0,
                16,
                "1056_RHumphries_rbh_city_night_crickets",
                "Nature",
                "Forest Ambiences",
                ['F', 'X'],
            )],
            vec![clip(
                0,
                16,
                "AMBForst_Spring Noon Deciduous Forest Wind Leaves Blackbird",
                "Justsoundeffects - Forest Ambiences",
                "Ambient Vol. 9",
                ['F', 'X'],
            )],
            vec![clip(
                0,
                16,
                "SD_VIBRATIONS_atmosphere_tender_90_Am",
                "Pad",
                "Ambient Vol. 9",
                ['P', 'D'],
            )],
            vec![clip(
                16,
                16,
                "Cyber Laser Synth 01",
                "Synth",
                "Cyberpunk",
                ['L', 'D'],
            )],
        ],
        audible: vec![true, true, true, true],
        sections: Arc::from(sections.as_slice()),
    });
    let ctx = SemanticContext {
        catalog: catalog.as_ref(),
        sample_map: Some(&map),
        sections: &sections,
        audio_bars: None,
        bpm: 120.0,
        live_mood: WindowMood::default(),
    };
    let mut seq = PartySequencer::default();
    let mut preset = preset_by_name("Hyperway");
    seq.jump_to(preset);
    let mut changed = false;
    let auto = AutoAdvanceConfig {
        enabled: true,
        cadence: PartyCadence::Sections,
        excluded_mask: 0,
        semantic: true,
    };
    let beat = BeatClock::from_ticks(0.0, 120.0, &sections);

    seq.update_beat(&mut preset, auto, &mut changed, &beat, true, Some(ctx));
    assert!(changed);
    assert_eq!(seq.current, preset);
    let mut nature_hits = HashMap::new();
    catalog.match_text("nature", &mut nature_hits);
    let nature_id = *nature_hits.keys().next().unwrap();
    assert!(
        scene_tags(&catalog, preset).contains(&nature_id),
        "opening picked non-nature scene {}",
        PRESETS[preset].name
    );
}

#[test]
fn muted_tracks_and_drum_one_shots_do_not_override_audible_ambience() {
    let catalog = SceneTagCatalog::load_runtime();
    let mut drum_hits = Vec::new();
    for step in 0..64 {
        drum_hits.push(SampleClipTag {
            sample_id: 1,
            start_tick: step * 4,
            end_tick: step * 4 + 2,
            name: "Volcano Kick 9".into(),
            group: "Drums".into(),
            pack: String::new(),
            category: ['D', 'R'],
        });
    }
    let map = Arc::new(SampleTrackMap {
        audio: Default::default(),
        title: String::new(),
        tracks: vec![
            drum_hits,
            vec![clip(0, 16, "Cyber Neon Highway", "Synth", "", ['L', 'D'])],
            vec![clip(
                0,
                16,
                "Arctic Glacier Snow Blizzard",
                "Atmospheres",
                "Nordic",
                ['P', 'D'],
            )],
        ],
        // Track 1 (Cyber Neon) is muted!
        audible: vec![true, false, true],
        sections: Arc::from([]),
    });
    let ctx = SemanticContext {
        catalog: catalog.as_ref(),
        sample_map: Some(&map),
        sections: &[],
        audio_bars: None,
        bpm: 120.0,
        live_mood: WindowMood::default(),
    };
    let picked = ctx.pick_destination([0.0, 16.0], 0, true, &[], LANDSCAPE_CYCLE[0]);
    assert!(
        ARCTIC_CYCLE.contains(&picked),
        "expected an Arctic ice scene, got {}",
        PRESETS[picked].name
    );
}

#[test]
fn dsp_mood_fallback_separates_calm_and_peak_for_abstract_sample_names() {
    let catalog = SceneTagCatalog::load_runtime();
    let map = Arc::new(SampleTrackMap {
        audio: Default::default(),
        title: String::new(),
        tracks: vec![vec![clip(0, 32, "loop_01", "Imported", "", ['S', 'M'])]],
        audible: vec![true],
        sections: Arc::from([]),
    });
    let mut frames = Vec::new();
    // 16 bars at 120 BPM, 10 FPS = 320 frames of quiet dark audio, then 320 frames of loud bright peak.
    for _ in 0..320 {
        frames.push(BandFeatures {
            slow: [0.12, 0.08, 0.02, 0.01],
            level: 0.08,
            ..BandFeatures::default()
        });
    }
    for _ in 0..320 {
        frames.push(BandFeatures {
            slow: [0.55, 0.65, 0.90, 0.85],
            level: 0.95,
            ..BandFeatures::default()
        });
    }
    let bars = bar_moods_from_frames(&frames, 10, 120.0);
    let ctx = SemanticContext {
        catalog: catalog.as_ref(),
        sample_map: Some(&map),
        sections: &[],
        audio_bars: Some(&bars),
        bpm: 120.0,
        live_mood: WindowMood::default(),
    };
    let calm_pick = ctx.pick_destination([0.0, 16.0], 0, true, &[], LANDSCAPE_CYCLE[0]);
    let peak_pick = ctx.pick_destination([16.0, 32.0], 0, true, &[calm_pick], LANDSCAPE_CYCLE[1]);
    assert_eq!(
        catalog.scene_profile(calm_pick).unwrap().energy,
        SceneEnergyTier::Calm,
        "calm DSP window picked {}",
        PRESETS[calm_pick].name
    );
    assert_eq!(
        catalog.scene_profile(peak_pick).unwrap().energy,
        SceneEnergyTier::Peak,
        "peak DSP window picked {}",
        PRESETS[peak_pick].name
    );
}

#[test]
fn section_contrast_respects_boundaries_negation_and_musical_energy() {
    let catalog = SceneTagCatalog::load_runtime();
    let t = TICKS_PER_BAR;
    let sections = [(0, "No drop"), (8, "Climax"), (16, "Outro")].map(|(bar, name)| Section {
        start_tick: bar * t,
        name: name.into(),
    });
    let ctx = SemanticContext {
        catalog: &catalog,
        sample_map: None,
        sections: &sections,
        audio_bars: None,
        live_mood: WindowMood::default(),
        bpm: 120.0,
    };
    assert_eq!(ctx.section_contrast(0, 8 * t), [0., 0.]);
    assert_eq!(ctx.section_contrast(12 * t, 28 * t), [0.25, 0.75]);
    for (label, expected) in [
        ("Climax 2", [1., 0.]),
        ("Crescendo", [1., 0.]),
        ("Drop", [1., 0.]),
        ("Outro", [0., 1.]),
        ("Coda", [0., 1.]),
        ("Fadeout", [0., 1.]),
        ("Fade Out", [0., 1.]),
        ("Fade-out", [0., 1.]),
        ("FadeOut", [0., 1.]),
        ("No fade out", [0., 0.]),
        ("Without fade-out", [0., 0.]),
        ("Fade in", [0., 0.]),
        ("Fade", [0., 0.]),
    ] {
        let single = [Section {
            start_tick: 0,
            name: label.into(),
        }];
        let role_ctx = SemanticContext {
            sections: &single,
            ..ctx
        };
        assert_eq!(role_ctx.section_contrast(0, t), expected, "{label}");
    }
    let choice = |bar, span, energy| {
        let ctx = SemanticContext {
            live_mood: WindowMood {
                energy,
                brightness: 0.5,
            },
            ..ctx
        };
        let id = ctx.pick_destination([bar, bar + span], 0, true, &[], LANDSCAPE_CYCLE[0]);
        catalog.scene_profile(id).unwrap().energy
    };
    assert_eq!(choice(8., 8., 1.), SceneEnergyTier::Peak);
    assert_eq!(choice(16., 8., 0.2), SceneEnergyTier::Calm);
    assert_eq!(choice(16., 0., 0.2), SceneEnergyTier::Calm);
}

#[test]
fn semantic_respects_excluded_mask_and_anti_repeat_recency() {
    let catalog = SceneTagCatalog::load_runtime();
    let wild_mask = voyage_excluded_mask(PartyVoyage::WildEarth);
    let map = Arc::new(SampleTrackMap {
        audio: Default::default(),
        title: "Cyberpunk Neon City".into(),
        tracks: vec![vec![clip(
            0,
            64,
            "Neon Laser City",
            "Synth",
            "",
            ['L', 'D'],
        )]],
        audible: vec![true],
        sections: Arc::from([]),
    });
    let ctx = SemanticContext {
        catalog: catalog.as_ref(),
        sample_map: Some(&map),
        sections: &[],
        audio_bars: None,
        bpm: 120.0,
        live_mood: WindowMood::default(),
    };
    let mut recent = Vec::new();
    let mut last = None;
    for step in 0..4 {
        let start = (step * 16) as f32;
        let pick = ctx.pick_destination(
            [start, start + 16.0],
            wild_mask,
            super::super::shaders::mixed_destinations(wild_mask),
            &recent,
            WILD_EARTH_CYCLE[0],
        );
        assert!(
            WILD_EARTH_CYCLE.contains(&pick),
            "semantic leaked outside Wild Earth filter: {}",
            PRESETS[pick].name
        );
        assert_ne!(Some(pick), last, "semantic repeated current scene");
        recent.push(pick);
        last = Some(pick);
    }
    let unique: std::collections::HashSet<usize> = recent.iter().copied().collect();
    assert!(
        unique.len() >= 3,
        "recency decay should rotate scenes: {recent:?}"
    );
}

#[test]
fn sequencer_semantic_lookahead_locks_upcoming_tint_and_exit() {
    let catalog = SceneTagCatalog::load_runtime();
    let sections = vec![
        Section {
            start_tick: 0,
            name: "Forest Dawn".into(),
        },
        Section {
            start_tick: 16 * TICKS_PER_BAR,
            name: "Cyberpunk Neon Highway".into(),
        },
        Section {
            start_tick: 32 * TICKS_PER_BAR,
            name: "Desert Sunset Drive".into(),
        },
    ];
    let map = Arc::new(SampleTrackMap {
        audio: Default::default(),
        title: String::new(),
        tracks: vec![],
        audible: vec![],
        sections: Arc::from(sections.as_slice()),
    });
    let ctx = SemanticContext {
        catalog: catalog.as_ref(),
        sample_map: Some(&map),
        sections: &sections,
        audio_bars: None,
        bpm: 120.0,
        live_mood: WindowMood::default(),
    };
    let auto = AutoAdvanceConfig {
        enabled: true,
        cadence: PartyCadence::Sections,
        excluded_mask: 0,
        semantic: true,
    };
    let mut seq = PartySequencer::default();
    let mut preset = preset_by_name("Aurora");
    seq.jump_to(preset);
    let mut changed = false;
    let mut planned_during_tunnel = None;
    let mut exits = Vec::new();

    for step in 0..=(34 * 16) {
        let bar = step as f32 / 16.0;
        let beat =
            BeatClock::from_ticks(f64::from(bar) * f64::from(TICKS_PER_BAR), 120.0, &sections)
                .with_song_bounds(Some(48.0), 0.0, 0.0);
        seq.update_beat(&mut preset, auto, &mut changed, &beat, true, Some(ctx));
        if voyage::PASSAGES.contains(&seq.current) {
            let up = seq.upcoming();
            if planned_during_tunnel.is_none() {
                planned_during_tunnel = up;
            } else {
                assert_eq!(up, planned_during_tunnel, "upcoming drifted mid-tunnel");
            }
        } else if seq.passage() == Passage::OutOfTunnel
            && exits.last().copied() != Some(seq.current)
        {
            assert_eq!(Some(seq.current), planned_during_tunnel.take());
            exits.push(seq.current);
        }
    }
    assert_eq!(exits.len(), 2);
    let neon_name = PRESETS[exits[0]].name;
    assert!(
        NEON_FUTURE_CYCLE.contains(&exits[0]),
        "expected a Neon Future landscape for 'Cyberpunk Neon Highway', got {neon_name}"
    );
    assert_eq!(PRESETS[exits[1]].name, "Sunset Drive");
}

#[test]
fn fixed_lookahead_ranks_the_landscape_after_the_tunnel() {
    let catalog = SceneTagCatalog::load_runtime();
    let map = Arc::new(SampleTrackMap {
        tracks: vec![
            vec![clip(16, 8, "Cyberpunk Neon Highway", "", "", ['F', 'X'])],
            vec![clip(32, 8, "Desert Sunset Drive", "", "", ['F', 'X'])],
        ],
        audible: vec![true; 2],
        ..SampleTrackMap::default()
    });
    let ctx = SemanticContext {
        catalog: &catalog,
        sample_map: Some(&map),
        sections: &[],
        audio_bars: None,
        bpm: 120.0,
        live_mood: WindowMood::default(),
    };
    let auto = AutoAdvanceConfig {
        enabled: true,
        cadence: PartyCadence::Fixed(16),
        excluded_mask: 0,
        semantic: true,
    };
    // Each section uses the 16-bar fallback when no bookmarks exist.
    for auto in [
        auto,
        AutoAdvanceConfig {
            cadence: PartyCadence::Sections,
            ..auto
        },
    ] {
        let mut seq = PartySequencer::default();
        let mut preset = LANDSCAPE_CYCLE[0];
        seq.jump_to(preset);
        for step in 0..=(25 * 16) {
            let tick = f64::from(step * TICKS_PER_BAR) / 16.0;
            let beat = BeatClock::from_ticks(tick, 120.0, &[]);
            seq.update_beat(&mut preset, auto, &mut false, &beat, true, Some(ctx));
        }
        assert_eq!(
            PRESETS[preset].name,
            "Sunset Drive",
            "sections={}",
            auto.cadence == PartyCadence::Sections
        );
    }
}

#[test]
fn a_seek_replans_the_exit_and_an_explicit_opening_survives_the_rewind() {
    let catalog = SceneTagCatalog::load_runtime();
    let sections = [
        "Forest Dawn",
        "Cyberpunk Neon Highway",
        "Break",
        "Desert Sunset Drive",
    ]
    .into_iter()
    .enumerate()
    .map(|(index, name)| Section {
        start_tick: index as u32 * 16 * TICKS_PER_BAR,
        name: name.into(),
    })
    .collect::<Vec<_>>();
    let ctx = SemanticContext {
        catalog: &catalog,
        sample_map: None,
        sections: &sections,
        audio_bars: None,
        bpm: 120.0,
        live_mood: WindowMood::default(),
    };
    let auto = AutoAdvanceConfig {
        enabled: true,
        cadence: PartyCadence::Sections,
        excluded_mask: 0,
        semantic: true,
    };
    let mut seq = PartySequencer::default();
    let mut preset = LANDSCAPE_CYCLE[0];
    let step = |seq: &mut PartySequencer, preset: &mut usize, bar: f64, playing| {
        let beat = BeatClock::from_ticks(bar * f64::from(TICKS_PER_BAR), 120.0, &sections);
        seq.update_beat(preset, auto, &mut false, &beat, playing, Some(ctx));
    };
    step(&mut seq, &mut preset, 0.0, true);
    step(&mut seq, &mut preset, 43.5, true);
    assert_eq!(PRESETS[seq.upcoming().unwrap()].name, "Sunset Drive");
    seq.keep_start_preset();
    let explicit = preset_by_name("Aurora");
    preset = explicit;
    step(&mut seq, &mut preset, 0.0, false);
    assert_eq!(preset, explicit);
}

#[test]
fn sub_bar_windows_exclude_the_following_sections_samples() {
    let catalog = SceneTagCatalog::load_runtime();
    let sections = [
        Section {
            start_tick: 0,
            name: "Forest".into(),
        },
        Section {
            start_tick: 2,
            name: "Cyberpunk".into(),
        },
    ];
    let map = Arc::new(SampleTrackMap {
        tracks: vec![vec![SampleClipTag {
            start_tick: 2,
            ..clip(0, 1, "Cyberpunk Neon Laser City", "", "", ['F', 'X'])
        }]],
        audible: vec![true],
        ..SampleTrackMap::default()
    });
    let ctx = SemanticContext {
        catalog: &catalog,
        sample_map: Some(&map),
        sections: &sections,
        audio_bars: None,
        bpm: 120.0,
        live_mood: WindowMood::default(),
    };
    let end = ctx.next_bookmark_after(0.0).unwrap();
    assert_eq!(end, 2.0 / TICKS_PER_BAR as f32);
    let mut neon = HashMap::new();
    catalog.match_text("Neon", &mut neon);
    let scores = ctx.score_window(0.0, end);
    assert_eq!(scores.tag_weights[*neon.keys().next().unwrap()], 0.0);
}

#[test]
fn editing_opening_metadata_before_play_updates_the_scene() {
    let catalog = SceneTagCatalog::load_runtime();
    let before = Arc::new(SampleTrackMap::default());
    let after = Arc::new(SampleTrackMap {
        sections: [Section {
            start_tick: 0,
            name: "Desert Sunset Drive".into(),
        }]
        .into(),
        ..SampleTrackMap::default()
    });
    let mut seq = PartySequencer::default();
    let mut preset = LANDSCAPE_CYCLE[0];
    let auto = AutoAdvanceConfig {
        enabled: true,
        cadence: PartyCadence::Sections,
        excluded_mask: 0,
        semantic: true,
    };
    for (sample_map, playing) in [(&before, false), (&after, true)] {
        let ctx = SemanticContext {
            catalog: &catalog,
            sample_map: Some(sample_map),
            sections: &[],
            audio_bars: None,
            bpm: 120.0,
            live_mood: WindowMood::default(),
        };
        let beat = BeatClock::from_tick(0, 120.0, &sample_map.sections);
        seq.update_beat(&mut preset, auto, &mut false, &beat, playing, Some(ctx));
        assert_eq!(PRESETS[preset].name == "Sunset Drive", playing);
    }
}

#[test]
fn editing_the_end_of_an_arrival_window_keeps_the_tunnel_destination() {
    let plan = SemanticPlan {
        preset: LANDSCAPE_CYCLE[0],
        window: [16.0, 32.0],
        mask: 0,
        sample_map: Some(Arc::new(SampleTrackMap::default())),
    };
    let updated_map = Arc::new(SampleTrackMap::default());
    assert!(plan.matches([16.0, 24.0], 0, Some(&updated_map), false));
    assert!(!plan.matches([16.0, 24.0], 0, Some(&updated_map), true));
    assert!(!plan.matches([20.0, 24.0], 0, Some(&updated_map), false));
}
