//! Shared clip envelope evaluation and lane naming helpers.
//!
//! The arrangement's clip waveforms (`src/ui/waveform.rs`) and its lane names
//! (`src/ui/lanes.rs`) use them.

use crate::{engine::Fades, peaks::Peaks};

/// The quietest peak scaled to full height; quieter sounds stay small rather
/// than revealing their noise floor.
pub const WAVE_FLOOR: f32 = 0.05;

/// Timing and fade geometry of one clip slice.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClipEnvelopeKey {
    pub offset_frames: u32,
    pub length_ticks: u32,
    pub reverse: bool,
    pub fades: Fades,
}

/// Active audible tick span `[start, end]` inside a clip's `0..=length_ticks`.
pub fn clip_sound_span(
    key: ClipEnvelopeKey,
    total_frames: u64,
    frames_per_tick: f64,
) -> (f64, f64) {
    let length = f64::from(key.length_ticks);
    if !frames_per_tick.is_finite() || frames_per_tick <= 0.0 {
        return (0.0, 0.0);
    }
    let offset = f64::from(key.offset_frames);
    let sound = ((total_frames as f64 - offset).max(0.0) / frames_per_tick).min(length);
    if key.reverse {
        (length - sound, length)
    } else {
        (0.0, sound)
    }
}

/// Fade multiplier at clip-local tick `local_tick`, where `sound_end` is the
/// upper bound of `clip_sound_span`.
pub fn clip_fade_gain(fades: Fades, sound_end: f64, local_tick: f64) -> f32 {
    let mut gain = 1.0_f32;
    let fade_in = fades.fade_in;
    if fade_in.ticks > 0 && local_tick < f64::from(fade_in.ticks) {
        let ratio = (local_tick / f64::from(fade_in.ticks)).clamp(0.0, 1.0) as f32;
        gain *= fade_in.curve.gain(ratio);
    }
    let fade_out = fades.fade_out;
    let out_start = sound_end - f64::from(fade_out.ticks);
    if fade_out.ticks > 0 && local_tick > out_start {
        let ratio = ((sound_end - local_tick) / f64::from(fade_out.ticks)).clamp(0.0, 1.0) as f32;
        gain *= fade_out.curve.gain(ratio);
    }
    gain
}

/// Normalized peak `[low, high]` in `-1.0..=1.0` across clip-local tick span
/// `(from, to)`, applying trim, reverse, and `gain`: the fade's gain and the
/// scale that brings the sound's loudest peak to full height.
pub fn clip_scaled_peak_range(
    key: ClipEnvelopeKey,
    peaks: &Peaks,
    (from, to): (f64, f64),
    gain: f32,
    frames_per_tick: f64,
    frames_per_point: f64,
) -> [f32; 2] {
    let length = f64::from(key.length_ticks);
    let offset = f64::from(key.offset_frames);
    let (a, b) = if key.reverse {
        (length - to, length - from)
    } else {
        (from, to)
    };
    let (low, high) = peaks.range(
        offset + a * frames_per_tick,
        offset + b * frames_per_tick,
        frames_per_point,
    );
    [low, high].map(|peak| (peak * gain).clamp(-1.0, 1.0))
}

/// A sound's family: its name without the trailing sibling index, so
/// `"deep chord 3"` and `"deep chord 12"` both become `"deep chord"`.
pub fn sound_family(name: &str) -> &str {
    let name = name.trim();
    let family = name.trim_end_matches(|c: char| c.is_ascii_digit());
    if family.len() == name.len() {
        return name;
    }
    let family = family.trim_end_matches([' ', '-', '_', '.', '#']);
    if family.is_empty() { name } else { family }
}
