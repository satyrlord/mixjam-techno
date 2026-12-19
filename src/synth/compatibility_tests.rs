//! Sample and Synth PCM captured before expressive steps on Windows x64 (MSVC).
//! The hashes cover interleaved little-endian f32 samples, including signed zeros.
use super::{Pcm, SourceMode, Step, StepSynthState, render, render_standalone, step_synth_presets};
use sha2::{Digest, Sha256};

// These saved patterns must retain their exact JSON fields when saved again.
const V2_SAMPLE: &str = r#"
{"bpm":140.0,"length":16,"steps":[{"trig":{"note":0}},{},{},
{"trig":{"note":-5},"velocity":40,"accent":true,"slide":true},{"trig":"tie"},
{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},
{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},
{},{},{},{},{},{},{}],"gate":100,"swing":50,"accent_db":6.0,"slide_ms":60.0,
"loop_source":false,"effects":{"dirty":0.0,"noise":0.0,"volume":1.0},
"scale":"minor","root":0,"start_ms":0.0}
"#;

const V2_SYNTH: &str = r#"
{"bpm":135.0,"length":16,"steps":[{"trig":{"note":0},"velocity":85,
"accent":true,"slide":true},{"trig":"tie"},{"trig":{"note":7},"velocity":62,
"slide":true},{"trig":{"note":-5},"velocity":96},{},{},{"trig":{"note":12},
"velocity":72},{"trig":"tie"},{},{"trig":{"note":-12},"accent":true},
{"trig":"tie"},{"trig":"tie"},{},{},{},{"trig":{"note":3},"velocity":43},{},
{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},
{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}],"gate":73,
"swing":61,"accent_db":8.0,"slide_ms":65.0,"loop_source":true,
"effects":{"filter":{"mode":"lp24","cutoff_hz":320.0,"resonance":0.76,
"drive":0.35,"wet":1.0},"dist_shape":"acid","dirty":0.2,"noise":0.0,
"volume":1.0},"scale":"minor","root":0,"start_ms":3.0,"source_mode":"synth",
"amp_decay_ms":380.0,"filter_env_amount":0.75,"filter_env_decay_ms":210.0}
"#;

fn load_v2(json: &str) -> StepSynthState {
    let state: StepSynthState = serde_json::from_str(json).unwrap();
    let saved = serde_json::to_string(&state).unwrap();
    let original: serde_json::Value = serde_json::from_str(json).unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&saved).unwrap(),
        original
    );
    state
}

fn input(sample_rate: u32, channels: u16) -> Pcm {
    let mut samples = Vec::with_capacity(8192 * usize::from(channels));
    for i in 0..8192 {
        samples.push(((i * 13 % 251) - 125) as f32 / 256.0);
        if channels == 2 {
            samples.push(((i * 17 % 191) - 95) as f32 / 256.0);
        }
    }
    Pcm {
        sample_rate,
        channels,
        samples,
    }
}

// Frame and digest pairs always list 44,100 Hz first, then 48,000 Hz.
fn check_pcm(
    name: &str,
    state: &StepSynthState,
    channels: u16,
    frames: [u64; 2],
    hashes: [&str; 2],
) {
    let saved = serde_json::to_vec(state).unwrap();
    let loaded: StepSynthState = serde_json::from_slice(&saved).unwrap();
    assert_eq!(&loaded, state, "{name} JSON round trip");

    for ((rate, count), expected) in [44_100, 48_000].into_iter().zip(frames).zip(hashes) {
        let pcm = if rate == 44_100 && loaded.source_mode == SourceMode::Synth {
            render_standalone(&loaded)
        } else {
            render(&input(rate, channels), &loaded)
        }
        .unwrap_or_else(|error| panic!("{name} at {rate} Hz: {error}"));
        assert_eq!(
            (pcm.sample_rate, pcm.channels, pcm.frames()),
            (rate, channels, count),
            "{name} at {rate} Hz"
        );
        pcm.validate()
            .unwrap_or_else(|error| panic!("{name} at {rate} Hz: {error}"));
        let mut hash = Sha256::new();
        for sample in pcm.samples {
            hash.update(sample.to_le_bytes());
        }
        assert_eq!(
            format!("{:x}", hash.finalize()),
            expected,
            "{name} at {rate} Hz"
        );
    }
}

