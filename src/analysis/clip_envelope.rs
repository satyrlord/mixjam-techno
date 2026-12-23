//! Shared clip envelope evaluation and lane naming helpers.
//!
//! The arrangement's clip waveforms (`ui/src/waveform.rs`) and its lane names
//! (`ui/src/lanes.rs`) use them.

use crate::{
    automation::{Point, Varispeed},
    engine::{Clip, Fades},
    peaks::Peaks,
};

/// The quietest peak scaled to full height; quieter sounds stay small rather
/// than revealing their noise floor.
pub const WAVE_FLOOR: f32 = 0.05;

/// The Pitch lane under one clip: the varispeed clock that playback reads the
/// clip's source by, in ticks. Two clocks are equal only when the clip starts
/// at the same tick under the same points, so a view can key a cache by it.
#[derive(Debug, PartialEq)]
pub struct ClipClock {
    start: f64,
    lane: Varispeed,
}

impl ClipClock {
    /// The clock of a clip under the track's Pitch lane. `None` where the lane
    /// leaves the whole clip at normal speed.
    pub fn new(pitch: &[Point], start_tick: u32, length_ticks: u32) -> Option<Self> {
        let first_point = pitch.first()?;
        let end = start_tick.saturating_add(length_ticks);
        if length_ticks == 0 || first_point.tick >= end {
            return None;
        }
        // Only the points from the last one at or before the clip's start to
        // the first one at or after its end move the clip.
        let first = pitch
            .partition_point(|point| point.tick <= start_tick)
            .saturating_sub(1);
        let last = pitch
            .partition_point(|point| point.tick < end)
            .min(pitch.len() - 1);
        let under = &pitch[first..=last];
        if under.iter().all(|point| point.value == 0.0) {
            return None;
        }
        Some(Self {
            start: f64::from(start_tick),
            lane: Varispeed::new(under, 1.0)?,
        })
    }

    /// How far the clip has read into its slice at clip-local tick
    /// `local_tick`, in ticks at normal speed.
    fn along(&self, local_tick: f64) -> f64 {
        self.lane.at_position(self.start + local_tick) - self.lane.at_position(self.start)
    }

    /// The clip-local tick, from 0 to `length`, at which the clip has read
    /// `distance` ticks into its slice.
    fn reach(&self, distance: f64, length: f64) -> f64 {
        if distance <= 0.0 {
            return 0.0;
        }
        if self.along(length) <= distance {
            return length;
        }
        let (mut low, mut high) = (0.0, length);
        // Each step halves the span: 48 leave far less than a frame of the
        // longest song. The result then rounds to a fraction of a frame, so
        // that a sound that ends on a tick ends on it exactly.
        for _ in 0..48 {
            let middle = (low + high) / 2.0;
            if self.along(middle) >= distance {
                high = middle;
            } else {
                low = middle;
            }
        }
        ((high * 1024.0).round() / 1024.0).min(length)
    }
}

/// Timing and fade geometry of one clip slice.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClipEnvelopeKey<'a> {
    pub offset_frames: u32,
    pub length_ticks: u32,
    pub reverse: bool,
    pub fades: Fades,
    /// The Pitch lane under the clip, if it changes the clip's speed.
    pub clock: Option<&'a ClipClock>,
}

impl<'a> ClipEnvelopeKey<'a> {
    /// The slice that `clip` plays under `clock`.
    pub fn of(clip: &Clip, clock: Option<&'a ClipClock>) -> Self {
        Self {
            offset_frames: clip.offset_frames,
            length_ticks: clip.length_ticks,
            reverse: clip.reverse,
            fades: clip.fades,
            clock,
        }
    }

    /// How far playback has moved through the slice at a clip-local tick, in
    /// ticks at normal speed.
    fn along(&self, local_tick: f64) -> f64 {
        self.clock
            .map_or(local_tick, |clock| clock.along(local_tick))
    }

