//! Pattern edits: what the Step synth board does to a pattern's notes, apart
//! from how the board draws them or reads its input. Each operation keeps the
//! pattern valid, so a front end may call them in any order.
use super::{BAR_STEPS, LENGTH_RANGE, NOTE_RANGE, STEPS, Step, StepSynthState, Trig};

mod lanes;
pub use lanes::{Lane, LaneTarget};

/// The bars a pattern stores.
pub const BARS: usize = STEPS / BAR_STEPS;

/// True when the step starts a note.
pub fn is_note(step: &Step) -> bool {
    matches!(step.trig, Trig::Note(_))
}

/// The steps that start a note, in order.
pub fn note_steps(steps: &[Step]) -> Vec<usize> {
    (0..steps.len().min(STEPS))
        .filter(|index| is_note(&steps[*index]))
        .collect()
}

/// For each step, the note that sounds there: its first step and pitch.
pub fn covers(steps: &[Step]) -> [Option<(usize, i8)>; STEPS] {
    let mut covers = [None; STEPS];
    let mut current = None;
    for (index, step) in steps.iter().enumerate().take(STEPS) {
        current = match step.trig {
            Trig::Note(note) => Some((index, note)),
            Trig::Tie => current,
            Trig::Rest => None,
        };
        covers[index] = current;
    }
    covers
}

/// The last step of the note that starts at `head`.
pub fn note_end(steps: &[Step], head: usize) -> usize {
    let mut end = head;
    while end + 1 < steps.len() && steps[end + 1].trig == Trig::Tie {
        end += 1;
    }
    end
}

/// The pitch midway between the lowest and highest note that sounds within
/// the pattern's length, or `None` when no note sounds there.
pub fn pitch_middle(state: &StepSynthState) -> Option<i32> {
    let pitches = covers(&state.steps)
        .iter()
        .take(usize::from(state.length))
        .flatten()
        .map(|(_, pitch)| i32::from(*pitch))
        .collect::<Vec<_>>();
    match (pitches.iter().min(), pitches.iter().max()) {
        (Some(low), Some(high)) => Some((low + high) / 2),
        _ => None,
    }
}

/// One edit of the pitch grid.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoteEdit {
    /// Put a note at a step. It replaces what the step held.
    Place { step: usize, note: i8 },
    /// Clear the note that starts at a step, with its ties.
    Clear(usize),
    /// Turn the accent of the note that starts at a step on or off.
    Accent(usize),
    /// Turn the slide of the note that starts at a step on or off.
    Slide(usize),
    /// Tie the note at `head` through `end`, from the steps as they were
    /// when the drag began. The tie replaces the notes it covers.
    Tie {
        snapshot: Vec<Step>,
        head: usize,
        end: usize,
    },
}

impl NoteEdit {
    /// A step past the pattern, or a snapshot of another size, changes
    /// nothing. A pitch or tie end outside its range is clamped.
    pub fn apply(self, state: &mut StepSynthState) {
        match self {
            Self::Place { step, note } if step < STEPS => {
                let note = note.clamp(*NOTE_RANGE.start(), *NOTE_RANGE.end());
                state.steps[step].trig = Trig::Note(note);
            }
            Self::Clear(head) if head < STEPS => clear_note(state, head),
            Self::Accent(head) if head < STEPS => state.steps[head].accent ^= true,
            Self::Slide(head) if head < STEPS => state.steps[head].slide ^= true,
            Self::Tie {
                snapshot,
                head,
                end,
            } if head < STEPS && snapshot.len() == STEPS => {
                tie_to(state, &snapshot, head, end.clamp(head, STEPS - 1));
            }
            _ => {}
        }
    }
}

/// Clear the note that starts at `head`, with its ties.
fn clear_note(state: &mut StepSynthState, head: usize) {
    let end = note_end(&state.steps, head);
    for step in &mut state.steps[head..=end] {
        clear_attack(step);
    }
}

/// Removing or replacing an attack leaves the grid's cutoff envelope intact.
fn clear_attack(step: &mut Step) {
    *step = Step {
        filter_mod: step.filter_mod,
        ..Step::default()
    };
}

/// Tie the note at `head` through `end`, from `snapshot`. The note's old ties
/// become rests first; the remaining ties of a note it covers become rests.
fn tie_to(state: &mut StepSynthState, snapshot: &[Step], head: usize, end: usize) {
    state.steps.copy_from_slice(snapshot);
    let old_end = note_end(snapshot, head);
    for step in &mut state.steps[head + 1..=old_end] {
        clear_attack(step);
    }
    for step in &mut state.steps[head + 1..=end] {
        clear_attack(step);
        step.trig = Trig::Tie;
    }
    let mut after = end + 1;
    while after < STEPS && state.steps[after].trig == Trig::Tie {
        clear_attack(&mut state.steps[after]);
        after += 1;
    }
}

/// The steps of a bar.
fn bar_steps(bar: usize) -> std::ops::Range<usize> {
    bar * BAR_STEPS..(bar + 1) * BAR_STEPS
}

/// The bar that Copy bar writes to, or `None` for the last bar.
pub fn copy_target(bar: usize) -> Option<usize> {
    (bar + 1 < BARS).then_some(bar + 1)
}

