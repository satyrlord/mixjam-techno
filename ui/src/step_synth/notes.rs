//! The pitch grid: 25 rows of the octave in view over the steps in view. A
//! tie draws as one joined bar, an accent as a bright top edge, and a slide
//! as a line to the next note. Notes outside the rows mark the grid's edge.
//! The grid turns clicks, keys, and drags into `pattern::NoteEdit`s.
use super::*;

/// The rows in view and where each one sits.
#[derive(Clone, Copy)]
struct Rows {
    top_note: i8,
    bottom_note: i8,
    /// The top of the grid's content.
    top: f32,
}

impl Rows {
    fn at(octave: i8, top: f32) -> Self {
        Self {
            top_note: ROWS + 12 * octave,
            bottom_note: -ROWS + 12 * octave,
            top,
        }
    }

    fn row_top(self, note: i8) -> f32 {
        self.top + f32::from(self.top_note - note) * ROW
    }

    fn contains(self, note: i8) -> bool {
        (self.bottom_note..=self.top_note).contains(&note)
    }
}

/// What the grid's keys asked for this frame.
#[derive(Default)]
struct GridKeys {
    toggle: bool,
    octave_change: i8,
    bar_change: i32,
}

pub(super) fn note_grid(
    ui: &mut egui::Ui,
    rect: Rect,
    state: &mut StepSynthState,
    view_bar: &mut usize,
    columns: Columns,
    editor: &mut Editor,
    available: bool,
) -> Option<i8> {
    let mut child = controls::clipped_top_down_child(ui, rect);
    form_style(&mut child);
    scroll_style(&mut child);
    const GRID: &str = "step-synth-notes";
    if std::mem::take(&mut editor.restore_pitch) {
        // Discard the previous scroll animation, even on an immediate Undo.
        let mut restored = egui::scroll_area::State::default();
        restored.offset.y = editor.pitch_offset.unwrap_or_default();
        restored.store(ui.ctx(), child.make_persistent_id(egui::Id::new(GRID)));
    }
    // Open on the notes: the octave nearest their middle, scrolled to it.
    let centre = editor.centre_on_notes(state);
    let mut keys = GridKeys::default();
    let scroll = egui::ScrollArea::vertical()
        .id_salt(GRID)
        .auto_shrink([false, false])
        .max_height(rect.height())
        .show(&mut child, |ui| {
            let frame = allocate_note_grid_frame(ui, rect.width(), editor.octave, columns, centre);
            let audition = pitch_gutter(ui, frame, state, available);
            show_note_grid_body(ui, frame, state, editor, &mut keys);
            audition
        });
    editor.pitch_offset = Some(scroll.state.offset.y);
    label_note_grid_scroll(ui, scroll.id);
    apply_grid_key_paging(&keys, editor, view_bar, columns);
    scroll.inner
}

#[derive(Clone, Copy)]
struct NoteGridFrame {
    content: Rect,
    rows: Rows,
    columns: Columns,
}

fn note_cell_id(grid_id: egui::Id, note: i8, step: usize) -> egui::Id {
    grid_id.with(("note", note, step))
}

fn note_cell_rect(columns: Columns, step: usize, y: f32) -> Rect {
    columns
        .span(step, step + 1, y + 1.0, y + 1.0 + CELL_HEIGHT)
        .shrink2(Vec2::new(1.0, 0.0))
}

fn show_note_grid_body(
    ui: &mut egui::Ui,
    frame: NoteGridFrame,
    state: &mut StepSynthState,
    editor: &mut Editor,
    keys: &mut GridKeys,
) {
    let cursor_id = ui.id().with("note-cursor");
    let (grid, mut cursor, reveal) = prepare_grid_focus(
        ui,
        frame,
        usize::from(state.length),
        editor,
        cursor_id,
        keys,
    );
    let painter = ui.painter().clone();
    let focus_state = GridFocus {
        grid: &grid,
        cursor: &mut cursor,
        reveal,
        toggle: keys.toggle,
    };
    let edit = show_grid_rows(ui, &painter, frame, state, focus_state);
    describe_pitch_grid(&grid, cursor, state);
    paint_notes(
        ui,
        &painter,
        frame.content,
        state,
        frame.rows,
        frame.columns,
        editor,
    );
    if grid.has_focus() {
        let (note, step) = cursor;
        let y = frame.rows.row_top(note);
        paint_step_cursor(ui, note_cell_rect(frame.columns, step, y));
    }
    apply_note_edit(edit, state, editor);
    ui.ctx()
        .data_mut(|data| data.insert_temp(cursor_id, cursor));
    editor.step = cursor.1;
}

