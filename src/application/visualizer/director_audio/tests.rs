use super::*;
use crate::{audio::Pcm, engine::TICKS_PER_BAR, library::Sample, test_folder::TestFolder};

fn fixture(root: &TestFolder) -> Arc<Library> {
    grouped_fixture(root, "")
}

fn grouped_fixture(root: &TestFolder, group: &str) -> Arc<Library> {
    let path = root.join("001.wav");
    let mut samples = vec![0.0; 48_000];
    samples.extend(
        (0..48_000).map(|i| (std::f64::consts::TAU * 375.0 * i as f64 / 48_000.0).sin() as f32),
    );
    Pcm {
        sample_rate: 48_000,
        channels: 1,
        samples,
    }
    .write_wav(&path)
    .unwrap();
    Arc::new(Library::fixture(vec![Sample {
        id: 1,
        code: String::new(),
        name: String::new(),
        group_name: group.into(),
        bars: 1,
        offset: 0,
        length: 192_000,
        frame_count: 96_000,
        sample_rate: 48_000,
        source_bpm: 120.0,
        channels: 1,
        wav_path: Some(path),
        digest: None,
    }]))
}

fn clip(id: u64, bar: u32) -> Clip {
    Clip {
        id,
        sample_id: 1,
        track: 0,
        start_tick: bar * TICKS_PER_BAR,
        length_ticks: TICKS_PER_BAR,
        offset_frames: 48_000,
        gain: 1.0,
        pitch_cents: 0,
        reverse: false,
        fades: Default::default(),
    }
}

fn map(library: &Arc<Library>, clips: Vec<Clip>) -> SampleTrackMap {
    let project = Project {
        bpm: 120.0,
        clips,
        ..Project::default()
    };
    let channels = active_channels(&project, &[true; crate::engine::TRACK_COUNT]);
    SampleTrackMap {
        audio: DirectorAudio::new(&project, library, &channels),
        ..Default::default()
    }
}

#[test]
fn opaque_audio_is_trimmed_shared_and_reused_only_in_its_windows() {
    let root = TestFolder::new("mixjam-director");
    let library = fixture(&root);
    let muted = Clip {
        gain: 0.0,
        ..clip(3, 3)
    };
    let silent = Clip {
        offset_frames: 0,
        length_ticks: TICKS_PER_BAR / 2,
        ..clip(4, 4)
    };
    let source = map(&library, vec![clip(1, 2), clip(2, 0), muted, silent]);
    let job = source.audio.job.as_ref().unwrap();
    assert!(job.queued.get().is_none());
    assert_eq!(job.crops.len(), 2);
    assert_eq!(job.crops[0].spans[0], [0, TICKS_PER_BAR / 2]);
    source.wait_for_director_audio();
    let replay = source.clone();
    assert!(replay.director_audio_ready());
    assert_eq!(replay.director_audio_revision(), 1);
    let all = replay.director_events(0, 5 * TICKS_PER_BAR);
    assert_eq!(all.len(), 1);
    let (mono, rate) = spectrum::read_source(&library, job.crops[0].source).unwrap();
    let features = spectrum::describe(&mono, rate).unwrap();
    assert!(features[10] > 0.99);
    let (probabilities, share, entering) = all[0];
    assert!(entering);
    assert_eq!(share, 0.1);
    assert_eq!(probabilities, super::super::director::sound(&features));
    assert!(probabilities.events.iter().all(|v| (0.0..=1.0).contains(v)));
    assert!(probabilities.events.iter().sum::<f32>() <= 1.00001);
    assert_eq!(
        replay.director_events(2 * TICKS_PER_BAR, 3 * TICKS_PER_BAR),
        [(probabilities, 0.5, true)]
    );
    assert!(
        source
            .director_events(TICKS_PER_BAR / 2, 2 * TICKS_PER_BAR)
            .is_empty()
    );
    assert!(
        source
            .director_events(3 * TICKS_PER_BAR, 5 * TICKS_PER_BAR)
            .is_empty()
    );
    assert!(source.director_events(1, 1).is_empty());
}

