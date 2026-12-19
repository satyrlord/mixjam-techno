//! The song and layout edits that a UI capture view starts from. Only a capture
//! run (`MIXJAM_TECHNO_CAPTURE_TO` with a view name) reaches this code; a normal
//! start never edits the session here.
use super::*;
use mixjam_techno::application::pattern::{DrumKitKind, DrumState, SourceMode};

pub(super) fn step_synth_board(view: &str) -> StepSynthBoard {
    let mut board = StepSynthBoard::default();
    match view {
        "step-synth-effects" => {
            board.effects_expanded = true;
            board.state.effects = every_effect();
        }
        "step-synth-osc" => board.state = pitched_pattern(),
        "step-synth-micro" | "step-synth-tools" | "step-synth-flam" | "step-synth-roll" => {
            expression(view, &mut board);
        }
        "step-synth-filter" | "step-synth-probability" | "step-synth-drum-tools" => {
            kit_lanes(view, &mut board);
        }
        _ => drum_pattern(view, &mut board),
    }
    board
}

fn expression(view: &str, board: &mut StepSynthBoard) {
    use mixjam_techno::application::pattern::Lane;
    board.state = pitched_pattern();
    board.grid.lane = match view {
        "step-synth-flam" => Lane::Flam,
        "step-synth-roll" => Lane::Roll,
        _ => Lane::MicroTiming,
    };
    board.grid.show_tools = view == "step-synth-tools";
    board.grid.selection = Some((3, 10));
    for (index, timing, flam, roll) in [
        (0, 25, 0, 0),
        (3, -34, 1, 2),
        (5, 15, 2, 0),
        (6, -10, 0, 3),
        (9, 44, 1, 1),
        (10, 0, 0, 4),
        (12, -48, 3, 7),
        (14, 30, 0, 6),
    ] {
        let step = &mut board.state.steps[index];
        step.micro_timing = timing;
        step.flam = flam;
        step.roll = roll;
    }
}

fn kit_lanes(view: &str, board: &mut StepSynthBoard) {
    use mixjam_techno::application::pattern::Lane;
    board.grid.lane = if view == "step-synth-filter" {
        Lane::FilterMod
    } else {
        Lane::Probability
    };
    board.grid.drum_voice = 2;
    board.grid.show_tools = view == "step-synth-drum-tools";
    board.state.effects.filter.enabled = true;
    let mut kit = capture_kit(DrumKitKind::DustyMosaic);
    for (i, probability) in [(0, 100), (2, 75), (4, 25), (6, 50)] {
        let step = &mut kit.voices[2].steps[i];
        step.trigger = true;
        step.probability = probability;
    }
    kit.filter_mod[..16].copy_from_slice(&[
        -85, -60, -35, -10, 20, 45, 70, 95, 40, 0, -40, -75, -25, 25, 90, 45,
    ]);
    board.state.source_mode = SourceMode::Drums;
    board.state.drums = Some(kit);
}

fn drum_pattern(view: &str, board: &mut StepSynthBoard) {
    let kit = match view {
        "step-synth-tin" => DrumKitKind::TinSoldier,
        "step-synth-thunder" => DrumKitKind::SoftThunder,
        "step-synth-twin" => DrumKitKind::TwinEngine,
        "step-synth-ghost" => DrumKitKind::GrayGhost,
        "step-synth-dusty" => DrumKitKind::DustyMosaic,
        _ => return,
    };
    board.state.source_mode = SourceMode::Drums;
    board.state.drums = Some(capture_kit(kit));
}

fn capture_kit(kit: DrumKitKind) -> DrumState {
    let mut drums = DrumState::new(kit);
    drums.voices[2].cycle_length = Some(7);
    drums.voices[3].mute = true;
    drums.randomise(16, 0x5523_9e72);
    drums
}

fn pitched_pattern() -> StepSynthState {
    let mut state = StepSynthState {
        source_mode: SourceMode::Synth,
        osc_sub: 0.22,
        osc2_mix: 0.45,
        osc2_detune_cents: 11.0,
        amp_decay_ms: 380.0,
        swing: 56,
        ..Default::default()
    };
    for (i, pitch, level) in [
        (0, 0, 96),
        (3, 3, 68),
        (5, 0, 85),
        (6, 7, 92),
        (9, -5, 74),
        (10, 0, 95),
        (12, 5, 72),
        (14, 3, 85),
    ] {
        state.steps[i] = Step {
            velocity: level,
            accent: level > 90,
            slide: i == 5 || i == 9,
            ..Step::note(pitch)
        };
    }
    for i in [1, 7, 13] {
        state.steps[i] = Step::tie();
    }
    state
}

/// Prepare `session` for the capture `view`: the playhead, the layout of the
/// panels, and the song edits that the view shows.
pub(super) fn prepare_session(session: &mut Session, view: &str) -> Result<(), String> {
    if view.is_empty() {
        return Ok(());
    }
    if view == "follow" {
        session.seek(40 * TICKS_PER_BAR);
    }
    set_capture_layout(session, view)?;
    master_board(session, view)?;
    match view {
        "mixer-eq" => tamed_hi_hats(session),
        "unsaved" => {
            let bpm = if session.project().bpm == 160.0 {
                140.0
            } else {
                160.0
            };
            session.edit(EditCommand::SetTempo(bpm))
        }
        _ => Ok(()),
    }
}

