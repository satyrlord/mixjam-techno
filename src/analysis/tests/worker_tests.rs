use super::*;

#[test]
fn a_new_epoch_resets_the_accumulation_and_a_seek_or_stop_keeps_it() {
    let mut bench = Bench::new(AnalyzerConfig::default());
    bench.transport(true, 1);
    assert_eq!(bench.play(1000.0, (0.4, 0.4)), Heard::Spectrum);
    let first = bench.frames();
    assert!(first > 0);

    // A seek starts another run in the same epoch.
    bench.transport(true, 1);
    bench.play(1000.0, (0.4, 0.4));
    let after_seek = bench.frames();
    assert!(after_seek > first);

    // Stopped playback holds the snapshot, whatever the ring holds.
    bench.transport(false, 1);
    assert_eq!(bench.play(1000.0, (0.4, 0.4)), Heard::Nothing);
    assert_eq!(bench.frames(), after_seek);

    assert_eq!(bench.transport(true, 2), Step::Publish);
    assert_eq!(bench.frames(), 0);

    // Without Reset on Play, a new epoch keeps it too.
    let mut bench = Bench::new(AnalyzerConfig {
        reset_on_play: false,
        ..Default::default()
    });
    bench.transport(true, 1);
    bench.play(1000.0, (0.4, 0.4));
    bench.transport(true, 2);
    assert!(bench.frames() > 0);
}

#[test]
fn a_stop_on_another_device_rate_keeps_the_held_snapshot() {
    let mut bench = Bench::new(AnalyzerConfig::default());
    bench.transport(true, 1);
    bench.play(1000.0, (0.4, 0.4));
    let held = bench.frames();
    bench.state.handle_message(WorkerMessage::Transport {
        playing_mix: false,
        master_run: 1,
        analysis_epoch: 1,
        flight: Some(Flight::new(2, 44_100)),
    });
    let snapshot = bench.state.build_snapshot();
    assert_eq!(snapshot.frames_analyzed, held);
    assert_eq!(snapshot.sample_rate, BENCH_RATE);
}

#[test]
fn a_new_ring_starts_at_its_end() {
    let mut bench = Bench::new(AnalyzerConfig::default());
    write_sine(&mut bench.writer, 1000.0, (0.4, 0.4));
    bench.transport(true, 1);
    assert_eq!(bench.state.poll_audio(), Heard::Nothing);
    assert_eq!(bench.frames(), 0);
    assert_eq!(bench.play(1000.0, (0.4, 0.4)), Heard::Spectrum);
    assert!(bench.frames() > 0);
}

#[test]
fn freeze_holds_the_spectrum_and_the_band_features_go_on() {
    let mut bench = Bench::new(AnalyzerConfig::default());
    bench.transport(true, 1);
    bench.play(1000.0, (0.4, 0.4));
    bench.state.handle_message(WorkerMessage::Freeze(true));
    let held = bench.state.build_snapshot();
    assert!(held.frozen);
    assert!(held.band_features.fast[0] < 0.1);

    assert_eq!(bench.play(60.0, (0.8, 0.8)), Heard::Bands);
    let live = bench.state.with_bands(&held);
    assert!(live.band_features.fast[0] > 0.5);
    assert_ne!(live.snapshot_seq, held.snapshot_seq);
    assert_eq!(
        VisualizerSnapshot {
            snapshot_seq: held.snapshot_seq,
            band_features: held.band_features.clone(),
            ..live
        },
        held
    );
    assert_eq!(bench.frames(), held.frames_analyzed);
}