/// Copy a bar onto the next one, replacing it. Returns false, and changes
/// nothing, for the last bar.
pub fn copy_bar(state: &mut StepSynthState, bar: usize) -> bool {
    let Some(target) = copy_target(bar) else {
        return false;
    };
    copy_to(state, bar, target);
    true
}

fn copy_steps<T: Copy + PartialEq>(steps: &mut [T], bar: usize, target: usize) -> bool {
    let start = bar * BAR_STEPS;
    let dest = target * BAR_STEPS;
    // Both sides must be original cells. A partial cycle can end partway
    // through either bar. Repeats and hidden hits must not replace the source.
    let count = steps.len().saturating_sub(start.max(dest)).min(BAR_STEPS);
    if count == 0 {
        return false;
    }
    let changed = steps[start..start + count] != steps[dest..dest + count];
    steps.copy_within(start..start + count, dest);
    changed
}

fn copy_to(state: &mut StepSynthState, bar: usize, target: usize) -> bool {
    let Some(kit) = state.active_drums_mut() else {
        return copy_steps(&mut state.steps, bar, target);
    };
    let mut changed = copy_steps(&mut kit.filter_mod, bar, target);
    for voice in &mut kit.voices {
        let end = voice.cycle_length.map_or(STEPS, usize::from);
        changed |= copy_steps(&mut voice.steps[..end], bar, target);
    }
    changed
}

/// Copy the bar to every other bar. Returns false when the pattern is
/// already four copies of it.
pub fn fill_bars(state: &mut StepSynthState, bar: usize) -> bool {
    let mut changed = false;
    for target in (0..BARS).filter(|target| *target != bar) {
        changed |= copy_to(state, bar, target);
    }
    changed
}

/// Reset every step of the pattern to a default rest. The length, the
/// settings, and the effects stay.
pub fn clear_pattern(state: &mut StepSynthState) {
    clear_range(state, 0..STEPS);
}

/// True when every step of the pattern is a default rest.
pub fn pattern_is_empty(state: &StepSynthState) -> bool {
    range_empty(state, 0..STEPS)
}

/// True when every step of the bar is a default rest.
pub fn bar_is_empty(state: &StepSynthState, bar: usize) -> bool {
    range_empty(state, bar_steps(bar))
}

fn original_cells(
    voice: &super::DrumVoiceState,
    range: std::ops::Range<usize>,
) -> std::ops::Range<usize> {
    let end = if range.len() == STEPS {
        STEPS
    } else {
        voice.cycle_length.map_or(STEPS, usize::from)
    };
    range.start.min(end)..range.end.min(end)
}

fn range_empty(state: &StepSynthState, range: std::ops::Range<usize>) -> bool {
    if let Some(kit) = state.active_drums() {
        return kit.filter_mod[range.clone()].iter().all(|&v| v == 0)
            && kit.voices.iter().all(|v| {
                v.steps[original_cells(v, range.clone())]
                    .iter()
                    .all(|s| *s == super::DrumStep::default())
            });
    }
    state.steps[range].iter().all(|s| *s == Step::default())
}

/// Reset every step of the bar to a default rest.
pub fn clear_bar(state: &mut StepSynthState, bar: usize) {
    clear_range(state, bar_steps(bar));
}

fn clear_range(state: &mut StepSynthState, range: std::ops::Range<usize>) {
    if let Some(kit) = state.active_drums_mut() {
        kit.filter_mod[range.clone()].fill(0);
        for voice in &mut kit.voices {
            let cells = original_cells(voice, range.clone());
            voice.steps[cells].fill(super::DrumStep::default());
        }
    } else {
        state.steps[range].fill(Step::default());
    }
}

/// How much of a bar the pattern's length plays, from 0 to 1.
pub fn bar_in_loop(length: u8, bar: usize) -> f32 {
    usize::from(length)
        .saturating_sub(bar * BAR_STEPS)
        .min(BAR_STEPS) as f32
        / BAR_STEPS as f32
}

/// A length clamped to the lengths a pattern may have.
pub fn clamp_length(length: i64) -> u8 {
    length.clamp(
        i64::from(*LENGTH_RANGE.start()),
        i64::from(*LENGTH_RANGE.end()),
    ) as u8
}

/// The length doubled, at most the longest length.
pub fn doubled_length(length: u8) -> u8 {
    clamp_length(i64::from(length) * 2)
}

/// Double the pattern's length. When the new steps hold only rests, they
/// get a copy of the loop, so the pattern plays as before, twice; steps that
/// already hold notes, such as those that Halve length hid, show again as
/// they are. Returns false at the longest length.
pub fn double_length(state: &mut StepSynthState) -> bool {
    let (old, new) = (
        usize::from(state.length),
        usize::from(doubled_length(state.length)),
    );
    if new == old {
        return false;
    }
    if can_repeat(state, old..new) {
        if let Some(kit) = state.active_drums_mut() {
            kit.filter_mod.copy_within(..new - old, old);
            for voice in &mut kit.voices {
                if voice.cycle_length.is_none() {
                    voice.steps.copy_within(..new - old, old);
                }
            }
        } else {
            state.steps.copy_within(..new - old, old);
        }
    }
    state.length = new as u8;
    true
}