#[test]
fn a_long_clip_uses_the_source_at_each_bookmark_in_both_directions() {
    let root = TestFolder::new("mixjam-director-span");
    let library = fixture(&root);
    for reverse in [false, true] {
        let project = Project {
            bpm: 120.0,
            sections: vec![crate::engine::Section {
                start_tick: TICKS_PER_BAR / 2,
                name: String::new(),
            }],
            clips: vec![Clip {
                offset_frames: 0,
                reverse,
                ..clip(1, 0)
            }],
            ..Project::default()
        };
        let source = SampleTrackMap {
            audio: DirectorAudio::new(&project, &library, &[[true, true]]),
            ..Default::default()
        };
        source.wait_for_director_audio();
        let half = TICKS_PER_BAR / 2;
        assert_eq!(source.director_events(0, half).is_empty(), !reverse);
        assert_eq!(
            source.director_events(half, TICKS_PER_BAR).is_empty(),
            reverse
        );
    }
}

#[test]
fn adjacent_placements_cover_one_contiguous_span() {
    let root = TestFolder::new("mixjam-director-adjacent");
    let library = fixture(&root);
    let second = Clip {
        start_tick: TICKS_PER_BAR / 2,
        ..clip(2, 0)
    };
    let source = map(&library, vec![second, clip(1, 0)]);
    source.wait_for_director_audio();
    let events = source.director_events(0, TICKS_PER_BAR);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].1, 1.0);
}

#[test]
fn recording_features_match_the_training_sweep_and_preserve_instrument_confidence() {
    for (rate, expected) in [
        (
            44100,
            [
                -70.75157, 12.05945, 9.02518, 2.34586, 2.81668, -38.60289, 2.30160,
            ],
        ),
        (
            48000,
            [
                -69.93871, 11.97283, 9.46902, 2.29750, 3.31675, -38.02308, 2.25684,
            ],
        ),
    ] {
        let mono: Vec<_> = (0..4 * rate)
            .map(|i: u32| {
                let t = f64::from(i) / f64::from(rate);
                let wave = |cycles: f64| (std::f64::consts::TAU * cycles).sin();
                let ramp = i.wrapping_mul(1664525).wrapping_add(1013904223) & 65535;
                (0.15 * wave(440. * t)
                    + 0.06 * wave(2600. * t + 600. * t * t)
                    + 0.012 * (f64::from(ramp) / 65536. - 0.5)) as f32
            })
            .collect();
        let features = calls::describe(&mono, rate).unwrap();
        for (index, reference) in [0, 12, 13, 43, 70, 99, 103].into_iter().zip(expected) {
            assert!(
                (features[index] - reference).abs() < 0.002,
                "{rate} Hz, {index}: {}",
                features[index]
            );
        }
        let mut instrument = SoundEvidence {
            events: [0.02, 0.01, 0.01],
            ..Default::default()
        };
        super::super::director::include_calls(&mut instrument, &features);
        assert!(instrument.events[0] <= 0.121);
        let sound = classify(&mono, rate, true).unwrap();
        assert!(sound.events[0] > 0.85);
        assert!(sound.events.iter().sum::<f32>() <= 1.00001);
    }
}

#[test]
fn broadband_noise_and_partial_windows_keep_the_original_result() {
    let mut state = 1u32;
    let noise: Vec<_> = (0..192000)
        .map(|_| {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            (state as f32 / 2.0_f32.powi(32) - 0.5) * 0.1
        })
        .collect();
    assert!(calls::describe(&noise, 48000).is_none());
    assert!(calls::describe(&noise[..191999], 48000).is_none());
    assert!(calls::describe(&noise, 96000).is_none());
    assert_eq!(
        classify(&noise, 48000, true),
        classify(&noise, 48000, false)
    );
}