fn allocate_note_grid_frame(
    ui: &mut egui::Ui,
    width: f32,
    octave: i8,
    columns: Columns,
    centre: Option<i8>,
) -> NoteGridFrame {
    let (content, _) = ui.allocate_exact_size(
        Vec2::new(width - 10.0, f32::from(2 * ROWS as u8 + 1) * ROW),
        Sense::hover(),
    );
    let rows = Rows::at(octave, content.top());
    if let Some(note) = centre {
        ui.scroll_to_rect(
            Rect::from_min_size(
                Pos2::new(content.left(), rows.row_top(note)),
                Vec2::new(content.width(), ROW),
            ),
            Some(egui::Align::Center),
        );
    }
    NoteGridFrame {
        content,
        rows,
        columns,
    }
}

fn prepare_grid_focus(
    ui: &mut egui::Ui,
    frame: NoteGridFrame,
    length: usize,
    editor: &Editor,
    cursor_id: egui::Id,
    keys: &mut GridKeys,
) -> (Response, (i8, usize), bool) {
    // The grid is one Tab stop. It holds keyboard focus and moves a
    // cursor among its cells, which stay pointer targets.
    let grid_id = ui.id();
    let cell_id = move |note: i8, step: usize| note_cell_id(grid_id, note, step);
    let mut cursor = load_grid_cursor(ui, cursor_id, editor, frame);
    let before = cursor;
    let cells = frame.content.with_min_x(frame.columns.left);
    let grid = ui.interact(cells, ui.id().with("pitch-grid"), Sense::FOCUSABLE);
    // Assistive technology can focus any cell directly.
    let requested = accesskit_focus_target(ui, frame.rows, frame.columns, &cell_id);
    if let Some(target) = requested {
        cursor = target;
        grid.request_focus();
    }
    if grid.has_focus() {
        *keys = grid_keys(ui, &grid, frame.rows, frame.columns, length, &mut cursor);
    }
    let reveal = compute_cursor_reveal(requested.is_some(), &grid, cursor != before);
    (grid, cursor, reveal)
}

fn load_grid_cursor(
    ui: &egui::Ui,
    cursor_id: egui::Id,
    editor: &Editor,
    frame: NoteGridFrame,
) -> (i8, usize) {
    let mut cursor = ui
        .ctx()
        .data(|data| data.get_temp::<(i8, usize)>(cursor_id))
        .unwrap_or((12 * editor.octave, frame.columns.first));
    cursor.1 = editor.step;
    cursor.0 = cursor.0.clamp(frame.rows.bottom_note, frame.rows.top_note);
    cursor.1 = cursor.1.clamp(frame.columns.first, frame.columns.last());
    cursor
}

fn compute_cursor_reveal(requested: bool, grid: &Response, moved: bool) -> bool {
    if requested {
        return true;
    }
    grid.has_focus() && (moved || grid.gained_focus())
}

fn describe_pitch_grid(grid: &Response, cursor: (i8, usize), state: &StepSynthState) {
    grid.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Other,
            true,
            format!("Pitch grid: step {}, {}", cursor.1 + 1, semitones(cursor.0)),
        )
    });
    grid.ctx.accesskit_node_builder(grid.id, |node| {
        node.set_description(pitch_description(
            cursor.0,
            state.scale.contains(state.root, cursor.0),
            synth_octave(state),
        ));
    });
}

struct GridFocus<'a> {
    grid: &'a Response,
    cursor: &'a mut (i8, usize),
    reveal: bool,
    toggle: bool,
}

#[derive(Clone, Copy)]
struct TiePointer {
    held: bool,
    reset: bool,
    pointer: Option<Pos2>,
}

fn read_tie_pointer(ui: &egui::Ui) -> TiePointer {
    ui.input(|input| {
        use egui::PointerButton::Primary;
        let reset = input.key_pressed(egui::Key::Escape) || input.pointer.button_pressed(Primary);
        let active = input.pointer.primary_down() || input.pointer.button_released(Primary);
        let pointer = if active {
            input.pointer.latest_pos()
        } else {
            None
        };
        TiePointer {
            held: input.pointer.primary_down(),
            reset,
            pointer,
        }
    })
}

