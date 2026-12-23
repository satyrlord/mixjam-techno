use super::*;

#[test]
fn clearing_the_limiter_reuses_its_buffers() {
    let mut limiter = SafetyLimiter::new();
    let pointers = limiter.delays.each_ref().map(|line| line.buffer.as_ptr());
    limiter.process(1.0, 1.0, true);
    limiter.clear();
    assert_eq!(
        pointers,
        limiter.delays.each_ref().map(|line| line.buffer.as_ptr())
    );
    for _ in 0..1000 {
        assert_eq!(limiter.process(0.0, 0.0, true), (0.0, 0.0));
    }
}

#[test]
fn batched_cubic_reads_match_individual_lines_across_wraps() {
    let mut bank = RingBank::<16, 64>::new();
    let delays = std::array::from_fn(|i| 0.2 + (i as f64 * 4.3));
    for frame in 0..137 {
        bank.push(std::array::from_fn(|i| ((frame * 23 + i * 17) % 97) as f32));
        let expected = std::array::from_fn(|i| bank.read_cubic(i, delays[i]));
        assert_eq!(bank.read_cubic_all(delays), expected);
    }
}

#[test]
fn a_line_reads_whole_and_fractional_delays() {
    let mut line = Line::new(64);
    for i in 0..64 {
        line.push(i as f32);
    }
    // A ramp interpolates exactly: 63 was pushed last.
    assert_eq!(line.at(1), 63.0);
    assert!((line.read(10.0) - 54.0).abs() < 1e-9);
    assert!((line.read(10.25) - 53.75).abs() < 1e-9);
}

#[test]
fn the_safety_limiter_holds_the_ceiling_and_keeps_its_delay() {
    let mut limiter = SafetyLimiter::new();
    let mut peak: f64 = 0.0;
    let mut first = None;
    for i in 0..20_000 {
        let x = if i >= 1000 {
            1.8 * (i as f64 * 0.05).sin()
        } else {
            0.0
        };
        let (l, r) = limiter.process(x, -x, true);
        peak = peak.max(l.abs()).max(r.abs());
        if first.is_none() && l.abs() > 1e-9 {
            first = Some(i);
        }
    }
    // The delay line holds 32-bit samples.
    assert!(peak <= SafetyLimiter::CEILING * (1.0 + 1e-6), "{peak}");
    // The first sound, at frame 1000, comes out LOOKAHEAD frames later.
    assert_eq!(first, Some(1000 + crate::fx::LOOKAHEAD));
    let mut off = SafetyLimiter::new();
    let mut loud: f64 = 0.0;
    for i in 0..2000 {
        loud = loud.max(
            off.process(1.5 * (i as f64 * 0.05).sin(), 0.0, false)
                .0
                .abs(),
        );
    }
    assert!(loud > 1.4);
}

#[test]
fn the_ceiling_holds_minus_one_dbfs_without_delay() {
    assert_eq!(ceiling(0.5, -0.6, true), (0.5, -0.6));
    assert_eq!(ceiling(3.0, -2.0, false), (3.0, -2.0));
    for step in 0..400 {
        let x = 0.6 + f64::from(step) * 0.05;
        let (l, r) = ceiling(x, -0.5 * x, true);
        assert!(l <= SafetyLimiter::CEILING && l > 0.59, "{x}: {l}");
        assert!((r / l + 0.5).abs() < 1e-12, "the image stays put");
    }
}

#[test]
fn drive_at_zero_is_exact_and_ducking_follows_the_input() {
    assert_eq!(drive(0.37, 0.0), 0.37);
    assert!(drive(0.9, 1.0) < 0.9);
    let mut ducker = Ducker::new();
    ducker.set_release(100.0);
    let mut gain = 1.0;
    for _ in 0..2000 {
        gain = ducker.gain(0.5, 0.5, 1.0);
    }
    assert!(gain < 10f64.powf(-20.0 / 20.0), "{gain}");
    for _ in 0..44_100 {
        gain = ducker.gain(0.0, 0.0, 1.0);
    }
    assert!(gain > 0.99);
}

#[test]
fn read_sinc_preserves_high_frequencies_at_half_sample_delay() {
    let mut line = Line::new(64);
    let freq = 12_000.0;
    for i in 0..48 {
        line.push((TAU * freq * i as f64 / RATE).sin() as f32);
    }
    let exact = line.read_sinc(20.0);
    assert!((exact - f64::from(line.at(20))).abs() < 1e-6);
    // Measure steady-state amplitude across 236 samples at half-sample delay.
    let mut line = Line::new(512);
    let mut energy = 0.0;
    for i in 0..300 {
        line.push((TAU * freq * i as f64 / RATE).sin() as f32);
        if i >= 64 {
            energy += line.read_sinc(20.5).powi(2);
        }
    }
    let rms = (energy / 236.0).sqrt();
    let db_err = 20.0 * (rms / std::f64::consts::FRAC_1_SQRT_2).log10();
    assert!(db_err.abs() < 0.15, "12 kHz sinc droop {db_err:.3} dB");
}

