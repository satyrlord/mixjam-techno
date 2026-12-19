//! The bar strip, step ruler, pitch or drum grid, and value lanes.
use super::super::hardware;
use super::*;

fn lane_height(height: f32, drums: bool) -> f32 {
    // A short panel keeps room for more rows. Drums have no Slide lane.
    match (height < 320.0, drums) {
        (true, true) => 54.0,
        (false, true) => 70.0,
        (true, false) => 72.0,
        (false, false) => LANES_HEIGHT,
    }
}

pub(super) fn grid_column(
    ui: &mut egui::Ui,
    rect: Rect,
    state: &mut StepSynthState,
    view_bar: &mut usize,
    editor: &mut Editor,
    playing: Option<usize>,
    available: bool,
) -> Action {
    // The edited bar is the one picked last; the grid shows its page of bars.
    *view_bar = (*view_bar).min(pattern::BARS - 1);
    let drums = state.active_drums().is_some();
    let width = rect.width() - 10.0; // Reserve space for the vertical scroll bar.
    let gutter = if drums {
        drum_grid::gutter_width(width)
    } else {
        GUTTER
    };
    let action = bar_strip(
        ui,
        Rect::from_min_size(rect.min, Vec2::new(rect.width(), 28.0)),
        state,
        view_bar,
        Columns::bars_that_fit(width - gutter),
        editor,
        playing,
        available,
    );
    // A bar key can switch pages before the ruler and grid read the cursor.
    let columns = Columns::fit(rect.left() + gutter, width - gutter, *view_bar);
    let clamped = editor.step.clamp(columns.first, columns.last());
    if clamped != editor.step {
        editor.step = clamped;
        ui.ctx().request_repaint();
    }
    let ruler = Rect::from_min_max(
        Pos2::new(rect.left(), rect.top() + 36.0),
        Pos2::new(rect.right(), rect.top() + 58.0),
    );
    let lanes = rect.with_min_y(rect.bottom() - lane_height(rect.height(), drums));
    let grid = Rect::from_min_max(
        Pos2::new(rect.left(), ruler.bottom() + 4.0),
        Pos2::new(rect.right(), lanes.top() - 6.0),
    );
    step_ruler(ui, ruler, state, columns, editor, playing);
    if columns.bars() > 1 {
        // The viewed bar's mark over the ruler, for Copy bar and Clear bar.
        let first = *view_bar * BAR;
        let mark_color = if theme::hardware() {
            theme::HARDWARE_LIT
        } else {
            controls::Palette::Olive.accent()
        };
        ui.painter().rect_filled(
            columns
                .span(first, first + BAR, ruler.top() - 4.0, ruler.top() - 1.0)
                .shrink2(Vec2::new(1.0, 0.0)),
            1.0,
            mark_color,
        );
    }
    if theme::hardware() {
        hardware::display::recess(ui.painter(), grid, hardware::display::WELL_RADIUS);
    }
    let length = usize::from(state.length);
    let action = if let Some(drums) = state.active_drums_mut() {
        drum_grid::show(ui, grid, drums, view_bar, columns, editor, length)
            .map_or(action, Action::AuditionDrum)
    } else {
        octave_keys(ui, rect.left(), ruler.center().y, editor);
        note_grid(ui, grid, state, view_bar, columns, editor, available)
            .map_or(action, Action::AuditionNote)
    };
    value_lanes(ui, lanes, state, columns, editor);
    action
}

/// The octave in view between its − and + keys, in the gutter over the rows.
fn octave_keys(ui: &mut egui::Ui, left: f32, y: f32, editor: &mut Editor) {
    let center = Pos2::new(left + GUTTER / 2.0, y);
    for (x, text, name, change) in [(-26.0, "−", "Octave down", -1), (26.0, "+", "Octave up", 1)]
    {
        let enabled = OCTAVES.contains(&(editor.octave + change));
        if key(
            ui,
            Rect::from_center_size(center + Vec2::new(x, 0.0), Vec2::new(24.0, 22.0)),
            Key {
                enabled,
                ..Key::new(name, text)
            },
        )
        .hover_hint(name)
        .clicked()
        {
            editor.octave += change;
        }
    }
    lettering(
        ui,
        center,
        &if editor.octave == 0 {
            "0".to_owned()
        } else {
            format!("{:+}", editor.octave)
        },
        11.0,
        roles().legend,
    );
}