fn take_active_tie(
    ui: &mut egui::Ui,
    drag_id: egui::Id,
    reset: bool,
) -> Option<(usize, Vec<Step>)> {
    let previous = ui.data_mut(|data| data.remove_temp::<(usize, Vec<Step>)>(drag_id));
    if reset { None } else { previous }
}

fn finish_tie_drag(
    ui: &mut egui::Ui,
    drag_id: egui::Id,
    tying: Option<(usize, Vec<Step>)>,
    tie_ptr: TiePointer,
    columns: Columns,
    edit: &mut Option<pattern::NoteEdit>,
) {
    let Some((head, snapshot)) = tying else {
        return;
    };
    if tie_ptr.held {
        ui.data_mut(|data| data.insert_temp(drag_id, (head, snapshot.clone())));
    }
    *edit = tie_ptr.pointer.map(|pointer| pattern::NoteEdit::Tie {
        snapshot,
        head,
        end: columns.at(pointer.x).max(head),
    });
}

fn show_grid_rows(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    frame: NoteGridFrame,
    state: &StepSynthState,
    focus_state: GridFocus<'_>,
) -> Option<pattern::NoteEdit> {
    let covers = pattern::covers(&state.steps);
    let modifiers = ui.input(|input| input.modifiers);
    let drag_id = ui.id().with("tie-drag");
    let tie_ptr = read_tie_pointer(ui);
    let mut tying = take_active_tie(ui, drag_id, tie_ptr.reset);
    let mut edit = None;
    let grid_id = ui.id();
    let cell_id = move |note: i8, step: usize| note_cell_id(grid_id, note, step);
    let mut cell_ctx = NoteCellCtx {
        painter,
        steps: &state.steps,
        columns: frame.columns,
        grid: focus_state.grid,
        cursor: focus_state.cursor,
        reveal: focus_state.reveal,
        modifiers,
        toggle: focus_state.toggle,
        tying: &mut tying,
        edit: &mut edit,
        cell_id: &cell_id,
    };
    for note in (frame.rows.bottom_note..=frame.rows.top_note).rev() {
        let y = frame.rows.row_top(note);
        let in_scale = state.scale.contains(state.root, note);
        for (step, cover) in covers
            .iter()
            .enumerate()
            .take(frame.columns.end())
            .skip(frame.columns.first)
        {
            note_cell(
                ui,
                NoteRowPos {
                    note,
                    step,
                    y,
                    in_scale,
                    synth_octave: synth_octave(state),
                },
                *cover,
                &mut cell_ctx,
            );
        }
    }
    finish_tie_drag(ui, drag_id, tying, tie_ptr, frame.columns, &mut edit);
    edit
}

fn apply_note_edit(
    edit: Option<pattern::NoteEdit>,
    state: &mut StepSynthState,
    editor: &mut Editor,
) {
    let Some(edit) = edit else {
        return;
    };
    editor.edit(match edit {
        pattern::NoteEdit::Tie { .. } => "the tie edit",
        pattern::NoteEdit::Slide(_) => "the slide edit",
        pattern::NoteEdit::Accent(_) => "the accent edit",
        _ => "the note edit",
    });
    edit.apply(state);
}

fn label_note_grid_scroll(ui: &egui::Ui, scroll_id: egui::Id) {
    // egui leaves the scroll bar unnamed; its vertical bar's id is the
    // area's id with axis 1.
    ui.ctx()
        .accesskit_node_builder(scroll_id.with(1_usize), |node| {
            node.set_label("Pitch grid scroll bar")
        });
    // Its drag surface is a Tab stop too, while the rows overflow.
    let surface = scroll_id.with("area");
    if ui
        .ctx()
        .read_response(surface)
        .is_some_and(|response| response.sense.is_focusable())
    {
        ui.ctx().accesskit_node_builder(surface, |node| {
            node.set_role(egui::accesskit::Role::ScrollView);
            node.set_label("Pitch grid drag to scroll");
        });
    }
}

fn apply_grid_key_paging(
    keys: &GridKeys,
    editor: &mut Editor,
    view_bar: &mut usize,
    columns: Columns,
) {
    if keys.octave_change != 0 {
        editor.octave =
            (editor.octave + keys.octave_change).clamp(*OCTAVES.start(), *OCTAVES.end());
    }
    if keys.bar_change != 0 {
        // Only a move to another page changes the bar in view: the bar that
        // Copy to and Clear bar act on does not change out of sight.
        let bars = columns.bars();
        let bar = (*view_bar as i32 + keys.bar_change * bars as i32)
            .clamp(0, pattern::BARS as i32 - 1) as usize;
        if bar / bars != *view_bar / bars {
            *view_bar = bar;
            editor.step = Columns::clamp_step_to_page(bars, bar, editor.step);
        }
    }
}