#[test]
fn a_reset_while_frozen_happens_when_freeze_ends() {
    let side = AnalyzerConfig {
        channel_mode: ChannelMode::Side,
        ..Default::default()
    };
    for reset in [
        |bench: &mut Bench| {
            bench.transport(true, 2);
        },
        |bench: &mut Bench| {
            bench
                .state
                .handle_message(WorkerMessage::Config(AnalyzerConfig {
                    channel_mode: ChannelMode::Side,
                    ..Default::default()
                }));
        },
    ] {
        let mut bench = Bench::new(AnalyzerConfig::default());
        bench.transport(true, 1);
        bench.play(1000.0, (0.4, 0.4));
        let held = bench.frames();
        assert!(held > 0);
        bench.state.handle_message(WorkerMessage::Freeze(true));
        reset(&mut bench);
        assert_eq!(bench.frames(), held, "Freeze holds the spectrum");
        bench.state.handle_message(WorkerMessage::Freeze(false));
        assert_eq!(bench.frames(), 0, "the reset is due when Freeze ends");
    }

    // A manual Reset does not wait, and no reset follows it.
    let mut bench = Bench::new(side);
    bench.transport(true, 1);
    bench.play(1000.0, (0.4, -0.4));
    bench.state.handle_message(WorkerMessage::Freeze(true));
    bench.transport(true, 2);
    assert_eq!(
        bench.state.handle_message(WorkerMessage::Reset),
        Step::Publish
    );
    assert_eq!(bench.frames(), 0);
    bench.state.handle_message(WorkerMessage::Freeze(false));
    bench.play(1000.0, (0.4, -0.4));
    assert!(bench.frames() > 0);
}

#[test]
fn side_mode_does_not_change_the_band_features() {
    let mut bench = Bench::new(AnalyzerConfig {
        channel_mode: ChannelMode::Side,
        ..Default::default()
    });
    bench.transport(true, 1);
    bench.play(60.0, (0.8, 0.8));
    let snapshot = bench.state.build_snapshot();
    assert!(snapshot.average_db.iter().all(|&db| db < -80.0));
    assert!(snapshot.band_features.fast[0] > 0.5);
    assert!(snapshot.band_features.level > 0.0);
}

#[test]
fn player_spectrum_keeps_quiet_bass_and_rejects_silence() {
    let rate = 48_000;
    let mut bands = BandAnalyzer::new(rate);
    bands.push_interleaved(&sine_interleaved(110.0, rate, 8192, 0.01), 2, 8192);
    let levels = &bands.latest().player_levels;
    let (index, level) = levels
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))
        .unwrap();
    assert!((7..=9).contains(&index), "{index}");
    assert!(*level > 0.25, "{level}");
    bands.reset();
    bands.push_interleaved(&vec![0.0; 8192], 2, 4096);
    assert!(
        bands
            .latest()
            .player_levels
            .iter()
            .all(|level| *level == 0.0)
    );
}

#[test]
fn offline_low_rate_audio_keeps_bass_and_spectrum_at_source_frequency() {
    let rate = 4_000;
    let mut bands = BandAnalyzer::new(rate);
    bands.push_interleaved(&sine_interleaved(100.0, rate, 4096, 0.5), 2, 4096);
    let features = bands.latest();
    assert!(features.fast[0] > features.fast[1] + 0.3);
    let strongest = features
        .spectrum_64
        .iter()
        .enumerate()
        .max_by(|(_, a), (_, b)| a.total_cmp(b))
        .unwrap()
        .0;
    let hz = MIN_HZ * (16_000.0 / MIN_HZ).powf(strongest as f32 / (PARTY_BINS - 1) as f32);
    assert!((85.0..120.0).contains(&hz), "{hz} Hz");
}

#[test]
fn rates_above_16_bits_keep_the_band_frequencies_and_the_release_time() {
    let rate = 96_000;
    let mut bands = BandAnalyzer::new(rate);
    bands.push_interleaved(&sine_interleaved(100.0, rate, LIVE_FFT_SIZE, 0.5), 2, 0);
    let features = bands.latest().clone();
    assert!(
        features.fast[0] > 0.5 && features.fast[2] < 0.1,
        "a 100 Hz sine is bass at {rate} Hz: {:?}",
        features.fast
    );

    let mut analyzer = SpectrumAnalyzer::new(rate);
    let tone = sine_interleaved(1000.0, rate, LIVE_FFT_SIZE, 1.0);
    analyzer.push_interleaved(&tone, 2, ChannelMode::Mid);
    let loud = analyzer.live_power_bins().into_iter().fold(0.0, f64::max);
    // The first quarter of the silence still shares a frame with the tone.
    let silence = vec![0.0; rate as usize * 2];
    analyzer.push_interleaved(&silence, 2, ChannelMode::Mid);
    let after = analyzer.live_power_bins().into_iter().fold(0.0, f64::max);
    let fall = power_to_db(loud) - power_to_db(after);
    assert!((30.0..=42.0).contains(&fall), "fell {fall} dB in a second");
}

