//! One row per kit voice. The cursor addresses displayed steps. The voice
//! maps them into its cycle for both playback marks and edits.
use super::*;
use pattern::{DrumEdit, DrumState, DrumStep, DrumVoiceState};

const SCROLL_ID: &str = "step-synth-drums";
const MIN_ROW: f32 = 24.0;

pub(super) fn gutter_width(width: f32) -> f32 {
    // Let a narrow gutter keep a second or fourth bar in view.
    let columns = Columns::fit(0.0, width - 104.0, 0);
    (width - columns.count as f32 * MIN_STEP_WIDTH).clamp(96.0, 120.0)
}

pub(super) fn show(
    ui: &mut egui::Ui,
    rect: Rect,
    drums: &mut DrumState,
    view_bar: &mut usize,
    columns: Columns,
    editor: &mut Editor,
    length: usize,
) -> Option<usize> {
    let count = drums.voices.len();
    if count == 0 {
        return None;
    }
    let mut child = controls::clipped_top_down_child(ui, rect);
    scroll_style(&mut child);
    editor.drum_voice = editor.drum_voice.min(count - 1);
    editor.step = editor.step.clamp(columns.first, columns.last());
    let scroll = egui::ScrollArea::vertical()
        .id_salt(SCROLL_ID)
        .scroll_source(egui::scroll_area::ScrollSource {
            drag: false,
            ..egui::scroll_area::ScrollSource::ALL
        })
        .auto_shrink(false)
        .max_height(rect.height())
        .show(&mut child, |ui| {
            let rows = Rows::allocate(ui, columns, rect, count);
            let audition = rows.gutter(ui, drums, editor);
            rows.triggers(ui, drums, editor, view_bar, length);
            audition
        });
    super::super::view::name_scroll_area(&child, SCROLL_ID, "Drum grid");
    scroll.inner
}

struct Rows {
    content: Rect,
    columns: Columns,
    pitch: f32,
}

impl Rows {
    fn allocate(ui: &mut egui::Ui, columns: Columns, rect: Rect, count: usize) -> Self {
        // A short viewport opens on whole rows. Scrolling reveals the
        // remaining voices without squeezing any of the gutter buttons.
        let visible = ((rect.height() / MIN_ROW).floor() as usize).clamp(1, count);
        let pitch = (rect.height() / visible as f32).max(MIN_ROW);
        let width = columns.x(columns.end()) - rect.left();
        let size = Vec2::new(width, pitch * count as f32);
        let (content, _) = ui.allocate_exact_size(size, Sense::hover());
        Self {
            content,
            columns,
            pitch,
        }
    }

    fn row(&self, index: usize) -> Rect {
        let y = |i: usize| (self.content.top() + i as f32 * self.pitch).round();
        self.content.with_min_y(y(index)).with_max_y(y(index + 1))
    }

    fn gutter(
        &self,
        ui: &mut egui::Ui,
        drums: &mut DrumState,
        editor: &mut Editor,
    ) -> Option<usize> {
        let mut audition = None;
        for (index, voice) in drums.voices.iter_mut().enumerate() {
            let name = drums.kit.voice_name(index);
            let row = self.row(index).with_max_x(self.columns.left);
            if voice_keys(ui, row, name, index, voice, editor) {
                audition = Some(index);
            }
        }
        audition
    }

    fn triggers(
        &self,
        ui: &mut egui::Ui,
        drums: &mut DrumState,
        editor: &mut Editor,
        view_bar: &mut usize,
        length: usize,
    ) {
        // Only the grid takes Tab. Every cell still accepts assistive focus.
        let bounds = self.content.with_min_x(self.columns.left);
        let grid = ui.interact(bounds, ui.id().with("drum-grid"), Sense::FOCUSABLE);
        let before = (editor.drum_voice, editor.step);
        let enabled = controls::control_allows_input(ui, &grid);
        if enabled && grid.has_focus() {
            read_keys(ui, &grid, self.columns, drums, editor, view_bar, length);
        }
        self.trigger_rows(ui, &grid, drums, editor, length, enabled);
        let cursor = (editor.drum_voice, editor.step);
        if grid.has_focus() && (grid.gained_focus() || before != cursor) {
            ui.scroll_to_rect(self.row(cursor.0), None);
        }
        grid.widget_info(|| {
            let name = drums.kit.voice_name(cursor.0);
            let label = format!("Drum grid: {name}, step {}", cursor.1 + 1);
            egui::WidgetInfo::labeled(egui::WidgetType::Other, enabled, label)
        });
        ui.ctx().accesskit_node_builder(grid.id, |node| {
            node.set_description(
                "Use the arrow keys to select a cell. Press Space or Enter to toggle the hit.",
            );
        });
    }

