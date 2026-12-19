use crate::help::Topic;
use mixjam_techno::application::pattern::{DrumKitKind, Lane, step_synth_presets};

#[test]
fn step_synth_help_lists_the_available_kits_lanes_and_preset_count() {
    let text = Topic::StepSynth.text();
    let kits = DrumKitKind::ALL.into_iter().map(DrumKitKind::name);
    let lanes = Lane::NUMERIC.into_iter().map(Lane::label);
    for label in kits.chain(lanes) {
        assert!(
            text.contains(&label),
            "Missing Step synth Help entry for {label}"
        );
    }
    let count = format!("{} presets", step_synth_presets().len());
    assert!(
        text.iter().any(|line| line.contains(&count)),
        "Step synth Help must list {count}"
    );
}