fn set_capture_layout(session: &mut Session, view: &str) -> Result<(), String> {
    // Captures run in their own data folder, so the saved layout stays there.
    // Every capture sets the whole layout, so one view never inherits another's
    // panels.
    let mut layout = session.layout();
    layout.tool_names = view != "rail-icons";
    layout.boards = view != "boards-folded";
    layout.maximised = view == "maximised";
    layout.sounds = matches!(view, "sounds-panel" | "sample-details");
    layout.overview = view != "overview-folded";
    layout.inspector = view.starts_with("inspector");
    session.set_layout(layout)
}

const MASTERING_EDITORS: &[(&str, PedalKind)] = &[
    ("master-deep-edit", PedalKind::SoftClip),
    ("master-deep-edit-eq", PedalKind::BoosterEq),
    ("master-deep-edit-trim", PedalKind::TrimEq),
    ("master-deep-edit-lift", PedalKind::LiftEq),
    ("master-deep-edit-imaging", PedalKind::Imaging),
    ("master-deep-edit-tape", PedalKind::Tape),
    ("master-deep-edit-comp", PedalKind::BusCompressor),
    ("master-deep-edit-multiband", PedalKind::Multiband),
    ("master-deep-edit-limiter", PedalKind::Limiter),
];

pub(super) fn mastering_editor(view: &str) -> Option<PedalKind> {
    MASTERING_EDITORS
        .iter()
        .find(|(name, _)| *name == view)
        .map(|(_, kind)| *kind)
}

/// The Booster settings of a D4 factory song, and every mastering pedal at its
/// default.
fn master_board(session: &mut Session, view: &str) -> Result<(), String> {
    let editor = mastering_editor(view);
    if editor.is_none()
        && !matches!(
            view,
            "master-active"
                | "master-reordered"
                | "master-end"
                | "master-metering"
                | "master-bypass"
        )
    {
        return Ok(());
    }
    let mut chain = session.project().master;
    for kind in PedalKind::ALL {
        chain.set_on(kind, true);
    }
    chain.trim = -3.0;
    chain.booster_eq.bands = [62, 58, 50, 44, 50, 54, 60, 64, 66, 70];
    (
        chain.booster_compressor.drive,
        chain.booster_compressor.speed,
    ) = (1000, 1000);
    chain.booster_compressor.gain = 278;
    chain.booster_wide.spread = 444;
    apply_master_capture_case(&mut chain, editor, view);
    session.edit(EditCommand::SetMaster(chain))
}

fn apply_editor_capture_preset(chain: &mut MasterChain, editor: PedalKind) {
    match editor {
        PedalKind::SoftClip => {
            chain.soft_clip.amount = 6.0;
            chain.soft_clip.ceiling = -1.0;
        }
        PedalKind::TrimEq => {
            chain.trim_eq.high_pass = 40.0;
            chain.trim_eq.mud = -2.5;
            chain.trim_eq.harsh = -3.0;
        }
        PedalKind::LiftEq => {
            chain.lift_eq.low = 1.5;
            chain.lift_eq.air = 2.0;
        }
        PedalKind::Imaging => {
            chain.imaging.width = 135.0;
            chain.imaging.mono_below = 120.0;
        }
        PedalKind::Tape => {
            chain.tape.drive = 6.5;
            chain.tape.speed = 15;
        }
        other => apply_dynamics_capture_preset(chain, other),
    }
}

fn apply_dynamics_capture_preset(chain: &mut MasterChain, editor: PedalKind) {
    if editor == PedalKind::BusCompressor {
        chain.bus_compressor.threshold = -11.0;
        chain.bus_compressor.ratio = 2.5;
        chain.bus_compressor.sc_hpf_hz = 90.0;
        chain.bus_compressor.mix = 85.0;
        chain.bus_compressor.makeup_db = 0.8;
    } else if editor == PedalKind::Multiband {
        chain.multiband.low = 55.0;
        chain.multiband.mid = 45.0;
        chain.multiband.high = 50.0;
    } else if editor == PedalKind::Limiter {
        chain.limiter.gain = 3.0;
        chain.limiter.ceiling = -1.0;
        chain.limiter.style = mixjam_techno::application::LimiterStyle::Modern;
    }
}

fn apply_master_capture_case(chain: &mut MasterChain, editor: Option<PedalKind>, view: &str) {
    if let Some(kind) = editor {
        apply_editor_capture_preset(chain, kind);
    } else if view == "master-reordered" {
        chain.move_pedal(9, 0);
        chain.move_pedal(3, 5);
        chain.booster_compressor.on = false;
        chain.tube.on = false;
    } else if view == "master-bypass" {
        chain.bypass = true;
    }
}

/// Hi-hats tamed: a low cut, a dip at the harsh band, and less top.
fn tamed_hi_hats(session: &mut Session) -> Result<(), String> {
    let mut tracks = session.project().tracks.clone();
    tracks[0].eq = mixjam_techno::application::eq::ChannelEq {
        on: true,
        low_cut: 180.0,
        mid_hz: 3500.0,
        mid_db: -4.5,
        mid_q: 1.6,
        high_db: -9.0,
        ..Default::default()
    };
    let master_gain = session.project().master_gain;
    session.edit(EditCommand::SetMixer {
        tracks,
        master_gain,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_mastering_editor_capture_uses_valid_pedal_settings() {
        for &(view, pedal) in MASTERING_EDITORS {
            let mut chain = MasterChain::default();
            apply_master_capture_case(&mut chain, Some(pedal), view);
            assert_eq!(chain.validate(), Ok(()), "{view}");
        }
    }
}