fn read_ruler_keys(
    ui: &mut egui::Ui,
    response: &Response,
    columns: Columns,
    length: usize,
    editor: &mut Editor,
) {
    if !response.has_focus() {
        return;
    }
    step_keys(ui, response, columns, length, &mut editor.step);
    let step = editor.step;
    ui.input_mut(|input| {
        if input.consume_key(egui::Modifiers::NONE, egui::Key::Space)
            || input.consume_key(egui::Modifiers::NONE, egui::Key::Enter)
        {
            editor.selection = Some((step, step));
        }
        for (key, next) in [
            (
                egui::Key::ArrowLeft,
                step.saturating_sub(1).max(columns.first),
            ),
            (egui::Key::ArrowRight, (step + 1).min(columns.last())),
        ] {
            if input.consume_key(egui::Modifiers::SHIFT, key) {
                let anchor = editor
                    .selection
                    .map_or(step, |(from, to)| if step == from { to } else { from });
                editor.step = next;
                editor.selection = Some((anchor.min(next), anchor.max(next)));
            }
        }
    });
}

fn clear_ruler_selection(ui: &egui::Ui, response: &Response, dragging: bool, editor: &mut Editor) {
    if !dragging
        && controls::primary_clicked(ui, response)
        && response.interact_pointer_pos().is_some()
    {
        editor.selection = None;
    }
    if !egui::Popup::is_any_open(ui.ctx()) && controls::layer_allows_input(ui) {
        editor.allow_ruler_escape();
    }
}

fn drag_ruler(ui: &egui::Ui, response: &Response, columns: Columns, editor: &mut Editor) {
    let start = controls::primary_drag_start(ui, response);
    if response.clicked() || start.is_some() {
        response.request_focus();
    }
    let anchor_id = response.id.with("anchor");
    if let Some(origin) = start {
        let step = columns.at(origin.x);
        editor.step = step;
        ui.ctx().data_mut(|data| data.insert_temp(anchor_id, step));
        editor.selection = Some((step, step));
    }
    let dragging = controls::primary_drag_or_stop(ui, response);
    if dragging
        && let Some(pointer) = controls::drag_position(ui, response)
        && let Some(anchor) = ui.ctx().data(|data| data.get_temp::<usize>(anchor_id))
    {
        let step = columns.at(pointer.x);
        editor.step = step;
        editor.selection = Some((anchor.min(step), anchor.max(step)));
    }
    clear_ruler_selection(ui, response, dragging, editor);
}

fn paint_length_end(
    ui: &egui::Ui,
    rect: Rect,
    state: &mut StepSynthState,
    columns: Columns,
    editor: &mut Editor,
) {
    let length = usize::from(state.length);
    if !(columns.first..=columns.end()).contains(&length) {
        return;
    }
    let x = columns.x(length);
    let handle = Rect::from_center_size(
        Pos2::new(x, rect.center().y),
        Vec2::new(10.0, rect.height()),
    );
    let marker = ui.interact(handle, ui.id().with("length-end"), Sense::DRAG);
    let dragged = controls::primary_drag_or_stop(ui, &marker);
    if dragged && let Some(pointer) = controls::drag_position(ui, &marker) {
        editor.edit("the length change");
        state.length = pattern::clamp_length(columns.boundary(pointer.x) as i64);
    }
    let color = if marker.hovered() || dragged {
        roles().legend
    } else {
        roles().coral
    };
    ui.painter().rect_filled(
        Rect::from_center_size(Pos2::new(x, rect.center().y), Vec2::new(4.0, rect.height())),
        2.0,
        color,
    );
    marker
        .on_hover_cursor(egui::CursorIcon::ResizeHorizontal)
        .hover_hint("Drag to set the pattern length.");
}

