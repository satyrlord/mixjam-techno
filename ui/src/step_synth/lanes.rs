//! Flag rows and numeric values share one editing path for notes and drums.
//! A pointer gesture is one edit, even across a selection or repeated cycle.
use super::*;
use pattern::{Lane, LaneTarget};

#[path = "lanes/paint.rs"]
mod paint;
#[path = "lanes/picker.rs"]
mod picker;

pub(super) fn value_lanes(
    ui: &mut egui::Ui,
    rect: Rect,
    state: &mut StepSynthState,
    columns: Columns,
    editor: &mut Editor,
) {
    let drums = state.active_drums().is_some();
    let regular = if drums { 70.0 } else { LANES_HEIGHT };
    let flag = if rect.height() < regular { 18.0 } else { 22.0 };
    let heading = rect.with_max_x(columns.left - 11.0);
    let accent = heading.with_max_y(rect.top() + flag);
    let reseed = editor.lane == Lane::Probability;
    let mut top = rect.top();
    for lane in [Lane::Accent, Lane::Slide] {
        if lane == Lane::Slide && drums {
            break;
        }
        let label = heading.with_min_y(top).with_max_y(top + flag);
        picker::flag_label(ui, label, lane, reseed);
        LaneRow::new(label, columns, lane, editor).show(ui, state, editor);
        top = label.bottom() + 2.0;
    }
    let numeric = heading.with_min_y(top);
    picker::show(ui, numeric, accent, state, editor);
    LaneRow::new(numeric, columns, editor.lane, editor).show(ui, state, editor);
}

struct LaneRow {
    bounds: Rect,
    columns: Columns,
    target: LaneTarget,
}

impl LaneRow {
    fn new(label: Rect, columns: Columns, lane: Lane, editor: &Editor) -> Self {
        Self {
            bounds: columns.span(columns.first, columns.end(), label.top(), label.bottom()),
            columns,
            target: LaneTarget {
                lane,
                voice: editor.drum_voice,
                selection: editor.selection,
            },
        }
    }

    fn show(&self, ui: &mut egui::Ui, state: &mut StepSynthState, editor: &mut Editor) {
        controls::well(ui, self.bounds);
        let lane = self.target.lane;
        let id = ui.id().with(("lane", lane.label()));
        let response = ui.interact(self.bounds, id, Sense::focusable_noninteractive());
        let keys = self.keyboard(ui, &response, state, &mut editor.step);
        if self.cells(ui, &response, state, editor) || keys {
            editor.edit(edit_name(lane));
        }
        self.describe(ui, &response, state, editor.step);
        self.paint(ui, state, editor, response.has_focus());
        focus(ui, &response, response.has_focus(), roles().legend);
    }

    fn keyboard(
        &self,
        ui: &mut egui::Ui,
        response: &Response,
        state: &mut StepSynthState,
        step: &mut usize,
    ) -> bool {
        if !controls::control_allows_input(ui, response) {
            return false;
        }
        if response.has_focus() {
            step_keys(ui, response, self.columns, self.target.length(state), step);
        }
        let current = self.target.value(state, *step);
        lane_draft(ui, response, self.target.lane, current)
            .is_some_and(|next| self.target.set(state, *step, Some(current), next))
    }

    fn describe(&self, ui: &egui::Ui, response: &Response, state: &StepSynthState, step: usize) {
        let lane = self.target.lane;
        describe_control(
            response,
            lane,
            response.enabled(),
            self.target.value(state, step),
            || format!("{} lane", lane.label()),
        );
        if self.target.mixed(state) {
            ui.painter().circle_filled(
                self.bounds.left_center() - Vec2::new(6.0, 0.0),
                3.0,
                roles().coral,
            );
            ui.ctx().accesskit_node_builder(response.id, |node| {
                node.set_description("Mixed values in the selected steps.")
            });
        }
    }

    fn cells(
        &self,
        ui: &mut egui::Ui,
        response: &Response,
        state: &mut StepSynthState,
        editor: &mut Editor,
    ) -> bool {
        let mut active = None;
        let mut changed = false;
        let row = self.bounds;
        for i in self.columns.first..self.columns.end() {
            let rect = self.columns.span(i, i + 1, row.top(), row.bottom());
            let cell = ui.interact(rect, response.id.with(i), Sense::CLICK | Sense::DRAG);
            focus_cell(ui, &cell, response, i, editor);
            if controls::primary_down_on(ui, &cell) || controls::primary_drag_or_stop(ui, &cell) {
                if let Some(position) = controls::drag_position(ui, &cell) {
                    active = Some((Some(position), i));
                }
            } else if controls::primary_clicked(ui, &cell) {
                active = Some((cell.interact_pointer_pos(), i));
            }
            changed |= self.cell_request(ui, cell, i, state);
        }
        self.pointer(ui, response.id, active, state, editor) || changed
    }