#[test]
fn a_change_of_rate_moves_the_band_edges_to_the_new_rate() {
    // The fast band levels after one sine at `rate`.
    let fast = |bands: &mut BandAnalyzer, hz: f32, rate: u32| {
        bands.push_interleaved(&sine_interleaved(hz, rate, LIVE_FFT_SIZE, 0.5), 2, 0);
        bands.latest().fast
    };
    let mut bands = BandAnalyzer::new(48_000);
    // At 96 kHz, 1000 Hz is high mid.
    bands.set_sample_rate(96_000);
    let high = fast(&mut bands, 1000.0, 96_000);
    assert!(high[2] > 0.5 && high[2] > high[1] + 0.3, "{high:?}");
    // Read with the old 48 kHz rate, the same bins are 500 Hz: low mid.
    let old = fast(&mut BandAnalyzer::new(48_000), 1000.0, 96_000);
    assert!(old[1] > old[2] + 0.3, "{old:?}");

    // Back at 48 kHz, 100 Hz is bass, while the high mid of the last sine
    // falls.
    bands.set_sample_rate(48_000);
    let low = fast(&mut bands, 100.0, 48_000);
    assert!(low[0] > 0.5 && low[0] > low[1] + 0.3, "{low:?}");
    // Read with the old 96 kHz rate, the same bins are 200 Hz: low mid.
    let old = fast(&mut BandAnalyzer::new(96_000), 100.0, 48_000);
    assert!(old[1] > old[0] + 0.3, "{old:?}");
}

fn wait_for(
    worker: &AnalyzerWorker,
    done: impl Fn(&VisualizerSnapshot) -> bool,
) -> Arc<VisualizerSnapshot> {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let snapshot = worker.snapshot();
        if done(&snapshot) {
            return snapshot;
        }
        assert!(Instant::now() < deadline, "the worker did not get there");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_parked_worker_goes_on_from_its_analysis() {
    let config = AnalyzerConfig::default();
    let flight = Flight::new(2, BENCH_RATE);
    let mut writer = flight.writer();
    let play = || WorkerMessage::Transport {
        playing_mix: true,
        master_run: 1,
        analysis_epoch: 1,
        flight: Some(Arc::clone(&flight)),
    };
    let worker = AnalyzerWorker::start(config, None).unwrap();
    worker.send(play());
    wait_for(&worker, |snapshot| snapshot.run == 1);
    write_sine(&mut writer, 1000.0, (0.4, 0.4));
    let held = wait_for(&worker, |snapshot| snapshot.frames_analyzed > 0);

    worker.send(WorkerMessage::Freeze(true));
    let frozen = wait_for(&worker, |snapshot| snapshot.frozen);
    let parked = worker.park().expect("the thread returns its state");
    // Sound that plays while the window is closed is not part of it.
    write_sine(&mut writer, 1000.0, (0.4, 0.4));

    let worker = AnalyzerWorker::start(config, Some(parked)).unwrap();
    assert_eq!(*worker.snapshot(), *frozen);
    worker.send(play());
    worker.send(WorkerMessage::Freeze(false));
    let resumed = wait_for(&worker, |snapshot| !snapshot.frozen);
    assert_eq!(resumed.frames_analyzed, held.frames_analyzed);
    write_sine(&mut writer, 1000.0, (0.4, 0.4));
    wait_for(&worker, |snapshot| {
        snapshot.frames_analyzed > held.frames_analyzed
    });
}