/// The step ruler: step numbers, the end marker, the playing step, and the
/// selected range, which a drag along it sets.
fn step_ruler(
    ui: &mut egui::Ui,
    rect: Rect,
    state: &mut StepSynthState,
    columns: Columns,
    editor: &mut Editor,
    playing: Option<usize>,
) {
    let length = usize::from(state.length);
    let area = Rect::from_min_max(
        Pos2::new(columns.left, rect.top()),
        Pos2::new(columns.x(columns.end()), rect.bottom()),
    );
    let response = ui.interact(area, ui.id().with("step-ruler"), Sense::click_and_drag());
    read_ruler_keys(ui, &response, columns, length, editor);
    drag_ruler(ui, &response, columns, editor);
    let response = name_region(response, "Step ruler").hover_hint(
        "Drag to select steps or use Shift+Left or Shift+Right. Click to clear the selection.",
    );
    ui.ctx().accesskit_node_builder(response.id, |node| {
        let step = editor.step + 1;
        node.set_value(match editor.selection {
            None => format!("Step {step}. No selection."),
            Some((a, b)) if a == b => format!("Step {step}. Selected step {}.", a + 1),
            Some((a, b)) => format!(
                "Step {step}. Selected steps {}–{}.",
                a.min(b) + 1,
                a.max(b) + 1
            ),
        });
    });
    paint_ruler_cells(ui, rect, length, columns, editor, playing);
    paint_length_end(ui, rect, state, columns, editor);
    if response.has_focus() {
        let step = editor.step;
        paint_step_cursor(
            ui,
            columns
                .span(step, step + 1, rect.top(), rect.bottom())
                .shrink2(Vec2::new(1.0, 0.0)),
        );
    }
}

fn paint_ruler_cells(
    ui: &egui::Ui,
    rect: Rect,
    length: usize,
    columns: Columns,
    editor: &Editor,
    playing: Option<usize>,
) {
    let hw = theme::hardware();
    for step in columns.first..columns.end() {
        let cell = columns
            .span(step, step + 1, rect.top(), rect.bottom())
            .shrink2(Vec2::new(1.0, 0.0));
        let color = if playing == Some(step) {
            let fill = if hw {
                theme::HARDWARE_LIT
            } else {
                roles().coral
            };
            ui.painter().rect_filled(cell, 2.0, fill);
            roles().ink
        } else if editor.selected(step) {
            ui.painter().rect_filled(cell, 2.0, roles().selection);
            roles().legend
        } else {
            ruler_step_color(hw, step >= length, step % 4 == 0)
        };
        lettering(ui, cell.center(), &format!("{}", step + 1), 11.0, color);
    }
}

fn ruler_step_color(hw: bool, past_end: bool, beat: bool) -> Color32 {
    if hw {
        if past_end {
            theme::HARDWARE_LEGEND_DIM.gamma_multiply(0.45)
        } else if beat {
            theme::HARDWARE_LEGEND
        } else {
            theme::HARDWARE_LEGEND_DIM
        }
    } else if past_end {
        roles().legend.gamma_multiply(0.35)
    } else if beat {
        roles().legend
    } else {
        roles().legend.gamma_multiply(0.7)
    }
}

/// Move the shared step cursor without leaving a focused grid control. End
/// goes to the last step in view that plays, inside `length`.
pub(super) fn step_keys(
    ui: &mut egui::Ui,
    response: &Response,
    columns: Columns,
    length: usize,
    step: &mut usize,
) {
    *step = (*step).clamp(columns.first, columns.last());
    lock_arrows(ui, response);
    ui.input_mut(|input| {
        if !input.modifiers.shift {
            if input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft) {
                *step = step.saturating_sub(1).max(columns.first);
            }
            if input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight) {
                *step = (*step + 1).min(columns.last());
            }
        }
        if input.consume_key(egui::Modifiers::NONE, egui::Key::Home) {
            *step = columns.first;
        }
        if input.consume_key(egui::Modifiers::NONE, egui::Key::End) {
            *step = columns
                .last()
                .min(length.saturating_sub(1))
                .max(columns.first);
        }
    });
}