#[test]
fn the_polynomial_sine_and_cosine_match_the_library_in_every_quarter() {
    for step in 0..4000u64 {
        let phase = step * (u64::MAX / 4000);
        let turn = phase as f64 / TWO_POW_64;
        let (s, c) = (TAU * turn).sin_cos();
        let (ps, pc) = sin_cos_u64(phase);
        assert!((s - ps).abs() < 1e-12 && (c - pc).abs() < 1e-12, "{turn}");
    }
    for radians in [-30.0, -1e-20, 0.0, PI, 30.0] {
        let (s, c) = f64::sin_cos(radians);
        let (ps, pc) = sin_cos_rad(radians);
        assert!(
            (s - ps).abs() < 1e-11 && (c - pc).abs() < 1e-11,
            "{radians}"
        );
    }
}

#[test]
fn first_order_shelf_shapes_target_band_monotonically() {
    let gain_at = |shelf: &mut ShelfBank<1>, high: bool, hz: f64| -> f64 {
        shelf.clear();
        let (mut sum, mut base) = (0.0, 0.0);
        for i in 0..8820 {
            let x = (TAU * hz * i as f64 / RATE).sin();
            let mut frame = [x];
            if high {
                shelf.process_high(&mut frame);
            } else {
                shelf.process_low(&mut frame);
            }
            if i >= 4410 {
                sum += frame[0] * frame[0];
                base += x * x;
            }
        }
        20.0 * (sum / base).sqrt().log10()
    };
    for db in [9.0, -9.0] {
        let mut low = ShelfBank::<1>::new();
        low.tune_low(0, 500.0, db);
        let mut high = ShelfBank::<1>::new();
        high.tune_high(0, 4000.0, db);
        assert!((gain_at(&mut low, false, 20.0) - db).abs() < 0.3);
        assert!(gain_at(&mut low, false, 18_000.0).abs() < 0.3);
        assert!((gain_at(&mut high, true, 20_000.0) - db).abs() < 0.5);
        assert!(gain_at(&mut high, true, 40.0).abs() < 0.3);
        let curve: Vec<f64> = [50.0, 200.0, 500.0, 2000.0, 8000.0]
            .iter()
            .map(|hz| gain_at(&mut low, false, *hz))
            .collect();
        assert!(
            curve
                .windows(2)
                .all(|w| (w[1] - w[0]) * db.signum() <= 1e-6)
        );
    }
}

#[test]
fn svf_low_and_high_boost_at_resonance_and_stay_bounded() {
    let mut lp = Svf::default();
    lp.tune(2000.0, 4.0);
    let mut hp = Svf::default();
    hp.tune(2000.0, 4.0);
    let measure = |f: &mut Svf, low: bool, hz: f64| -> f64 {
        f.clear();
        let mut sum = 0.0;
        for i in 0..4410 {
            let x = 0.1 * (TAU * hz * i as f64 / RATE).sin();
            let y = if low { f.low(x) } else { f.high(x) };
            if i >= 2205 {
                sum += y * y;
            }
        }
        (sum / 2205.0).sqrt()
    };
    assert!(measure(&mut lp, true, 2000.0) > 2.5 * measure(&mut lp, true, 200.0));
    assert!(measure(&mut hp, false, 2000.0) > 2.5 * measure(&mut hp, false, 12_000.0));
    assert!(measure(&mut lp, true, 12_000.0) < 0.1 * measure(&mut lp, true, 200.0));
    assert!(measure(&mut hp, false, 200.0) < 0.1 * measure(&mut hp, false, 12_000.0));

    lp.clear();
    for i in 0..4410 {
        let x = 10.0 * (TAU * 2000.0 * i as f64 / RATE).sin();
        let y = lp.low(x);
        assert!(y.is_finite() && y.abs() < 15.0, "{y}");
    }
}

#[test]
fn batched_sinc_reads_match_individual_lines_across_wraps_and_limits() {
    let mut bank = RingBank::<16, 64>::new();
    for frame in 0..400 {
        bank.push(std::array::from_fn(|i| {
            ((frame * 23 + i * 17) % 97) as f32 - 48.0
        }));
        // Whole frames, fractions, and delays past both ends of the sinc.
        let delays = std::array::from_fn(|i| match i % 4 {
            0 => (8 + i + frame % 30) as f64,
            1 => 9.3 + i as f64 + frame as f64 * 0.07,
            2 => i as f64 * 0.9 + frame as f64 * 0.01,
            _ => 40.0 + i as f64 + frame as f64 * 0.013,
        });
        let expected: [f64; 16] = std::array::from_fn(|i| bank.read_sinc(i, delays[i]));
        assert_eq!(
            bank.read_sinc_all(&delays).map(f64::to_bits),
            expected.map(f64::to_bits)
        );
    }
}

#[test]
fn the_branch_free_sine_and_cosine_have_the_bits_of_the_phase_table() {
    for step in -4000..4000 {
        let radians = f64::from(step) * 0.007_853_981_7 + 1e-9 * f64::from(step % 7);
        let turns = radians * (1.0 / TAU);
        let phase = ((turns - turns.floor()) * TWO_POW_64) as u64;
        let (sin, cos) = sin_cos_u64(phase);
        let (free_sin, free_cos) = sin_cos_rad(radians);
        if radians != 0.0 {
            assert_eq!(free_sin.to_bits(), sin.to_bits(), "{radians}");
            assert_eq!(free_cos.to_bits(), cos.to_bits(), "{radians}");
        }
    }
    assert_eq!(sin_cos_rad(0.0), (0.0, 1.0));
}