    /// The clip-local tick that plays the sound `distance` ticks, at normal
    /// speed, after the trim start. A sound that the clip does not reach
    /// gives the clip's end, or its start when reversed.
    pub fn tick_of(&self, distance: f64) -> f64 {
        let distance = distance.max(0.0);
        let length = f64::from(self.length_ticks);
        match self.clock {
            None if self.reverse => length - distance.min(length),
            None => distance.min(length),
            // Reversed, playback reads backwards to the trim start, which it
            // reaches at the clip's end.
            Some(clock) if self.reverse => clock.reach(clock.along(length) - distance, length),
            Some(clock) => clock.reach(distance, length),
        }
    }
}

/// Active audible tick span `[start, end]` inside a clip's `0..=length_ticks`.
pub fn clip_sound_span(
    key: ClipEnvelopeKey<'_>,
    total_frames: u64,
    frames_per_tick: f64,
) -> (f64, f64) {
    let length = f64::from(key.length_ticks);
    if !frames_per_tick.is_finite() || frames_per_tick <= 0.0 {
        return (0.0, 0.0);
    }
    let offset = f64::from(key.offset_frames);
    let edge = key.tick_of((total_frames as f64 - offset).max(0.0) / frames_per_tick);
    if key.reverse {
        (edge, length)
    } else {
        (0.0, edge)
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
/// `(from, to)`, applying trim, reverse, the Pitch lane, and `gain`: the
/// fade's gain and the scale that brings the sound's loudest peak to full
/// height. `frames_per_tick` and `frames_per_point` are those of normal speed.
pub fn clip_scaled_peak_range(
    key: ClipEnvelopeKey<'_>,
    peaks: &Peaks,
    (from, to): (f64, f64),
    gain: f32,
    frames_per_tick: f64,
    frames_per_point: f64,
) -> [f32; 2] {
    let length = f64::from(key.length_ticks);
    let (from, to) = (from.clamp(0.0, length), to.clamp(0.0, length));
    let offset = f64::from(key.offset_frames);
    let (a, b) = if key.reverse {
        let end = key.along(length);
        (end - key.along(to), end - key.along(from))
    } else {
        (key.along(from), key.along(to))
    };
    // The table to read follows the speed under the lane.
    let frames_per_point = match key.clock {
        Some(_) if to > from => frames_per_point * (b - a) / (to - from),
        _ => frames_per_point,
    };
    let (low, high) = peaks.range(
        offset + a * frames_per_tick,
        offset + b * frames_per_tick,
        frames_per_point,
    );
    [low, high].map(|peak| (peak * gain).clamp(-1.0, 1.0))
}

/// Move an anchored clip edge `edge_tick` towards `target` within
/// `min_tick..=max_tick`, bounded by `left_ticks` of normal-speed audio to the
/// left and `right_ticks` to the right under `pitch`. Returns the clamped edge
/// tick and the normal-speed ticks moved from `edge_tick`.
pub fn clip_trim_edge(
    pitch: &[Point],
    (min_tick, edge_tick, max_tick): (u32, u32, u32),
    (left_ticks, right_ticks): (f64, f64),
    target: u32,
) -> (u32, f64) {
    let min_tick = min_tick.min(edge_tick);
    let max_tick = max_tick.max(edge_tick);
    let (left_ticks, right_ticks) = (left_ticks.max(0.0), right_ticks.max(0.0));
    let Some(clock) = ClipClock::new(pitch, min_tick, max_tick - min_tick) else {
        let first = min_tick.max(edge_tick.saturating_sub(left_ticks as u32));
        let last = max_tick.min(edge_tick.saturating_add(right_ticks as u32));
        let edge = target.clamp(first, last);
        return (edge, f64::from(edge) - f64::from(edge_tick));
    };
    let current = f64::from(edge_tick - min_tick);
    let latest = f64::from(max_tick - min_tick);
    let at_edge = clock.along(current);
    let first = min_tick + clock.reach(at_edge - left_ticks, current).ceil() as u32;
    let last = min_tick + clock.reach(at_edge + right_ticks, latest).floor() as u32;
    let edge = target.clamp(first, last);
    (edge, clock.along(f64::from(edge - min_tick)) - at_edge)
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
