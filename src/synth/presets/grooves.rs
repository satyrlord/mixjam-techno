//! A starter bar for each kit. Every row gives the voice, its timing
//! offset in percent of a step, and sixteen velocities. Zero is a rest.
use super::{DrumKitKind, DrumState};
use crate::synth::{BAR_STEPS, DrumStep, drums::VoiceId};
use VoiceId::*;

type Row = (VoiceId, i8, [u8; BAR_STEPS]);

const ELECTRO: &[Row] = &[
    (
        Kick,
        0,
        [100, 0, 0, 78, 0, 0, 0, 87, 0, 0, 94, 0, 0, 0, 71, 0],
    ),
    (
        Snare,
        3,
        [0, 0, 0, 0, 94, 0, 0, 0, 0, 37, 0, 0, 97, 0, 0, 0],
    ),
    (Rim, -4, [0, 0, 0, 0, 0, 0, 52, 0, 0, 0, 0, 62, 0, 0, 0, 46]),
    (Clap, 6, [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 66, 0, 0, 0]),
    (
        ClosedHat,
        0,
        [51, 0, 83, 0, 42, 0, 76, 33, 54, 0, 0, 0, 46, 0, 71, 29],
    ),
    (
        OpenHat,
        -2,
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 64, 0, 0, 0, 0, 0],
    ),
];

const SUB: &[Row] = &[
    (
        Kick,
        0,
        [100, 0, 0, 0, 0, 0, 86, 0, 0, 0, 92, 0, 0, 0, 0, 0],
    ),
    (
        SubKick,
        0,
        [0, 0, 0, 85, 0, 0, 0, 0, 96, 0, 0, 0, 0, 78, 0, 0],
    ),
    (
        Snare,
        5,
        [0, 0, 0, 0, 95, 0, 0, 0, 0, 0, 0, 0, 99, 0, 0, 37],
    ),
    (LowTom, 4, [0, 0, 0, 0, 0, 0, 0, 58, 0, 0, 0, 0, 0, 0, 0, 0]),
    (
        HighTom,
        -3,
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 44, 0, 0, 0, 59],
    ),
    (
        ClosedHat,
        2,
        [58, 0, 74, 0, 49, 0, 67, 41, 58, 0, 73, 0, 48, 0, 0, 0],
    ),
    (
        OpenHat,
        4,
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 68, 0],
    ),
];

const TECHNO: &[Row] = &[
    (
        Kick,
        0,
        [100, 0, 0, 0, 92, 0, 0, 0, 96, 0, 0, 0, 92, 0, 0, 0],
    ),
    (
        Snare,
        2,
        [0, 0, 0, 0, 64, 0, 0, 39, 0, 0, 0, 0, 78, 0, 0, 0],
    ),
    (Clap, 5, [0, 0, 0, 0, 82, 0, 0, 0, 0, 0, 0, 0, 75, 0, 0, 0]),
    (Rim, -3, [0, 0, 0, 55, 0, 0, 0, 0, 0, 0, 0, 0, 0, 61, 0, 46]),
    (
        ClosedHat,
        2,
        [39, 53, 0, 0, 51, 38, 0, 29, 49, 51, 0, 0, 57, 48, 0, 37],
    ),
    (
        OpenHat,
        -1,
        [0, 0, 75, 0, 0, 0, 69, 0, 0, 0, 86, 0, 0, 0, 72, 0],
    ),
    (Ride, 0, [39, 0, 0, 0, 0, 0, 0, 0, 48, 0, 0, 0, 0, 0, 0, 0]),
];

const CRUSHED: &[Row] = &[
    (
        Kick,
        0,
        [99, 0, 0, 0, 0, 0, 84, 0, 0, 89, 0, 0, 0, 0, 78, 0],
    ),
    (
        Snare,
        4,
        [0, 0, 0, 38, 96, 0, 0, 0, 0, 0, 0, 47, 98, 0, 0, 0],
    ),
    (Clap, -3, [0, 0, 0, 0, 61, 0, 0, 0, 0, 0, 72, 0, 0, 0, 0, 0]),
    (Tom, 1, [0, 0, 0, 0, 0, 0, 0, 68, 0, 0, 0, 0, 0, 0, 0, 54]),
    (
        ClosedHat,
        0,
        [41, 0, 78, 0, 53, 37, 67, 0, 48, 0, 0, 0, 57, 38, 71, 29],
    ),
    (
        OpenHat,
        1,
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 59, 0, 0, 0, 0, 0],
    ),
    (Crash, 0, [41, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
];

const PERCUSSION: &[Row] = &[
    (
        Kick,
        0,
        [98, 0, 0, 0, 0, 0, 73, 0, 87, 0, 0, 0, 0, 84, 0, 0],
    ),
    (Snare, 6, [0, 0, 0, 0, 81, 0, 0, 0, 0, 0, 0, 0, 87, 0, 0, 0]),
    (
        Hat,
        -1,
        [0, 0, 67, 0, 0, 0, 53, 0, 0, 0, 72, 0, 0, 0, 62, 0],
    ),
    (
        Conga,
        3,
        [0, 0, 0, 72, 0, 0, 0, 0, 0, 0, 81, 0, 0, 0, 0, 58],
    ),
    (
        Bongo,
        -3,
        [0, 0, 0, 0, 0, 68, 0, 51, 0, 0, 0, 0, 0, 0, 79, 0],
    ),
    (
        Cowbell,
        5,
        [0, 0, 0, 0, 0, 0, 52, 0, 0, 0, 0, 0, 0, 46, 0, 0],
    ),
    (
        Shaker,
        4,
        [46, 28, 0, 53, 38, 0, 61, 0, 32, 54, 0, 64, 40, 0, 58, 31],
    ),
    (
        Clave,
        0,
        [65, 0, 0, 48, 0, 0, 0, 0, 0, 59, 0, 0, 62, 0, 0, 0],
    ),
];

fn pattern(kit: DrumKitKind) -> &'static [Row] {
    match kit {
        DrumKitKind::TinSoldier => ELECTRO,
        DrumKitKind::SoftThunder => SUB,
        DrumKitKind::TwinEngine => TECHNO,
        DrumKitKind::GrayGhost => CRUSHED,
        DrumKitKind::DustyMosaic => PERCUSSION,
    }
}

pub(super) fn write(grid: &mut DrumState, length: u8) {
    let rows = pattern(grid.kit);
    for (profile, voice) in grid.kit.profiles().iter().zip(&mut grid.voices) {
        let Some((_, timing, levels)) = rows.iter().find(|row| row.0 == profile.id) else {
            continue;
        };
        for (i, step) in voice.steps.iter_mut().take(usize::from(length)).enumerate() {
            let velocity = levels[i % BAR_STEPS];
            if velocity > 0 {
                *step = DrumStep {
                    trigger: true,
                    velocity,
                    accent: velocity >= 96,
                    micro_timing: *timing,
                    ..DrumStep::default()
                };
            }
        }
    }
}