#[derive(Clone, Copy)]
struct NoteRowPos {
    note: i8,
    step: usize,
    y: f32,
    in_scale: bool,
    synth_octave: Option<i8>,
}

struct NoteCellCtx<'a, F> {
    painter: &'a egui::Painter,
    steps: &'a [Step],
    columns: Columns,
    grid: &'a Response,
    cursor: &'a mut (i8, usize),
    reveal: bool,
    modifiers: egui::Modifiers,
    toggle: bool,
    tying: &'a mut Option<(usize, Vec<Step>)>,
    edit: &'a mut Option<pattern::NoteEdit>,
    cell_id: &'a F,
}

fn accesskit_focus_target(
    ui: &egui::Ui,
    rows: Rows,
    columns: Columns,
    cell_id: &impl Fn(i8, usize) -> egui::Id,
) -> Option<(i8, usize)> {
    ui.input(|input| {
        use egui::accesskit::Action;
        let any = input.events.iter().any(|event| {
            matches!(event, egui::Event::AccessKitActionRequest(request)
                if request.action == Action::Focus)
        });
        any.then(|| {
            (rows.bottom_note..=rows.top_note)
                .flat_map(|note| (columns.first..columns.end()).map(move |step| (note, step)))
                .find(|(note, step)| {
                    input.has_accesskit_action_request(cell_id(*note, *step), Action::Focus)
                })
        })
        .flatten()
    })
}

fn note_cell<F: Fn(i8, usize) -> egui::Id>(
    ui: &mut egui::Ui,
    pos: NoteRowPos,
    cover: Option<(usize, i8)>,
    ctx: &mut NoteCellCtx<'_, F>,
) {
    let cell = note_cell_rect(ctx.columns, pos.step, pos.y);
    let held = matching_held_note(cover, pos.note);
    let response = ui.interact(
        cell,
        (ctx.cell_id)(pos.note, pos.step),
        Sense::CLICK | Sense::DRAG,
    );
    if response.clicked() {
        *ctx.cursor = (pos.note, pos.step);
        ctx.grid.request_focus();
    }
    let current = ctx.grid.has_focus() && *ctx.cursor == (pos.note, pos.step);
    paint_note_cell_box(
        ctx.painter,
        cell,
        response.hovered(),
        held.is_some(),
        pos.in_scale,
    );
    describe_note_cell(ui, &response, pos, held.is_some());
    focus(ui, &response, false, roles().legend);
    if *ctx.cursor == (pos.note, pos.step) && ctx.reveal {
        ui.scroll_to_rect(cell, None);
    }
    maybe_start_tie_drag(ui, &response, ctx.steps, held, pos.step, ctx.tying);
    let response = with_note_hover_hint(response, pos);
    if is_note_cell_activated(ui, &response, current, ctx.toggle) {
        *ctx.edit = Some(note_click_edit(held, ctx.modifiers, pos));
    }
}

fn matching_held_note(cover: Option<(usize, i8)>, note: i8) -> Option<(usize, i8)> {
    let pair = cover?;
    (pair.1 == note).then_some(pair)
}

pub(super) fn paint_note_cell_box(
    painter: &egui::Painter,
    cell: Rect,
    hovered: bool,
    is_held: bool,
    in_scale: bool,
) {
    let fill = if hovered && !is_held {
        roles().cell_hover
    } else if in_scale {
        roles().face
    } else {
        roles().cell_alternate
    };
    painter.rect_filled(cell, 2.0, fill);
    painter.rect_stroke(
        cell,
        2.0,
        Stroke::new(1.0_f32, roles().cell_edge),
        egui::StrokeKind::Inside,
    );
}

fn describe_note_cell(ui: &egui::Ui, response: &Response, pos: NoteRowPos, is_held: bool) {
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::Checkbox,
            response.enabled(),
            is_held,
            format!("Step {}, {}", pos.step + 1, semitones(pos.note)),
        )
    });
    ui.ctx().accesskit_node_builder(response.id, move |node| {
        node.add_action(egui::accesskit::Action::Focus);
        node.set_description(pitch_description(pos.note, pos.in_scale, pos.synth_octave));
    });
}