#[test]
fn non_finite_and_overflowing_call_windows_preserve_valid_probabilities() {
    let rate = 48_000_u32;
    let sweep: Vec<_> = (0..4 * rate)
        .map(|i| {
            let t = f64::from(i) / f64::from(rate);
            let wave = |cycles: f64| (std::f64::consts::TAU * cycles).sin();
            (0.15 * wave(440. * t) + 0.06 * wave(2600. * t + 600. * t * t)) as f32
        })
        .collect();
    assert!(calls::describe(&sweep, rate).is_some());

    // Sample 1100 sits between frame 0 (0..1024) and frame 1 (1201..2225).
    let mut gap_nan = sweep.clone();
    gap_nan[1100] = f32::NAN;
    assert!(calls::describe(&gap_nan, rate).is_none());

    // Samples 6100..=6102 sit inside calls frame 5 (6005..7029) and between
    // spectrum::describe's 48 windows (4063..5087 and 8126..9150), overflowing FFT to NaN.
    let mut overflow = sweep;
    overflow[6100] = 3e38;
    overflow[6102] = 3e38;
    assert!(calls::describe(&overflow, rate).is_none());
    assert_eq!(
        classify(&overflow, rate, true),
        classify(&overflow, rate, false)
    );

    let mut base = SoundEvidence {
        events: [0.2, 0.2, 0.2],
        ..Default::default()
    };
    super::super::director::include_calls(
        &mut base,
        &[f32::NAN; super::super::director::CALL_FEATURES],
    );
    assert_eq!(base.events, [0.2, 0.2, 0.2]);
}

#[test]
fn single_long_placement_and_external_recording_detect_mid_clip_quiet_calls() {
    let rate = 48_000_u32;
    let window = 4 * rate as usize;
    let total = 9 * rate as usize * 2; // 9 bars = 18 seconds at 120 BPM
    let mut samples: Vec<f32> = (0..total)
        .map(|i| (std::f64::consts::TAU * 440.0 * i as f64 / f64::from(rate)).sin() as f32 * 0.15)
        .collect();
    for i in 0..window {
        let t = i as f64 / f64::from(rate);
        let wave = |cycles: f64| (std::f64::consts::TAU * cycles).sin();
        let ramp = (i as u32).wrapping_mul(1664525).wrapping_add(1013904223) & 65535;
        samples[3 * window + i] = (0.15 * wave(440. * t)
            + 0.06 * wave(2600. * t + 600. * t * t)
            + 0.012 * (f64::from(ramp) / 65536. - 0.5)) as f32;
    }
    let pcm = Pcm {
        sample_rate: rate,
        channels: 1,
        samples,
    };
    let end = 9 * TICKS_PER_BAR;
    let onset = 6 * TICKS_PER_BAR;
    let external = SampleTrackMap::recording(
        DirectorAudio::analyze_recording(&pcm, 120.0, &AtomicBool::new(false)).unwrap(),
    );
    assert_eq!(external.next_director_cue(0, end), Some(onset));

    let root = TestFolder::new("mixjam-single-call-wav");
    let path = root.join("master.wav");
    pcm.write_wav(&path).unwrap();
    let library = Arc::new(Library::fixture(vec![Sample {
        id: 1,
        code: String::new(),
        name: String::new(),
        group_name: "Pad".into(),
        bars: 9,
        offset: 0,
        length: total as u64,
        frame_count: total as u32,
        sample_rate: rate,
        source_bpm: 120.0,
        channels: 1,
        wav_path: Some(path),
        digest: None,
    }]));
    let placed = map(
        &library,
        vec![Clip {
            offset_frames: 0,
            length_ticks: end,
            ..clip(1, 0)
        }],
    );
    placed.wait_for_director_audio();
    assert_eq!(placed.next_director_cue(0, end), Some(onset));
    let events = placed.director_events(onset, 8 * TICKS_PER_BAR);
    assert_eq!(events.len(), 1);
    assert!(events[0].0.events[0] > 0.85);
    assert_eq!(events[0].1, 1.0);
    assert!(!events[0].2);
    assert!(
        recording_windows(
            Source {
                sample_id: 1,
                offset: 0,
                length: 0,
                channels: [true, true],
                reverse: false,
                recording: false,
            },
            [0, 0],
            0,
        )
        .is_empty()
    );
}

