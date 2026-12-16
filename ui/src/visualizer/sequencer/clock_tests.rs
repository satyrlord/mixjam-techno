use super::*;

#[test]
fn offline_clock_keeps_one_second_frame_step() {
    let mut seq = PartySequencer::default();
    let time = seq.advance_offline_motion(1.0, 0.0, 1.0, 0.0, &BeatClock::default(), false);

    assert!((time - 0.2).abs() < 1e-12);
    assert_eq!(seq.last_dt, 1.0);
}

#[test]
fn live_clock_caps_shader_step_but_keeps_elapsed_suspension_time() {
    let mut seq = PartySequencer::default();
    let start = std::time::Instant::now();
    let beat = BeatClock::default();
    seq.advance_live_motion(start, 0.0, 1.0, 0.0, &beat, false);
    seq.advance_live_motion(
        start + std::time::Duration::from_secs(2),
        0.0,
        1.0,
        0.0,
        &beat,
        false,
    );

    assert_eq!(seq.last_dt, 0.1);
    assert_eq!(seq.last_elapsed_dt, 2.0);
}

#[test]
fn smooth_pads_glide_slower_than_percussive_drops() {
    use super::super::drivers::Drivers;
    use mixjam_techno::application::analysis::BandFeatures;

    let pad = Drivers::of(&BandFeatures {
        fast: [0.35, 0.45, 0.40, 0.25],
        slow: [0.35, 0.45, 0.40, 0.25],
        punch: [0.02, 0.02, 0.01, 0.01],
        level: 0.55,
        flux: 0.04,
        spectrum_64: vec![0.3; 64],
        ..Default::default()
    });
    let drop = Drivers::of(&BandFeatures {
        fast: [0.90, 0.65, 0.70, 0.75],
        slow: [0.70, 0.55, 0.50, 0.55],
        punch: [0.88, 0.55, 0.60, 0.70],
        level: 0.85,
        flux: 0.82,
        spectrum_64: vec![0.7; 64],
        ..Default::default()
    });
    assert!(pad.smoothness() > 0.85);
    assert!(drop.smoothness() < 0.30);
    assert!(pad.motion_drive() * 2.0 < drop.motion_drive());

    let beat = BeatClock::default().with_song_bounds(Some(64.0), 0.0, 0.0);
    let mid_beat = BeatClock {
        bar_index: 20,
        ..beat.clone()
    };
    let mut seq_pad = PartySequencer::default();
    let mut seq_drop = PartySequencer::default();
    for _ in 0..120 {
        seq_pad.advance_offline_motion(
            1.0 / 60.0,
            pad.motion_drive(),
            pad.smoothness(),
            pad.level,
            &mid_beat,
            true,
        );
        seq_drop.advance_offline_motion(
            1.0 / 60.0,
            drop.motion_drive(),
            drop.smoothness(),
            drop.level,
            &mid_beat,
            true,
        );
    }
    assert!(
        seq_pad.last_speed * 1.8 < seq_drop.last_speed,
        "pad={} drop={}",
        seq_pad.last_speed,
        seq_drop.last_speed
    );
}

#[test]
fn fades_open_from_black_and_close_to_black_while_mid_song_breaks_stay_visible() {
    use mixjam_techno::application::{Section, TICKS_PER_BAR};

    let sections = vec![
        Section {
            start_tick: 0,
            name: "Fade In".into(),
        },
        Section {
            start_tick: 8 * TICKS_PER_BAR,
            name: "Breakdown".into(),
        },
        Section {
            start_tick: 16 * TICKS_PER_BAR,
            name: "Fade Out".into(),
        },
    ];
    let mut seq = PartySequencer::default();
    let step_at = |seq: &mut PartySequencer, bar: f32, level: f32, playing: bool| {
        let beat =
            BeatClock::from_ticks(f64::from(bar) * f64::from(TICKS_PER_BAR), 120.0, &sections)
                .with_song_bounds(Some(24.0), 8.0, 8.0);
        seq.advance_offline_motion(1.0 / 30.0, level * 0.4, 0.9, level, &beat, playing);
    };

    // Opening frame in Fade In starts at black and slow speed.
    step_at(&mut seq, 0.0, 0.0, true);
    assert!(seq.fade_visibility < 0.05, "start={}", seq.fade_visibility);
    assert!(seq.last_speed < 0.10, "start_speed={}", seq.last_speed);

    // Ramp through the 8-bar Fade In.
    for i in 1..=240 {
        let p = i as f32 / 240.0;
        step_at(&mut seq, p * 8.0, p * 0.6, true);
    }
    assert!(
        seq.fade_visibility > 0.85,
        "after_in={}",
        seq.fade_visibility
    );

    // Mid-song quiet Breakdown (zero level) slows down gently without blacking out.
    for i in 0..180 {
        step_at(&mut seq, 8.0 + (i as f32 / 180.0) * 7.5, 0.0, true);
    }
    assert!(
        seq.fade_visibility > 0.95,
        "mid_break={}",
        seq.fade_visibility
    );

    // Explicit Fade Out section glides smoothly to black and near-still speed.
    for i in 0..240 {
        let p = i as f32 / 240.0;
        step_at(&mut seq, 16.0 + p * 8.0, (1.0 - p) * 0.5, true);
    }
    assert!(seq.fade_visibility < 0.12, "end={}", seq.fade_visibility);
    assert!(seq.last_speed < 0.10, "end_speed={}", seq.last_speed);

    // Stopping live playback restores full visibility for browsing presets.
    for _ in 0..90 {
        step_at(&mut seq, 24.0, 0.0, false);
    }
    assert!(
        seq.fade_visibility > 0.98,
        "stopped={}",
        seq.fade_visibility
    );
}

