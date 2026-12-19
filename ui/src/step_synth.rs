//! Step synth board. The settings sit in a fixed column at the left; the grid
//! column fills the rest of the lower panel and shows as many bars as keep
//! the steps wide enough. Shared hardware controls own presentation.
//!
//! The board only draws and reads input. What an edit does to the pattern,
//! and the board's undo, live in `application::pattern`, which the board
//! calls through the `pattern` name; a change of look stays in these files.
//!
//! - `editor`: the board's view state, such as the octave and selection.
//! - `layout`: the board's measures and where the steps in view sit.
//! - `keys` and `parts`: the board's keys, dials, wells, and lettering.
//! - `settings`, `bar_strip`, `grid`, `notes`, `lanes`, and `toolbar`: the
//!   board's areas, from the left column to the top row.
use super::*;
use mixjam_techno::application::pattern;

#[path = "step_synth/bar_strip.rs"]
mod bar_strip;
#[path = "step_synth/drum_grid.rs"]
mod drum_grid;
#[path = "step_synth/editor.rs"]
mod editor;
#[path = "step_synth/grid.rs"]
mod grid;
#[path = "step_synth/keys.rs"]
mod keys;
#[path = "step_synth/lanes.rs"]
mod lanes;
#[path = "step_synth/layout.rs"]
mod layout;
#[path = "step_synth/notes.rs"]
mod notes;
#[path = "step_synth/parts.rs"]
mod parts;
#[path = "step_synth/settings.rs"]
mod settings;
#[path = "step_synth/toolbar.rs"]
mod toolbar;
#[path = "step_synth/transforms_ui.rs"]
mod transforms_ui;
use self::lanes::*;
use bar_strip::*;
pub(super) use editor::Editor;
use grid::*;
use keys::*;
pub(super) use layout::MODULE_HEIGHT;
use layout::*;
use notes::*;
use parts::*;
use settings::*;
pub(super) use toolbar::{hint, toolbar};

#[derive(Clone, Copy)]
pub(super) struct Source<'a> {
    pub name: &'a str,
    pub available: bool,
    pub missing: bool,
    pub explicit_file: bool,
    pub mode: pattern::SourceMode,
    /// The source's length in ms, when it can be read. Start stays inside it.
    pub length_ms: Option<f64>,
}

impl Source<'_> {
    /// True when the palette's sound is missing and no file replaces it.
    fn missing_audio(&self) -> bool {
        self.mode == pattern::SourceMode::Sample && self.missing && !self.explicit_file
    }

    /// True when Sample mode has playable audio, regardless of the active mode.
    fn sample_ready(&self) -> bool {
        self.available && !(self.missing && !self.explicit_file)
    }

    /// True when Listen, pitch audition, and Save sound have audio to play.
    fn playable(&self) -> bool {
        self.mode != pattern::SourceMode::Sample || self.sample_ready()
    }

    fn available_for(&self, mode: pattern::SourceMode) -> bool {
        mode != pattern::SourceMode::Sample || self.sample_ready()
    }
}

#[derive(Clone, Copy)]
pub(super) enum Action {
    None,
    ChooseSource,
    PaletteSource,
    FindStart,
    Listen,
    PreviewTool(pattern::Transform),
    CancelToolPreview,
    AuditionNote(i8),
    AuditionDrum(usize),
    ChooseVoiceSample(usize),
    FindVoiceStart(usize),
    Stop,
    SaveSound,
    SavePattern,
    LoadPattern,
    Details,
    Undo,
    Redo,
}

/// The top row shares the draft and cursor with the board below it.
pub(super) struct Toolbar<'a> {
    pub state: &'a mut StepSynthState,
    pub grid: &'a mut Editor,
    pub bar: &'a mut usize,
    pub icons: Option<&'a RailIcons>,
}