#[test]
fn one_long_placement_uses_its_source_clock_and_can_cue_inside_the_clip() {
    let root = TestFolder::new("mixjam-single-song");
    let library = fixture(&root);
    let original = Source {
        sample_id: 1,
        offset: 100,
        length: 60 * 44100,
        channels: [true, true],
        reverse: false,
        recording: false,
    };
    let end = 32 * TICKS_PER_BAR;
    let mut placements = vec![(
        Source {
            length: 60 * 48000,
            ..original
        },
        [0, end],
    )];
    split_long(&Project::default(), &library, &mut placements);
    assert_eq!(placements.len(), 15);
    assert_eq!(placements[3].0.offset, 100 + 12 * 48000);
    assert_eq!(placements[3].1[0], (end + 2) / 5);
    assert_eq!(placements.last().unwrap().1[1], end);
    let reversed = recording_windows(
        Source {
            reverse: true,
            ..original
        },
        [0, end],
        44100,
    );
    assert_eq!(reversed[0].0.offset, 100 + 56 * 44100);
    assert_eq!(reversed.last().unwrap().0.offset, 100);
    let long = recording_windows(
        Source {
            length: 3600 * 44100,
            ..original
        },
        [0, 1000 * TICKS_PER_BAR],
        44100,
    );
    assert_eq!(long.len(), MAX_CROPS);
    assert!(long.last().unwrap().0.offset > 3500 * 44100);
    let job = Job {
        library,
        crops: group_crops(placements),
        queued: OnceLock::new(),
        revision: AtomicUsize::new(0),
        complete: OnceLock::new(),
    };
    for (i, crop) in job.crops.iter().enumerate() {
        crop.evidence
            .set(SoundEvidence {
                events: [if i >= 3 { 0.91 } else { 0.1 }, 0., 0.],
                ..Default::default()
            })
            .unwrap();
    }
    let onset = job.crops[3].spans[0][0];
    assert_eq!(job.first_onset(0, end, &HashSet::new()), Some(onset));
    assert_eq!(job.first_onset(onset + 1, end, &HashSet::new()), None);
}

#[test]
fn recording_uses_only_stereo_pcm_and_its_native_clock() {
    let rate = 44_100;
    let mut samples = vec![0.0; 8 * rate];
    let mono: Vec<_> = (0..rate)
        .map(|i| (std::f32::consts::TAU * 375.0 * i as f32 / rate as f32).sin() * 0.5)
        .collect();
    samples.extend(mono.iter().flat_map(|x| [0.0, x * 2.0]));
    let pcm = Pcm {
        channels: 2,
        sample_rate: rate as u32,
        samples,
    };
    let cancel = AtomicBool::new(true);
    assert!(DirectorAudio::analyze_recording(&pcm, 120.0, &cancel).is_err());
    cancel.store(false, Ordering::Release);
    let events = DirectorAudio::analyze_recording(&pcm, 120.0, &cancel).unwrap();
    let features = spectrum::describe(&mono, pcm.sample_rate).unwrap();
    let probabilities = super::super::director::sound(&features);
    let source = SampleTrackMap::recording(events);
    assert!(source.title.is_empty() && source.sections.is_empty() && source.tracks.is_empty());
    assert!(source.director_audio_ready());
    assert_eq!(source.director_audio_revision(), 1);
    assert!(source.director_events(0, 2 * TICKS_PER_BAR).is_empty());
    assert_eq!(
        source.director_events(2 * TICKS_PER_BAR, 3 * TICKS_PER_BAR),
        [(probabilities, 0.5, false)]
    );
    assert!(
        source
            .director_events(5 * TICKS_PER_BAR / 2, 3 * TICKS_PER_BAR)
            .is_empty()
    );
}

#[test]
fn instrument_metadata_limits_false_field_cues_without_changing_shared_audio() {
    let root = TestFolder::new("instrument-cue");
    let library = grouped_fixture(&root, "Pads");
    let mut placed = map(&library, vec![clip(1, 0)]);
    let t = TICKS_PER_BAR;
    let job = Arc::get_mut(placed.audio.job.as_mut().unwrap()).unwrap();
    job.queued.get_or_init(|| {});
    job.crops[0].spans = vec![[0, 4 * t]];
    let raw = SoundEvidence {
        events: [0.96, 0.02, 0.01],
        music: [0., 0., 1., 0., 0.],
    };
    job.crops[0].evidence.set(raw).unwrap();
    let mut hidden = placed.clone();
    hidden.audio.hide_instrument_groups();
    assert_eq!(hidden.next_director_cue(0, t), Some(0));
    assert_eq!(hidden.director_events(0, t)[0].0, raw);
    assert_eq!(placed.next_director_cue(0, t), None);
    let limited = placed.director_events(0, t)[0].0;
    assert!(limited.events[0] < 0.25);
    assert_eq!(limited.music, raw.music);
    for group in [
        "Forest Ambiences",
        "Drone",
        "Church",
        "Paddington Station",
        "",
    ] {
        assert!(!instrument_group(group));
    }
}

