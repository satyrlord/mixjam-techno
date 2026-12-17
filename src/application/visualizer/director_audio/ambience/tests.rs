use super::*;

fn stereo(rate: u32) -> Vec<f32> {
    (0..4 * rate)
        .flat_map(|i| {
            let scale = 0.2 + 0.8 * f64::from(i) / (4.0 * f64::from(rate));
            let sample = |a: u32, b: u32| {
                let code = i.wrapping_mul(a).wrapping_add(b) & 65535;
                ((f64::from(code) / 65536.0 - 0.5) * scale) as f32
            };
            [sample(1664525, 1013904223), sample(22695477, 1)]
        })
        .collect()
}

#[test]
fn stereo_features_match_python_and_ignore_channel_order() {
    for (rate, distance, rise, coherence) in [
        (44100, 80.082, 9.71381, 0.059515),
        (48000, 60.143, 9.83056, 0.087862),
    ] {
        let mut pcm = stereo(rate);
        let observation = describe(&pcm, rate).unwrap();
        assert!(
            (observation.distance - distance).abs() < 0.05,
            "{observation:?}"
        );
        assert!((observation.rise - rise).abs() < 0.002);
        assert!((observation.initial_coherence - coherence).abs() < 0.0001);
        for pair in pcm.as_chunks_mut::<2>().0 {
            pair.swap(0, 1);
        }
        let swapped = describe(&pcm, rate).unwrap();
        assert!((swapped.distance - observation.distance).abs() < 1e-6);
        for pair in pcm.as_chunks_mut::<2>().0 {
            pair[0] = pair[1];
        }
        assert!(describe(&pcm, rate).is_none());
    }
}

#[test]
fn invalid_or_incomplete_audio_has_no_stereo_evidence() {
    let mut pcm = stereo(48000);
    assert!(describe(&pcm[..pcm.len() - 2], 48000).is_none());
    assert!(describe(&pcm, 96000).is_none());
    pcm[200] = f32::NAN;
    assert!(describe(&pcm, 48000).is_none());
    pcm.fill(f32::MAX);
    assert!(describe(&pcm, 48000).is_none());
}

fn observation(distance: f64, rise: f64) -> Observation {
    Observation {
        distance,
        rise,
        coherence: 0.2,
        initial_coherence: 0.4,
    }
}

fn replay(input: &[(Option<Observation>, f32)]) -> Vec<f32> {
    let mut result = Vec::new();
    let mut context = Context::new();
    let mut record = |key, s: SoundEvidence| {
        assert_eq!(key, result.len());
        result.push(s.events[0]);
    };
    for (i, &(obs, water)) in input.iter().enumerate() {
        let sound = SoundEvidence {
            events: [0., water, 0.25 * (1.0 - water)],
            ..Default::default()
        };
        context.push(i, sound, obs, &mut record);
    }
    context.flush(record);
    result
}

#[test]
fn widening_stereo_noise_over_a_confident_instrument_does_not_create_a_cue() {
    let instrument = SoundEvidence {
        events: [0.11, 0.005, 0.005],
        ..Default::default()
    };
    let mut context = Context::new();
    let mut output = Vec::new();
    for (i, frame) in [
        observation(20., 6.3),
        observation(1.6, 0.),
        observation(1.6, 0.),
    ]
    .into_iter()
    .enumerate()
    {
        context.push(i, instrument, Some(frame), |_, s| output.push(s));
    }
    context.flush(|_, s| output.push(s));
    assert_eq!(output, [instrument; 3]);
}

#[test]
fn two_adjacent_matches_can_confirm_a_rising_background_up_to_eight_seconds_earlier() {
    let rise = (Some(observation(30., 6.)), 0.);
    let flat = (Some(observation(30., 0.)), 0.);
    let hit = (Some(observation(1., 0.)), 0.);
    let result = replay(&[flat, rise, flat, hit, hit]);
    assert!(result[1] > STRONG);
    assert_eq!(result[0], 0.);
    assert_eq!(&result[2..], &[0.; 3]);
    for sequence in [
        [rise, flat, flat, hit, hit],
        [flat, rise, hit, flat, hit],
        [flat, rise, (None, 0.), hit, hit],
        [flat, rise, (flat.0, 0.95), hit, hit],
        [flat, flat, (rise.0, 0.6), hit, hit],
        [flat, flat, rise, hit, (hit.0, 0.5)],
        [flat, flat, flat, hit, hit],
        [
            flat,
            flat,
            (
                Some(Observation {
                    initial_coherence: 0.2,
                    ..rise.0.unwrap()
                }),
                0.,
            ),
            hit,
            hit,
        ],
    ] {
        assert_eq!(replay(&sequence), [0.; 5]);
    }
}