fn pitch_description(note: i8, in_scale: bool, octave: Option<i8>) -> String {
    let scale = if in_scale { "in scale" } else { "not in scale" };
    let name = pattern::ROOTS[note.rem_euclid(12) as usize];
    match octave {
        Some(octave) => format!(
            "Relative note {name}, {scale}. Sounds {}.",
            synth_pitch(octave, note)
        ),
        None => format!("Note {name}, {scale}."),
    }
}

fn maybe_start_tie_drag(
    ui: &egui::Ui,
    response: &Response,
    steps: &[Step],
    held: Option<(usize, i8)>,
    step: usize,
    tying: &mut Option<(usize, Vec<Step>)>,
) {
    // A drag that starts on a note's last step ties it on.
    if tying.is_none()
        && controls::primary_drag_start(ui, response).is_some()
        && let Some((head, _)) = held
        && pattern::note_end(steps, head) == step
    {
        *tying = Some((head, steps.to_vec()));
    }
}

fn with_note_hover_hint(response: Response, pos: NoteRowPos) -> Response {
    if response.hovered() {
        response.hover_hint(format!("Step {}, {}", pos.step + 1, semitones(pos.note)))
    } else {
        response
    }
}

fn is_note_cell_activated(ui: &egui::Ui, response: &Response, current: bool, toggle: bool) -> bool {
    controls::primary_clicked(ui, response) || (current && toggle)
}

fn note_click_edit(
    held: Option<(usize, i8)>,
    modifiers: egui::Modifiers,
    pos: NoteRowPos,
) -> pattern::NoteEdit {
    match held {
        Some((head, _)) if modifiers.alt => pattern::NoteEdit::Slide(head),
        Some((head, _)) if modifiers.shift => pattern::NoteEdit::Accent(head),
        Some((head, _)) => pattern::NoteEdit::Clear(head),
        None => pattern::NoteEdit::Place {
            step: pos.step,
            note: pos.note,
        },
    }
}

/// A pitch as its accessible name says it, such as "+1 semitone".
fn semitones(note: i8) -> String {
    if note.abs() == 1 {
        format!("{note:+} semitone")
    } else {
        format!("{note:+} semitones")
    }
}

/// Read the focused grid's keys: arrows, Home, and End move the cursor,
/// Page Up and Page Down the octave, Ctrl with Left or Right the bar page,
/// and Space or Enter puts or clears the note. End goes to the last step in
/// view that plays, inside `length`.
fn grid_keys(
    ui: &mut egui::Ui,
    grid: &Response,
    rows: Rows,
    columns: Columns,
    length: usize,
    cursor: &mut (i8, usize),
) -> GridKeys {
    lock_arrows(ui, grid);
    let last = columns.last();
    let last_played = last.min(length.saturating_sub(1)).max(columns.first);
    ui.input_mut(|input| {
        apply_grid_cursor_keys(input, rows, columns, last_played, cursor);
        read_grid_command_keys(input)
    })
}

fn apply_grid_cursor_keys(
    input: &mut egui::InputState,
    rows: Rows,
    columns: Columns,
    last_played: usize,
    cursor: &mut (i8, usize),
) {
    let last = columns.last();
    pitch_keys(input, rows, &mut cursor.0);
    if input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft) {
        cursor.1 = cursor.1.saturating_sub(1).max(columns.first);
    }
    if input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight) {
        cursor.1 = (cursor.1 + 1).min(last);
    }
    if input.consume_key(egui::Modifiers::NONE, egui::Key::Home) {
        cursor.1 = columns.first;
    }
    if input.consume_key(egui::Modifiers::NONE, egui::Key::End) {
        cursor.1 = last_played;
    }
}

fn read_grid_command_keys(input: &mut egui::InputState) -> GridKeys {
    let mut keys = GridKeys::default();
    if input.consume_key(egui::Modifiers::NONE, egui::Key::PageUp) {
        keys.octave_change = 1;
    }
    if input.consume_key(egui::Modifiers::NONE, egui::Key::PageDown) {
        keys.octave_change = -1;
    }
    keys.toggle = input.consume_key(egui::Modifiers::NONE, egui::Key::Enter)
        | input.consume_key(egui::Modifiers::NONE, egui::Key::Space);
    if input.consume_key(egui::Modifiers::COMMAND, egui::Key::ArrowLeft) {
        keys.bar_change = -1;
    }
    if input.consume_key(egui::Modifiers::COMMAND, egui::Key::ArrowRight) {
        keys.bar_change = 1;
    }
    keys
}