#[test]
fn long_closing_clip_fade_uses_its_full_declared_span() {
    use mixjam_techno::application::{Section, TICKS_PER_BAR};

    let sections = [Section {
        start_tick: 0,
        name: "Outro".into(),
    }];
    let beat = |bar: f32| {
        BeatClock::from_ticks(f64::from(bar) * f64::from(TICKS_PER_BAR), 120.0, &sections)
            .with_song_bounds(Some(100.0), 0.0, 40.0)
    };
    assert_eq!(super::closing_fade_target(&beat(59.0), 59.0, 0.0), None);
    assert_eq!(
        super::closing_fade_target(&beat(60.0), 60.0, 0.0),
        Some(1.0)
    );
    let middle = super::closing_fade_target(&beat(80.0), 80.0, 1.0).unwrap();
    assert!((middle - 0.5).abs() < 1e-5, "middle={middle}");
    let quiet = super::closing_fade_target(&beat(80.0), 80.0, 0.0).unwrap();
    assert!(quiet > 0.0 && quiet < middle);
    assert_eq!(
        super::closing_fade_target(&beat(100.0), 100.0, 1.0),
        Some(0.0)
    );
}

#[test]
fn a_short_quiet_song_finishes_its_opening_before_the_closing_clip_fade() {
    let mut seq = PartySequencer::default();
    let beat = BeatClock::default().with_song_bounds(Some(8.0), 0.0, 4.0);
    assert_eq!(seq.fade_target(&beat, 4.0), 1.0);
    assert!(seq.fade_target(&beat, 6.0) < 0.5);
    assert_eq!(seq.fade_target(&beat, 8.0), 0.0);
}

#[test]
fn opening_fade_progress_is_not_reset_for_each_frame_in_the_first_quarter_bar() {
    use mixjam_techno::application::{Section, TICKS_PER_BAR};

    let sections = [Section {
        start_tick: 0,
        name: "Fade In".into(),
    }];
    let mut seq = PartySequencer::default();
    let mut visibility = Vec::new();
    for bar in [0.0_f32, 0.1, 0.2] {
        let beat =
            BeatClock::from_ticks(f64::from(bar) * f64::from(TICKS_PER_BAR), 120.0, &sections);
        seq.advance_offline_motion(1.0 / 30.0, 0.0, 1.0, 0.0, &beat, true);
        visibility.push(seq.fade_visibility);
    }
    assert!(visibility[1] > visibility[0], "{visibility:?}");
    assert!(visibility[2] > visibility[1], "{visibility:?}");
}

#[test]
fn seeking_back_to_the_opening_rearms_the_fade_once() {
    use mixjam_techno::application::{Section, TICKS_PER_BAR};

    let sections = [Section {
        start_tick: 0,
        name: "Fade In".into(),
    }];
    let auto = AutoAdvanceConfig {
        enabled: false,
        cadence: PartyCadence::Fixed(16),
        excluded_mask: 0,
        semantic: false,
    };
    let mut seq = PartySequencer::default();
    let mut preset = 0;
    let mut changed = false;
    let mut step_at = |bar: f32| {
        let beat =
            BeatClock::from_ticks(f64::from(bar) * f64::from(TICKS_PER_BAR), 120.0, &sections);
        seq.advance_offline_motion(1.0 / 30.0, 0.0, 1.0, 0.0, &beat, true);
        seq.update_beat(&mut preset, auto, &mut changed, &beat, true, None);
        seq.fade_visibility
    };
    let before_seek = step_at(4.0);
    assert!(before_seek > 0.5, "before seek={before_seek}");
    let after_seek = step_at(0.1);
    assert!(after_seek < 0.1, "after seek={after_seek}");

    // At the same position, the fade target stays fixed. The second frame
    // moves closer only if it keeps the progress made on the seek frame.
    let next_frame = step_at(0.1);
    assert!(next_frame > after_seek, "{after_seek} -> {next_frame}");
    let advancing = step_at(0.2);
    assert!(advancing > next_frame, "{next_frame} -> {advancing}");
}