    fn cell_request(
        &self,
        ui: &egui::Ui,
        cell: Response,
        i: usize,
        state: &mut StepSynthState,
    ) -> bool {
        let lane = self.target.lane;
        let enabled = controls::control_allows_input(ui, &cell) && self.target.enabled(state, i);
        let mut changed = false;
        if !lane.is_flag() && enabled {
            let current = self.target.value(state, i);
            let next = read_numeric(ui, cell.id, lane, current);
            changed = next != current && self.target.set(state, i, Some(current), next);
        }
        let value = self.target.value(state, i);
        describe_control(&cell, lane, enabled, value, || {
            format!("{}, step {}", lane.label(), i + 1)
        });
        cell_hint(cell, lane, enabled, value);
        changed
    }
}

fn focus_cell(ui: &egui::Ui, cell: &Response, row: &Response, step: usize, editor: &mut Editor) {
    if !cell.enabled() {
        return;
    }
    let focus = egui::accesskit::Action::Focus;
    ui.ctx()
        .accesskit_node_builder(cell.id, |node| node.add_action(focus));
    if ui.input(|input| input.has_accesskit_action_request(cell.id, focus)) {
        editor.step = step;
        row.request_focus();
    } else if cell.clicked() || controls::primary_drag_start(ui, cell).is_some() {
        row.request_focus();
    }
}

fn edit_name(lane: Lane) -> &'static str {
    match lane {
        Lane::Accent => "the accent edit",
        Lane::Slide => "the slide edit",
        Lane::Velocity => "the velocity edit",
        Lane::Probability => "the probability edit",
        Lane::MicroTiming => "the micro-timing edit",
        Lane::Flam => "the flam edit",
        Lane::Roll => "the roll edit",
        Lane::FilterMod => "the filter mod edit",
    }
}

fn lane_hint(lane: Lane) -> &'static str {
    match lane {
        Lane::Accent => "Click to accent a hit or note. Drag to paint several steps.",
        Lane::Slide => "Click to slide into the next note. Drag to paint several steps.",
        Lane::Velocity => "Set the level of a note or hit.",
        Lane::Probability => "Set the chance that a note or hit plays.",
        Lane::MicroTiming => "Move a note or hit up to half a step early or late.",
        Lane::Flam => "Add up to three closely spaced hits.",
        Lane::Roll => "Play up to eight hits in one step, including the first hit.",
        Lane::FilterMod => "Set filter cutoff on each step. In Drums this affects the whole kit.",
    }
}

fn cell_hint(cell: Response, lane: Lane, enabled: bool, value: i32) {
    if lane.is_flag() {
        cell.hover_hint(lane_hint(lane));
    } else if enabled {
        let count = if lane == Lane::Roll && value > 0 {
            " The count includes the first hit."
        } else {
            ""
        };
        cell.hover_hint(format!(
            "{} {}.{count} Drag to edit. Shift-drag to give selected steps the same value.",
            lane.label(),
            value_text(lane, value),
        ));
    } else {
        cell.hover_hint("Add a note or hit to edit this value.");
    }
}

fn value_text(lane: Lane, value: i32) -> String {
    match lane {
        Lane::Flam | Lane::Roll if value == 0 => "off".to_owned(),
        Lane::Flam => format!("F{value}"),
        Lane::Roll => format!("R{}", value + 1),
        Lane::MicroTiming => format!("{value:+}% of a step"),
        Lane::FilterMod => format!("{value:+}%"),
        _ => format!("{value}%"),
    }
}

fn describe_control(
    control: &Response,
    lane: Lane,
    enabled: bool,
    value: i32,
    label: impl Fn() -> String,
) {
    if lane.is_flag() {
        control.widget_info(|| {
            egui::WidgetInfo::selected(egui::WidgetType::Checkbox, enabled, value != 0, label())
        });
        return;
    }
    control.widget_info(|| egui::WidgetInfo::slider(enabled, f64::from(value), label()));
    controls::numeric_accesskit_range(control, value, lane.range(), 1.0, enabled);
}

