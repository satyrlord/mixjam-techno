use super::bands::BandAnalyzer;
use super::worker::{Heard, Step, WorkerState};
use super::*;
use crate::audio::flight::{Flight, Tap, Writer};
use crate::engine::Section;
use std::sync::Arc;
use std::time::{Duration, Instant};

fn sine_interleaved(freq_hz: f32, sample_rate: u32, frames: usize, amp: f32) -> Vec<f32> {
    let mut out = Vec::with_capacity(frames * 2);
    for n in 0..frames {
        let phase = std::f32::consts::TAU * freq_hz * n as f32 / sample_rate as f32;
        let s = amp * phase.sin();
        out.push(s);
        out.push(s);
    }
    out
}

struct Lcg(u64);

impl Lcg {
    fn next_u32(&mut self) -> u32 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 32) as u32
    }

    fn next_unit(&mut self) -> f32 {
        (self.next_u32() as f64 / u32::MAX as f64 * 2.0 - 1.0) as f32
    }
}

fn white_noise(frames: usize, seed: u64, amp: f32) -> Vec<f32> {
    let mut rng = Lcg(seed);
    let mut out = Vec::with_capacity(frames * 2);
    for _ in 0..frames {
        let s = amp * rng.next_unit();
        out.push(s);
        out.push(s);
    }
    out
}

/// Generate noise shaped with `slope_db_per_oct` PSD (0 = white, -3.01 = pink)
/// by synthesizing a clean multi-bin harmonic spectrum at exact spacing.
fn shaped_noise_bed(sample_rate: u32, frames: usize, slope_db_per_oct: f32, seed: u64) -> Vec<f32> {
    // Spectral shaping on `ACCUM_FFT_SIZE` blocks via overlap-add is not needed:
    // direct FFT-domain synthesis of a full `frames` power-of-two buffer gives
    // exact slope and uncorrelated random phases.
    assert!(frames.is_power_of_two());
    let mut rng = Lcg(seed ^ 0x9e37_79b9);
    let mut real = vec![0.0_f32; frames];
    let mut imag = vec![0.0_f32; frames];
    let bin_hz = sample_rate as f32 / frames as f32;
    for k in 1..frames / 2 {
        let f = k as f32 * bin_hz;
        if f < 20.0 || f > 20_000.0 {
            continue;
        }
        let db = slope_db_per_oct * (f / 1000.0).log2() - 28.0;
        let mag = 10.0_f32.powf(db / 20.0) * (frames as f32 * 0.15);
        let angle = std::f32::consts::TAU * (rng.next_unit() * 0.5 + 0.5);
        real[k] = mag * angle.cos();
        imag[k] = mag * angle.sin();
        real[frames - k] = real[k];
        imag[frames - k] = -imag[k];
    }
    let tw = crate::fft::twiddles(frames);
    // Inverse DFT via conjugated forward FFT.
    for x in &mut imag {
        *x = -*x;
    }
    crate::fft::fft(&mut real, &mut imag, &tw);
    let scale = 1.0 / frames as f32;
    let mut out = Vec::with_capacity(frames * 2);
    for r in real {
        let s = (r * scale).clamp(-0.95, 0.95);
        out.push(s);
        out.push(s);
    }
    out
}

#[test]
fn sine_1khz_peaks_within_one_bin_and_50hz_resolves() {
    let rate = 48_000;
    let mut analyzer = SpectrumAnalyzer::new(rate);
    let s1k = sine_interleaved(1000.0, rate, ACCUM_FFT_SIZE * 3, 0.5);
    analyzer.push_interleaved(&s1k, 2, ChannelMode::Mid);
    let avg = analyzer.average_power_bins();
    let (peak_bin, _) = avg
        .iter()
        .enumerate()
        .skip(1)
        .max_by(|a, b| a.1.total_cmp(b.1))
        .unwrap();
    let expected = (1000.0_f64 * ACCUM_FFT_SIZE as f64 / f64::from(rate)).round() as usize;
    assert!(
        peak_bin.abs_diff(expected) <= 1,
        "1 kHz peak bin {peak_bin} vs expected {expected}"
    );

    let mut low = SpectrumAnalyzer::new(rate);
    let s50 = sine_interleaved(50.0, rate, ACCUM_FFT_SIZE * 3, 0.5);
    low.push_interleaved(&s50, 2, ChannelMode::Mid);
    let avg_low = low.average_power_bins();
    let (low_bin, low_pow) = avg_low
        .iter()
        .enumerate()
        .skip(1)
        .max_by(|a, b| a.1.total_cmp(b.1))
        .unwrap();
    let expected_low = (50.0_f64 * ACCUM_FFT_SIZE as f64 / f64::from(rate)).round() as usize;
    assert!(
        low_bin.abs_diff(expected_low) <= 1,
        "50 Hz peak bin {low_bin} vs expected {expected_low}"
    );
    let neighbor_pow = avg_low[low_bin + 4];
    assert!(
        *low_pow > neighbor_pow * 100.0,
        "50 Hz sine must resolve clearly above nearby bins"
    );
}