#[test]
fn migrated_active_bars_preserve_held_and_cut_pcm() {
    let mut steps = vec![None; 64];
    for (i, pitch) in [(0, 0), (4, 7), (32, -3), (48, 12)] {
        steps[i] = Some(pitch);
    }
    let mut old = serde_json::json!({
        "bpm": 140.0, "active_bars": [true, false, true, false],
        "steps": steps, "cut_sixteenth": false, "loop_source": true,
        "effects": {"dirty": 0.0, "noise": 0.0, "volume": 1.0}
    });
    let frames = [151_200, 164_571];
    check_pcm(
        "V1 held",
        &serde_json::from_value(old.clone()).unwrap(),
        1,
        frames,
        [
            "d3edce71d4585c61b6509d28f0951e3f3e2fbbf88ebd98bfa939c2a21390add7",
            "51cad3a304f1cce2cdb8811d86454c92c5b19d112d691e5988b798ab2929bff9",
        ],
    );
    old["cut_sixteenth"] = true.into();
    check_pcm(
        "V1 cut",
        &serde_json::from_value(old).unwrap(),
        1,
        frames,
        [
            "d5a29293b80404457e8d1e9f242b902c405a71d540721d1b0105e1817fb33e91",
            "27893504731b0fd99e7073b9a73d9ac4920a54822ddd77d52785b5333dfae70c",
        ],
    );
}

#[test]
fn saved_sample_preserves_pcm_with_ties_slides_and_inactive_steps() {
    let mut state = load_v2(V2_SAMPLE);
    check_pcm(
        "V2 saved",
        &state,
        1,
        [75_600, 82_286],
        [
            "757c757a2f7977fe1d7e441e0b6fcc419d020a14c7ae64c8fdbb8ad163c32bb2",
            "4b30e7d83c23d2cd50a1d1099b3372272ca31c17db086a4d9cb24a1afe425a92",
        ],
    );
    state.length = 12;
    state.steps[5] = Step::note(7);
    state.steps[20] = Step::note(5);
    check_pcm(
        "V2 12-step",
        &state,
        1,
        [226_800, 246_857],
        [
            "1fe1053c82bcd5be6aa67b4fe40ac3b51e9e460c825e8deb86bf20e16ae2371a",
            "17aa5bea77fea96043e3400ba3f5f4e2fa78f8e4ae230e5b2139346fd83521bc",
        ],
    );
}

#[test]
fn original_presets_preserve_default_and_phrase_pcm() {
    // All eight presets use the same swung phrase from the saved 303 Acid Saw pattern.
    let phrase = load_v2(V2_SYNTH);
    for baseline in PRESETS {
        let name = baseline.name;
        let preset = step_synth_presets()
            .iter()
            .find(|preset| preset.name == name)
            .unwrap_or_else(|| panic!("Missing preset {name}"));
        let mut plain = StepSynthState::default();
        preset.apply(&mut plain);
        check_pcm(name, &plain, 2, [75_600, 82_286], baseline.plain);

        let mut state = phrase.clone();
        preset.apply(&mut state);
        if name == "303 Acid Saw" {
            assert_eq!(state, phrase);
        }
        check_pcm(
            &format!("{name} (phrase)"),
            &state,
            2,
            [78_400, 85_333],
            baseline.phrase,
        );
    }
}

