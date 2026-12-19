//! Dual oscillator voices and the five kit buses. The drum presets
//! leave individual voice settings alone when the kit stays the same.
use super::*;

fn echo(beats: f32, feedback: f32, tone: f32, wet: f32) -> Echo {
    Echo {
        enabled: true,
        delay_beats: beats,
        feedback,
        tone,
        ping_pong: true,
        wet,
    }
}

fn space(space: ReverbSpace, decay_s: f32, damping: f32, wet: f32) -> Reverb {
    Reverb {
        enabled: true,
        space,
        decay_s,
        damping,
        wet,
    }
}

pub(super) fn dual_acid(base: &StepSynthPreset) -> StepSynthPreset {
    StepSynthPreset {
        name: "Dual Acid Squelch",
        source_mode: SourceMode::Synth,
        osc_sub: 0.14,
        osc2_mix: 0.32,
        osc2_detune_cents: 9.0,
        amp_decay_ms: 410.0,
        filter_env_amount: 0.83,
        filter_env_decay_ms: 155.0,
        accent_db: 7.0,
        slide_ms: 52.0,
        effects: EffectsState {
            filter: Filter {
                enabled: true,
                mode: FilterMode::Lp24,
                cutoff_hz: 390.0,
                resonance: 0.68,
                drive: 0.29,
                wet: 1.0,
            },
            echo: echo(0.75, 0.23, 0.42, 0.12),
            dist_shape: DistortionShape::Acid,
            dirty: 0.19,
            volume: 0.40,
            ..EffectsState::default()
        },
        ..base.clone()
    }
}

pub(super) fn wide_lead(base: &StepSynthPreset) -> StepSynthPreset {
    StepSynthPreset {
        name: "Wide Detune Rave",
        source_mode: SourceMode::Synth,
        osc_sub: 0.12,
        osc_octave: 1,
        osc2_mix: 0.47,
        osc2_detune_cents: -19.0,
        amp_decay_ms: 720.0,
        filter_env_amount: 0.38,
        filter_env_decay_ms: 325.0,
        accent_db: 4.5,
        slide_ms: 84.0,
        effects: EffectsState {
            filter: Filter {
                enabled: true,
                cutoff_hz: 2_650.0,
                resonance: 0.23,
                drive: 0.08,
                ..Filter::default()
            },
            modulation: Modulation {
                enabled: true,
                rate_hz: 0.39,
                feedback: 0.11,
                depth: 0.58,
                wet: 0.34,
                ..Modulation::default()
            },
            echo: echo(0.75, 0.33, 0.57, 0.22),
            reverb: space(ReverbSpace::Hall, 1.8, 0.56, 0.16),
            volume: 1.15,
            ..EffectsState::default()
        },
        ..base.clone()
    }
}

fn drum(
    base: &StepSynthPreset,
    name: &'static str,
    kit: DrumKitKind,
    bus: DrumBus,
    effects: EffectsState,
) -> StepSynthPreset {
    StepSynthPreset {
        name,
        source_mode: SourceMode::Drums,
        drums: Some(DrumPreset { kit, bus }),
        effects,
        ..base.clone()
    }
}

pub(super) fn tin(base: &StepSynthPreset) -> StepSynthPreset {
    drum(
        base,
        "Tin Electro",
        DrumKitKind::TinSoldier,
        DrumBus {
            level: 0.66,
            drive: 0.13,
            tone: 0.91,
            ..DrumBus::default()
        },
        EffectsState {
            echo: echo(0.375, 0.21, 0.38, 0.09),
            reverb: space(ReverbSpace::Plate, 0.62, 0.54, 0.08),
            volume: 0.90,
            ..EffectsState::default()
        },
    )
}

pub(super) fn thunder(base: &StepSynthPreset) -> StepSynthPreset {
    drum(
        base,
        "Thunder Sub Boom",
        DrumKitKind::SoftThunder,
        DrumBus {
            level: 0.86,
            tone: 0.78,
            compression: 0.46,
            ..DrumBus::default()
        },
        EffectsState {
            filter: Filter {
                enabled: true,
                mode: FilterMode::Hp12,
                cutoff_hz: 25.0,
                resonance: 0.10,
                ..Filter::default()
            },
            dirty: 0.075,
            volume: 0.73,
            ..EffectsState::default()
        },
    )
}

pub(super) fn twin(base: &StepSynthPreset) -> StepSynthPreset {
    drum(
        base,
        "Twin Engine Techno",
        DrumKitKind::TwinEngine,
        DrumBus {
            level: 0.77,
            filter: 0.90,
            ..DrumBus::default()
        },
        EffectsState {
            reverb: space(ReverbSpace::Room, 0.48, 0.62, 0.085),
            dirty: 0.09,
            volume: 0.56,
            ..EffectsState::default()
        },
    )
}

pub(super) fn ghost(base: &StepSynthPreset) -> StepSynthPreset {
    drum(
        base,
        "Ghost Crushed Kit",
        DrumKitKind::GrayGhost,
        DrumBus {
            level: 0.79,
            compression: 0.42,
            bits: 0.52,
            rate: 0.36,
            lofi_enabled: true,
            ..DrumBus::default()
        },
        EffectsState {
            echo: echo(0.25, 0.17, 0.64, 0.095),
            dist_shape: DistortionShape::Crush,
            dirty: 0.11,
            volume: 1.30,
            ..EffectsState::default()
        },
    )
}

pub(super) fn dusty(base: &StepSynthPreset) -> StepSynthPreset {
    drum(
        base,
        "Dusty Perc Groove",
        DrumKitKind::DustyMosaic,
        DrumBus {
            level: 0.87,
            filter: 0.76,
            bits: 0.24,
            rate: 0.18,
            lofi_enabled: true,
            ..DrumBus::default()
        },
        EffectsState {
            echo: echo(0.75, 0.24, 0.54, 0.105),
            reverb: space(ReverbSpace::Room, 0.82, 0.45, 0.12),
            volume: 1.35,
            ..EffectsState::default()
        },
    )
}