fn paint_board_frames(board: &egui::Ui, area: Rect, settings_rect: Rect, grid_rect: Rect) {
    if theme::hardware() {
        controls::panel(board, area);
        hardware::panel::groove_v(
            board.painter(),
            settings_rect.right() + 4.0,
            settings_rect.top()..=settings_rect.bottom(),
        );
    } else if theme::roles().material == theme::Material::Metal {
        controls::metal_rack_cabinet(board.painter(), area);
        controls::panel(board, settings_rect);
        controls::inset(board, grid_rect);
    } else {
        controls::panel(board, area);
        controls::inset(board, settings_rect);
        controls::inset(board, grid_rect);
    }
}

/// Show the Step synth board in the space left in `ui`. The board is a tab
/// panel named Step synth, so agents can scope to it by that name.
/// `playing` is the pattern step Listen is playing. `icons` draws the
/// pattern file keys' icons; without them the keys show text only.
#[expect(
    clippy::too_many_arguments,
    reason = "board entry point takes independent UI state slices directly"
)]
pub(super) fn show(
    ui: &mut egui::Ui,
    source: Source<'_>,
    state: &mut StepSynthState,
    view_bar: &mut usize,
    show_effects: bool,
    editor: &mut Editor,
    playing: Option<usize>,
    icons: Option<&RailIcons>,
) -> Action {
    let ctx = ui.ctx().clone();
    let area = ui.available_rect_before_wrap();
    ui.advance_cursor_after_rect(area);
    editor.show_at(area);
    // Adopt external changes before drawing, but close a pointer gesture only
    // after this frame's controls have made their final edits.
    editor.track(state, true, false);
    let mode = state.source_mode;
    let popup_open = egui::Popup::is_any_open(&ctx);
    let (action, listen) = theme::with_hardware(|| {
        let mut board = board_panel(ui, area);
        let inner = area.shrink(BOARD_INSET + 8.0);
        let settings_rect =
            Rect::from_min_size(inner.min, Vec2::new(SETTINGS_WIDTH, inner.height()));
        let grid_rect = Rect::from_min_max(
            Pos2::new(settings_rect.right() + 8.0, inner.top()),
            inner.max,
        );
        paint_board_frames(&board, area, settings_rect, grid_rect);
        let action = settings(
            &mut board,
            settings_rect.shrink(6.0),
            source,
            state,
            editor,
            icons,
        );
        let available = source.available_for(state.source_mode);
        let listen = if show_effects {
            effects_pane(
                &mut board,
                grid_rect.shrink(8.0),
                state,
                editor,
                available,
                playing,
            )
        } else {
            grid_column(
                &mut board,
                grid_rect.shrink(8.0),
                state,
                view_bar,
                editor,
                playing,
                available,
            )
        };
        (action, listen)
    });
    finish_input(&ctx, editor, state, mode, popup_open);
    if matches!(action, Action::None) {
        listen
    } else {
        action
    }
}

fn board_panel(ui: &mut egui::Ui, area: Rect) -> egui::Ui {
    let mut board = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("step-synth-board")
            .max_rect(area),
    );
    if !controls::layer_allows_input(ui) {
        board.disable();
    }
    dialog::hardware_style(&mut board, controls::Palette::Olive);
    board.set_clip_rect(area.intersect(ui.clip_rect()));
    name_accesskit_bounds(
        ui.ctx(),
        board.unique_id(),
        egui::accesskit::Role::TabPanel,
        "Step synth",
        area,
    );
    board
}

fn finish_input(
    ctx: &egui::Context,
    editor: &mut Editor,
    state: &StepSynthState,
    mode: pattern::SourceMode,
    popup_open: bool,
) {
    // A menu above the ruler can dismiss itself before the ruler draws.
    // Keep that Escape from clearing the range it was opened for.
    if popup_open && !egui::Popup::is_any_open(ctx) {
        ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
    }
    // The host adopts any new sample before closing a mode change.
    let held = mode != state.source_mode || ctx.input(|input| input.pointer.any_down());
    editor.track(state, held, true);
    if editor.tools_changed(state) {
        editor.close_tools(ctx);
    }
}