#[test]
fn project_cues_require_a_new_sustained_source() {
    let root = TestFolder::new("mixjam-cue-onset");
    let library = fixture(&root);
    let source = map(
        &library,
        vec![clip(1, 0), clip(2, 8), clip(3, 14), clip(4, 17)],
    );
    let job = source.audio.job.as_ref().unwrap();
    let tick = TICKS_PER_BAR;
    let mut job_copy = Job {
        library: job.library.clone(),
        crops: Vec::new(),
        queued: OnceLock::new(),
        revision: AtomicUsize::new(0),
        complete: OnceLock::new(),
    };
    for (start, end, confidence) in [
        (0, 8, 0.95),
        (8, 12, 0.95),
        (14, 15, 0.99),
        (17, 20, 0.4),
        (22, 28, 0.93),
    ] {
        job_copy.crops.push(Crop {
            source: job.crops[0].source,
            spans: vec![[start * tick, end * tick]],
            evidence: OnceLock::from(SoundEvidence {
                events: [confidence, 0., 0.],
                ..Default::default()
            }),
        });
    }
    assert_eq!(job_copy.first_onset(0, tick, &HashSet::new()), Some(0));
    assert_eq!(job_copy.first_onset(tick, 21 * tick, &HashSet::new()), None);
    assert_eq!(
        job_copy.first_onset(8 * tick, 22 * tick, &HashSet::new()),
        Some(22 * tick)
    );
}

#[test]
fn rounding_an_entrance_to_the_next_downbeat_preserves_its_priority() {
    let root = TestFolder::new("mixjam-cue-rounding");
    let library = fixture(&root);
    let t = TICKS_PER_BAR;
    let source = map(
        &library,
        vec![Clip {
            start_tick: 14 * t - t / 4,
            ..clip(1, 0)
        }],
    );
    source.wait_for_director_audio();
    assert!(source.director_events(14 * t, 15 * t)[0].2);
}

#[test]
fn recording_cues_ignore_continuation_and_allow_reentry_after_silence() {
    let strong = SoundEvidence {
        events: [0.9, 0., 0.],
        ..Default::default()
    };
    let t = TICKS_PER_BAR;
    let source = SampleTrackMap::recording(vec![
        ([0, t], strong),
        ([t, 2 * t], strong),
        ([3 * t, 5 * t], strong),
    ]);
    assert_eq!(source.next_director_cue(1, 2 * t), None);
    assert_eq!(source.next_director_cue(1, 3 * t), Some(3 * t));
    assert_eq!(source.next_director_cue(3 * t, 2 * t), None);
}