fn pitch_keys(input: &mut egui::InputState, rows: Rows, note: &mut i8) -> bool {
    let up = input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp);
    let down = input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown);
    if up {
        *note = (*note + 1).min(rows.top_note);
    }
    if down {
        *note = (*note - 1).max(rows.bottom_note);
    }
    up || down
}

/// One pitch accepts Tab. Up and Down move focus between the buttons
/// without moving the note cursor or changing the selected steps.
fn gutter_tab_stop(ui: &egui::Ui, rows: Rows) -> i8 {
    let focused = ui.memory(|memory| memory.focused());
    let Some(mut note) =
        (rows.bottom_note..=rows.top_note).find(|&note| Some(ui.id().with(note)) == focused)
    else {
        return rows.top_note - ROWS;
    };
    if ui.is_enabled() && ui.input_mut(|input| pitch_keys(input, rows, &mut note)) {
        ui.memory_mut(|memory| {
            memory.request_focus(ui.id().with(note));
            memory.move_focus(egui::FocusDirection::None);
        });
    }
    note
}

fn pitch_gutter(
    ui: &mut egui::Ui,
    frame: NoteGridFrame,
    state: &StepSynthState,
    available: bool,
) -> Option<i8> {
    let bounds = frame.content.with_max_x(frame.columns.left);
    let mut gutter = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("pitch-gutter")
            .max_rect(bounds),
    );
    if !available {
        gutter.disable();
    }
    let rows = frame.rows;
    let tab_stop = gutter_tab_stop(&gutter, rows);
    let mut audition = None;
    for note in (rows.bottom_note..=rows.top_note).rev() {
        let y = rows.row_top(note);
        let rect = bounds.with_min_y(y).with_max_y(y + ROW);
        let in_scale = state.scale.contains(state.root, note);
        row_label(
            ui.painter(),
            bounds.left(),
            y,
            note,
            in_scale,
            synth_octave(state),
        );
        if audition_button(&gutter, rect, note, note == tab_stop, synth_octave(state)) {
            audition = Some(note);
        }
    }
    audition
}

fn audition_button(
    ui: &egui::Ui,
    rect: Rect,
    note: i8,
    tab_stop: bool,
    octave: Option<i8>,
) -> bool {
    let sense = if tab_stop {
        Sense::click()
    } else {
        Sense::CLICK
    };
    let response = ui.interact(rect, ui.id().with(note), sense);
    let name = format!("Audition {}", semitones(note));
    named(&response, egui::WidgetType::Button, &name);
    if !response.enabled() {
        response.disabled_hint(NO_SOURCE);
        return false;
    }
    let id = response.id;
    let focus_action = egui::accesskit::Action::Focus;
    ui.ctx()
        .accesskit_node_builder(id, |node| node.add_action(focus_action));
    let clicked = controls::primary_clicked(ui, &response);
    if clicked || ui.input(|input| input.has_accesskit_action_request(id, focus_action)) {
        response.request_focus();
    }
    controls::reveal_focus(ui, &response);
    focus(ui, &response, response.has_focus(), roles().legend);
    let pitch = octave.map_or_else(
        || "this pitch".to_owned(),
        |octave| synth_pitch(octave, note),
    );
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .hover_hint(format!(
            "Play {pitch}. Use Up or Down to choose a pitch and Space or Enter to hear it."
        ));
    clicked
}

fn synth_octave(state: &StepSynthState) -> Option<i8> {
    (state.source_mode == pattern::SourceMode::Synth).then_some(state.osc_octave)
}

/// The oscillator starts at C2. The pattern's relative names start at A.
pub(super) fn synth_pitch(octave: i8, offset: i8) -> String {
    let octave = i16::from(octave);
    let offset = i16::from(offset);
    // C-1 (8.18 Hz) is the lowest semitone above the render floor.
    if 12 * octave + offset < -36 {
        return "8 Hz".to_owned();
    }
    let name = pattern::ROOTS[(offset + 3).rem_euclid(12) as usize];
    format!("{name}{}", 2 + octave + offset.div_euclid(12))
}

