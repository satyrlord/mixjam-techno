use super::*;

#[test]
fn processors_prepare_tables_before_the_first_audio_block() {
    const CHILD: &str = "MIXJAM_DSP_TABLE_INIT_TEST";
    const CHECKED: &str = "DSP tables are ready before processing.";
    if let Ok(processor) = std::env::var(CHILD) {
        use std::sync::atomic::Ordering;
        assert_eq!(TABLE_INITIALIZATIONS.load(Ordering::Relaxed), 0);
        match processor.as_str() {
            "master" => {
                let chain = crate::master::MasterChain::default();
                let _processor = crate::master::MasterProcessor::new(&chain);
            }
            "returns" => {
                let buses = crate::fx::FxBuses::default();
                let _processor = crate::fx::ReturnsProcessor::new(&buses, 120.0);
            }
            _ => panic!("Unknown processor {processor}"),
        }
        assert_eq!(TABLE_INITIALIZATIONS.load(Ordering::Relaxed), 3);
        println!("{CHECKED}");
        return;
    }
    // A fresh test process proves constructor ownership without depending
    // on which other DSP tests initialized the process-wide tables first.
    for processor in ["master", "returns"] {
        let result = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "master::dsp::tests::processors_prepare_tables_before_the_first_audio_block",
                "--nocapture",
            ])
            .env(CHILD, processor)
            .output()
            .unwrap();
        assert!(
            result.status.success() && String::from_utf8_lossy(&result.stdout).contains(CHECKED),
            "{}{}",
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        );
    }
}

fn sine(hz: f64, amplitude: f64, frames: usize) -> Vec<f32> {
    (0..frames)
        .map(|i| (amplitude * (2.0 * PI * hz * i as f64 / RATE).sin()) as f32)
        .collect()
}

fn rms(samples: &[f32]) -> f64 {
    (samples.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / samples.len() as f64).sqrt()
}

#[test]
fn oversampling_delays_audible_sound_by_whole_frames_without_coloring_it() {
    for hz in [40.0, 1000.0, 10_000.0, 19_000.0] {
        let input = sine(hz, 0.8, 8000);
        let mut oversampler = Oversampler::ZERO;
        let output: Vec<f32> = input
            .iter()
            .map(|v| oversampler.process(*v, |x| x))
            .collect();
        let tail = &output[2000..];
        let error: Vec<f32> = tail
            .iter()
            .zip(&input[2000 - Oversampler::LATENCY..])
            .map(|(out, inp)| out - inp)
            .collect();
        let level = gain_to_db(rms(&error) / rms(tail));
        assert!(level < -80.0, "{hz} Hz differs by {level:.1} dB");
    }
}

#[test]
fn live_saturation_grouped_fir_matches_scalar_to_rounding_precision() {
    fn compare<const TAPS: usize>(taps: &[f32; TAPS]) {
        let (mut scalar, mut grouped) = (Oversampler::ZERO, Oversampler::ZERO);
        let mut input = sine(440.0, 0.7, 2000);
        input.extend(sine(17_000.0, 0.9, 2000));
        input.extend(std::iter::repeat_n(0.0, 128));
        let shape = |x: f32| x / (1.0 + 4.0 * x * x).sqrt();
        let tables = LiveSatTables {
            outer: taps,
            inner: &INNER,
            avx2_fma: has_avx2_fma(),
        };
        for (frame, sample) in input.into_iter().enumerate() {
            let expected = scalar.process_live_with_tables(sample, tables, false, shape);
            let actual = grouped.process_live_with_tables(sample, tables, true, shape);
            assert!(
                (actual - expected).abs() <= 2e-6,
                "frame {frame}: {actual} vs {expected}"
            );
        }
    }
    compare::<64>(&OUTER);
    compare(&halfband::<28>(6.0));
}

#[test]
fn oversampling_keeps_curve_harmonics_from_folding_into_the_band() {
    // A hard clip of 15 kHz makes 45 kHz and 75 kHz, which would fold
    // to 0.9 kHz and 13.2 kHz at the mix rate. The analysis spans whole
    // cycles of every tone involved, so none leaks into another's bin.
    let input = sine(15_000.0, 1.0, 4096 + 11_760);
    let mut oversampler = Oversampler::ZERO;
    let output: Vec<f64> = input
        .iter()
        .map(|v| f64::from(oversampler.process(*v, |x| x.clamp(-0.5, 0.5))))
        .collect();
    let tail = &output[4096..];
    let amplitude = |hz: f64| {
        let (mut re, mut im) = (0.0, 0.0);
        for (i, v) in tail.iter().enumerate() {
            let angle = 2.0 * PI * hz * i as f64 / RATE;
            re += v * angle.cos();
            im += v * angle.sin();
        }
        2.0 * re.hypot(im) / tail.len() as f64
    };
    let fundamental = amplitude(15_000.0);
    for alias in [900.0, 13_200.0] {
        let level = gain_to_db(amplitude(alias) / fundamental);
        assert!(level < -70.0, "Alias at {alias} Hz is {level:.1} dB");
    }
}