#[test]
fn white_and_pink_noise_slopes_match_psd_and_band_power_conventions() {
    let rate = 48_000;
    let frames = 131_072;
    let freqs = display_frequencies();

    let mut white_an = SpectrumAnalyzer::new(rate);
    let white = white_noise(frames, 1, 0.25);
    white_an.push_interleaved(&white, 2, ChannelMode::Mid);
    let white_db = smooth_psd_curve(
        &white_an.average_power_bins(),
        rate,
        ACCUM_FFT_SIZE,
        &freqs,
        1.0 / 6.0,
        0.0,
    );
    let (white_psd_slope, _) = fit_log_line(&freqs, &white_db).unwrap();
    let white_band_slope = white_psd_slope + 3.0103;
    assert!(
        white_psd_slope.abs() < 0.35 && (white_band_slope - 3.0103).abs() < 0.35,
        "white psd_slope={white_psd_slope}, band_slope={white_band_slope}"
    );

    let mut pink_an = SpectrumAnalyzer::new(rate);
    let pink = shaped_noise_bed(rate, frames, -3.0103, 2);
    pink_an.push_interleaved(&pink, 2, ChannelMode::Mid);
    let pink_db = smooth_psd_curve(
        &pink_an.average_power_bins(),
        rate,
        ACCUM_FFT_SIZE,
        &freqs,
        1.0 / 6.0,
        0.0,
    );
    let (pink_psd_slope, _) = fit_log_line(&freqs, &pink_db).unwrap();
    let pink_band_slope = pink_psd_slope + 3.0103;
    assert!(
        (pink_psd_slope + 3.0103).abs() < 0.35 && pink_band_slope.abs() < 0.35,
        "pink psd_slope={pink_psd_slope}, band_slope={pink_band_slope}"
    );
}

fn evaluate_buffer(
    rate: u32,
    interleaved: &[f32],
    reference_slope: f32,
) -> (f32, Vec<AnalysisHint>) {
    let mut an = SpectrumAnalyzer::new(rate);
    an.push_interleaved(interleaved, 2, ChannelMode::Mid);
    let freqs = an.display_frequencies().to_vec();
    let avg = an.average_power_bins();
    let avg_1_12 = smooth_psd_curve(&avg, rate, ACCUM_FFT_SIZE, &freqs, 1.0 / 12.0, 0.0);
    let trend_1 = smooth_psd_curve(&avg, rate, ACCUM_FFT_SIZE, &freqs, 1.0, 0.0);
    let peakiness = an.sample_fraction_at(&an.peakiness_bins(), ACCUM_FFT_SIZE, &freqs);
    let intermittency = an.sample_fraction_at(&an.intermittency_bins(), ACCUM_FFT_SIZE, &freqs);
    analyze_hints(
        &freqs,
        &avg_1_12,
        &trend_1,
        &peakiness,
        &intermittency,
        reference_slope,
    )
}

#[test]
fn synthetic_hint_rules_match_clean_resonance_spiky_tilt_and_broad() {
    let rate = 48_000;
    let frames = 131_072;

    // 1. Clean bed at reference slope (-4.5 dB/oct) gives 0 hints.
    let clean = shaped_noise_bed(rate, frames, -4.5, 10);
    let (_, clean_hints) = evaluate_buffer(rate, &clean, -4.5);
    assert!(
        clean_hints.is_empty(),
        "expected no hints, got {clean_hints:?}"
    );

    // 2. Steady +6 dB narrow resonance near 2.4 kHz -> 1 Resonance hint within 1/12 oct.
    let mut steady = shaped_noise_bed(rate, frames, -4.5, 11);
    let res_hz = 2400.0_f32;
    let tone = sine_interleaved(res_hz, rate, frames, 0.25);
    for (dst, &s) in steady.iter_mut().zip(tone.iter()) {
        *dst += s;
    }
    let (_, res_hints) = evaluate_buffer(rate, &steady, -4.5);
    let res = res_hints
        .iter()
        .find(|h| h.kind == HintKind::Resonance)
        .unwrap_or_else(|| panic!("expected resonance hint, got {res_hints:?}"));
    let ratio_oct = (res.freq_hz / res_hz).log2().abs();
    assert!(
        ratio_oct <= 1.0 / 12.0,
        "resonance hint at {} Hz too far from {res_hz} Hz ({ratio_oct} oct)",
        res.freq_hz
    );

    // 3. Intermittent bursts at 6.5 kHz -> 1 Spiky hint.
    let mut bursty = shaped_noise_bed(rate, frames, -4.5, 12);
    let burst_hz = 6500.0_f32;
    let burst_tone = sine_interleaved(burst_hz, rate, frames, 0.45);
    for frame in 0..frames {
        // Active for 18% of frames in short 1024-frame bursts.
        if (frame / 1024) % 6 == 0 {
            bursty[frame * 2] += burst_tone[frame * 2];
            bursty[frame * 2 + 1] += burst_tone[frame * 2 + 1];
        }
    }
    let (_, spiky_hints) = evaluate_buffer(rate, &bursty, -4.5);
    assert!(
        spiky_hints.iter().any(|h| h.kind == HintKind::Spiky),
        "expected spiky hint, got {spiky_hints:?}"
    );

    // 4. +4 dB/oct tilted bed relative to -4.5 reference -> Tilt hint.
    let tilted = shaped_noise_bed(rate, frames, -0.5, 13);
    let (_, tilt_hints) = evaluate_buffer(rate, &tilted, -4.5);
    assert!(
        tilt_hints.iter().any(|h| h.kind == HintKind::Tilt),
        "expected tilt hint, got {tilt_hints:?}"
    );

    // 5. Broad buildup (>= 1 octave wide, >= 3 dB above fitted line).
    let freqs = display_frequencies();
    let avg_broad: Vec<f32> = freqs
        .iter()
        .map(|&f| {
            let base = -30.0 - 4.5 * (f / 1000.0).log2();
            if (200.0..=600.0).contains(&f) {
                base + 6.0
            } else {
                base
            }
        })
        .collect();
    let trend_broad = vec![-30.0; freqs.len()];
    let zeros = vec![0.0; freqs.len()];
    let (_, broad_hints) = analyze_hints(&freqs, &avg_broad, &trend_broad, &zeros, &zeros, -4.5);
    assert!(
        broad_hints.iter().any(|h| h.kind == HintKind::BroadBuildup),
        "expected broad buildup hint, got {broad_hints:?}"
    );
}

