//! The board's editing view: what the grid shows, the selected steps, and
//! the board's undo. None of it is saved with the pattern.
use super::*;

#[derive(Clone, Copy, Debug, Default)]
struct PitchView {
    octave: i8,
    offset: Option<f32>,
}

#[derive(Clone, Debug, Default)]
pub(in super::super) struct Editor {
    /// Octaves the 25 pitch rows are shifted by, within `OCTAVES`.
    pub octave: i8,
    /// Row used by the voice controls and lanes. This is view state.
    pub drum_voice: usize,
    pub reveal_drum_voice: bool,
    pub lane: pattern::Lane,
    pub(super) tools: transforms_ui::Tools,
    pub(super) tool_target: Option<Box<transforms_ui::Target>>,
    /// Ask the next frame to open the pattern tools for a release capture.
    pub show_tools: bool,
    /// The first and last selected step. Lane edits apply to all of them.
    pub selection: Option<(usize, usize)>,
    /// The step shared by the pitch cursor, ruler, and value lanes.
    pub(super) step: usize,
    seed: u64,
    history: pattern::PatternHistory<PitchView>,
    /// True when the notes ruler may consume an unhandled Escape this frame.
    ruler_escape: bool,
    /// The board's rectangle last frame, where Ctrl+Z undoes its edits.
    board: Option<Rect>,
    /// Last vertical scroll offset. None centres the grid on the next draw.
    pub(super) pitch_offset: Option<f32>,
    pub(super) restore_pitch: bool,
    /// What the board's last edit did, for the status line.
    notice: Option<String>,
}

impl Editor {
    pub(in super::super) fn tools_open(&self) -> bool {
        self.tool_target.is_some()
    }

    pub(in super::super) fn popup_open(&self, ctx: &egui::Context) -> bool {
        self.tools_open() || bar_strip::confirm_open(ctx)
    }

    pub(in super::super) fn close_tools(&mut self, ctx: &egui::Context) {
        if self.tool_target.take().is_some() {
            transforms_ui::close_tools(ctx);
        }
        bar_strip::close_confirm(ctx);
    }

    pub(super) fn tools_changed(&self, state: &StepSynthState) -> bool {
        self.tool_target
            .as_ref()
            .is_some_and(|target| !target.matches(state, self))
    }

    /// Record an edit made since the last observation. Every change while a
    /// pointer is held is one undo step, as is each change without one.
    /// `board` is true after the board's controls drew; a change before
    /// them came from elsewhere, such as a load, and centres the grid.
    pub(super) fn track(&mut self, state: &StepSynthState, held: bool, board: bool) {
        if let Some(drums) = state.active_drums() {
            self.drum_voice = self.drum_voice.min(drums.voices.len().saturating_sub(1));
        }
        if !board {
            self.history.remember_outside_context(self.pitch_view());
        }
        if self.history.track(state, held, board) {
            self.pitch_offset = None;
        }
    }

    /// Name the edit this frame makes, for the undo message.
    pub(in super::super) fn edit(&mut self, what: &'static str) {
        self.history.name(what);
    }

    /// A host action finishes after the board has drawn. Record it before
    /// keyboard shortcuts can consume an Undo on the next frame.
    pub(in super::super) fn finish_edit(&mut self, state: &StepSynthState) {
        self.track(state, false, false);
    }

    /// Name the edit this frame makes, and tell the status line what it did.
    pub(super) fn edit_saying(&mut self, what: &'static str, notice: String) {
        self.edit(what);
        self.notice = Some(notice);
    }

    /// What the board's last edit did, once, for the status line.
    pub(in super::super) fn take_notice(&mut self) -> Option<String> {
        self.notice.take()
    }

    /// Note where the board shows this frame.
    pub(super) fn show_at(&mut self, area: Rect) {
        self.board = Some(area);
        self.ruler_escape = false;
    }

    /// Record that the ruler can clear its selection on an unhandled Escape
    /// after floating windows have had first chance at the key.
    pub(super) fn allow_ruler_escape(&mut self) {
        self.ruler_escape = true;
    }

    pub(in super::super) fn take_ruler_escape(&mut self) -> bool {
        std::mem::take(&mut self.ruler_escape)
    }

    fn pitch_view(&self) -> PitchView {
        PitchView {
            octave: self.octave,
            offset: self.pitch_offset,
        }
    }

    /// Only edits that move the view should move it back on Undo.
    fn recentre(&mut self) {
        self.history.remember_context(self.pitch_view());
        self.pitch_offset = None;
    }

    /// The board's rectangle if it showed since the last call. The keyboard
    /// takes it each frame before the board draws.
    pub(in super::super) fn take_board(&mut self) -> Option<Rect> {
        self.board.take()
    }

    /// True when Ctrl+Z (or, with `redo`, Ctrl+Y) has an edit to restore.
    pub(in super::super) fn can_undo(&self, redo: bool) -> bool {
        self.history.can_undo(redo)
    }