fn read_numeric(ui: &egui::Ui, id: egui::Id, lane: Lane, mut value: i32) -> i32 {
    use controls::NumericAction;
    let range = lane.range();
    let clamp = |n: i32| n.clamp(*range.start(), *range.end());
    ui.input(|input| {
        for action in controls::numeric_actions(input, id) {
            value = clamp(match action {
                NumericAction::Set(n) => n.round() as i32,
                NumericAction::Increment => value + 1,
                NumericAction::Decrement => value - 1,
            });
        }
    });
    clamp(value)
}

/// The lane's value after this frame's keys and assistive requests: Up and
/// Down step it, and Space, Enter, or a click toggles a flag.
fn lane_draft(ui: &mut egui::Ui, response: &Response, lane: Lane, current: i32) -> Option<i32> {
    let mut draft = current;
    if response.has_focus() {
        ui.input_mut(|input| apply_lane_key_draft(input, lane, current, &mut draft));
    }
    if lane.is_flag()
        && ui.input(|input| {
            input.has_accesskit_action_request(response.id, egui::accesskit::Action::Click)
        })
    {
        return Some(i32::from(current == 0));
    }
    let next = read_numeric(ui, response.id, lane, draft);
    // Up sets a flag across a mixed selection even when the focused
    // note already has the flag. Down has the same rule for clearing it.
    (next != current || (lane.is_flag() && draft != current)).then_some(next)
}

fn apply_lane_key_draft(input: &mut egui::InputState, lane: Lane, current: i32, draft: &mut i32) {
    if input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp) {
        *draft += 1;
    }
    if input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown) {
        *draft -= 1;
    }
    let toggled = input.consume_key(egui::Modifiers::NONE, egui::Key::Space)
        || input.consume_key(egui::Modifiers::NONE, egui::Key::Enter);
    if lane.is_flag() && toggled {
        *draft = i32::from(current == 0);
    }
}

#[derive(Clone, Copy, Default)]
struct Brush {
    flag: Option<i32>,
    last: Option<(usize, i32)>,
    baseline: Option<[i32; STEPS]>,
}

impl Brush {
    fn apply(
        &mut self,
        target: LaneTarget,
        state: &mut StepSynthState,
        step: usize,
        value: i32,
        absolute: bool,
    ) -> bool {
        if target.lane.is_flag() {
            let flag = self
                .flag
                .get_or_insert_with(|| i32::from(target.value(state, step) == 0));
            return target.set(state, step, None, *flag);
        }
        if !absolute && pattern::in_selection(target.selection, step) {
            // Dragging to a limit clips the preview. Moving back restores
            // the differences between the original values.
            let start = self.baseline.get_or_insert_with(|| target.levels(state));
            return target.set_from(state, start, step, value);
        }
        target.set(state, step, None, value)
    }
}

impl LaneRow {
    fn pointer(
        &self,
        ui: &egui::Ui,
        id: egui::Id,
        active: Option<(Option<Pos2>, usize)>,
        state: &mut StepSynthState,
        editor: &mut Editor,
    ) -> bool {
        let brush_id = id.with("brush");
        let Some((pointer, cell)) = active else {
            ui.data_mut(|d| d.remove::<Brush>(brush_id));
            return false;
        };
        let Some(pointer) = pointer else {
            editor.step = cell;
            let next = i32::from(self.target.value(state, cell) == 0);
            return self.target.lane.is_flag() && self.target.set(state, cell, None, next);
        };
        let mut brush = ui
            .data(|d| d.get_temp::<Brush>(brush_id))
            .unwrap_or_default();
        let point = self.point_at(pointer);
        editor.step = point.0;
        let absolute = ui.input(|i| i.modifiers.shift);
        let changed = self.paint_span(state, &mut brush, point, absolute);
        if ui.input(|i| i.pointer.primary_down()) {
            ui.data_mut(|d| d.insert_temp(brush_id, brush));
        } else {
            ui.data_mut(|d| d.remove::<Brush>(brush_id));
        }
        changed
    }

    fn point_at(&self, pointer: Pos2) -> (usize, i32) {
        let (low, high) = self.target.lane.range().into_inner();
        let cell = self.bounds.shrink(2.0);
        // A velocity bar starts at zero. Its smallest editable value is 1%.
        let value = egui::remap_clamp(
            pointer.y,
            cell.bottom()..=cell.top(),
            low.min(0) as f32..=high as f32,
        );
        (self.columns.at(pointer.x), (value.round() as i32).max(low))
    }

