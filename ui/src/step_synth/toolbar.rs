//! The board's top row in the lower panel: the Notes and Effects switch, the
//! board's undo and redo keys and, for missing audio, Import details. The
//! board's messages and its idle hint show in the status bar.
use super::*;

/// The board's idle hint for the status bar: what to do next with `source`,
/// on the pane that `show_effects` picks.
pub(in super::super) fn hint(source: &Source<'_>, show_effects: bool) -> &'static str {
    if source.missing_audio() {
        "Missing audio. Use Source file or Import details."
    } else if !source.playable() {
        "Choose a source file or select a sound in the palette."
    } else if show_effects {
        "Adjust the pattern effects. Notes returns to the grid."
    } else if source.mode == pattern::SourceMode::Drums {
        "Drag to paint. Shift-click to accent. Right-click to clear."
    } else {
        "Click places or clears a note. Drag a note's end to hold it."
    }
}

/// The toolbar, `width` points wide.
pub(in super::super) fn toolbar(
    ui: &mut egui::Ui,
    width: f32,
    source: Source<'_>,
    show_effects: &mut bool,
    mut board: Toolbar<'_>,
) -> Action {
    let missing = source.missing_audio();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width.max(0.0), 28.0), Sense::hover());
    let mut strip = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    if !controls::layer_allows_input(ui) {
        strip.disable();
    }
    dialog::hardware_style(&mut strip, controls::Palette::Olive);
    pane_switch(&mut strip, rect.min, show_effects);
    let (action, x) = history_keys(&mut strip, rect.min + Vec2::new(154.0, 0.0), &board);
    let scope = rect.with_min_x(x + 10.0);
    let next = loop_range(&mut strip, scope, &mut board);
    if scope_actions(
        &mut strip,
        scope.with_min_x(next),
        &mut board,
        show_effects,
        missing,
    ) {
        Action::Details
    } else {
        action
    }
}

fn scope_actions(
    strip: &mut egui::Ui,
    rect: Rect,
    board: &mut Toolbar<'_>,
    show_effects: &mut bool,
    missing: bool,
) -> bool {
    let short = board.grid.selection.is_some() && rect.width() < 245.0;
    let width = if short { 62.0 } else { 106.0 };
    if let Some((first, last)) = board.grid.selection {
        let right = if missing {
            rect.right() - width - 6.0
        } else {
            rect.right()
        };
        selection_keys(
            strip,
            rect.with_max_x(right),
            board,
            show_effects,
            first,
            last,
        );
    }
    let details = Rect::from_min_size(
        Pos2::new(rect.right() - width, rect.top() + 1.0),
        Vec2::new(width, 26.0),
    );
    missing
        && key(
            strip,
            details,
            Key::new(
                "Import details",
                if short { "Details" } else { "Import details" },
            ),
        )
        .hover_hint("Open Import details for the missing audio.")
        .clicked()
}

/// A bar key moves the cursor. Only Extend changes playback length.
fn loop_range(ui: &mut egui::Ui, rect: Rect, board: &mut Toolbar<'_>) -> f32 {
    let length = usize::from(board.state.length);
    let step = board.grid.step;
    loop_label(ui, rect, board, length, step);
    if step < length {
        return rect.left() + 114.0;
    }
    let end = (step / BAR + 1) * BAR;
    let text = format!("Extend to {end}");
    let cell = Rect::from_min_size(rect.min + Vec2::new(116.0, 0.0), Vec2::new(86.0, 28.0));
    if key(ui, cell, Key::new(&text, &text))
        .hover_hint(format!(
            "Set Length to {end}. Keep all existing steps and fixed voice cycles."
        ))
        .clicked()
    {
        board.grid.edit("the length change");
        board.state.length = pattern::clamp_length(end as i64);
        board.grid.finish_edit(board.state);
    }
    cell.right() + 8.0
}

fn loop_label(ui: &mut egui::Ui, rect: Rect, board: &Toolbar<'_>, length: usize, step: usize) {
    let cycle = board
        .state
        .active_drums()
        .and_then(|kit| kit.voices.get(board.grid.drum_voice))
        .and_then(|voice| voice.cycle_length);
    let (label, color) = match cycle {
        Some(cycle) => (format!("Cycle {cycle} · Len {length}"), roles().legend),
        None if step >= length => (format!("Outside loop · {length}"), roles().warning),
        None => (format!("Loop 1–{length}"), roles().legend),
    };
    let hint = if let Some(cycle) = cycle {
        format!("The selected voice repeats every {cycle} steps. Global Length is {length}.")
    } else {
        format!("The loop ends at step {length}. Later steps stay saved but do not play.")
    };
    let label_rect = rect.with_max_x(rect.left() + 114.0);
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(label_rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
        |ui| {
            ui.add(
                egui::Label::new(egui::RichText::new(label).size(12.0).color(color))
                    .wrap_mode(egui::TextWrapMode::Extend)
                    .selectable(false),
            )
            .hover_hint(hint);
        },
    );
}

