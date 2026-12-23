use super::*;

#[test]
fn beat_clock_exact_boundaries_and_sections() {
    let sections = vec![
        Section {
            start_tick: 0,
            name: "Intro".into(),
        },
        Section {
            start_tick: 512,
            name: "Drop".into(),
        },
    ];
    let c0 = BeatClock::from_tick(0, 138.0, &sections);
    assert_eq!(c0.bar_index, 0);
    assert_eq!(c0.beat_in_bar, 0);
    assert_eq!(c0.beat_phase, 0.0);
    assert_eq!(c0.bar_phase, 0.0);
    assert_eq!(c0.section_name.as_deref(), Some("Intro"));

    let c_mid = BeatClock::from_tick(256 + 64 + 32, 138.0, &sections);
    assert_eq!(c_mid.bar_index, 1);
    assert_eq!(c_mid.beat_in_bar, 1);
    assert!((c_mid.beat_phase - 0.5).abs() < 1e-6);
    assert!((c_mid.bar_phase - 96.0 / 256.0).abs() < 1e-6);
    assert_eq!(c_mid.section_name.as_deref(), Some("Intro"));

    let c_drop = BeatClock::from_tick(512, 138.0, &sections);
    assert_eq!(c_drop.bar_index, 2);
    assert_eq!(c_drop.beat_in_bar, 0);
    assert_eq!(c_drop.section_index, Some(1));
    assert_eq!(c_drop.section_name.as_deref(), Some("Drop"));
}

#[test]
fn clip_envelope_matches_fades_trim_and_reverse() {
    use crate::engine::{Fade, FadeCurve, Fades};
    use crate::peaks::Peaks;
    // Build a 1-second ramp from 0.2 to 1.0 at 44100 Hz.
    let pcm = crate::audio::Pcm {
        sample_rate: 44_100,
        channels: 1,
        samples: (0..44_100)
            .map(|i| 0.2 + 0.8 * (i as f32 / 44_099.0))
            .collect(),
    };
    let peaks = Peaks::from_pcm(&pcm);
    let fpt = 44_100.0 * 240.0 / 120.0 / 256.0;
    let fwd = ClipEnvelopeKey {
        offset_frames: 0,
        length_ticks: 64,
        reverse: false,
        fades: Fades {
            fade_in: Fade {
                ticks: 32,
                curve: FadeCurve::Linear,
            },
            fade_out: Fade {
                ticks: 0,
                curve: FadeCurve::Linear,
            },
        },
        clock: None,
    };
    let scale = 1.0 / peaks.loudest().max(WAVE_FLOOR);
    let level = |key: ClipEnvelopeKey, tick: f64| {
        let (_, sound_end) = clip_sound_span(key, peaks.frames, fpt);
        let gain = clip_fade_gain(key.fades, sound_end, tick) * scale;
        clip_scaled_peak_range(key, &peaks, (tick, tick + 1.0), gain, fpt, fpt)[1]
    };
    let (early, later) = (level(fwd, 4.0), level(fwd, 48.0));
    assert!(
        later > early + 0.2,
        "fade-in & ramp: early={early}, later={later}"
    );
    let halfway = clip_fade_gain(fwd.fades, 64.0, 16.0);
    assert!(
        (halfway - 0.5).abs() < 1e-6,
        "halfway up the fade: {halfway}"
    );

    let rev = ClipEnvelopeKey {
        reverse: true,
        fades: Fades::default(),
        ..fwd
    };
    let (rev_start, rev_end) = (level(rev, 4.0), level(rev, 56.0));
    assert!(
        rev_start > rev_end,
        "reversed plays louder end first: {rev_start} vs {rev_end}"
    );
}

#[test]
fn sound_family_strips_trailing_sibling_index() {
    assert_eq!(sound_family("Deep chord 12"), "Deep chord");
    assert_eq!(sound_family("Acid_04"), "Acid");
    assert_eq!(sound_family("Analog kick"), "Analog kick");
}