#[test]
fn section_bookmark_split_preserves_sustained_cue_and_ignores_sub_fft_pickup() {
    let root = TestFolder::new("mixjam-cue-bookmark-split");
    let rate = 8_000_u32;
    let frames = 16 * rate;
    let path = root.join("field.wav");
    let samples = (0..frames)
        .map(|i| (std::f64::consts::TAU * 375.0 * i as f64 / f64::from(rate)).sin() as f32)
        .collect();
    Pcm {
        sample_rate: rate,
        channels: 1,
        samples,
    }
    .write_wav(&path)
    .unwrap();
    let library = Arc::new(Library::fixture(vec![Sample {
        id: 1,
        code: String::new(),
        name: String::new(),
        group_name: String::new(),
        bars: 8,
        offset: 0,
        length: u64::from(frames),
        frame_count: frames,
        sample_rate: rate,
        source_bpm: 120.0,
        channels: 1,
        wav_path: Some(path),
        digest: None,
    }]));
    let t = TICKS_PER_BAR;
    let project = Project {
        bpm: 120.0,
        sections: vec![
            crate::engine::Section {
                start_tick: 18 * t,
                name: String::new(),
            },
            crate::engine::Section {
                start_tick: 30 * t,
                name: String::new(),
            },
            crate::engine::Section {
                start_tick: 41 * t,
                name: String::new(),
            },
        ],
        clips: vec![
            Clip {
                offset_frames: 0,
                length_ticks: 5 * t,
                ..clip(1, 17)
            },
            Clip {
                offset_frames: 0,
                start_tick: 30 * t - 2,
                length_ticks: 4 * t + 2,
                ..clip(2, 0)
            },
            Clip {
                offset_frames: 4 * rate,
                length_ticks: 5 * t,
                ..clip(3, 40)
            },
        ],
        ..Project::default()
    };
    let source = SampleTrackMap {
        audio: DirectorAudio::new(&project, &library, &[[true, true]]),
        ..Default::default()
    };
    let job = source.audio.job.as_ref().unwrap();
    job.queued.get_or_init(|| {});
    for crop in &job.crops {
        if spectrum::read_source(&job.library, crop.source)
            .and_then(|(mono, rate)| spectrum::describe(&mono, rate))
            .is_some()
        {
            let tail_fade = crop.spans.iter().any(|s| s[0] == 41 * t);
            let p = if tail_fade { 0.1 } else { 0.92 };
            let _ = crop.evidence.set(SoundEvidence {
                events: [p, 0.0, 0.0],
                ..Default::default()
            });
        }
    }
    let _ = job.complete.set(());
    assert_eq!(source.next_director_cue(16 * t, 20 * t), Some(17 * t));
    assert_eq!(source.next_director_cue(28 * t, 32 * t), Some(30 * t));
    assert!(source.director_events(30 * t, 31 * t)[0].2);
    assert_eq!(source.next_director_cue(39 * t, 45 * t), None);
}

#[test]
fn rejected_work_releases_the_waiter() {
    let root = TestFolder::new("mixjam-director-cancel");
    let library = fixture(&root);
    let map = map(&library, vec![clip(1, 0)]);
    let job = map.audio.job.as_ref().unwrap();
    job.queued.get_or_init(|| drop(Work(Arc::downgrade(job))));
    assert!(map.director_audio_ready());
    assert_eq!(map.director_audio_revision(), 0);
}

#[test]
fn reversed_short_source_and_missing_audio_finish_without_stale_results() {
    let root = TestFolder::new("mixjam-director-reverse");
    let library = fixture(&root);
    let reversed = map(
        &library,
        vec![Clip {
            reverse: true,
            ..clip(1, 0)
        }],
    );
    reversed.wait_for_director_audio();
    assert!(reversed.director_events(0, TICKS_PER_BAR / 2).is_empty());
    assert_eq!(
        reversed
            .director_events(TICKS_PER_BAR / 2, TICKS_PER_BAR)
            .len(),
        1
    );
    let missing = map(&library, vec![clip(2, 0)]);
    drop(root);
    missing.wait_for_director_audio();
    assert!(missing.director_audio_ready());
    assert!(missing.director_events(0, TICKS_PER_BAR).is_empty());
    assert_eq!(missing.director_audio_revision(), 0);
}

#[test]
fn audible_sources_follow_mute_solo_zero_gain_and_channel_switches() {
    let mut project = Project::default();
    project.tracks[0].solo = true;
    project.tracks[0].left_enabled = false;
    let audible: Vec<_> = (0..project.tracks.len())
        .map(|i| project.track_sounds(i, project.any_solo()))
        .collect();
    let channels = active_channels(&project, &audible);
    assert_eq!(channels[0], [false, true]);
    assert_eq!(channels[1], [false, false]);
    project.tracks[0].gain = 0.0;
    assert_eq!(active_channels(&project, &audible)[0], [false, false]);
}

