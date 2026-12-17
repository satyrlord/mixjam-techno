use super::*;
use crate::{analysis::SoundEvidence, application::SampleTrackMap, engine::TICKS_PER_BAR};

fn noise(seed: u32) -> Vec<f32> {
    let mut state = seed;
    (0..4 * 48_000)
        .map(|_| {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            (state as f32 / 4294967296.0 - 0.5) * 0.1
        })
        .collect()
}

#[test]
fn export_recovers_a_quiet_source_only_when_present_and_enabled() {
    use crate::{engine::Clip, library::Sample, test_folder::TestFolder};
    let folder = TestFolder::new("mixjam-verified-audio");
    let path = folder.join("source.wav");
    let mut dry = noise(42);
    let mut music = noise(93);
    for (i, (x, y)) in dry.iter_mut().zip(&mut music).enumerate() {
        let t = i as f64 / 48000.;
        let tone = |hz: f64| (std::f64::consts::TAU * hz * t).sin();
        *x += (0.1 * tone(5200.) * (0.75 + 0.25 * (t * 90.).sin())) as f32;
        *y += (1..=10)
            .map(|k| 0.15 * tone(440. * f64::from(k)) / f64::from(k))
            .sum::<f64>() as f32;
    }
    let mix = music.iter().zip(&dry).map(|(y, x)| y + 0.15 * x).collect();
    let inverted_mix = music.iter().zip(&dry).map(|(y, x)| y - 0.15 * x).collect();
    let pcm = |samples| Pcm {
        samples,
        sample_rate: 48000,
        channels: 1,
    };
    pcm(dry).write_wav(&path).unwrap();
    let sample = Sample {
        id: 1,
        code: String::new(),
        name: "Unnamed".into(),
        group_name: String::new(),
        bars: 2,
        offset: 0,
        length: 384000,
        frame_count: 192000,
        sample_rate: 48000,
        source_bpm: 120.,
        channels: 1,
        wav_path: Some(path.clone()),
        digest: None,
    };
    let library = Arc::new(Library::fixture(vec![
        sample.clone(),
        Sample {
            id: 2,
            source_bpm: 140.,
            ..sample.clone()
        },
        Sample {
            id: 3,
            wav_path: None,
            ..sample
        },
    ]));
    let mut project = Project {
        bpm: 120.,
        clips: vec![Clip {
            id: 1,
            sample_id: 1,
            track: 0,
            start_tick: 0,
            length_ticks: 2 * TICKS_PER_BAR,
            offset_frames: 0,
            gain: 1.,
            pitch_cents: 0,
            reverse: false,
            fades: Default::default(),
        }],
        ..Default::default()
    };
    let cancel = AtomicBool::new(false);
    let analyze = |project: &Project, audio: &Pcm| {
        DirectorAudio::recording_analysis(project.clone(), library.clone())(audio, 120., &cancel)
            .unwrap()
    };
    let mix = pcm(mix);
    let inverted_mix = pcm(inverted_mix);
    let music = pcm(music);
    let baseline = DirectorAudio::analyze_recording(&mix, 120., &cancel).unwrap();
    let inverted_baseline = DirectorAudio::analyze_recording(&inverted_mix, 120., &cancel).unwrap();
    assert!(baseline[0].1.events[0] < 0.5);
    assert!(analyze(&project, &mix)[0].1.events[0] >= CONFIDENCE);
    assert_eq!(analyze(&project, &inverted_mix), inverted_baseline);
    assert_eq!(
        DirectorAudio::recording_analysis(project.clone(), library.clone())(&mix, 140., &cancel)
            .unwrap(),
        DirectorAudio::analyze_recording(&mix, 140., &cancel).unwrap()
    );
    project.tracks[0].polarity_inverted = true;
    assert_eq!(analyze(&project, &mix), baseline);
    assert!(analyze(&project, &inverted_mix)[0].1.events[0] >= CONFIDENCE);
    project.tracks[0].polarity_inverted = false;
    assert_eq!(
        analyze(&project, &music),
        DirectorAudio::analyze_recording(&music, 120., &cancel).unwrap()
    );
    project.tracks[0].muted = true;
    assert_eq!(analyze(&project, &mix), baseline);
    project.tracks[0].muted = false;
    project.clips[0].reverse = true;
    assert_eq!(analyze(&project, &mix), baseline);
    project.clips[0].reverse = false;
    project.clips[0].pitch_cents = 100;
    assert_eq!(analyze(&project, &mix), baseline);
    project.clips[0].pitch_cents = 0;
    project.clips[0].length_ticks = TICKS_PER_BAR;
    assert_eq!(analyze(&project, &mix), baseline);
    project.clips[0].length_ticks = 2 * TICKS_PER_BAR;
    for rejected_id in [2, 3] {
        project.clips[0].sample_id = rejected_id;
        assert_eq!(analyze(&project, &mix), baseline);
    }
    let base_clip = Clip {
        sample_id: 1,
        ..project.clips[0].clone()
    };
    project.clips = (0..MAX_REFERENCES as u64 + 4)
        .map(|i| Clip {
            id: i + 1,
            start_tick: (i as u32 + 4) * 2 * TICKS_PER_BAR,
            ..base_clip.clone()
        })
        .chain([Clip {
            id: 100,
            length_ticks: 4 * TICKS_PER_BAR,
            ..base_clip
        }])
        .collect();
    assert!(analyze(&project, &mix)[0].1.events[0] >= CONFIDENCE);
}

