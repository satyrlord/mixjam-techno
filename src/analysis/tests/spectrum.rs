use super::*;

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

/// Short hits fill the short live window more than the long accumulation
/// window. The max hold must still hold everything that the live trace showed.
#[test]
fn no_trace_goes_above_the_max_hold() {
    let rate = 48_000;
    let mut analyzer = SpectrumAnalyzer::new(rate);
    let freqs = display_frequencies();
    let tone = sine_interleaved(6500.0, rate, 24_000, 0.8);
    let mut hits = white_noise(24_000, 5, 0.01);
    for (index, sample) in hits.iter_mut().enumerate() {
        // A 2 ms hit, ten times a second.
        if (index / 2) % 4800 < 96 {
            *sample += tone[index];
        }
    }
    let check = |analyzer: &SpectrumAnalyzer, when: &str| {
        for octaves in [1.0 / 24.0, 1.0 / 6.0, 1.0] {
            let hold = analyzer.max_hold_db_at(&freqs, octaves, 4.5);
            let live = analyzer.live_power_bins();
            let live = analyzer.smooth_db_at(&live, LIVE_FFT_SIZE, &freqs, octaves, 4.5);
            let average = analyzer.average_power_bins();
            let average = analyzer.smooth_db_at(&average, ACCUM_FFT_SIZE, &freqs, octaves, 4.5);
            for (index, hold) in hold.iter().enumerate() {
                let (live, average) = (live[index], average[index]);
                assert!(
                    live <= hold + 1e-3 && average <= hold + 1e-3,
                    "{when}, {octaves} oct, {} Hz: live {live}, average {average}, hold {hold}",
                    freqs[index]
                );
            }
        }
    };
    for (index, block) in hits.chunks(2 * 480).enumerate() {
        analyzer.push_interleaved(block, 2, ChannelMode::Mid);
        check(&analyzer, &format!("block {index}"));
    }
    let loudest = |analyzer: &SpectrumAnalyzer| {
        let live = analyzer.live_power_bins();
        power_to_db(live.into_iter().fold(0.0, f64::max))
    };
    assert!(loudest(&analyzer) > -60.0);

    // A reset clears the live trace too, so it cannot stay above a new hold.
    analyzer.reset();
    assert_eq!(loudest(&analyzer), FLOOR_DB);
    check(&analyzer, "after the reset");
    analyzer.push_interleaved(&hits[..2 * 4096], 2, ChannelMode::Side);
    check(&analyzer, "after the new start");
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
