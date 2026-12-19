//! The Step synth board's own undo, apart from the song's. It watches the
//! whole pattern (notes, length, settings, effects, scale, and source) and
//! makes each edit one step: every change while a pointer is held, or each
//! change without one.
use super::StepSynthState;

#[derive(Clone, Debug)]
struct Edit<T> {
    state: StepSynthState,
    what: &'static str,
    context: Option<T>,
}

#[derive(Clone, Debug, Default)]
pub struct PatternHistory<T = ()> {
    /// The last observed pattern.
    seen: Option<StepSynthState>,
    /// The pattern before the edit in progress, and what the edit is. A
    /// gesture ends when the pointer is released.
    gesture: Option<Edit<T>>,
    /// What the edit made this frame is, for the undo message.
    what: Option<&'static str>,
    /// Optional transient context for the next observed edit.
    context: Option<T>,
    /// Snapshot to undo to and to redo to, oldest first, with what changed them.
    history: Vec<Edit<T>>,
    future: Vec<Edit<T>>,
}

impl PatternHistory {
    /// Undo or redo a pattern edit and return its name.
    pub fn undo(&mut self, state: &mut StepSynthState, redo: bool) -> Option<&'static str> {
        self.undo_with_context(state, redo, ())
            .map(|(what, _)| what)
    }
}

impl<T> PatternHistory<T> {
    /// Record an edit made since the last observation. `held` is true while
    /// a pointer is down. `board` is true after the board's controls drew;
    /// a change before them came from elsewhere, such as a load. Returns true
    /// for such an outside change.
    pub fn track(&mut self, state: &StepSynthState, held: bool, board: bool) -> bool {
        let changed = self.seen.as_ref().is_some_and(|seen| seen != state);
        let outside = changed && self.gesture.is_none() && self.begin_edit(state, board);
        self.what = None;
        self.context = None;
        if changed || self.seen.is_none() {
            self.seen = Some(state.clone());
        }
        if !held {
            self.finish_gesture(state);
        }
        outside
    }

    fn begin_edit(&mut self, current: &StepSynthState, board: bool) -> bool {
        let Some(state) = self.seen.take() else {
            return false;
        };
        let what = match self.what {
            Some(what) => what,
            None if !board => "the pattern change",
            None if state.steps != current.steps => "the note edit",
            None => "the setting change",
        };
        self.gesture = Some(Edit {
            state,
            what,
            context: self.context.take(),
        });
        !board && self.what.is_none()
    }

    fn finish_gesture(&mut self, state: &StepSynthState) {
        if let Some(before) = self.gesture.take()
            && before.state != *state
        {
            self.history.push(before);
            self.future.clear();
        }
    }

    /// Name the edit this frame makes, such as "Clear bar", for the undo
    /// message.
    pub fn name(&mut self, what: &'static str) {
        self.what = Some(what);
    }

    /// Attach context to an edit without making the context itself undoable.
    pub fn remember_context(&mut self, context: T) {
        self.context = Some(context);
    }

    /// Attach context only when the next observation records an unnamed outside change.
    pub fn remember_outside_context(&mut self, context: T) {
        if self.what.is_none() && self.context.is_none() {
            self.context = Some(context);
        }
    }

    /// True when undo (or, with `redo`, redo) has an edit to restore.
    pub fn can_undo(&self, redo: bool) -> bool {
        if redo {
            !self.future.is_empty()
        } else {
            !self.history.is_empty()
                || self.gesture.as_ref().is_some_and(|before| {
                    self.seen.as_ref().is_some_and(|seen| *seen != before.state)
                })
        }
    }

    /// Swap the pattern and, only for edits that carried it, the caller's context.
    pub fn undo_with_context(
        &mut self,
        state: &mut StepSynthState,
        redo: bool,
        current: T,
    ) -> Option<(&'static str, Option<T>)> {
        self.finish_gesture(state);
        let (from, to) = if redo {
            (&mut self.future, &mut self.history)
        } else {
            (&mut self.history, &mut self.future)
        };
        let mut edit = from.pop()?;
        std::mem::swap(state, &mut edit.state);
        let context = edit
            .context
            .as_mut()
            .map(|value| std::mem::replace(value, current));
        let what = edit.what;
        to.push(edit);
        self.seen = Some(state.clone());
        Some((what, context))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gesture_that_returns_to_its_start_does_not_add_an_undo_step() {
        for release in [false, true] {
            let mut history = PatternHistory::<()>::default();
            let mut state = StepSynthState::default();
            history.track(&state, false, true);
            state.length = 32;
            history.track(&state, true, true);
            state.length = 16;
            history.track(&state, !release, true);
            assert!(!history.can_undo(false));
        }
    }

    #[test]
    fn only_a_changed_gesture_with_context_exchanges_it_on_undo_and_redo() {
        let mut history = PatternHistory::default();
        let mut state = StepSynthState::default();
        history.track(&state, false, true);
        history.remember_context(1);
        history.track(&state, false, true);
        state.length = 20;
        history.track(&state, false, true);
        history.remember_context(2);
        state.length = 24;
        history.track(&state, true, true);
        state.length = 32;
        history.track(&state, false, true);
        for (redo, expected) in [
            (false, Some(2)),
            (false, None),
            (true, None),
            (true, Some(3)),
        ] {
            let (_, restored) = history.undo_with_context(&mut state, redo, 3).unwrap();
            assert_eq!(restored, expected);
        }
    }

    #[test]
    fn a_gesture_that_returns_to_its_start_preserves_redo() {
        for release in [false, true] {
            let mut history = PatternHistory::default();
            let mut state = StepSynthState::default();
            history.track(&state, false, true);
            state.length = 32;
            history.name("Length");
            history.track(&state, false, true);
            assert_eq!(history.undo(&mut state, false), Some("Length"));
            state.length = 24;
            history.track(&state, true, true);
            state.length = 16;
            history.track(&state, !release, true);
            assert_eq!(history.undo(&mut state, true), Some("Length"));
            assert_eq!(state.length, 32);
        }
    }

    #[test]
    fn outside_context_attaches_only_to_unnamed_outside_changes() {
        let mut history = PatternHistory::default();
        let mut state = StepSynthState::default();
        history.track(&state, false, true);

        history.name("the length change");
        history.remember_outside_context(10);
        state.length = 32;
        assert!(!history.track(&state, false, false));

        history.remember_outside_context(20);
        state.length = 48;
        assert!(history.track(&state, false, false));

        let (what, restored) = history.undo_with_context(&mut state, false, 30).unwrap();
        assert_eq!((what, restored), ("the pattern change", Some(20)));
        let (what, restored) = history.undo_with_context(&mut state, false, 20).unwrap();
        assert_eq!((what, restored), ("the length change", None));
        let (what, restored) = history.undo_with_context(&mut state, true, 20).unwrap();
        assert_eq!((what, restored), ("the length change", None));
        let (what, restored) = history.undo_with_context(&mut state, true, 20).unwrap();
        assert_eq!((what, restored), ("the pattern change", Some(30)));
    }
}