fn can_repeat(state: &StepSynthState, range: std::ops::Range<usize>) -> bool {
    let Some(kit) = state.active_drums() else {
        return range_empty(state, range);
    };
    kit.filter_mod[range.clone()].iter().all(|&v| v == 0)
        && kit
            .voices
            .iter()
            .filter(|v| v.cycle_length.is_none())
            .all(|v| {
                v.steps[range.clone()]
                    .iter()
                    .all(|s| *s == super::DrumStep::default())
            })
}

/// The length halved, at least one step.
pub fn halved_length(length: u8) -> u8 {
    clamp_length(i64::from(length) / 2)
}

/// True when `step` is in the selected range.
pub fn in_selection(selection: Option<(usize, usize)>, step: usize) -> bool {
    selection.is_some_and(|(from, to)| (from..=to).contains(&step))
}

/// The scale that shades the pitch rows. Notes outside it stay playable.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scale {
    Chromatic,
    Major,
    #[default]
    Minor,
    Dorian,
    Phrygian,
    HarmonicMinor,
    MinorPentatonic,
    MajorPentatonic,
}

impl Scale {
    pub const ALL: [Self; 8] = [
        Self::Chromatic,
        Self::Major,
        Self::Minor,
        Self::Dorian,
        Self::Phrygian,
        Self::HarmonicMinor,
        Self::MinorPentatonic,
        Self::MajorPentatonic,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Chromatic => "Chromatic",
            Self::Major => "Major",
            Self::Minor => "Minor",
            Self::Dorian => "Dorian",
            Self::Phrygian => "Phrygian",
            Self::HarmonicMinor => "Harmonic minor",
            Self::MinorPentatonic => "Minor pentatonic",
            Self::MajorPentatonic => "Major pentatonic",
        }
    }

    /// The scale's degrees in semitones above its root.
    pub fn degrees(self) -> &'static [i8] {
        match self {
            Self::Chromatic => &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
            Self::Major => &[0, 2, 4, 5, 7, 9, 11],
            Self::Minor => &[0, 2, 3, 5, 7, 8, 10],
            Self::Dorian => &[0, 2, 3, 5, 7, 9, 10],
            Self::Phrygian => &[0, 1, 3, 5, 7, 8, 10],
            Self::HarmonicMinor => &[0, 2, 3, 5, 7, 8, 11],
            Self::MinorPentatonic => &[0, 3, 5, 7, 10],
            Self::MajorPentatonic => &[0, 2, 4, 7, 9],
        }
    }

    /// True when `note`, in semitones from the source pitch, is in the scale
    /// on `root`, in semitones above the source pitch.
    pub fn contains(self, root: u8, note: i8) -> bool {
        let degree = (i32::from(note) - i32::from(root)).rem_euclid(12) as i8;
        self.degrees().contains(&degree)
    }
}

/// Root names, from the source pitch A upward.
pub const ROOTS: [&str; 12] = [
    "A", "A#", "B", "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#",
];

/// Where Randomise writes: the scale, its root, and the octave in view.
#[derive(Clone, Copy, Debug)]
pub struct Line {
    pub scale: Scale,
    pub root: u8,
    pub octave: i8,
}

/// Write a new line over the pattern's length: notes in the scale near the
/// root of the octave, with ties, rests, accents, and slides. The same seed
/// writes the same line. Returns the seed for the next line.
pub fn randomise(state: &mut StepSynthState, line: Line, seed: u64) -> u64 {
    let length = state.length;
    if let Some(kit) = state.active_drums_mut() {
        return kit.randomise(length, seed);
    }
    randomise_pitched(state, line, seed)
}

fn randomise_pitched(state: &mut StepSynthState, line: Line, seed: u64) -> u64 {
    let mut stream = super::random::Stream(seed);
    let mut next = || stream.unit();
    let root = (line.root % 12) as i8;
    // Keep the centre inside the pitch range, as the generators do.
    let octave = line.octave.clamp(
        (*NOTE_RANGE.start() - root) / 12,
        (*NOTE_RANGE.end() - root) / 12,
    );
    let centre = 12 * octave + root;
    let pool: Vec<i8> = (centre - 7..=centre + 12)
        .filter(|note| NOTE_RANGE.contains(note) && line.scale.contains(line.root, *note))
        .collect();
    let mut sounding = false;
    for index in 0..usize::from(state.length) {
        let roll = next();
        let step = &mut state.steps[index];
        clear_attack(step);
        if index == 0 || roll < 0.45 {
            let pick = (next() * pool.len() as f64) as usize;
            step.trig = Trig::Note(pool.get(pick).copied().unwrap_or(centre));
            step.accent = next() < 0.2;
            step.slide = next() < 0.12;
            step.velocity = 70 + (next() * 31.0) as u8;
            sounding = true;
        } else if sounding && roll < 0.62 {
            step.trig = Trig::Tie;
        } else {
            sounding = false;
        }
    }
    next().to_bits()
}