#[test]
fn filters_follow_the_cookbook_shapes() {
    let close = |a: f64, b: f64| (a - b).abs() < 0.01;
    let peak = Coefficients::peaking(250.0, 2.5, -3.0);
    assert!(close(gain_to_db(peak.magnitude(250.0)), -3.0));
    assert!(close(gain_to_db(peak.magnitude(5000.0)), 0.0));
    let high = Coefficients::high_pass(20.0, std::f64::consts::FRAC_1_SQRT_2);
    assert!(close(gain_to_db(high.magnitude(20.0)), -3.01));
    let shelf = Coefficients::high_shelf(12_000.0, 0.6, 2.0);
    assert!(close(gain_to_db(shelf.magnitude(20.0)), 0.0));
    assert!(gain_to_db(shelf.magnitude(20_000.0)) > 1.5);
    // A shelf and its opposite cancel.
    let back = Coefficients::high_shelf(12_000.0, 0.6, -2.0);
    for hz in [100.0, 5000.0, 15_000.0] {
        assert!((shelf.magnitude(hz) * back.magnitude(hz) - 1.0).abs() < 1e-9);
    }
    // Linkwitz-Riley low and high halves sum to an all-pass.
    let q = std::f64::consts::FRAC_1_SQRT_2;
    let (mut low, mut high) = (
        [Biquad::new(Coefficients::low_pass(500.0, q)); 2],
        [Biquad::new(Coefficients::high_pass(500.0, q)); 2],
    );
    let mut all = Biquad::new(Coefficients::all_pass(500.0, q));
    for i in 0..4000 {
        let x = if i == 0 { 1.0 } else { 0.0 };
        let (a, b) = (low[0].process(0, x), high[0].process(0, x));
        let sum = low[1].process(0, a) + high[1].process(0, b);
        assert!((sum - all.process(0, x)).abs() < 1e-12);
    }
}

#[test]
fn a_steep_shelf_slope_at_a_high_gain_stays_finite() {
    // Above a slope of 1, 24 dB makes the cookbook's square root negative.
    for shelf in [Coefficients::low_shelf, Coefficients::high_shelf] {
        let steep = shelf(1000.0, 2.0, 24.0);
        assert!(steep.values().iter().all(|value| value.is_finite()));
        assert_eq!(steep, shelf(1000.0, 1.0, 24.0));
    }
}

#[test]
fn true_peaks_see_between_the_samples() {
    // A quarter-rate sine sampled at 45 degrees peaks between samples, 3 dB
    // above them.
    let input: Vec<f32> = (0..400)
        .map(|i| (0.5 * (PI / 2.0 * i as f64 + PI / 4.0).sin()) as f32)
        .collect();
    let sample_peak = input.iter().fold(0.0_f32, |a, v| a.max(v.abs()));
    let mut meter = TruePeak::ZERO;
    // Skip the tone's abrupt start, which rings like any step.
    let true_peak = input
        .iter()
        .map(|v| meter.push(*v))
        .skip(2 * TruePeak::DELAY)
        .fold(0.0_f32, f32::max);
    let lift = gain_to_db(f64::from(true_peak / sample_peak));
    assert!((lift - 3.01).abs() < 0.02, "{lift}");
}

#[test]
fn true_peak_matches_the_three_scalar_filters_bit_for_bit() {
    let taps: [[f32; 32]; 3] = std::array::from_fn(|phase| PHASES.map(|row| row[phase]));
    let mut meter = TruePeak::ZERO;
    let mut history = History::ZERO;
    let mut seed = 0x5a4b_d303_u32;
    for _ in 0..4096 {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        let sample = (seed as i32) as f32 / 2.0_f32.powi(31);
        let window = history.push(sample);
        let endpoint = window[15].abs().max(window[16].abs());
        let expected = taps
            .iter()
            .map(|phase| dot(phase, window).abs())
            .fold(endpoint, f32::max);
        assert_eq!(meter.push(sample).to_bits(), expected.to_bits());
    }
}