    fn trigger_rows(
        &self,
        ui: &egui::Ui,
        grid: &Response,
        drums: &mut DrumState,
        editor: &mut Editor,
        length: usize,
        enabled: bool,
    ) {
        // Read a complete row before painting it. A backward drag or a
        // wrapped hit can change cells to the left of the pointer.
        let mut cells = Vec::with_capacity(self.columns.count);
        for (index, voice) in drums.voices.iter_mut().enumerate() {
            let row = self.row(index);
            for step in self.columns.first..self.columns.end() {
                let id = grid.id.with((index, step));
                let rect = self.columns.span(step, step + 1, row.top(), row.bottom());
                let cell = ui.interact(rect, id, Sense::CLICK | Sense::DRAG);
                if enabled {
                    self.cell_input(ui, grid, &cell, voice, editor, (index, step));
                }
                cells.push((step, cell));
            }
            let name = drums.kit.voice_name(index);
            for (step, cell) in cells.drain(..) {
                draw_cell(ui, cell, name, voice, step);
            }
            let cycle = voice.cycle_length.map_or(length, usize::from);
            paint_note_overlays(ui.painter(), row, cycle, self.columns, editor);
            if grid.has_focus() && index == editor.drum_voice && self.columns.contains(editor.step)
            {
                let cell = self
                    .columns
                    .span(editor.step, editor.step + 1, row.top(), row.bottom())
                    .shrink(1.0);
                paint_step_cursor(ui, cell);
            }
        }
    }

    fn cell_input(
        &self,
        ui: &egui::Ui,
        grid: &Response,
        cell: &Response,
        voice: &mut DrumVoiceState,
        editor: &mut Editor,
        (index, step): (usize, usize),
    ) {
        let target = if let Some(last) = paint_drag(ui, cell, self.columns, voice, step) {
            editor.edit("the drum trigger edit");
            last
        } else if let Some(edit) = click_edit(ui, cell) {
            edit_trigger(voice, step, edit, editor);
            step
        } else if ui.input(|input| {
            input.has_accesskit_action_request(cell.id, egui::accesskit::Action::Focus)
        }) {
            step
        } else {
            return;
        };
        editor.drum_voice = index;
        editor.step = target;
        grid.request_focus();
    }
}

/// Short print on narrow keys. The full voice name stays in the tooltip
/// and in every accessible label.
fn caption(name: &str, width: f32) -> &str {
    match (name, width < 60.0) {
        ("Closed hat", _) => "Cl. hat",
        ("Open hat", true) => "Op. hat",
        ("High tom", true) => "Hi tom",
        ("Low tom", true) => "Lo tom",
        ("Sub kick", true) => "Sub",
        ("Cowbell", true) => "Bell",
        _ => name,
    }
}

fn row_key(ui: &mut egui::Ui, rect: Rect, spec: Key<'_>, hint: String) -> bool {
    let button = key(ui, rect, spec).hover_hint(hint);
    controls::reveal_focus(ui, &button);
    controls::primary_clicked(ui, &button)
}

fn voice_keys(
    ui: &mut egui::Ui,
    row: Rect,
    name: &str,
    index: usize,
    voice: &mut DrumVoiceState,
    editor: &mut Editor,
) -> bool {
    let y = row.center().y - 11.0;
    let width = if row.width() < 116.0 { 18.0 } else { 20.0 };
    let start = row.right() - 3.0 * width;
    let small =
        |i: f32| Rect::from_min_size(Pos2::new(start + i * width, y), Vec2::new(width, 22.0));
    let label = Rect::from_min_size(
        Pos2::new(row.left(), y),
        Vec2::new(start - row.left(), 22.0),
    );
    let select_name = format!("Select {name}");
    let select = Key {
        selected: Some(index == editor.drum_voice),
        ..Key::new(&select_name, caption(name, label.width()))
    };
    if row_key(
        ui,
        label,
        select,
        format!("Edit the {name} settings and value lanes."),
    ) {
        editor.drum_voice = index;
        editor.reveal_drum_voice = true;
    }
    for (rect, text, action, flag, edit) in [
        (
            small(0.0),
            "M",
            "mute",
            &mut voice.mute,
            "the drum mute change",
        ),
        (
            small(1.0),
            "S",
            "solo",
            &mut voice.solo,
            "the drum solo change",
        ),
    ] {
        let toggle_name = format!("{name} {action}");
        let toggle = Key {
            selected: Some(*flag),
            ..Key::new(&toggle_name, text)
        };
        if row_key(ui, rect, toggle, format!("Turn {name} {action} on or off.")) {
            *flag = !*flag;
            editor.edit(edit);
        }
    }
    let audition_name = format!("Audition {name}");
    let audition = Key {
        glyph: Glyph::Play,
        ..Key::new(&audition_name, "")
    };
    row_key(ui, small(2.0), audition, format!("Play one {name} hit."))
}

fn read_keys(
    ui: &mut egui::Ui,
    grid: &Response,
    columns: Columns,
    drums: &mut DrumState,
    editor: &mut Editor,
    view_bar: &mut usize,
    length: usize,
) {
    use egui::{Key, Modifiers};
    let cycle = drums.voices[editor.drum_voice]
        .cycle_length
        .map_or(length, usize::from);
    step_keys(ui, grid, columns, cycle, &mut editor.step);
    ui.input_mut(|input| {
        if input.consume_key(Modifiers::NONE, Key::ArrowUp) {
            editor.drum_voice = editor.drum_voice.saturating_sub(1);
        }
        if input.consume_key(Modifiers::NONE, Key::ArrowDown) {
            editor.drum_voice = (editor.drum_voice + 1).min(drums.voices.len() - 1);
        }
        page_keys(input, view_bar, columns);
        editor.step = Columns::clamp_step_to_page(columns.bars(), *view_bar, editor.step);
        if input.consume_key(Modifiers::NONE, Key::Space)
            || input.consume_key(Modifiers::NONE, Key::Enter)
        {
            let voice = &mut drums.voices[editor.drum_voice];
            edit_trigger(voice, editor.step, DrumEdit::Toggle, editor);
        }
    });
}

