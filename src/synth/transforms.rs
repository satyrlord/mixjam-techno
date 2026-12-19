//! Pure Step synth edits. Each operation can run on a staged draft or commit
//! as one board edit. An inclusive selection overrides the active loop.
use super::{
    DrumStep, DrumVoiceState, NOTE_RANGE, STEPS, Step, StepSynthState, Trig,
    edit::{self, Line},
};
use std::ops::Range;

mod generate;
pub use generate::{generate_euclidean, humanize, randomize_strength, vary};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Transform {
    Euclidean {
        cycle_len: u8,
        pulses: u8,
        rotation: i32,
    },
    Randomise {
        strength: f32,
    },
    Humanize {
        timing: f32,
        velocity: f32,
    },
    Variation {
        similarity: f32,
    },
    Reverse,
    Invert {
        pivot: Option<i8>,
        snap: bool,
    },
    Transpose(i8),
    DoubleTime,
    HalfTime,
    Shift(i32),
    Legato,
    Stretch(u8),
}

impl Transform {
    pub fn pitched_only(self) -> bool {
        matches!(
            self,
            Self::Invert { .. } | Self::Transpose(_) | Self::Legato
        )
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Reverse => "Reverse",
            Self::Invert { .. } => "Invert",
            Self::Transpose(_) => "Transpose",
            Self::Shift(_) => "Shift",
            Self::Legato => "Legato",
            Self::DoubleTime => "Double time",
            Self::HalfTime => "Half time",
            other => other.generator_name(),
        }
    }

    fn generator_name(self) -> &'static str {
        match self {
            Self::Euclidean { .. } => "Euclidean",
            Self::Randomise { .. } => "Vary expression",
            Self::Humanize { .. } => "Humanize",
            Self::Variation { .. } => "Variation",
            Self::Stretch(_) => "Stretch",
            _ => unreachable!(),
        }
    }
}

fn region(selection: Option<(usize, usize)>, length: u8) -> Range<usize> {
    match selection {
        None => 0..usize::from(length).min(STEPS),
        Some((a, b)) => a.min(b).min(STEPS)..a.max(b).saturating_add(1).min(STEPS),
    }
}

/// Edit only the selected steps, or all active steps when nothing is selected.
/// A selected Stretch fits inside the selection. Only a loop Stretch changes Length.
/// In Drums mode a tool targets named voices through [`apply_drum_transform`],
/// so this call changes nothing, not even the dormant pitched grid.
pub fn apply_transform(
    state: &mut StepSynthState,
    selection: Option<(usize, usize)>,
    op: Transform,
    line: Line,
    seed: u64,
) -> bool {
    if state.active_drums().is_some() {
        return false;
    }
    apply_line(
        &mut state.steps,
        &mut state.length,
        selection,
        op,
        Some(line),
        seed,
    )
}

/// Edit specific drum rows as one transaction. Each row wraps in its own
/// cycle and a whole-row Stretch changes only that row's cycle.
pub fn apply_drum_transform(
    state: &mut StepSynthState,
    rows: &[usize],
    selection: Option<(usize, usize)>,
    op: Transform,
    seed: u64,
) -> bool {
    if op.pitched_only() {
        return false;
    }
    let length = state.length;
    let Some(kit) = state.active_drums_mut() else {
        return false;
    };
    let mut changed = false;
    for (index, voice) in kit.voices.iter_mut().enumerate() {
        if rows.contains(&index) {
            let stream = seed.wrapping_add((index as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15));
            changed |= edit_voice(voice, length, selection, op, stream);
        }
    }
    changed
}

fn edit_voice(
    voice: &mut DrumVoiceState,
    length: u8,
    selection: Option<(usize, usize)>,
    op: Transform,
    seed: u64,
) -> bool {
    let mut cycle = voice.cycle_length.unwrap_or(length);
    let mut steps: Vec<_> = voice.steps.iter().copied().map(Step::from).collect();
    if !edit_cycle(
        &mut steps,
        &mut cycle,
        voice.cycle_length.is_some(),
        selection,
        op,
        seed,
    ) {
        return false;
    }
    let mut changed = cycle != voice.cycle_length.unwrap_or(length);
    if changed {
        // A fixed cycle can coincide with Length. It must still be fixed
        // after the next Length edit. Only Follow length removes it.
        voice.cycle_length = Some(cycle);
    }
    for (slot, step) in voice.steps.iter_mut().zip(steps) {
        let next = DrumStep::from(step);
        changed |= next != *slot;
        *slot = next;
    }
    changed
}

