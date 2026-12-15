use super::*;
use crate::{audio::Pcm, engine::TICKS_PER_BAR, library::Sample, test_folder::TestFolder};

fn fixture(root: &TestFolder) -> Arc<Library> {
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
        group_name: String::new(),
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
    let features = spectrum::extract(&library, job.crops[0].source).unwrap();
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
    assert_eq!(job_copy.first_onset(0, tick), Some(0));
    assert_eq!(job_copy.first_onset(tick, 21 * tick), None);
    assert_eq!(job_copy.first_onset(8 * tick, 22 * tick), Some(22 * tick));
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
        if spectrum::extract(&job.library, crop.source).is_some() {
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