fn page_keys(input: &mut egui::InputState, view_bar: &mut usize, columns: Columns) {
    let bars = columns.bars();
    if input.consume_key(egui::Modifiers::COMMAND, egui::Key::ArrowLeft) && *view_bar >= bars {
        *view_bar -= bars;
    }
    if input.consume_key(egui::Modifiers::COMMAND, egui::Key::ArrowRight)
        && *view_bar + bars < pattern::BARS
    {
        *view_bar += bars;
    }
}

fn click_edit(ui: &egui::Ui, cell: &Response) -> Option<DrumEdit> {
    if cell.secondary_clicked() && !ui.input(|input| input.pointer.any_down()) {
        return Some(DrumEdit::Paint(false));
    }
    controls::primary_clicked(ui, cell).then(|| {
        if ui.input(|input| input.modifiers.shift) {
            DrumEdit::Accent
        } else {
            DrumEdit::Toggle
        }
    })
}

fn edit_trigger(voice: &mut DrumVoiceState, step: usize, edit: DrumEdit, editor: &mut Editor) {
    editor.edit(match edit {
        DrumEdit::Accent => "the drum accent edit",
        _ => "the drum trigger edit",
    });
    edit.apply(voice, step);
}

/// The first hit determines paint or erase for the entire drag. Keep that
/// choice even when the pointer goes back or crosses a cycle boundary.
fn paint_drag(
    ui: &egui::Ui,
    cell: &Response,
    columns: Columns,
    voice: &mut DrumVoiceState,
    step: usize,
) -> Option<usize> {
    let id = cell.id.with("brush");
    if controls::primary_drag_start(ui, cell).is_some() {
        let paint = !voice.steps[voice.step_index(step)].trigger;
        ui.data_mut(|data| data.insert_temp(id, (step, paint)));
    }
    if !controls::primary_drag_or_stop(ui, cell) {
        return None;
    }
    let end = columns.at(controls::drag_position(ui, cell)?.x);
    let (previous, paint) = ui.data(|data| data.get_temp::<(usize, bool)>(id))?;
    for displayed in previous.min(end)..=previous.max(end) {
        DrumEdit::Paint(paint).apply(voice, displayed);
    }
    ui.data_mut(|data| data.insert_temp(id, (end, paint)));
    Some(end)
}

fn draw_cell(ui: &egui::Ui, cell: Response, name: &str, voice: &DrumVoiceState, step: usize) {
    let source = voice.step_index(step);
    let hit = voice.steps[source];
    let face = cell.rect.shrink(1.0);
    paint_note_cell_box(
        ui.painter(),
        face,
        cell.hovered(),
        hit.trigger,
        !step.is_multiple_of(4),
    );
    if hit.trigger {
        draw_hit(ui.painter(), face.shrink(2.0), hit);
    }
    focus(ui, &cell, false, roles().legend);
    cell.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::Checkbox,
            cell.enabled(),
            hit.trigger,
            format!("{name}, step {}", step + 1),
        )
    });
    let hovered = cell.hovered();
    ui.ctx().accesskit_node_builder(cell.id, |node| {
        node.add_action(egui::accesskit::Action::Focus);
        if !hovered {
            node.set_description(hit_hint(name, step, source, hit));
        }
    });
    if hovered {
        cell.hover_hint(hit_hint(name, step, source, hit));
    }
}

fn hit_hint(name: &str, step: usize, source: usize, hit: DrumStep) -> String {
    let mut hint = format!("{name}, step {}.", step + 1);
    if source != step {
        hint.push_str(&format!(" Repeats step {}.", source + 1));
    }
    if hit.trigger {
        let accent = if hit.accent { " Accented." } else { "" };
        hint.push_str(&format!(" Velocity {}.{accent}", hit.velocity));
    }
    hint.push_str(" Click to toggle. Drag to paint. Shift-click to accent. Right-click to clear.");
    hint
}

fn draw_hit(painter: &egui::Painter, rect: Rect, hit: DrumStep) {
    let level = f32::from(hit.velocity) / f32::from(*pattern::VELOCITY_RANGE.end());
    let height = 5.0 + (rect.height() - 5.0) * level;
    let bar = rect.with_min_y((rect.bottom() - height).round());
    // The row overlay dims every cell past the end of the cycle once.
    painter.rect_filled(bar, 2.0, roles().coral);
    if hit.accent {
        let edge = bar.with_max_y(bar.top() + 3.0);
        painter.rect_filled(edge, 1.0, roles().legend);
    }
}