#[test]
fn tunnel_travel_slows_for_ambient_caps_at_peak_and_splits_bands_cleanly() {
    use super::super::drivers::Drivers;
    use mixjam_techno::application::analysis::BandFeatures;

    let ambient = BandFeatures {
        fast: [0.16, 0.22, 0.18, 0.10],
        slow: [0.16, 0.22, 0.18, 0.10],
        punch: [0.01, 0.01, 0.01, 0.01],
        level: 0.24,
        flux: 0.03,
        spectrum_64: vec![0.15; 64],
        ..Default::default()
    };
    let peak = BandFeatures {
        fast: [0.95, 0.85, 0.90, 0.92],
        slow: [0.90, 0.80, 0.82, 0.85],
        punch: [0.95, 0.78, 0.85, 0.90],
        level: 0.96,
        flux: 0.90,
        spectrum_64: vec![0.85; 64],
        ..Default::default()
    };
    let bass_only = BandFeatures {
        fast: [1.0, 0.0, 0.0, 0.0],
        slow: [1.0, 0.0, 0.0, 0.0],
        punch: [1.0, 0.0, 0.0, 0.0],
        level: 0.80,
        flux: 0.45,
        spectrum_64: vec![0.0; 64],
        ..Default::default()
    };
    let high_mid_only = BandFeatures {
        fast: [0.0, 0.0, 0.9, 0.0],
        slow: [0.0, 0.0, 0.8, 0.0],
        punch: [0.0, 0.0, 0.9, 0.0],
        level: 0.55,
        flux: 0.50,
        spectrum_64: vec![0.0; 64],
        ..Default::default()
    };

    let bass_split = Drivers::of(&bass_only).split_bands(bass_only.slow);
    assert!(
        bass_split[0] > 0.60 && bass_split[0] < 0.92,
        "bass should compress cleanly: {bass_split:?}"
    );
    assert_eq!(bass_split[1], 0.0);
    assert_eq!(bass_split[2], 0.0);
    assert_eq!(bass_split[3], 0.0);

    let mid_split = Drivers::of(&high_mid_only).split_bands(high_mid_only.slow);
    assert_eq!(mid_split[0], 0.0);
    assert_eq!(mid_split[1], 0.0);
    assert!(mid_split[2] > 0.70, "high-mid split too low: {mid_split:?}");
    assert_eq!(mid_split[3], 0.0);

    let mid_beat = BeatClock {
        bar_index: 20,
        ..BeatClock::default().with_song_bounds(Some(64.0), 0.0, 0.0)
    };
    let step_seq = |seq: &mut PartySequencer, feat: &BandFeatures, playing: bool| {
        let d = Drivers::of(feat);
        let b = if playing {
            d.split_bands(feat.slow)
        } else {
            [0.0; 4]
        };
        seq.advance_offline_motion(
            1.0 / 60.0,
            d.motion_drive(),
            d.smoothness(),
            d.level,
            &mid_beat,
            playing,
        );
        seq.update_tunnel_motion(b, d.balanced_activity(), d.smoothness(), playing);
    };

    let mut seq_ambient = PartySequencer::default();
    let mut seq_peak = PartySequencer::default();
    let mut seq_bass = PartySequencer::default();
    for _ in 0..180 {
        step_seq(&mut seq_ambient, &ambient, true);
        step_seq(&mut seq_peak, &peak, true);
        step_seq(&mut seq_bass, &bass_only, true);
    }

    assert!(
        seq_ambient.travel_rate * 3.5 < seq_peak.travel_rate,
        "ambient={} peak={}",
        seq_ambient.travel_rate,
        seq_peak.travel_rate
    );
    assert!(
        seq_peak.travel_rate <= MAX_TRAVEL_RATE + 1e-6,
        "peak exceeded cap: {} > {}",
        seq_peak.travel_rate,
        MAX_TRAVEL_RATE
    );
    assert!(
        seq_bass.band_phase[0] > seq_bass.band_phase[2] * 3.0,
        "bass phase did not isolate cleanly: {:?}",
        seq_bass.band_phase
    );

    // Dropping straight from peak techno to silence must keep all tunnel clocks monotonic.
    let mut prev_travel = seq_peak.travel_sec;
    let mut prev_bands = seq_peak.band_phase;
    for _ in 0..60 {
        step_seq(&mut seq_peak, &BandFeatures::default(), true);
        assert!(seq_peak.travel_sec >= prev_travel);
        for (&curr, &prev) in seq_peak.band_phase.iter().zip(prev_bands.iter()) {
            assert!(curr >= prev);
        }
        prev_travel = seq_peak.travel_sec;
        prev_bands = seq_peak.band_phase;
    }
}