/// A row's pitch in the gutter. The source pitch, 0, is in the board's
/// accent, with a tick at the gutter's edge.
fn row_label(
    painter: &egui::Painter,
    left: f32,
    y: f32,
    note: i8,
    in_scale: bool,
    octave: Option<i8>,
) {
    let accent = if theme::hardware() {
        theme::HARDWARE_LIT
    } else {
        controls::Palette::Olive.accent()
    };
    if let Some(octave) = octave {
        painter.text(
            Pos2::new(left + 8.0, y + ROW / 2.0),
            Align2::LEFT_CENTER,
            synth_pitch(octave, note),
            FontId::proportional(11.0),
            if note == 0 { accent } else { roles().muted },
        );
    }
    if !in_scale {
        painter.circle_stroke(
            Pos2::new(left + GUTTER - 44.0, y + ROW / 2.0),
            2.0,
            Stroke::new(1.0_f32, roles().muted),
        );
    }
    painter.text(
        Pos2::new(left + GUTTER - 8.0, y + ROW / 2.0),
        Align2::RIGHT_CENTER,
        if note == 0 {
            "0".into()
        } else {
            format!("{note:+}")
        },
        FontId::proportional(12.0),
        if note == 0 {
            accent
        } else if in_scale {
            roles().legend
        } else {
            roles().legend.gamma_multiply(0.6)
        },
    );
    if note == 0 {
        painter.rect_filled(
            Rect::from_min_size(
                Pos2::new(left + GUTTER - 3.0, y + 2.0),
                Vec2::new(2.0, CELL_HEIGHT - 2.0),
            ),
            1.0,
            accent,
        );
    }
}

fn hidden_note_marker(bar: Rect, viewport: Rect) -> Option<Rect> {
    if !viewport.is_positive() || viewport.height() < 4.0 || !bar.is_positive() {
        return None;
    }
    let edge = if bar.bottom() <= viewport.top() {
        viewport.top()
    } else if bar.top() >= viewport.bottom() {
        viewport.bottom() - 4.0
    } else {
        return None;
    };
    let inset = 4.0_f32.min(bar.width() * 0.25);
    Some(Rect::from_min_max(
        Pos2::new(bar.left() + inset, edge),
        Pos2::new(bar.right() - inset, edge + 4.0),
    ))
}

fn paint_note_bar(
    painter: &egui::Painter,
    state: &StepSynthState,
    rows: Rows,
    columns: Columns,
    head: usize,
    note: i8,
    bar: Rect,
) {
    let step = &state.steps[head];
    let end = pattern::note_end(&state.steps, head);
    let length = usize::from(state.length);
    let color = if head >= length {
        roles().coral.gamma_multiply(0.45)
    } else {
        roles().coral
    };
    painter.rect_filled(bar, 3.0, color);
    painter.rect_stroke(
        bar,
        3.0,
        Stroke::new(1.0_f32, roles().coral.lerp_to_gamma(roles().legend, 0.4)),
        egui::StrokeKind::Inside,
    );
    if step.accent {
        painter.rect_filled(
            Rect::from_min_size(bar.min, Vec2::new(bar.width(), 3.0)),
            egui::CornerRadius {
                nw: 3,
                ne: 3,
                sw: 0,
                se: 0,
            },
            roles().legend,
        );
    }
    if !state.scale.contains(state.root, note) && columns.contains(head) {
        // An off-scale note keeps its cell, with a notched corner.
        let corner = bar.right_top();
        painter.add(egui::Shape::convex_polygon(
            vec![
                corner + Vec2::new(-6.0, 1.0),
                corner + Vec2::new(-1.0, 1.0),
                corner + Vec2::new(-1.0, 6.0),
            ],
            roles().ink,
            Stroke::NONE,
        ));
    }
    if step.slide
        && let Some(Step {
            trig: Trig::Note(next),
            ..
        }) = state.steps.get(end + 1)
        && columns.contains(end + 1)
        && rows.contains(*next)
    {
        let y = rows.row_top(note);
        let from = Pos2::new(bar.right() - 4.0, y + 1.0 + CELL_HEIGHT / 2.0);
        let to = Pos2::new(
            columns.x(end + 1) + 4.0,
            rows.row_top(*next) + 1.0 + CELL_HEIGHT / 2.0,
        );
        painter.line_segment([from, to], Stroke::new(2.5_f32, roles().legend));
    }
}

