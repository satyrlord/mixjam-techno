//! Step timing is shared by the pattern display and the offline renderer.
//! Decisions depend on the source step, so edits elsewhere cannot reroll a hit.
use super::{Note, Step, StepSynthState, Trig, random};

pub(super) struct Attack {
    pub start: f64,
    pub level: f64,
    last: bool,
    interval: f64,
}

/// Round the offset independently of the beat. A late roll still needs at
/// least one frame per attack before the following grid line.
pub(super) fn onset(state: &StepSynthState, index: usize, step: Step, frames: f64) -> f64 {
    let grid = state.step_time(index);
    if step.micro_timing == 0 {
        return grid;
    }
    let base = (grid * frames).round();
    let offset = (f64::from(step.micro_timing) * frames / 100.0).round();
    let boundary = if step.roll == 0 {
        state.sequence_steps() as f64
    } else {
        state.step_time(index + 1)
    };
    let latest = (boundary * frames).round() - f64::from(step.roll) - 1.0;
    (base + offset).clamp(0.0, latest.max(0.0)) / frames
}

/// All times are in sixteenths. Preserve the main hit on the first beat by
/// placing its grace notes just after it when there is no room before it.
pub(super) fn attacks(
    state: &StepSynthState,
    index: usize,
    step: Step,
    main: f64,
) -> impl Iterator<Item = Attack> {
    let count = f64::from(step.roll) + 1.0;
    let grid = state.step_time(index);
    let start = if step.roll == 0 { grid } else { grid.max(main) };
    let interval = (state.step_time(index + 1) - start) / count;
    let grace_span = if step.roll == 0 {
        (state.step_time(index + 1) - main).max(0.0)
    } else {
        interval
    };
    let spacing = 0.016 * state.bpm / 15.0;
    let before = main >= spacing * f64::from(step.flam);
    let grace_ends_group = !before && step.roll == 0;
    let grace = (1..=step.flam).map(move |n| {
        let offset = if before {
            -spacing
        } else {
            spacing.min(grace_span / (f64::from(step.flam) + 1.0))
        };
        Attack {
            start: main + f64::from(n) * offset,
            level: 0.7_f64.powi(i32::from(n)),
            last: grace_ends_group && n == step.flam,
            interval,
        }
    });
    let repeats = (0..=step.roll).map(move |n| Attack {
        start: main + f64::from(n) * interval,
        level: 0.9_f64.powi(i32::from(n)),
        last: !grace_ends_group && n == step.roll,
        interval,
    });
    grace.chain(repeats)
}

impl Attack {
    fn gated_end(&self, step: Step, gate: f64, frames: f64) -> f64 {
        let duration = gate * self.interval;
        if step.roll == 0 && step.flam == 0 {
            // A short original gate can round down to zero frames.
            self.start + duration
        } else {
            self.start + duration.max(1.0 / frames)
        }
    }
}

struct Scheduled {
    source: usize,
    slide_to: Option<usize>,
    note: Note,
}

struct Sequence<'a> {
    state: &'a StepSynthState,
    total: usize,
    frames_per_step: f64,
    accent: f64,
}

impl Sequence<'_> {
    fn append(&self, out: &mut Vec<Scheduled>, index: usize, next: usize, pitch: i8) {
        let state = self.state;
        let step = state.step_at(index);
        let main = onset(state, index, step, self.frames_per_step);
        let gate = f64::from(state.gate) / 100.0;
        let last = state.step_time(next - 1);
        // The attack can move. A tie still holds to the gate on its own
        // grid step, even when the following slide target does not play.
        let end = last + gate * (state.step_time(next) - last);
        let level = f64::from(step.velocity) / 100.0 * if step.accent { self.accent } else { 1.0 };
        for attack in attacks(state, index, step, main) {
            if attack.start >= self.total as f64 {
                continue;
            }
            let release = if attack.last && next > index + 1 {
                end
            } else {
                attack.gated_end(step, gate, self.frames_per_step)
            };
            out.push(Scheduled {
                source: index,
                slide_to: (step.slide && attack.last).then_some(next),
                note: Note {
                    start: attack.start,
                    end: release.min(self.total as f64),
                    note: pitch,
                    gain: level * attack.level,
                    accent: step.accent,
                    slide_in: false,
                },
            });
        }
    }
}

pub(super) fn notes(state: &StepSynthState, rate: u32) -> Vec<Note> {
    let total = state.sequence_steps();
    let sequence = Sequence {
        state,
        total,
        frames_per_step: state.frames_per_step(f64::from(rate)),
        accent: 10f64.powf(state.accent_db / 20.0),
    };
    let mut out = Vec::new();
    for index in 0..total {
        let step = state.step_at(index);
        let Trig::Note(pitch) = step.trig else {
            continue;
        };
        let position = index % usize::from(state.length.max(1));
        if !random::plays(state.pattern_seed, position, step.probability) {
            continue;
        }
        let mut next = index + 1;
        while next < total && state.step_at(next).trig == Trig::Tie {
            next += 1;
        }
        sequence.append(&mut out, index, next, pitch);
    }
    join_phrases(out, sequence.frames_per_step)
}

/// A displaced attack can cross the adjacent step. Trim the earlier voice
/// before rendering it so it still receives its release fade. Only the
/// intended, sounding destination of a slide can keep a phrase open.
fn join_phrases(mut items: Vec<Scheduled>, frames_per_step: f64) -> Vec<Note> {
    let frame = |item: &Scheduled| (item.note.start * frames_per_step).round() as usize;
    items.sort_by_key(frame);
    // At a shared onset the later grid event wins.
    items.dedup_by(|later, first| {
        if frame(later) != frame(first) {
            return false;
        }
        std::mem::swap(later, first);
        true
    });
    for i in 1..items.len() {
        let next = items[i].note.start;
        if items[i - 1].slide_to == Some(items[i].source) {
            items[i - 1].note.end = next;
            items[i].note.slide_in = true;
        } else {
            items[i - 1].note.end = items[i - 1].note.end.min(next);
        }
    }
    items.into_iter().map(|item| item.note).collect()
}