#[test]
fn a_buildup_that_reaches_the_last_band_is_still_reported() {
    // A 1/12 octave grid that ends inside the fit range, at its highest band.
    let freqs: Vec<f32> = (0..=80)
        .map(|i| 125.0 * 2.0_f32.powf(i as f32 / 12.0))
        .collect();
    let last = freqs.len() - 1;
    assert!(freqs[last] <= FIT_HIGH_HZ && freqs[last] > 8000.0);
    // The bed follows the reference slope. Every band from 4 kHz up, up to
    // the last band, lies 30 dB above it.
    let avg: Vec<f32> = freqs
        .iter()
        .map(|&f| {
            let base = -30.0 - 4.5 * (f / 1000.0).log2();
            if f >= 4000.0 { base + 30.0 } else { base }
        })
        .collect();
    assert!(freqs[last] / 4000.0 >= 2.0_f32.powf(BROAD_MIN_WIDTH_OCT));
    // The trend equals the average, so no narrow peak covers the buildup.
    let zeros = vec![0.0; freqs.len()];
    let (_, hints) = analyze_hints(&freqs, &avg, &avg, &zeros, &zeros, -4.5);
    // Only the scan end can close a buildup at the last band. A buildup that a
    // lower band closed ends below it. The fitted line leaves a low buildup
    // too: it is not the one that this test looks for.
    let at_top: Vec<&AnalysisHint> = hints
        .iter()
        .filter(|h| h.kind == HintKind::BroadBuildup && h.end_freq_hz == Some(freqs[last]))
        .collect();
    assert_eq!(at_top.len(), 1, "expected a buildup to the top: {hints:?}");
    assert!((at_top[0].freq_hz - 4000.0).abs() < 1.0, "{:?}", at_top[0]);
}

/// A worker state with a ring of its own, driven without the thread.
struct Bench {
    state: WorkerState,
    flight: Arc<Flight>,
    writer: Writer,
}

const BENCH_RATE: u32 = 48_000;

impl Bench {
    fn new(config: AnalyzerConfig) -> Self {
        let flight = Flight::new(2, BENCH_RATE);
        let writer = flight.writer();
        Self {
            state: WorkerState::new(config),
            flight,
            writer,
        }
    }

    fn transport(&mut self, playing_mix: bool, epoch: u32) -> Step {
        self.state.handle_message(WorkerMessage::Transport {
            playing_mix,
            master_run: epoch,
            analysis_epoch: epoch,
            flight: Some(Arc::clone(&self.flight)),
        })
    }

    /// Play a block of a sine, as `(left, right)` gains of it, and look at it.
    fn play(&mut self, freq_hz: f32, (left, right): (f32, f32)) -> Heard {
        write_sine(&mut self.writer, freq_hz, (left, right));
        self.state.poll_audio()
    }

    fn frames(&mut self) -> u64 {
        self.state.build_snapshot().frames_analyzed
    }
}

fn write_sine(writer: &mut Writer, freq_hz: f32, (left, right): (f32, f32)) {
    let sine = sine_interleaved(freq_hz, BENCH_RATE, ACCUM_FFT_SIZE, 1.0);
    for [to_left, to_right] in sine.as_chunks().0 {
        for sample in [to_left * left, to_right * right] {
            writer.sample(Some(sample), sample);
        }
    }
    writer.finish(0);
}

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