#[test]
fn advancing_a_silent_detector_keeps_its_next_peak_bit_exact() {
    let mut reference = TruePeak::ZERO;
    let mut detector = TruePeak::ZERO;
    for gap in [1, 7, 31, 32, 33] {
        for i in 0..95 {
            let sample = (i as f32 * 0.19).sin();
            assert_eq!(
                detector.push(sample).to_bits(),
                reference.push(sample).to_bits()
            );
        }
        for _ in 0..gap {
            detector.advance_silence();
            reference.push(0.0);
        }
    }
    assert_eq!(detector.push(1.0).to_bits(), reference.push(1.0).to_bits());
}

#[test]
fn a_mirrored_history_reads_as_a_shifted_one() {
    let mut history = History::<5>::ZERO;
    let mut shifted = [0.0_f32; 5];
    for step in 0..23 {
        let sample = step as f32 * 0.5 - 3.0;
        shifted.copy_within(..4, 1);
        shifted[0] = sample;
        assert_eq!(
            history.push(sample).map(f32::to_bits),
            shifted.map(f32::to_bits),
            "step {step}"
        );
    }
}

#[test]
fn moving_min_keeps_a_full_window_and_survives_timestamp_wrap() {
    const SPAN: usize = 530;
    for span in [1, 89, SPAN] {
        for start in [0, u32::MAX - SPAN as u32] {
            for shape in 0..3 {
                let mut queue = MovingMin::<SPAN> {
                    now: start,
                    ..MovingMin::EMPTY
                };
                let values: Vec<f64> = (0..SPAN * 4)
                    .map(|frame| match shape {
                        0 => frame as f64,
                        1 => -(frame as f64),
                        _ => ((frame * 37) % 101) as f64,
                    })
                    .collect();
                for (frame, &value) in values.iter().enumerate() {
                    let first = (frame + 1).saturating_sub(span);
                    let expected = values[first..=frame]
                        .iter()
                        .copied()
                        .fold(f64::INFINITY, f64::min);
                    assert_eq!(
                        queue.push(value, span),
                        expected,
                        "span {span}, frame {frame}"
                    );
                    assert!(queue.len <= span);
                }
            }
        }
    }
}

#[test]
fn a_cascade_runs_each_channel_through_the_sections_in_order() {
    let designs = [
        Coefficients::high_pass(30.0, 0.7),
        Coefficients::peaking(300.0, 1.0, -3.0),
        Coefficients::high_shelf(8000.0, 0.6, 2.0),
    ];
    let (mut cascaded, mut by_hand) = (designs.map(Biquad::new), designs.map(Biquad::new));
    for (frame, (left, right)) in program(2000).into_iter().enumerate() {
        let mut expected = [f64::from(left), f64::from(right)];
        for filter in &mut by_hand {
            for (channel, sample) in expected.iter_mut().enumerate() {
                *sample = filter.process(channel, *sample);
            }
        }
        let actual = [
            cascade(&mut cascaded, 0, f64::from(left)),
            cascade(&mut cascaded, 1, f64::from(right)),
        ];
        assert_eq!(
            actual.map(f64::to_bits),
            expected.map(f64::to_bits),
            "frame {frame}"
        );
    }
}

#[test]
fn decramped_high_shelf_and_peaking_match_analog_prototypes() {
    let analog_peaking_db = |hz: f64, fc: f64, q: f64, db: f64| -> f64 {
        let a = 10f64.powf(db / 40.0);
        let u = hz / fc;
        let uu = (1.0 - u * u).powi(2);
        10.0 * ((uu + (u * a / q).powi(2)) / (uu + (u / (q * a)).powi(2))).log10()
    };
    for db in [0.5, 1.0, 2.0, -2.0] {
        let matched = Coefficients::high_shelf_matched(12_000.0, 0.6, db);
        let max_err_18k = (20..=18_000)
            .step_by(20)
            .map(|hz| {
                let f = f64::from(hz);
                let got = gain_to_db(matched.magnitude(f));
                let want =
                    10.0 * Coefficients::analog_high_shelf_mag2(f, 12_000.0, 0.6, db).log10();
                (got - want).abs()
            })
            .fold(0.0_f64, f64::max);
        assert!(
            max_err_18k <= 0.12,
            "12 kHz shelf {db} dB err {max_err_18k:.4} dB"
        );
    }
    let plus = Coefficients::high_shelf_matched(12_000.0, 0.6, 2.0);
    let minus = Coefficients::high_shelf_matched(12_000.0, 0.6, -2.0);
    for hz in [100.0, 5000.0, 15_000.0, 18_000.0] {
        assert!((plus.magnitude(hz) * minus.magnitude(hz) - 1.0).abs() < 1e-10);
    }
    for (fc, q, db) in [(3500.0, 3.0, -3.0), (3500.0, 3.0, -6.0), (250.0, 2.5, -3.0)] {
        let matched = Coefficients::peaking_matched(fc, q, db);
        let max_err = (20..=20_000)
            .step_by(20)
            .map(|hz| {
                let f = f64::from(hz);
                (gain_to_db(matched.magnitude(f)) - analog_peaking_db(f, fc, q, db)).abs()
            })
            .fold(0.0_f64, f64::max);
        assert!(max_err <= 0.05, "{fc} Hz Q={q} {db} dB err {max_err:.4} dB");
    }
}