#[test]
fn matching_needs_sustained_audio_at_the_placed_position() {
    let dry = noise(42);
    let unrelated = noise(93);
    let mut mix: Vec<_> = dry
        .iter()
        .zip(&unrelated)
        .map(|(x, y)| 0.2 * x + y)
        .collect();
    assert!(matches_audio(&dry, &mix));
    assert!(broadband(&dry) && sustained(&dry));
    assert!(!matches_audio(&dry, &unrelated));
    let mut first_half_only = mix.clone();
    first_half_only[96000..].copy_from_slice(&unrelated[96000..]);
    assert!(!matches_audio(&dry, &first_half_only));
    mix[..96000].copy_from_slice(&unrelated[..96000]);
    assert!(!matches_audio(&dry, &mix));
    mix.rotate_left(24000);
    assert!(!matches_audio(&dry, &mix));
    mix[..175000].fill(0.0);
    assert!(!sustained(&mix));
    assert!(!sustained(&[]));
    assert!(!sustained(&[1.0; 100]));
    assert!(!broadband(&[0.0; 4000]));
    assert!(!matches_audio(&[], &[]));
}

#[test]
fn an_instrument_sharing_high_harmonics_is_not_a_recording_match() {
    let tone = |i: usize, k: usize| {
        (std::f64::consts::TAU * 440.0 * k as f64 * i as f64 / 48000.0).sin() as f32
    };
    let single: Vec<f32> = (0..192000).map(|i| 0.1 * tone(i, 8)).collect();
    let pair: Vec<f32> = (0..192000)
        .map(|i| 0.1 * tone(i, 7) + 0.05 * tone(i, 9))
        .collect();
    let instrument: Vec<f32> = (0..192000)
        .map(|i| (1..=10).map(|k| 0.15 * tone(i, k) / k as f32).sum())
        .collect();
    // The pair by itself passes correlation. Spectral concentration must veto it.
    assert!(matches_audio(&pair, &instrument));
    for reference in [&single, &pair] {
        assert!(!broadband(reference));
        assert!(nature_confidence(reference, 48000).is_none());
    }
}

#[test]
fn confirmed_window_crossing_an_analysis_boundary_keeps_the_onset() {
    let t = TICKS_PER_BAR;
    let low = SoundEvidence::default();
    let mut high = SoundEvidence {
        events: [0.1, 0.2, 0.3],
        music: [0.2; 5],
    };
    super::super::super::director::strengthen_nature(&mut high, 0.9);
    assert_eq!(high.music, [0.2; 5]);
    assert!((high.events[0] - 0.9).abs() < 0.00001);
    assert!((high.events[1] / high.events[2] - 2.0 / 3.0).abs() < 0.00001);
    let mut events = vec![([0, 2 * t], low), ([2 * t, 4 * t], low)];
    insert_window(&mut events, 3 * t / 2, 7 * t / 2, high);
    assert_eq!(
        events,
        vec![
            ([0, 3 * t / 2], low),
            ([3 * t / 2, 7 * t / 2], high),
            ([7 * t / 2, 4 * t], low)
        ]
    );
    let unchanged = events.clone();
    insert_window(&mut events, t, 3 * t, high);
    assert_eq!(events, unchanged);
    let map = SampleTrackMap::recording(events);
    assert_eq!(map.next_director_cue(0, 4 * t), Some(3 * t / 2));
    assert_eq!(
        map.director_events(3 * t / 2, 7 * t / 2),
        vec![(high, 1.0, false)]
    );
}

#[test]
fn cancelled_and_empty_projects_do_not_supply_evidence() {
    let pcm = Pcm {
        sample_rate: 48000,
        channels: 1,
        samples: noise(12),
    };
    let analyze =
        || DirectorAudio::recording_analysis(Project::default(), Arc::new(Library::empty()));
    let cancel = AtomicBool::new(false);
    assert_eq!(
        analyze()(&pcm, 120.0, &cancel).unwrap(),
        DirectorAudio::analyze_recording(&pcm, 120.0, &cancel).unwrap()
    );
    assert!(analyze()(&pcm, 120.0, &AtomicBool::new(true)).is_err());
}