#[test]
fn split_cap_preserves_later_long_and_section_crossing_placement_spans() {
    let root = TestFolder::new("mixjam-director-split-cap");
    let rate = 8_000_u32;
    let frames = 36 * rate;
    let path = root.join("long.wav");
    let samples = (0..frames)
        .map(|i| (std::f64::consts::TAU * 375.0 * i as f64 / f64::from(rate)).sin() as f32)
        .collect();
    Pcm {
        sample_rate: rate,
        channels: 1,
        samples,
    }
    .write_wav(&path)
    .unwrap();
    let library = Arc::new(Library::fixture(vec![Sample {
        id: 1,
        code: String::new(),
        name: String::new(),
        group_name: String::new(),
        bars: 18,
        offset: 0,
        length: u64::from(frames),
        frame_count: frames,
        sample_rate: rate,
        source_bpm: 120.0,
        channels: 1,
        wav_path: Some(path),
        digest: None,
    }]));

    // Clip 0 adds one split and clips 1..128 add 254 splits (255 total), so
    // clip 128's [8..18] split is the 256th and clip 200 follows a pickup bookmark.
    let mut clips: Vec<Clip> = (0..129)
        .map(|i| Clip {
            id: i + 1,
            sample_id: 1,
            track: 0,
            start_tick: i as u32 * 20 * TICKS_PER_BAR,
            length_ticks: if i == 0 { 10 } else { 18 } * TICKS_PER_BAR,
            offset_frames: 0,
            gain: 1.0,
            pitch_cents: 0,
            reverse: false,
            fades: Default::default(),
        })
        .collect();
    let tail_start = 2600 * TICKS_PER_BAR;
    clips.push(Clip {
        id: 200,
        start_tick: tail_start,
        length_ticks: 16 * TICKS_PER_BAR,
        ..clips[0]
    });
    let project = Project {
        bpm: 120.0,
        sections: vec![crate::engine::Section {
            start_tick: tail_start + TICKS_PER_BAR / 4,
            name: String::new(),
        }],
        clips,
        ..Project::default()
    };
    let source = SampleTrackMap {
        audio: DirectorAudio::new(&project, &library, &[[true, true]]),
        ..Default::default()
    };
    let job = source.audio.job.as_ref().unwrap();
    assert!(job.crops.iter().all(|c| c.source.length <= 4 * rate));
    source.wait_for_director_audio();

    // Clip 128's 256th split retains its remaining [8..18] bars through bars 16..18.
    let capped_tail = 128 * 20 * TICKS_PER_BAR + 16 * TICKS_PER_BAR;
    let capped_events = source.director_events(capped_tail, capped_tail + 2 * TICKS_PER_BAR);
    assert_eq!(capped_events.len(), 1);
    assert_eq!(capped_events[0].1, 1.0);
    // The post-cap clip retains its full 16-bar span across both the bookmark and 8 bars.
    let after_bookmark =
        source.director_events(tail_start + TICKS_PER_BAR, tail_start + 5 * TICKS_PER_BAR);
    assert_eq!(after_bookmark.len(), 1);
    assert_eq!((after_bookmark[0].1, after_bookmark[0].2), (1.0, false));
    let second_half = source.director_events(
        tail_start + 10 * TICKS_PER_BAR,
        tail_start + 16 * TICKS_PER_BAR,
    );
    assert_eq!(second_half.len(), 1);
    assert_eq!((second_half[0].1, second_half[0].2), (1.0, false));
}

#[test]
#[ignore = "Set MIXJAM_DIRECTOR_PROJECT to a local song with available sample audio."]
fn director_audio_project() {
    let path = std::env::var_os("MIXJAM_DIRECTOR_PROJECT").unwrap();
    let (project, library, _) =
        crate::project_io::open_song(std::path::Path::new(&path), &Library::empty()).unwrap();
    let mut session = crate::application::Session::headless(Arc::new(library), project).unwrap();
    let start = std::time::Instant::now();
    let map = session.sample_track_map();
    let _ = map.director_audio_revision();
    let requested = start.elapsed();
    map.wait_for_director_audio();
    let crops = map.director_events(0, u32::MAX);
    assert_eq!(crops.len(), map.director_audio_revision());
    assert!(!crops.is_empty());
    assert!(
        crops
            .iter()
            .flat_map(|(p, _, _)| p.events.iter().chain(&p.music))
            .all(|x| x.is_finite())
    );
    eprintln!(
        "Request {requested:?}, complete {:?}, {} crops",
        start.elapsed(),
        crops.len()
    );
}