#[test]
fn band_features_track_volume_changes_treble_energy_and_kick_punch() {
    let rate = 48_000;
    let features_of = |freq_hz: f32, amp: f32| {
        let mut bands = BandAnalyzer::new(rate);
        bands.push_interleaved(&sine_interleaved(freq_hz, rate, 4096, amp), 2, 0);
        let features = bands.latest().clone();
        (bands, features)
    };

    // Quiet 90 Hz bass (-36 dBFS) vs loud 90 Hz bass (-6 dBFS).
    let (_, quiet) = features_of(90.0, 0.016);
    let (mut bands, loud) = features_of(90.0, 0.5);
    assert!(
        loud.level - quiet.level >= 0.40,
        "loud vs quiet level delta too small: loud={} quiet={}",
        loud.level,
        quiet.level
    );
    assert!(
        loud.fast[0] - quiet.fast[0] >= 0.50,
        "loud vs quiet bass delta too small: loud={} quiet={}",
        loud.fast[0],
        quiet.fast[0]
    );
    // Sound after silence is all rise, so the flux reaches its top.
    let flux = bands
        .stamped()
        .iter()
        .map(|(_, features)| features.flux)
        .fold(0.0, f32::max);
    assert_eq!(flux, 1.0);

    // 6 kHz treble energy must register strongly (not divided down by 1000+ bins).
    let (_, treble) = features_of(6000.0, 0.45);
    assert!(
        treble.fast[3] > 0.60,
        "expected treble energy > 0.60, got {}",
        treble.fast[3]
    );

    // Kick hit produces high punch, then 250ms silence drops fast[0] quickly.
    assert!(
        loud.punch[0] > 0.35,
        "expected kick punch > 0.35, got {}",
        loud.punch[0]
    );
    // 24 pushes of 512 frames are 256 ms.
    let silence = vec![0.0_f32; 512 * 2];
    let quickly = (0..24).any(|_| {
        bands.push_interleaved(&silence, 2, 0);
        bands.latest().fast[0] < 0.15
    });
    assert!(quickly, "fast[0] did not fall below 0.15 in 250 ms");
}

#[test]
fn sample_track_map_cleans_names_assigns_categories_and_respects_audibility() {
    use crate::application::{EditCommand, clean_sample_display_name, sample_category_code};
    use crate::engine::{Clip, Project};
    use crate::library::{Library, Sample};

    assert_eq!(
        clean_sample_display_name(" I need Oxygen.wav "),
        "I need Oxygen"
    );
    assert_eq!(clean_sample_display_name("Lush & Erie.WAV"), "Lush & Erie");
    assert_eq!(clean_sample_display_name(".wav"), ".wav");

    assert_eq!(sample_category_code("Bass", "Sub"), ['B', 'A']);
    assert_eq!(
        sample_category_code("Loop", "Rolling Bassline 1"),
        ['B', 'A']
    );
    assert_eq!(sample_category_code("Wave", "Dream Lead.wav"), ['L', 'D']);
    assert_eq!(sample_category_code("Sphere", "Nebula"), ['S', 'P']);
    assert_eq!(sample_category_code("Sequence", "Arp"), ['S', 'Q']);
    assert_eq!(sample_category_code("Loop", "Groove 01"), ['L', 'P']);
    for drum in ["Rimshot 2", "hihat_03", "OpenHat", "Dry-Claps"] {
        assert_eq!(sample_category_code("Loop", drum), ['D', 'R'], "{drum}");
    }
    assert_eq!(sample_category_code("Loop", "SubBass 4"), ['B', 'A']);
    // A category inside another word is not that category.
    for other in ["What a night", "Primal", "Sharp", "Padded cell"] {
        let code = sample_category_code("Loop", other);
        let expected = if other == "Padded cell" {
            ['P', 'D']
        } else {
            ['L', 'P']
        };
        assert_eq!(code, expected, "{other}");
    }

    let make_sample = |id: u32, name: &str, group: &str| Sample {
        id,
        code: format!("S{id}"),
        name: name.into(),
        bars: 1,
        group_name: group.into(),
        offset: 0,
        length: 88_200,
        frame_count: 44_100,
        sample_rate: 44_100,
        source_bpm: 140.0,
        channels: 1,
        wav_path: Some(std::path::PathBuf::from(format!("{name}.wav"))),
        digest: None,
    };
    let library = Arc::new(Library::fixture(vec![
        make_sample(1, "Butter and Bread.wav", "Lead"),
        make_sample(2, "Shimmer Glimmer.WAV", "Voice"),
    ]));
    let project = Project {
        clips: vec![
            Clip {
                id: 1,
                sample_id: 1,
                track: 0,
                start_tick: 0,
                length_ticks: 64,
                offset_frames: 0,
                gain: 1.0,
                fades: Default::default(),
                pitch_cents: 0,
                reverse: false,
            },
            Clip {
                id: 2,
                sample_id: 2,
                track: 1,
                start_tick: 32,
                length_ticks: 64,
                offset_frames: 0,
                gain: 1.0,
                fades: Default::default(),
                pitch_cents: 0,
                reverse: false,
            },
        ],
        ..Default::default()
    };
    let mut session = crate::application::Session::headless(library, project).unwrap();
    let map = session.sample_track_map();
    assert!(Arc::ptr_eq(&map, &session.sample_track_map()));
    let tag0 = map.at(0, 10).unwrap();
    assert_eq!(tag0.name, "Butter and Bread");
    assert_eq!(tag0.category, ['L', 'D']);
    assert!(map.at(1, 10).is_none());
    let tag1 = map.at(1, 40).unwrap();
    assert_eq!(tag1.name, "Shimmer Glimmer");
    assert_eq!(tag1.category, ['V', 'O']);

    let mut track0 = session.project().tracks[0].clone();
    track0.muted = true;
    session
        .edit(EditCommand::SetTrack {
            index: 0,
            track: Box::new(track0.clone()),
        })
        .unwrap();
    let muted_map = session.sample_track_map();
    assert!(muted_map.at(0, 10).is_none());
    assert!(muted_map.at(1, 40).is_some());

    track0.muted = false;
    track0.solo = true;
    session
        .edit(EditCommand::SetTrack {
            index: 0,
            track: Box::new(track0),
        })
        .unwrap();
    let solo_map = session.sample_track_map();
    assert!(solo_map.at(0, 10).is_some());
    assert!(solo_map.at(1, 40).is_none());

    // A level change keeps the map. A song change makes another one.
    let mut track1 = session.project().tracks[1].clone();
    track1.gain = 0.5;
    session
        .edit(EditCommand::SetTrack {
            index: 1,
            track: Box::new(track1),
        })
        .unwrap();
    let same = session.sample_track_map();
    assert_eq!(*same, *solo_map);
    session.new_mix().unwrap();
    assert!(session.sample_track_map().at(0, 10).is_none());
}