/// Displayed repeats address the same cells as their original cycle.
/// Rotate a wrapped selection to the front and touch each source cell once.
fn edit_cycle(
    steps: &mut [Step],
    cycle: &mut u8,
    independent: bool,
    selection: Option<(usize, usize)>,
    op: Transform,
    seed: u64,
) -> bool {
    if !independent || selection.is_none() {
        return apply_line(steps, cycle, selection, op, None, seed);
    }
    let selected = region(selection, *cycle);
    let n = usize::from(*cycle);
    if selected.is_empty() || n == 0 || n > steps.len() {
        return false;
    }
    let offset = selected.start % n;
    steps[..n].rotate_left(offset);
    let range = Some((0, selected.len().min(n) - 1));
    let changed = apply_line(steps, cycle, range, op, None, seed);
    steps[..n].rotate_right(offset);
    changed
}

fn apply_line(
    steps: &mut [Step],
    length: &mut u8,
    selection: Option<(usize, usize)>,
    op: Transform,
    line: Option<Line>,
    seed: u64,
) -> bool {
    let range = region(selection, *length);
    if range.is_empty() || steps.len() != STEPS {
        return false;
    }
    if !has_target(&steps[range.clone()], op, selection.is_none()) {
        return false;
    }
    let before = steps.to_vec();
    let old_len = *length;
    let mut boundary = range.end;
    if let Transform::Stretch(size) = op {
        let size = usize::from(edit::clamp_length(i64::from(size)));
        stretch_region(steps, range, size, selection.is_none());
        if selection.is_none() {
            *length = size as u8;
            boundary = size;
        }
    } else {
        edit_slice(&mut steps[range], op, line, seed);
    }
    // The filter belongs to the grid, independently of moved attacks or ties.
    for (out, original) in steps.iter_mut().zip(&before) {
        out.filter_mod = original.filter_mod;
    }
    if !op.pitched_only() {
        detach_tail(&before, steps, boundary);
    }
    before != steps || old_len != *length
}

fn has_target(steps: &[Step], op: Transform, entire_loop: bool) -> bool {
    match op {
        Transform::Euclidean { .. } => true,
        Transform::Stretch(_) if entire_loop => true,
        _ => steps.iter().any(edit::is_note),
    }
}

/// Never transfer ties beyond the range to a different attack. Only the
/// contiguous tail at this boundary can become detached by a local edit.
fn detach_tail(before: &[Step], after: &mut [Step], boundary: usize) {
    if boundary >= after.len() || after[boundary].trig != Trig::Tie {
        return;
    }
    if edit::covers(before)[boundary] != edit::covers(after)[boundary] {
        for step in after[boundary..]
            .iter_mut()
            .take_while(|s| s.trig == Trig::Tie)
        {
            step.trig = Trig::Rest;
        }
    }
}

fn edit_slice(steps: &mut [Step], op: Transform, line: Option<Line>, seed: u64) {
    match op {
        Transform::Euclidean {
            cycle_len,
            pulses,
            rotation,
        } => generate_euclidean(
            steps,
            line.unwrap_or(Line {
                scale: edit::Scale::Chromatic,
                root: 0,
                octave: 0,
            }),
            cycle_len,
            pulses,
            rotation,
        ),
        Transform::Randomise { strength } => randomize_strength(steps, strength, seed),
        Transform::Humanize { timing, velocity } => humanize(steps, timing, velocity, seed),
        Transform::Variation { similarity } => vary(steps, line, similarity, seed),
        Transform::Invert { pivot, snap } => invert(steps, pivot, line.filter(|_| snap)),
        Transform::Transpose(by) => transpose(steps, by),
        other => edit_timing(steps, other),
    }
}

fn edit_timing(steps: &mut [Step], op: Transform) {
    match op {
        Transform::Reverse => reverse(steps),
        Transform::Shift(by) => shift(steps, by),
        Transform::DoubleTime => double_time(steps),
        Transform::HalfTime => half_time(steps),
        Transform::Legato => legato(steps),
        _ => unreachable!(),
    }
}

fn stretch_region(steps: &mut [Step], range: Range<usize>, size: usize, entire_loop: bool) {
    let target = if entire_loop {
        size
    } else {
        size.min(range.len())
    };
    let result = stretch(&steps[range.clone()], target as u8);
    if !entire_loop {
        steps[range.clone()].fill(Step::default());
    }
    steps[range.start..range.start + target].copy_from_slice(&result);
}

fn clear_orphans(steps: &mut [Step]) {
    let mut sounding = false;
    for step in steps {
        if step.trig == Trig::Tie && !sounding {
            step.trig = Trig::Rest;
        }
        sounding = step.trig != Trig::Rest;
    }
}