    fn paint_span(
        &self,
        state: &mut StepSynthState,
        brush: &mut Brush,
        point: (usize, i32),
        absolute: bool,
    ) -> bool {
        let (step, level) = point;
        let (last, old) = brush.last.replace(point).unwrap_or(point);
        // Only a move entirely inside the selection can skip the intervening steps.
        let first = if pattern::in_selection(self.target.selection, step)
            && pattern::in_selection(self.target.selection, last)
        {
            step
        } else {
            last
        };
        let mut changed = false;
        // A fast drag can cross several repeats of the same trigger.
        // The value under the final pointer position must win.
        for offset in 0..=first.abs_diff(step) {
            let at = if first <= step {
                first + offset
            } else {
                first - offset
            };
            if !self.target.enabled(state, at) {
                continue;
            }
            let value = if last == step {
                level
            } else {
                let t = (at as f32 - last as f32) / (step as f32 - last as f32);
                egui::lerp(old as f32..=level as f32, t).round() as i32
            };
            changed |= brush.apply(self.target, state, at, value, absolute);
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(lane: Lane, page: usize) -> LaneRow {
        LaneRow::new(
            Rect::from_min_size(Pos2::ZERO, Vec2::new(93.0, 32.0)),
            Columns::fit(104.0, 500.0, page),
            lane,
            &Editor::default(),
        )
    }

    #[test]
    fn pointer_outside_the_lane_clamps_to_the_visible_corners() {
        for lane in Lane::NUMERIC {
            let (low, high) = lane.range().into_inner();
            for page in [0, 3] {
                let row = row(lane, page);
                let outside = row.bounds.expand(60.0);
                let first = page * BAR;
                assert_eq!(row.point_at(outside.left_top()), (first, high));
                assert_eq!(row.point_at(outside.right_bottom()), (first + BAR - 1, low));
            }
        }
    }

    #[test]
    fn dragging_back_from_either_limit_recovers_the_selected_levels() {
        for lane in Lane::NUMERIC {
            let mut state = StepSynthState::default();
            state.steps[..3].fill(Step::note(0));
            let mut row = row(lane, 0);
            let (low, high) = lane.range().into_inner();
            let middle = (low + high) / 2;
            for (i, value) in [middle, middle - 1, middle + 1].into_iter().enumerate() {
                row.target.set(&mut state, i, None, value);
            }
            row.target.selection = Some((0, 2));
            let before = row.target.levels(&state);
            let mut brush = Brush::default();
            for limit in [low, high] {
                assert!(row.paint_span(&mut state, &mut brush, (0, limit), false));
                assert_eq!(row.target.value(&state, 0), limit);
                assert!(row.paint_span(&mut state, &mut brush, (0, middle), false));
                assert_eq!(row.target.levels(&state), before, "{lane:?}");
            }
        }
    }

    #[test]
    fn fast_drags_into_a_selection_paint_steps_outside_it_in_both_directions() {
        let mut row = row(Lane::FilterMod, 0);
        row.target.selection = Some((2, 3));
        for (start, end, between) in [(0, 3, 1), (5, 2, 4)] {
            let mut state = StepSynthState::default();
            let mut brush = Brush::default();
            row.paint_span(&mut state, &mut brush, (start, -80), false);
            row.paint_span(&mut state, &mut brush, (end, 70), false);
            assert_eq!(row.target.value(&state, between), -30);
            assert_eq!(row.target.value(&state, 2), 70);
            assert_eq!(row.target.value(&state, 3), 70);
        }
    }

    #[test]
    fn a_backwards_velocity_drag_over_repeats_keeps_the_endpoint() {
        let mut state = StepSynthState::default();
        state.set_source_mode(pattern::SourceMode::Drums);
        let voice = &mut state.active_drums_mut().unwrap().voices[0];
        voice.cycle_length = Some(2);
        voice.steps[0].trigger = true;
        voice.steps[1].trigger = true;
        let row = row(Lane::Velocity, 0);
        let mut brush = Brush::default();
        row.paint_span(&mut state, &mut brush, (4, 10), false);
        row.paint_span(&mut state, &mut brush, (0, 90), false);
        assert_eq!(row.target.value(&state, 0), 90);
        assert_eq!(row.target.value(&state, 1), 70);
    }
}