    pub(super) fn map_voice(&mut self, from: pattern::DrumKitKind, to: pattern::DrumKitKind) {
        self.drum_voice = from.map_voice(self.drum_voice, to).unwrap_or(0);
        self.reveal_drum_voice = false;
    }

    fn adopt_grid(&mut self, from: Option<pattern::DrumKitKind>, state: &StepSynthState) {
        if let (Some(from), Some(to)) = (from, &state.drums) {
            self.map_voice(from, to.kit);
        } else {
            self.drum_voice = 0;
            self.reveal_drum_voice = false;
        }
        self.selection = None;
    }

    /// File dialogs run after the board. Record the replacement here so
    /// Undo and inspection see it even before the next board frame.
    pub(in super::super) fn load(&mut self, state: &mut StepSynthState, loaded: StepSynthState) {
        self.finish_edit(state);
        let previous = state.drums.as_ref().map(|kit| kit.kit);
        self.edit("the pattern load");
        *state = loaded;
        self.adopt_grid(previous, state);
        self.recentre();
        self.finish_edit(state);
    }

    /// Take back the board's last edit, or with `redo` put it back. Returns
    /// what the edit was, such as "Clear bar".
    pub(in super::super) fn undo(
        &mut self,
        state: &mut StepSynthState,
        redo: bool,
    ) -> Option<&'static str> {
        let previous = state.drums.as_ref().map(|kit| kit.kit);
        let (what, view) = self
            .history
            .undo_with_context(state, redo, self.pitch_view())?;
        if let Some(view) = view {
            self.octave = view.octave;
            self.pitch_offset = view.offset;
            self.restore_pitch = true;
        }
        self.adopt_grid(previous, state);
        Some(what)
    }

    /// Once after a recentre, move the view to the octave nearest the middle
    /// of the notes when it is out of view. Returns the pitch row to scroll
    /// to, or `None` when the grid has already centred.
    pub(super) fn centre_on_notes(&mut self, state: &StepSynthState) -> Option<i8> {
        if self.pitch_offset.is_some() {
            return None;
        }
        let middle = pattern::pitch_middle(state).unwrap_or(12 * i32::from(self.octave));
        if !shown_pitches(self.octave).contains(&middle) {
            self.octave =
                ((middle as f32 / 12.0).round() as i8).clamp(*OCTAVES.start(), *OCTAVES.end());
        }
        let shown = shown_pitches(self.octave);
        Some(middle.clamp(*shown.start(), *shown.end()) as i8)
    }

    fn line(&self, state: &StepSynthState) -> pattern::Line {
        pattern::Line {
            scale: state.scale,
            root: state.root,
            octave: self.octave,
        }
    }

    fn transform(&self, state: &mut StepSynthState, op: pattern::Transform) -> bool {
        let seed = state.pattern_seed;
        if state.active_drums().is_some() {
            pattern::apply_drum_transform(state, &[self.drum_voice], self.selection, op, seed)
        } else {
            let line = self.line(state);
            pattern::apply_transform(state, self.selection, op, line, seed)
        }
    }

    /// Preview and Apply use the same seed, selection and line. Preview can
    /// never become an edit, even if rendering fails or a menu loses focus.
    pub(in super::super) fn preview_tool(
        &self,
        original: &StepSynthState,
        op: pattern::Transform,
    ) -> StepSynthState {
        let mut draft = original.clone();
        self.transform(&mut draft, op);
        draft
    }

    pub(super) fn apply_tool(&mut self, state: &mut StepSynthState, op: pattern::Transform) {
        let name = op.name();
        if self.transform(state, op) {
            self.edit_saying(name, format!("Applied {name}. Ctrl+Z takes it back."));
            if state.active_drums().is_none() {
                self.recentre();
            }
        } else {
            self.notice = Some(format!("{name} left the pattern unchanged."));
        }
    }

    /// Write a new line in the scale over the pattern's length.
    pub(super) fn randomise(&mut self, state: &mut StepSynthState) {
        // The clock makes the first pattern of each launch differ. The
        // saved pattern seed stays as it is.
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |time| time.as_nanos() as u64);
        let seed = pattern::next_pattern_seed(self.seed ^ state.pattern_seed ^ now);
        let line = self.line(state);
        self.seed = pattern::randomise(state, line, seed);
        self.selection = None;
        if state.active_drums().is_some() {
            self.edit_saying(
                "New groove",
                "Wrote a new drum groove. Ctrl+Z takes it back.".into(),
            );
            return;
        }
        self.edit_saying(
            "New line",
            format!(
                "New {} line. Relative root {}. Ctrl+Z undoes it.",
                state.scale.label(),
                pattern::ROOTS[usize::from(state.root % 12)]
            ),
        );
        self.recentre();
    }

    /// True when `step` is in the selected range.
    pub(super) fn selected(&self, step: usize) -> bool {
        pattern::in_selection(self.selection, step)
    }
}

/// The pitches the rows show at an octave.
fn shown_pitches(octave: i8) -> std::ops::RangeInclusive<i32> {
    i32::from(-ROWS + 12 * octave)..=i32::from(ROWS + 12 * octave)
}