fn single_step_caption(width: f32, bar: usize, step: usize) -> (String, String) {
    let label = if width >= 146.0 {
        format!("Bar {} · Step {step}", bar + 1)
    } else if width >= 92.0 {
        format!("Go to {step}")
    } else {
        format!("Step {step}")
    };
    (
        label,
        format!("Show selected step {step}, in bar {}.", bar + 1),
    )
}

fn selection_caption(width: f32, bar: usize, first: usize, last: usize) -> (String, String) {
    if first == last {
        return single_step_caption(width, bar, first + 1);
    }
    let range = format!("{}–{}", first + 1, last + 1);
    let label = if width >= 146.0 {
        format!("Bar {} · Steps {range}", bar + 1)
    } else if width >= 92.0 {
        format!("Go to {range}")
    } else {
        range.clone()
    };
    (
        label,
        format!("Show selected steps {range}, starting in bar {}.", bar + 1),
    )
}

fn selection_keys(
    ui: &mut egui::Ui,
    rect: Rect,
    board: &mut Toolbar<'_>,
    effects: &mut bool,
    first: usize,
    last: usize,
) {
    let (first, last) = (first.min(last), first.max(last));
    let bar = first / BAR;
    let clear_width = if rect.width() >= 168.0 { 74.0 } else { 64.0 };
    let jump_right = (rect.right() - clear_width - 4.0)
        .min(rect.left() + 148.0)
        .max(rect.left() + 48.0);
    let jump = rect.with_max_x(jump_right);
    let (label, hint) = selection_caption(jump.width(), bar, first, last);
    if key(ui, jump, Key::new("Go to selected steps", &label))
        .hover_hint(hint)
        .clicked()
    {
        *board.bar = bar;
        board.grid.step = first;
        *effects = false;
    }
    let clear = Rect::from_min_size(
        jump.right_top() + Vec2::new(4.0, 0.0),
        Vec2::new(clear_width, 28.0),
    );
    if key(ui, clear, Key::new("Clear step selection", "Deselect"))
        .hover_hint("Clear the selection. Keep the notes and hits.")
        .clicked()
    {
        board.grid.selection = None;
    }
}

/// Notes and Effects, the choice keys that switch the board's pane.
fn pane_switch(ui: &mut egui::Ui, at: Pos2, show_effects: &mut bool) {
    for (x, text, name, effects, hint) in [
        (
            0.0,
            "Notes",
            "Notes pane",
            false,
            "Edit the notes in the grid.",
        ),
        (
            74.0,
            "Effects",
            "Effects pane",
            true,
            "Shape the pattern's sound with its effects.",
        ),
    ] {
        if key(
            ui,
            Rect::from_min_size(at + Vec2::new(x, 0.0), Vec2::new(72.0, 28.0)),
            Key {
                selected: Some(*show_effects == effects),
                ..Key::new(name, text)
            },
        )
        .hover_hint(hint)
        .clicked()
        {
            *show_effects = effects;
        }
    }
}

/// The board's own undo and redo keys, apart from the song's, from `at`.
/// Returns the action and where the keys end.
fn history_keys(ui: &mut egui::Ui, at: Pos2, history: &Toolbar<'_>) -> (Action, f32) {
    let mut action = Action::None;
    let mut x = at.x;
    for (redo, enabled, icon, text, name, hint) in [
        (
            false,
            history.grid.can_undo(false),
            RailIcon::Undo,
            "Undo",
            "Undo pattern edit",
            "Undo the last pattern edit. Ctrl+Z over the board does the same.",
        ),
        (
            true,
            history.grid.can_undo(true),
            RailIcon::Redo,
            "Redo",
            "Redo pattern edit",
            "Redo the pattern edit undone last. Ctrl+Y over the board does the same.",
        ),
    ] {
        let width = if history.icons.is_some() { 30.0 } else { 52.0 };
        let response = key(
            ui,
            Rect::from_min_size(Pos2::new(x, at.y), Vec2::new(width, 28.0)),
            Key {
                enabled,
                glyph: Glyph::rail(history.icons, icon),
                ..Key::new(name, if history.icons.is_some() { "" } else { text })
            },
        );
        let response = if enabled {
            response.hover_hint(hint)
        } else if redo {
            response.disabled_hint("No pattern edit to redo.")
        } else {
            response.disabled_hint("No pattern edit to undo.")
        };
        if response.clicked() {
            action = if redo { Action::Redo } else { Action::Undo };
        }
        x += width + 2.0;
    }
    (action, x)
}