#[test]
fn the_beat_clock_shares_its_sections_until_they_change() {
    use crate::application::{EditCommand, Session};
    use crate::engine::Project;
    use crate::library::Library;
    let mut session = Session::headless(Arc::new(Library::empty()), Project::default()).unwrap();
    assert_eq!(session.live_beat_clock().now().section_name, None);
    let intro = vec![Section {
        start_tick: 0,
        name: "Intro".into(),
    }];
    session.edit(EditCommand::SetSections(intro)).unwrap();
    let name = session.live_beat_clock().now().section_name;
    assert_eq!(name.as_deref(), Some("Intro"));
}

#[test]
fn the_beat_clock_runs_smoothly_between_ticks() {
    let clock = BeatClock::from_ticks(256.0 + 64.0 + 16.5, 140.0, &[]);
    assert_eq!(clock.tick, 336);
    assert_eq!(clock.bar_index, 1);
    assert_eq!(clock.beat_in_bar, 1);
    assert!((clock.beat_phase - 16.5 / 64.0).abs() < 1e-6);
    assert!((clock.bar_phase - 80.5 / 256.0).abs() < 1e-6);
    assert_eq!(BeatClock::from_ticks(-5.0, 140.0, &[]).tick, 0);
    assert_eq!(
        BeatClock::from_ticks(512.0, 140.0, &[]),
        BeatClock::from_tick(512, 140.0, &[])
    );
}