#[test]
fn low_pass_at_matches_butterworth_and_resonant_response_across_rates() {
    let mag_at = |filter: Coefficients, hz: f64, rate: f64| filter.magnitude(hz * RATE / rate);
    for rate in [8000.0, 22_050.0, 44_100.0, 48_000.0, 96_000.0] {
        for hz in [20.0, 440.0, 5000.0, 19_000.0] {
            let hz = f64::min(hz, rate * 0.45);
            for q in [0.5, std::f64::consts::FRAC_1_SQRT_2, 3.0] {
                let filter = Coefficients::low_pass_at(hz, q, rate);
                assert!(
                    (mag_at(filter, 0.0, rate) - 1.0).abs() < 1e-6,
                    "DC gain at {hz} Hz, Q {q}, {rate} Hz"
                );
                assert!(
                    (mag_at(filter, hz, rate) - q).abs() < 1e-6,
                    "cutoff gain at {hz} Hz, Q {q}, {rate} Hz"
                );
                assert!(
                    mag_at(filter, 0.5 * rate, rate) < 1e-12,
                    "Nyquist gain at {hz} Hz, Q {q}, {rate} Hz"
                );
            }
            let butter = Coefficients::low_pass_at(hz, std::f64::consts::FRAC_1_SQRT_2, rate);
            assert!((gain_to_db(mag_at(butter, hz, rate)) + 3.0103).abs() < 0.01);
            if 2.0 * hz < 0.48 * rate {
                assert!(
                    gain_to_db(mag_at(butter, 2.0 * hz, rate)) < -12.0,
                    "stopband at {hz} Hz, {rate} Hz"
                );
            }
        }
    }
    assert_eq!(
        Coefficients::low_pass(1000.0, 0.7),
        Coefficients::low_pass_at(1000.0, 0.7, RATE)
    );
}

#[test]
fn fast_audio_math_matches_std_within_tight_tolerance() {
    for power in [1e-12, 1e-8, 1e-4, 0.01, 0.25, 1.0, 4.0] {
        assert!(
            (fast_log10(power) - power.log10()).abs() < 1e-6,
            "log10({power})"
        );
    }
    for db in [-96.0, -30.0, -6.0, -0.5, 0.0, 6.0, 24.0] {
        let fast = fast_db_to_gain(db);
        let exact = db_to_gain(db);
        assert!(
            ((fast - exact) / exact).abs() < 1e-6,
            "db_to_gain({db}): {fast} vs {exact}"
        );
    }
    for x in [0.001, 0.05, 0.25, 0.78, 0.79, 1.1, 1.45] {
        let fast = fast_tan(x);
        let exact = x.tan();
        assert!(
            ((fast - exact) / exact).abs() < 1e-6,
            "tan({x}): {fast} vs {exact}"
        );
    }
}

#[test]
fn halfband_taps_are_even_symmetric_and_dot_lanes_matches_dot() {
    fn check<const N: usize>(taps: &[f32; N]) {
        for i in 0..N / 2 {
            assert_eq!(
                taps[i].to_bits(),
                taps[N - 1 - i].to_bits(),
                "asymmetric tap at {i} for N={N}"
            );
        }
        let hist: [f32; N] = std::array::from_fn(|i| ((i as f32) * 0.37).sin());
        let expected = dot(taps, &hist);
        let scalar = dot_symmetric_scalar(taps, &hist);
        assert!(
            (scalar - expected).abs() < 1e-6,
            "N={N} scalar {scalar} vs {expected}"
        );
        let fast = dot_lanes(taps, &hist, has_avx2_fma());
        assert!(
            (fast - expected).abs() < 1e-6,
            "N={N} dot_lanes {fast} vs {expected}"
        );
    }
    check(&OUTER);
    check(&INNER);
    check(&halfband::<28>(6.0));
}
