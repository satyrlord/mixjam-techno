//! Seeded generators for the active steps of one line.

use crate::synth::{
    FLAM_RANGE, MICRO_TIMING_RANGE, NOTE_RANGE, PROBABILITY_RANGE, ROLL_RANGE, Step, Trig,
    VELOCITY_RANGE,
    edit::{Line, is_note},
    random::Stream,
};
use std::ops::RangeInclusive;

// Sixty ticks out of 240, expressed as a percentage of a straight step.
const TIMING_SPREAD: f64 = 25.0;

/// Replace the rhythm with evenly spaced hits. Positive rotation delays the
/// cycle. Keep the pitches of coincident notes and the filter lane on the grid.
pub fn generate_euclidean(
    steps: &mut [Step],
    line: Line,
    cycle_len: u8,
    pulses: u8,
    rotation: i32,
) {
    if steps.is_empty() {
        return;
    }
    let cycle = usize::from(cycle_len).clamp(1, steps.len());
    let hits = usize::from(pulses).min(cycle);
    let delay = rotation.rem_euclid(cycle as i32) as usize;
    let root = (line.root % 12) as i8;
    let octave = line.octave.clamp(
        (*NOTE_RANGE.start() - root) / 12,
        (*NOTE_RANGE.end() - root) / 12,
    );
    for (index, step) in steps.iter_mut().enumerate() {
        let phase = (index + cycle - delay) % cycle;
        let mut next = Step {
            filter_mod: step.filter_mod,
            ..Step::default()
        };
        if phase * hits % cycle < hits {
            let pitch = match step.trig {
                Trig::Note(note) => note.clamp(*NOTE_RANGE.start(), *NOTE_RANGE.end()),
                _ => octave * 12 + root,
            };
            next.trig = Trig::Note(pitch);
            next.velocity = 80;
        }
        *step = next;
    }
}

fn amount(value: f32) -> f64 {
    if value.is_finite() {
        f64::from(value.clamp(0.0, 1.0))
    } else {
        0.0
    }
}

fn signed(stream: &mut Stream) -> f64 {
    stream.unit() * 2.0 - 1.0
}

// At an exact half, round toward the higher integer even for negative values.
fn rounded(value: f64) -> i8 {
    (value + 0.5).floor() as i8
}

fn timing(value: f64) -> i8 {
    rounded(value).clamp(*MICRO_TIMING_RANGE.start(), *MICRO_TIMING_RANGE.end())
}

fn blend_level(old: u8, range: RangeInclusive<u8>, strength: f64, draw: f64) -> u8 {
    let target = draw * f64::from(*range.end());
    let old = f64::from(old);
    let value = old + (target - old) * strength;
    (value.round() as u8).clamp(*range.start(), *range.end())
}

fn blend_flag(old: bool, strength: f64, stream: &mut Stream) -> bool {
    let candidate = stream.unit() >= 0.5;
    if stream.unit() < strength {
        candidate
    } else {
        old
    }
}

// Keep all nine draws in the same order for Randomize and Variation.
fn randomize_note(step: &mut Step, strength: f64, stream: &mut Stream) {
    step.velocity = blend_level(step.velocity, VELOCITY_RANGE, strength, stream.unit());
    step.accent = blend_flag(step.accent, strength, stream);
    step.slide = blend_flag(step.slide, strength, stream);
    step.probability = blend_level(step.probability, PROBABILITY_RANGE, strength, stream.unit());
    let old = f64::from(step.micro_timing);
    step.micro_timing = timing(old + (signed(stream) * TIMING_SPREAD - old) * strength);
    step.flam = blend_level(step.flam, FLAM_RANGE, strength, stream.unit());
    step.roll = blend_level(step.roll, ROLL_RANGE, strength, stream.unit());
}

/// Blend note expression with seeded values. Pitch, position and duration stay.
pub fn randomize_strength(steps: &mut [Step], strength: f32, seed: u64) {
    let strength = amount(strength);
    if strength == 0.0 {
        return;
    }
    let mut stream = Stream(seed);
    for step in steps.iter_mut().filter(|step| is_note(step)) {
        randomize_note(step, strength, &mut stream);
    }
}

/// Vary timing by up to a quarter step and velocity by up to 20 percentage
/// points. Each note uses both draws so either control can change independently.
pub fn humanize(steps: &mut [Step], timing_strength: f32, velocity_strength: f32, seed: u64) {
    let time = amount(timing_strength);
    let velocity = amount(velocity_strength);
    if time == 0.0 && velocity == 0.0 {
        return;
    }
    let mut stream = Stream(seed);
    for step in steps.iter_mut().filter(|step| is_note(step)) {
        let offset = signed(&mut stream) * TIMING_SPREAD * time;
        step.micro_timing = timing(f64::from(step.micro_timing) + offset);
        let level = f64::from(step.velocity) + signed(&mut stream) * 20.0 * velocity;
        step.velocity = (level.round() as u8).clamp(*VELOCITY_RANGE.start(), *VELOCITY_RANGE.end());
    }
}

/// Vary whole notes and snap their pitches to the line's scale. With no
/// pitched line, keep the drum voice and omit slides. Filter values stay
/// on their original steps, including rests and ties.
pub fn vary(steps: &mut [Step], line: Option<Line>, similarity: f32, seed: u64) {
    let strength = 1.0 - amount(similarity);
    if strength == 0.0 || steps.is_empty() {
        return;
    }
    let len = steps.len();
    let radius = (len / 2).min(4) as f64;
    let mut stream = Stream(seed);
    let result = super::remap(steps, len, |start, duration, step| {
        let shift = rounded(signed(&mut stream) * radius * strength);
        let target = (start as isize + isize::from(shift)).rem_euclid(len as isize);
        randomize_note(step, strength, &mut stream);
        let delta = rounded(signed(&mut stream) * 12.0 * strength);
        if let (Some(line), Trig::Note(note)) = (line, step.trig) {
            let pitch = super::limit_pitch(i16::from(note) + i16::from(delta));
            step.trig = Trig::Note(super::snap(pitch, line));
        } else {
            step.slide = false;
        }
        Some((target as usize, duration))
    });
    for (step, event) in steps.iter_mut().zip(result) {
        *step = Step {
            filter_mod: step.filter_mod,
            ..event
        };
    }
}