pub(super) fn paint_note_overlays(
    painter: &egui::Painter,
    content: Rect,
    length: usize,
    columns: Columns,
    editor: &Editor,
) {
    // Steps past the length are dimmed.
    if length < columns.end() {
        let from = length.max(columns.first);
        painter.rect_filled(
            columns.span(from, columns.end(), content.top(), content.bottom()),
            0.0,
            roles().ink.gamma_multiply(0.35),
        );
        if columns.contains(length) || length == columns.end() {
            let x = columns.x(length);
            painter.line_segment(
                [Pos2::new(x, content.top()), Pos2::new(x, content.bottom())],
                Stroke::new(2.0_f32, roles().coral),
            );
        }
    }
    if let Some((from, to)) = editor.selection {
        let from = from.max(columns.first);
        let to = (to + 1).min(columns.end());
        if from < to {
            let tint = if theme::hardware() {
                theme::HARDWARE_LIT.gamma_multiply(0.14)
            } else {
                controls::Palette::Olive.accent().gamma_multiply(0.12)
            };
            painter.rect_filled(
                columns.span(from, to, content.top(), content.bottom()),
                0.0,
                tint,
            );
        }
    }
}

/// Bar and beat lines, then the notes over the cells, the dimmed steps past
/// the length, and the selection.
fn paint_notes(
    ui: &egui::Ui,
    painter: &egui::Painter,
    content: Rect,
    state: &StepSynthState,
    rows: Rows,
    columns: Columns,
    editor: &Editor,
) {
    for step in (columns.first..=columns.end()).step_by(4) {
        let x = columns.x(step);
        painter.line_segment(
            [Pos2::new(x, content.top()), Pos2::new(x, content.bottom())],
            Stroke::new(
                if step % BAR == 0 { 1.5 } else { 1.0_f32 },
                roles().grid_line,
            ),
        );
    }
    for (head, step) in state.steps.iter().enumerate() {
        let Trig::Note(note) = step.trig else {
            continue;
        };
        let end = pattern::note_end(&state.steps, head);
        if end < columns.first || head >= columns.end() {
            continue;
        }
        let y = rows.row_top(note);
        let bar = columns
            .span(
                head.max(columns.first),
                (end + 1).min(columns.end()),
                y + 1.0,
                y + 1.0 + CELL_HEIGHT,
            )
            .shrink2(Vec2::new(1.0, 0.0));
        if let Some(marker) = hidden_note_marker(bar, content.intersect(ui.clip_rect())) {
            painter.rect_filled(marker, 1.0, roles().coral);
        }
        // A slide can cross the viewport even when its start is hidden.
        if rows.contains(note) {
            paint_note_bar(painter, state, rows, columns, head, note, bar);
        }
    }
    paint_note_overlays(painter, content, usize::from(state.length), columns, editor);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synth_pitch_respects_the_oscillator_floor() {
        assert_eq!(synth_pitch(0, 0), "C2");
        assert_eq!(synth_pitch(0, -1), "B1");
        assert_eq!(synth_pitch(0, -36), "C-1");
        assert_eq!(synth_pitch(-2, -12), "C-1");
        assert_eq!(synth_pitch(-2, -13), "8 Hz");
        assert_eq!(synth_pitch(0, -48), "8 Hz");
        assert_eq!(synth_pitch(2, 48), "C8");
    }

    #[test]
    fn hidden_note_marker_ignores_empty_viewports_and_clamps_narrow_bars() {
        let bar = Rect::from_min_size(Pos2::new(10.0, 0.0), Vec2::new(20.0, 14.0));
        assert_eq!(hidden_note_marker(bar, Rect::NOTHING), None);
        let thin_viewport = Rect::from_min_size(Pos2::new(0.0, 40.0), Vec2::new(100.0, 2.0));
        assert_eq!(hidden_note_marker(bar, thin_viewport), None);

        let viewport = Rect::from_min_size(Pos2::new(0.0, 40.0), Vec2::new(100.0, 80.0));
        let narrow_bar = Rect::from_min_size(Pos2::new(10.0, 0.0), Vec2::new(6.0, 14.0));
        let marker = hidden_note_marker(narrow_bar, viewport).expect("marker above viewport");
        assert!(marker.is_positive(), "{marker:?}");
        assert!(marker.left() > narrow_bar.left() && marker.right() < narrow_bar.right());
        assert_eq!(marker.top(), viewport.top());
        assert_eq!(marker.height(), 4.0);
    }
}
