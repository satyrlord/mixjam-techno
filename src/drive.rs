//! The lane drive: a saturation that adds harmonics to its track, between
//! the channel EQ and the compressor.
//!
//! A held synth bass is close to a pure tone. Speakers that cannot play its
//! fundamental leave nothing of it, and an EQ cannot raise harmonics that
//! are not there. The drive makes them: it bends a copy of the track
//! through a saturation curve and adds what the curve changed to the clean
//! track, so the clean sound stays and the new harmonics come in under it.
//!
//! - In `RenderQuality::Offline`, the curve and its straight-line reference
//!   run at 8× the mix rate through linear-phase halfband FIR oversampling
//!   (`fx::oversample::FirOversampler`, latency `71` frames) using second-order
//!   antiderivative anti-aliasing (ADAA2) in `f64`, so high-note harmonics do
//!   not fold back as aliases.
//! - In `RenderQuality::Live` with `DriveOversampling::TwoX` (default), both
//!   run at 2× through zero-lookahead polyphase IIR halfband oversampling
//!   (`fx::oversample::StereoUpsampler2x` and `StereoDownsampler2x`, the
//!   two halves of `HalfBandIir2x` for both channels) + ADAA2
//!   (`latency = 0`). With `Off`, both
//!   run at the base rate (`1×` ADAA2, `latency = 0`).
//! - `amount` drives the copy into the curve. `character` bends one half of
//!   the wave less than the other: symmetric at 0% gives odd harmonics,
//!   one-sided at 100% mostly even ones, at any drive.
//! - The copy is matched to the clean track's power before it is compared,
//!   so `amount` changes the tone, not the level. Matching smoothly relaxes
//!   toward unity below `-55 dBFS` so quiet reverb tails never pump upward.
//! - `focus` high-passes the difference between the copy and the clean
//!   track at 24 dB per octave. Below it the clean track passes unchanged;
//!   at about twice the lowest note, the fundamental stays clean and only
//!   harmonics are added. The asymmetric curve's offset goes first through a
//!   5 Hz blocker, so the result carries no DC and no thump.
//! - `mix` is how much of the difference is added: 0% is the clean track,
//!   100% with `focus` at its lowest is the driven copy.
//! - The result is matched to the power of the clean track, so turning the
//!   drive on adds harmonics without making the track louder; `output`
//!   then trims the level by hand.
//!
//! The power detectors follow both channels together, each through two
//! smoothing stages, so the gains move without ripple and the stereo image
//! stays put. The gains take a new value at every eighth frame; the
//! detectors move so slowly that these steps stay far below the signal.
//! Offline delays `dry` by `LATENCY` (`71`) integer
//! frames (compensated per track); Live uses zero `dry` delay, so `mix == 0%`
//! at `0 dB` output returns the clean track bit for bit in every mode.
use crate::fx::RenderQuality;
use crate::fx::oversample::FirOversampler;
use crate::master::{
    KnobRange,
    dsp::{
        Coefficients, Delay, POWER_FLOOR, PowerDetector, StereoBiquad, StereoDcBlocker, db_to_gain,
        log_cosh, pole,
    },
    range, ratio_range,
};
use crate::playback_quality::DriveOversampling;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

/// The frames by which Offline Drive output follows its input (`8×` FIR).
pub(crate) const LATENCY: usize = FirOversampler::LATENCY_8X;
/// Maximum Drive lookahead across all quality modes (`0` in Live, `71` Offline).
pub(crate) const MAX_LATENCY: usize = LATENCY;

/// One track's drive settings. The drive keeps them while it is off.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Drive {
    pub on: bool,
    /// How hard the copy is driven into the curve, in dB.
    pub amount: f32,
    /// From 0% (symmetric, odd harmonics) to 100% (one-sided, even ones).
    pub character: f32,
    /// How much of the change is added, in percent.
    pub mix: f32,
    /// The corner of the high-pass on the change, in Hz.
    pub focus: f32,
    /// The level after the drive, in dB.
    pub output: f32,
}

impl Default for Drive {
    fn default() -> Self {
        let mut drive = Self {
            on: false,
            amount: 0.0,
            character: 0.0,
            mix: 0.0,
            focus: 0.0,
            output: 0.0,
        };
        for param in DriveParam::ALL {
            param.set(&mut drive, param.range().default);
        }
        drive
    }
}

/// A continuous control of the drive.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DriveParam {
    Amount,
    Character,
    Mix,
    Focus,
    Output,
}

impl DriveParam {
    pub const ALL: [Self; 5] = [
        Self::Amount,
        Self::Character,
        Self::Mix,
        Self::Focus,
        Self::Output,
    ];

    pub const fn range(self) -> KnobRange {
        match self {
            Self::Amount => range(0.0, 24.0, 12.0, 0.5),
            Self::Character => range(0.0, 100.0, 25.0, 1.0),
            Self::Mix => range(0.0, 100.0, 50.0, 1.0),
            Self::Focus => ratio_range(20.0, 2000.0, 100.0, 1.0),
            Self::Output => range(-12.0, 12.0, 0.0, 0.5),
        }
    }

    /// The control's name after its track's, such as "drive amount".
    pub fn name(self) -> &'static str {
        match self {
            Self::Amount => "drive amount",
            Self::Character => "drive character",
            Self::Mix => "drive mix",
            Self::Focus => "drive focus",
            Self::Output => "drive output",
        }
    }

    pub fn get(self, drive: &Drive) -> f32 {
        match self {
            Self::Amount => drive.amount,
            Self::Character => drive.character,
            Self::Mix => drive.mix,
            Self::Focus => drive.focus,
            Self::Output => drive.output,
        }
    }

    /// Set the control, held to its range.
    pub fn set(self, drive: &mut Drive, value: f32) {
        let value = self.range().hold(value);
        match self {
            Self::Amount => drive.amount = value,
            Self::Character => drive.character = value,
            Self::Mix => drive.mix = value,
            Self::Focus => drive.focus = value,
            Self::Output => drive.output = value,
        }
    }
}

impl Drive {
    pub fn validate(&self) -> Result<(), String> {
        if !DriveParam::ALL
            .into_iter()
            .all(|param| param.range().contains(param.get(self)))
        {
            return Err("A drive setting is out of range.".into());
        }
        Ok(())
    }

    /// The settings and the switch as a new track has them.
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

mod adaa;
mod run;
use adaa::curve;
pub(crate) use adaa::prepare_tables;
pub(crate) use run::{Run, State};

/// Sample the static Drive transfer curve over input amplitudes `[-1, 1]`.
/// This preview includes Mix and Output. The focus filter and power matching
/// need a sequence of samples, so they do not enter a static curve.
pub fn sample_drive_curve(drive: &Drive, points: usize) -> Vec<f32> {
    if points == 0 {
        return Vec::new();
    }
    if points == 1 {
        return vec![0.0];
    }
    let gain = db_to_gain(f64::from(drive.amount));
    let character = f64::from(drive.character) / 100.0;
    let mix = f64::from(drive.mix) / 100.0;
    let output = db_to_gain(f64::from(drive.output));
    (0..points)
        .map(|i| {
            let x = -1.0 + 2.0 * (i as f64) / ((points - 1) as f64);
            let shaped = curve(x * gain, character) / gain;
            let blended = (1.0 - mix) * x + mix * shaped;
            (blended * output) as f32
        })
        .collect()
}

#[cfg(test)]
mod tests;