struct PresetBaseline {
    name: &'static str,
    plain: [&'static str; 2],
    phrase: [&'static str; 2],
}

const PRESETS: [PresetBaseline; 8] = [
    PresetBaseline {
        name: "Clean Sample",
        plain: [
            "88a8b4f80a0adc35b814ab374ba0aaa1f21f1d9aa18aee2d83b073c369a87f12",
            "921dd24ee40982fa94e8691aacac64a7488dcb243eec6349c019d7da8f61b69b",
        ],
        phrase: [
            "89d4c8aac846d222f5accafdf0dfd672eb69826058ea163a549d012d6a896c52",
            "f976cdb0205bed0de0adcc53df1c78f9cb0313be42a816e3b9f4be524d90df2d",
        ],
    },
    PresetBaseline {
        name: "303 Acid Saw",
        plain: [
            "b2afd3a3b8bea6e936cdc62473f2875f8ef821185de338a4f4be6295f39e0950",
            "c6b7974d4c0c1bdf9bf15abfb3203061b23e129870442aee2f6d3ccfdaba42dc",
        ],
        phrase: [
            "503419c6bd0dd9b4ba9e176c70e05597927c0ed78f7d1f54c7be5dffd994979f",
            "ccbb12bbcddfda54281d32bb07b40f70c3a7081f438ca722fc92800b1fc27a9f",
        ],
    },
    PresetBaseline {
        name: "303 Hollow Square",
        plain: [
            "0b4c79dc84cee41d33ab78589ab0043c172d514e0b4d79304deb4ae20b252487",
            "1e418f6b8bc0f47ebb0d5734efe9485fe8a785bf358244002d0dfa3b41190ee4",
        ],
        phrase: [
            "a6349c4481d9b35287e3e9405fd7466a755abd142cecb370919ddda8f25fd51f",
            "aa502f45f0e41a5c8c5b2f52a22ef32e7b9d27970a7bd1c68734035b946b0acc",
        ],
    },
    PresetBaseline {
        name: "Sub Punch Bass",
        plain: [
            "d955ac90069ca96d78cb70bfa65744669ed538b8badf7a7966f95221478fa720",
            "1ae553b6a03fe50ca208291bee33ae55f852007d53bfbd58f505d3024d86b716",
        ],
        phrase: [
            "83fd738a9fd1cd95030eceb60ca334abe8998ccd309860513da4863b7957ffc8",
            "67c1b4b12cddae4ef21f6b5bd251de7a566a771f5c5b7312ee28477f79fa4526",
        ],
    },
    PresetBaseline {
        name: "Detuned Chorus Lead",
        plain: [
            "2c051036b8cf53e4542e2ea6da2676f755fa45f4aceec5cd31da52ec0368a2ac",
            "7e56513088f8fb5cc3e7ac4cb760a5335cb1bdb18645f6e6e0c182be9624346f",
        ],
        phrase: [
            "cae6ae8106265462a6083d0fefcffaf4e451ff4579ca48eebc72f5f6ba797f82",
            "a02777bfa054962ccf2f462333bf8fbd1bd819af3a5f22d6d950de74bb66b345",
        ],
    },
    PresetBaseline {
        name: "Dub Chord Stab",
        plain: [
            "36898ac87e858f9b86e818c790eecd59e2316f2ccd90ad7d33b3b7ed987085d7",
            "8ea772902c3a53476f76f50b5cd066de4798b822e2d5886f2c4821a2c7e4d704",
        ],
        phrase: [
            "28214add9b662dc69b8a1821359f8162779e1c547d9d849eb900295f79388370",
            "f8a27fcb49f021355430a0876ad99ed192c5362b783451850ba86e7be24aeae3",
        ],
    },
    PresetBaseline {
        name: "Pluck Percussion",
        plain: [
            "c1f68d49dacee3e4cadf7a3b0b9762ba05f457451d6cfdcbea40d0e4a8f45fc3",
            "6e40036740a80470e56780be6fb6f86dfa157086730d23e039371571b65f51a2",
        ],
        phrase: [
            "e37c45937d4ea1ee3b954cef70844c6329bc0207a1dd9a8120e044ab100c8231",
            "3931c19a041a26061b90b9146c7eb2752296c64d857d59aa19644bade3537924",
        ],
    },
    PresetBaseline {
        name: "Industrial Crush",
        plain: [
            "57406c027cec0600307a669ecba5589eb1fd4434937e23a6c9086360363a5155",
            "677506d303a02880ed8eb515642c7ca76f1690f4ef8fd1a21ca61f48e0c36073",
        ],
        phrase: [
            "6ce3e3d9fe91d6243bc35c774b9e88f972357cdcef6d4275ac154a59e6c8f0fb",
            "de1ff496905d86a294147d9d2e47a869969479f0bb1abbd46e1279b6357f1596",
        ],
    },
];
