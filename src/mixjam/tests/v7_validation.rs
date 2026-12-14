//! Validate the source document before looking up samples or converting ticks.
use super::{Document, Value, fixture, json, validate};

fn check(value: &Value) -> Result<(), String> {
    let document: Document = serde_json::from_value(value.clone()).unwrap();
    validate(&document)
}

#[test]
fn v7_reports_the_first_invalid_record_in_import_order() {
    let mut value = fixture();
    let errors = [
        ("/appVersion", json!(""), "document metadata"),
        ("/song/bpm", json!(201), "track count, tempo"),
        (
            "/song/clipEdgeMicroFades/fadeOutMs",
            json!(-1),
            "fade settings",
        ),
        ("/masterBus/preset", json!("Unknown"), "master bus settings"),
        ("/masterBus/order/0", json!("lim"), "master bus settings"),
        (
            "/masterBus/params/gain.trim",
            json!(-25),
            "master gain trim",
        ),
        ("/fxBuses/0/module", json!("empty"), "return bus settings"),
        ("/fxBuses/2/index", json!(1), "return bus settings"),
        ("/lanes/0/sends/3", json!(1.1), "lane identity"),
        (
            "/lanes/0/placements/1/id",
            json!("a"),
            "placement has invalid",
        ),
    ];
    for (field, invalid, expected) in errors.into_iter().rev() {
        *value.pointer_mut(field).unwrap() = invalid;
        let error = check(&value).unwrap_err();
        assert!(error.contains(expected), "{field}: {error}");
    }
}

#[test]
fn v7_lane_ids_placement_ids_and_wav_spans_apply_across_lanes() {
    let mut value = fixture();
    let mut second = value["lanes"][0].clone();
    second["placements"].as_array_mut().unwrap().truncate(1);
    value["lanes"].as_array_mut().unwrap().push(second);
    assert!(check(&value).unwrap_err().contains("lane identity"));
    value["lanes"][1]["id"] = json!("lane-2");
    assert!(check(&value).unwrap_err().contains("placement has invalid"));
    value["lanes"][1]["placements"][0]["id"] = json!("c");
    check(&value).unwrap();
    value["lanes"][1]["placements"][0]["durationTicks"] = json!(16);
    assert!(check(&value).unwrap_err().contains("same source span"));
    value["lanes"][1]["placements"][0]["sampleRef"] = json!("KICK.WAV");
    assert!(check(&value).unwrap_err().contains("same source span"));
    value["lanes"][1]["placements"][0]["durationTicks"] = json!(32);
    check(&value).unwrap();
    value["lanes"][1]["placements"][0]["durationTicks"] = json!(16);
    value["lanes"][1]["placements"][0]["sampleRef"] = json!("other/kick.wav");
    check(&value).unwrap();
}

#[test]
fn v7_checks_last_tick_overflow_and_optional_placement_data() {
    let mut value = fixture();
    let last_start = 999 * 32 - 32;
    value["lanes"][0]["placements"][1]["startTick"] = json!(last_start);
    value["lanes"][0]["placements"][1]["slot"] = json!(8);
    check(&value).unwrap();
    for (field, invalid) in [
        ("startTick", json!(last_start + 1)),
        ("startTick", json!(u32::MAX)),
        ("durationTicks", json!(0)),
        ("nativeBPM", json!(0)),
        ("durationSeconds", json!(-1)),
        ("slot", json!(9)),
    ] {
        let mut changed = value.clone();
        changed["lanes"][0]["placements"][1][field] = invalid;
        assert!(
            check(&changed)
                .unwrap_err()
                .contains("placement has invalid"),
            "{field}"
        );
    }
}