/// Reverse complete events, preserving the attack before its held steps.
pub fn reverse(steps: &mut [Step]) {
    clear_orphans(steps);
    for head in 0..steps.len() {
        if edit::is_note(&steps[head]) {
            let end = edit::note_end(steps, head);
            steps[head..=end].reverse();
        }
    }
    steps.reverse();
}

/// Rotate onsets. A hold crossing the new start ends at the loop boundary.
pub fn shift(steps: &mut [Step], by: i32) {
    if !steps.is_empty() {
        let offset = by.rem_euclid(steps.len() as i32) as usize;
        if offset == 0 {
            return;
        }
        clear_orphans(steps);
        steps.rotate_right(offset);
        clear_orphans(steps);
    }
}

pub fn legato(steps: &mut [Step]) {
    if let Some(first) = steps.iter().position(edit::is_note) {
        for step in &mut steps[first + 1..] {
            if step.trig == Trig::Rest {
                step.trig = Trig::Tie;
            }
        }
    }
}

fn limit_pitch(pitch: i16) -> i8 {
    pitch.clamp(i16::from(*NOTE_RANGE.start()), i16::from(*NOTE_RANGE.end())) as i8
}

/// Nearest allowed pitch. At an equal distance use the lower degree.
fn snap(note: i8, line: Line) -> i8 {
    NOTE_RANGE
        .filter(|&n| line.scale.contains(line.root, n))
        .min_by_key(|n| n.abs_diff(note))
        .unwrap_or(note)
}

pub fn transpose(steps: &mut [Step], by: i8) {
    for step in steps {
        if let Trig::Note(note) = step.trig {
            step.trig = Trig::Note(limit_pitch(i16::from(note) + i16::from(by)));
        }
    }
}

pub fn invert(steps: &mut [Step], pivot: Option<i8>, scale: Option<Line>) {
    let pitches = steps.iter().filter_map(|s| match s.trig {
        Trig::Note(n) => Some(i16::from(n)),
        _ => None,
    });
    let midpoint = || {
        let low = pitches.clone().min().unwrap_or(0);
        let high = pitches.max().unwrap_or(0);
        (low + high + 1).div_euclid(2)
    };
    let centre = pivot.map(i16::from).unwrap_or_else(midpoint);
    for step in steps {
        if let Trig::Note(note) = step.trig {
            let mirrored = limit_pitch(centre * 2 - i16::from(note));
            step.trig = Trig::Note(scale.map_or(mirrored, |line| snap(mirrored, line)));
        }
    }
}

/// Remap starts and durations together. At a shared start the lowest pitch
/// wins. A new onset always cuts the preceding sustain.
fn remap(
    steps: &[Step],
    out_len: usize,
    mut map: impl FnMut(usize, usize, &mut Step) -> Option<(usize, usize)>,
) -> Vec<Step> {
    let mut events = Vec::new();
    for head in edit::note_steps(steps) {
        let duration = edit::note_end(steps, head) + 1 - head;
        let mut step = steps[head];
        if let Some((start, len)) = map(head, duration, &mut step)
            && start < out_len
        {
            events.push((start, len, step));
        }
    }
    events.sort_by_key(|&(start, _, step)| (start, step_pitch(step)));
    events.dedup_by_key(|event| event.0);
    let mut out = vec![Step::default(); out_len];
    let mut stop = out_len;
    for (start, len, step) in events.into_iter().rev() {
        out[start] = step;
        out[start + 1..(start + len.max(1)).min(stop)].fill(Step::tie());
        stop = start;
    }
    out
}

fn step_pitch(step: Step) -> i8 {
    match step.trig {
        Trig::Note(n) => n,
        _ => 0,
    }
}

fn rescale(steps: &[Step], out_len: usize, numerator: usize, denominator: usize) -> Vec<Step> {
    remap(steps, out_len, |start, duration, _| {
        Some((
            start * numerator / denominator,
            duration * numerator / denominator,
        ))
    })
}

pub fn double_time(steps: &mut [Step]) {
    steps.copy_from_slice(&rescale(steps, steps.len(), 1, 2));
}

pub fn half_time(steps: &mut [Step]) {
    steps.copy_from_slice(&rescale(steps, steps.len(), 2, 1));
}

pub fn stretch(steps: &[Step], length: u8) -> Vec<Step> {
    let size = usize::from(edit::clamp_length(i64::from(length)));
    if size == steps.len() {
        return steps.to_vec();
    }
    rescale(steps, size, size, steps.len().max(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_note_interrupts_a_longer_one_without_inheriting_its_tail() {
        let input = [Step::note(1), Step::note(3)];
        let out = remap(&input, 6, |i, _, _| Some((i, if i == 0 { 5 } else { 1 })));
        assert_eq!(&out[..2], &input);
        assert!(out[2..].iter().all(|s| s.trig == Trig::Rest));
    }
}