#[test]
fn the_timeline_gives_the_features_of_the_sound_at_a_frame() {
    let stamped = |end: u64, level: f32| {
        (
            end,
            BandFeatures {
                level,
                ..BandFeatures::default()
            },
        )
    };
    let mut timeline = FeatureTimeline::default();
    assert!(timeline.at(0).is_none());
    timeline.extend(&[stamped(256, 0.1), stamped(512, 0.2)], 48_000);
    timeline.extend(&[stamped(768, 0.3)], 48_000);
    // Before the oldest, the oldest; between two, the one before; past the
    // newest, the newest.
    assert_eq!(timeline.at(100).unwrap().level, 0.1);
    assert_eq!(timeline.at(511).unwrap().level, 0.1);
    assert_eq!(timeline.at(512).unwrap().level, 0.2);
    assert_eq!(timeline.at(10_000).unwrap().level, 0.3);
    assert_eq!(timeline.newest_frame(), Some(768));
    // It keeps one second.
    timeline.extend(&[stamped(768 + 48_000, 0.4)], 48_000);
    assert_eq!(timeline.at(0).unwrap().level, 0.3);
    timeline.extend(&[stamped(768 + 48_001, 0.5)], 48_000);
    assert_eq!(timeline.at(0).unwrap().level, 0.4);
    // A ring that starts again starts the timeline again.
    timeline.extend(&[stamped(256, 0.6)], 48_000);
    assert_eq!(timeline.newest_frame(), Some(256));
    assert_eq!(timeline.at(0).unwrap().level, 0.6);
    timeline.clear();
    assert!(timeline.at(0).is_none());
}

/// A sine in a band reads as the band's FFT bins read it before: its level
/// on the shaders' scale is that of its peak power, and the steep filters
/// keep it out of the next band.
#[test]
fn a_sine_lights_its_band_at_the_level_of_its_power() {
    let mut bands = BandAnalyzer::new(48_000);
    let amp = 0.5_f32;
    bands.push_interleaved(&sine_interleaved(100.0, 48_000, 48_000, amp), 2, 48_000);
    let features = bands.latest().clone();
    let peak_db = 20.0 * amp.log10();
    let expected = ((peak_db + 48.0) / 44.0).powf(1.65);
    assert!((features.fast[0] - expected).abs() < 0.02, "{features:?}");
    assert!(
        features.fast[1] < 0.3 && features.fast[2] < 0.05,
        "{features:?}"
    );
    let rms_db = 20.0 * (amp / 2.0_f32.sqrt()).log10();
    let level = ((rms_db + 48.0) / 44.0).powf(1.5);
    assert!((features.level - level).abs() < 0.02, "{features:?}");
    // Each block of 256 frames is stamped with the frame that ends it.
    let ends: Vec<u64> = bands.stamped().iter().map(|(end, _)| *end).collect();
    assert_eq!(ends.len(), 48_000 / 256);
    assert_eq!(ends[0], 256);
    assert!(ends.windows(2).all(|pair| pair[1] - pair[0] == 256));
}

#[test]
fn stopping_clears_band_followers_without_losing_the_held_spectrum() {
    let mut bench = Bench::new(AnalyzerConfig {
        reset_on_play: false,
        ..Default::default()
    });
    bench.transport(true, 1);
    assert_eq!(bench.play(90.0, (0.8, 0.8)), Heard::Spectrum);
    let loud = bench.state.build_snapshot();
    assert!(loud.frames_analyzed > 0);
    assert!(
        loud.band_features.slow[0] > 0.15,
        "{:?}",
        loud.band_features
    );
    assert!(loud.band_features.fast[0] > 0.6, "{:?}", loud.band_features);

    // Pause skips preview/idle audio in the ring and clears band followers,
    // even when Pause and Play arrive before the next poll.
    write_sine(&mut bench.writer, 90.0, (0.9, 0.9));
    bench.transport(false, 1);
    bench.transport(true, 2);

    let silent = vec![0.0_f32; 512 * 2];
    for &sample in &silent {
        bench.writer.sample(Some(sample), sample);
    }
    bench.writer.finish(0);
    assert_eq!(bench.state.poll_audio(), Heard::Spectrum);
    let after = bench.state.build_snapshot();
    assert_eq!(after.frames_analyzed, loud.frames_analyzed);
    assert_eq!(after.band_features.fast, [0.0; 4]);
    assert_eq!(after.band_features.slow, [0.0; 4]);
    assert_eq!(after.band_features.level, 0.0);

    // Extreme finite stereo values do not overflow mid/side downmix into NaN.
    let mut bands = BandAnalyzer::new(BENCH_RATE);
    let extreme = vec![f32::MAX; 512];
    bands.push_interleaved(&extreme, 2, 256);
    assert!(bands.latest().fast.iter().all(|v| v.is_finite()));
    bands.reset();
    assert_eq!(*bands.latest(), BandFeatures::default());
}
