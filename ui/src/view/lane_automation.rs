//! Automation lanes and FX return lanes in the arrangement: their points,
//! their line, and the gestures that add, move, and delete a point.
use super::*;

impl MixJamApp {
    /// Draw FX bus `bus`'s return lane across the visible rows and edit its
    /// points with the pointer, as a track's lane is edited. The lane runs
    /// from silence at the bottom to `RETURN_CEILING` at the top; a dashed
    /// line marks the full return, 100%.
    pub(super) fn return_lane(
        &mut self,
        ui: &egui::Ui,
        response: &Response,
        painter: &egui::Painter,
        rect: Rect,
        visible: Rect,
        bus: usize,
    ) {
        painter.rect_filled(rect, 0.0, roles().canvas.gamma_multiply(0.45));
        let row = return_row(rect, visible);
        let lanes = Lanes::Return { bus, row };
        painter.text(
            Pos2::new(visible.left() + 8.0, visible.top() + 4.0),
            Align2::LEFT_TOP,
            format!("{} (100% dashed)", return_lane_label(bus)),
            FontId::proportional(12.0),
            roles().muted,
        );
        let full = return_y(1.0, row);
        painter.add(egui::Shape::dashed_line(
            &[Pos2::new(rect.left(), full), Pos2::new(rect.right(), full)],
            Stroke::new(1.0_f32, roles().line),
            3.0,
            6.0,
        ));
        let pointer = ui.input(|i| i.pointer.latest_pos());
        let hit = self.draw_return_points(painter, rect, row, bus, pointer);
        let dragged = self
            .gestures
            .automation_drag
            .and_then(|drag| lanes.dragged(drag))
            .map(|(_, index)| index);
        if let Some(index) = dragged.or(hit)
            && let Some(point) = self.session.project().return_automation[bus].get(index)
        {
            response.clone().hover_hint_at_pointer(format!(
                "{}, bar {:.2}: {}",
                return_lane_label(bus),
                f64::from(point.tick) / f64::from(TICKS_PER_BAR) + 1.0,
                automation::return_label(point.value)
            ));
        }
        self.edit_points(ui, response, rect, lanes);
    }

    fn draw_return_points(
        &self,
        painter: &egui::Painter,
        rect: Rect,
        row: Rect,
        bus: usize,
        pointer: Option<Pos2>,
    ) -> Option<usize> {
        let project = self.session.project();
        let points = &project.return_automation[bus];
        if points.is_empty() {
            // The Return knob, which the bus keeps without points.
            let y = return_y(project.fx.buses[bus].return_level, row);
            draw_resting_level(painter, rect, y);
            return None;
        }
        let x = |tick: u32| rect.left() + tick as f32 / TICKS_PER_BAR as f32 * self.score.bar_width;
        let markers: Vec<Pos2> = points
            .iter()
            .map(|point| Pos2::new(x(point.tick), return_y(point.value, row)))
            .collect();
        let mut line = vec![Pos2::new(rect.left(), markers[0].y)];
        line.extend(markers.iter().copied());
        finish_line(painter, rect, line);
        draw_markers(painter, &markers, pointer, |index| {
            self.gestures.automation_drag == Some(AutomationDrag::Return { bus, index })
        })
    }

    /// The lane's row rectangle for a track the arrangement shows.
    fn automation_row(&self, track: usize, rect: Rect) -> Option<Rect> {
        let row = self.score.row_by_track[track]?;
        Some(Rect::from_min_size(
            Pos2::new(rect.left(), rect.top() + row as f32 * self.score.row_height),
            Vec2::new(rect.width(), self.score.row_height),
        ))
    }

    fn automation_tick(&self, x: f32, rect: Rect, free: bool) -> u32 {
        let raw = (x - rect.left()).max(0.0) / self.score.bar_width * TICKS_PER_BAR as f32;
        let step = if free {
            1.0
        } else {
            (TICKS_PER_BAR / 16) as f32
        };
        ((raw / step).round() * step) as u32
    }

    /// Draw `lane` on each row and edit its points with the pointer.
    pub(super) fn automation_lanes(
        &mut self,
        ui: &egui::Ui,
        response: &Response,
        painter: &egui::Painter,
        rect: Rect,
        lane: automation::Lane,
        tracks: &[usize],
    ) {
        // Dim the clips so the lines stand out.
        painter.rect_filled(rect, 0.0, roles().canvas.gamma_multiply(0.45));
        let project = self.session.project();
        let mut hit = None;
        let pointer = ui.input(|i| i.pointer.latest_pos());
        for &track in tracks {
            if let Some(row) = self.automation_row(track, rect)
                && let Some(index) = self.draw_track_points(painter, row, track, lane, pointer)
            {
                hit = Some((track, index));
            }
        }
        let lanes = Lanes::Tracks { lane, tracks };
        let dragged = self
            .gestures
            .automation_drag
            .and_then(|drag| lanes.dragged(drag));
        if let Some((track, index)) = dragged.or(hit)
            && let Some(point) = project.tracks[track].automation.lane(lane).get(index)
        {
            response.clone().hover_hint_at_pointer(format!(
                "Track {}, bar {:.2}: {}",
                track + 1,
                f64::from(point.tick) / f64::from(TICKS_PER_BAR) + 1.0,
                lane.format(point.value)
            ));
        }
        self.edit_points(ui, response, rect, lanes);
    }

    fn draw_track_points(
        &self,
        painter: &egui::Painter,
        row: Rect,
        track: usize,
        lane: automation::Lane,
        pointer: Option<Pos2>,
    ) -> Option<usize> {
        let project = self.session.project();
        let points = project.tracks[track].automation.lane(lane);
        let x = |tick: u32| row.left() + tick as f32 / TICKS_PER_BAR as f32 * self.score.bar_width;
        if points.is_empty() {
            // The value the track keeps without points.
            let value = match lane {
                automation::Lane::Send(bus) => project.tracks[track].sends[bus],
                automation::Lane::Pan => project.tracks[track].pan,
                _ => lane.before_first(),
            };
            let y = automation_y(lane, value, row);
            draw_resting_level(painter, row, y);
            return None;
        }
        let markers: Vec<Pos2> = points
            .iter()
            .map(|point| Pos2::new(x(point.tick), automation_y(lane, point.value, row)))
            .collect();
        draw_track_line(painter, row, lane, &markers);
        draw_markers(painter, &markers, pointer, |index| {
            self.gestures.automation_drag == Some(AutomationDrag::Track { track, lane, index })
        })
    }

    fn edit_points(&mut self, ui: &egui::Ui, response: &Response, rect: Rect, lanes: Lanes<'_>) {
        if self
            .gestures
            .automation_drag
            .is_some_and(|drag| lanes.dragged(drag).is_none())
        {
            self.gestures.automation_drag = None;
            self.session.end_automation_gesture();
        }
        let free = ui.input(|input| input.modifiers.ctrl);
        if self.gestures.automation_drag.is_none()
            && let Some(origin) = controls::primary_drag_start(ui, response)
        {
            self.begin_point_drag(lanes, rect, origin, free);
        }
        if let Some(point) = self
            .gestures
            .automation_drag
            .and_then(|drag| lanes.dragged(drag))
        {
            self.drag_lane_point(ui, response, lanes, rect, point, free);
        } else if let Some(pos) = response.interact_pointer_pos() {
            self.click_lane_point(lanes, response, rect, pos, free);
        }
    }

    fn drag_lane_point(
        &mut self,
        ui: &egui::Ui,
        response: &Response,
        lanes: Lanes<'_>,
        rect: Rect,
        (slot, index): (usize, usize),
        free: bool,
    ) {
        let (down, released) =
            ui.input(|i| (i.pointer.primary_down(), i.pointer.primary_released()));
        if (down || released)
            && let Some(pos) = controls::drag_position(ui, response)
        {
            self.move_lane_point(lanes, rect, slot, index, pos, free);
        }
        if !down {
            self.gestures.automation_drag = None;
            self.session.end_automation_gesture();
        }
    }

    fn begin_point_drag(&mut self, lanes: Lanes<'_>, rect: Rect, origin: Pos2, free: bool) {
        let hit = lanes.hit(self, origin, rect);
        let Some(slot) = hit
            .map(|(slot, _)| slot)
            .or_else(|| lanes.slot_at(self, origin))
        else {
            return;
        };
        let result = match lanes {
            Lanes::Tracks { lane, .. } => self.session.begin_automation_gesture(slot, lane),
            Lanes::Return { bus, .. } => self.session.begin_return_gesture(bus),
        };
        if let Err(error) = result {
            self.error(error);
            return;
        }
        self.gestures.automation_drag = hit
            .or_else(|| self.add_lane_point(lanes, slot, rect, origin, free))
            .map(|(slot, index)| lanes.drag(slot, index));
        if self.gestures.automation_drag.is_none() {
            self.session.end_automation_gesture();
        }
    }

    fn click_lane_point(
        &mut self,
        lanes: Lanes<'_>,
        response: &Response,
        rect: Rect,
        pos: Pos2,
        free: bool,
    ) {
        let hit = lanes.hit(self, pos, rect);
        if response.double_clicked() || response.secondary_clicked() {
            if let Some((slot, index)) = hit {
                let mut points = lanes.points(self.session.project(), slot).to_vec();
                points.remove(index);
                let result = self.session.edit(lanes.command(slot, points));
                self.apply(result);
            }
        } else if response.clicked()
            && hit.is_none()
            && let Some(slot) = lanes.slot_at(self, pos)
        {
            self.add_lane_point(lanes, slot, rect, pos, free);
        }
    }

    fn add_lane_point(
        &mut self,
        lanes: Lanes<'_>,
        slot: usize,
        rect: Rect,
        pos: Pos2,
        free: bool,
    ) -> Option<(usize, usize)> {
        let tick = self.automation_tick(pos.x, rect, free);
        let value = lanes.value(self, slot, rect, pos.y)?;
        let mut points = lanes.points(self.session.project(), slot).to_vec();
        let index = automation::set_point(&mut points, tick, value);
        let result = self.session.edit(lanes.command(slot, points));
        let added = result.is_ok();
        self.apply(result);
        added.then_some((slot, index))
    }

    fn move_lane_point(
        &mut self,
        lanes: Lanes<'_>,
        rect: Rect,
        slot: usize,
        index: usize,
        pos: Pos2,
        free: bool,
    ) {
        let Some(value) = lanes.value(self, slot, rect, pos.y) else {
            return;
        };
        let tick = self.automation_tick(pos.x, rect, free);
        let points = lanes.points(self.session.project(), slot);
        let Some(current) = points.get(index) else {
            return;
        };
        let moved = automation::moved_point(points, index, tick, value);
        if *current != moved {
            let mut updated = points.to_vec();
            updated[index] = moved;
            let result = self.session.edit(lanes.command(slot, updated));
            self.apply(result);
        }
    }

    /// The point of `lane` within reach of `pos`, as its track and index.
    fn automation_hit(
        &self,
        pos: Pos2,
        rect: Rect,
        lane: automation::Lane,
        tracks: &[usize],
    ) -> Option<(usize, usize)> {
        tracks.iter().find_map(|&track| {
            let row = self.automation_row(track, rect)?;
            self.session.project().tracks[track]
                .automation
                .lane(lane)
                .iter()
                .position(|point| {
                    let at = Pos2::new(
                        rect.left()
                            + point.tick as f32 / TICKS_PER_BAR as f32 * self.score.bar_width,
                        automation_y(lane, point.value, row),
                    );
                    at.distance(pos) <= AUTOMATION_REACH
                })
                .map(|index| (track, index))
        })
    }
}

/// A slot is a track number in the arrangement or the selected return bus.
#[derive(Clone, Copy)]
enum Lanes<'a> {
    Tracks {
        lane: automation::Lane,
        tracks: &'a [usize],
    },
    Return {
        bus: usize,
        row: Rect,
    },
}

impl Lanes<'_> {
    fn slot_at(self, app: &MixJamApp, pos: Pos2) -> Option<usize> {
        match self {
            Self::Tracks { tracks, .. } => app
                .timeline_track_at(pos)
                .filter(|track| tracks.contains(track)),
            Self::Return { bus, row } => row.y_range().contains(pos.y).then_some(bus),
        }
    }

    fn hit(self, app: &MixJamApp, pos: Pos2, rect: Rect) -> Option<(usize, usize)> {
        match self {
            Self::Tracks { lane, tracks } => app.automation_hit(pos, rect, lane, tracks),
            Self::Return { bus, row } => app.session.project().return_automation[bus]
                .iter()
                .position(|point| {
                    let x = rect.left()
                        + point.tick as f32 / TICKS_PER_BAR as f32 * app.score.bar_width;
                    Pos2::new(x, return_y(point.value, row)).distance(pos) <= AUTOMATION_REACH
                })
                .map(|index| (bus, index)),
        }
    }

    fn points(self, project: &Project, slot: usize) -> &[automation::Point] {
        match self {
            Self::Tracks { lane, .. } => project.tracks[slot].automation.lane(lane),
            Self::Return { bus, .. } => &project.return_automation[bus],
        }
    }

    fn value(self, app: &MixJamApp, slot: usize, rect: Rect, y: f32) -> Option<f32> {
        match self {
            Self::Tracks { lane, .. } => {
                Some(automation_value(lane, y, app.automation_row(slot, rect)?))
            }
            Self::Return { row, .. } => Some(return_value(y, row)),
        }
    }

    fn command(self, slot: usize, points: Vec<automation::Point>) -> EditCommand {
        match self {
            Self::Tracks { lane, .. } => EditCommand::SetAutomation {
                track: slot,
                lane,
                points,
            },
            Self::Return { bus, .. } => EditCommand::SetReturnAutomation { bus, points },
        }
    }

    fn drag(self, slot: usize, index: usize) -> AutomationDrag {
        match self {
            Self::Tracks { lane, .. } => AutomationDrag::Track {
                track: slot,
                lane,
                index,
            },
            Self::Return { bus, .. } => AutomationDrag::Return { bus, index },
        }
    }

    fn dragged(self, drag: AutomationDrag) -> Option<(usize, usize)> {
        match (self, drag) {
            (
                Self::Tracks { lane, tracks },
                AutomationDrag::Track {
                    track,
                    lane: active,
                    index,
                },
            ) if lane == active && tracks.contains(&track) => Some((track, index)),
            (Self::Return { bus, .. }, AutomationDrag::Return { bus: active, index })
                if bus == active =>
            {
                Some((bus, index))
            }
            _ => None,
        }
    }
}

fn finish_line(painter: &egui::Painter, rect: Rect, mut line: Vec<Pos2>) {
    line.push(Pos2::new(rect.right(), line[line.len() - 1].y));
    painter.add(egui::Shape::line(
        line,
        Stroke::new(1.6_f32, roles().accent),
    ));
}

fn draw_resting_level(painter: &egui::Painter, rect: Rect, y: f32) {
    painter.add(egui::Shape::dashed_line(
        &[Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
        Stroke::new(1.0_f32, roles().muted.gamma_multiply(0.6)),
        6.0,
        5.0,
    ));
}

fn draw_track_line(painter: &egui::Painter, row: Rect, lane: automation::Lane, markers: &[Pos2]) {
    // A stepped lane holds its resting value before its first point
    // (Repeat off, the gate at 100%) and each value until the next
    // point; the Pitch lane rests at 0 before its first point and
    // then moves in straight lines; the others hold their first
    // value and move in straight lines.
    let mut line = vec![Pos2::new(
        row.left(),
        if lane.rests_before_first() {
            automation_y(lane, lane.before_first(), row)
        } else {
            markers[0].y
        },
    )];
    for (index, marker) in markers.iter().enumerate() {
        if lane.steps() || (index == 0 && lane.rests_before_first()) {
            line.push(Pos2::new(marker.x, line[line.len() - 1].y));
        }
        line.push(*marker);
    }
    finish_line(painter, row, line);
}

/// How far from a point, in points, the pointer still takes it.
const AUTOMATION_REACH: f32 = 7.0;

/// Draw a lane's point markers, bigger under the pointer or while dragged,
/// and return the last one under the pointer.
fn draw_markers(
    painter: &egui::Painter,
    markers: &[Pos2],
    pointer: Option<Pos2>,
    dragged: impl Fn(usize) -> bool,
) -> Option<usize> {
    let mut hit = None;
    for (index, point) in markers.iter().enumerate() {
        let active = dragged(index);
        let hovered = pointer.is_some_and(|pos| point.distance(pos) <= AUTOMATION_REACH);
        if hovered {
            hit = Some(index);
        }
        painter.circle(
            *point,
            if active || hovered { 4.5 } else { 3.5 },
            if active { roles().text } else { roles().accent },
            Stroke::new(1.0_f32, roles().canvas),
        );
    }
    hit
}

/// Where a lane value sits in a track row, 4 points in from its edges. The
/// Repeat lane's values sit at even heights, from Off at the bottom to 1/64
/// at the top.
fn automation_y(lane: automation::Lane, value: f32, row: Rect) -> f32 {
    let inner = row.shrink2(Vec2::new(0.0, 4.0));
    let along = if lane == automation::Lane::Repeat {
        let steps = &automation::REPEAT_STEPS;
        let step = steps.iter().position(|step| *step >= value).unwrap_or(0);
        step as f32 / (steps.len() - 1) as f32
    } else {
        let (low, high) = lane.range();
        (value - low) / (high - low)
    };
    inner.bottom() - along * inner.height()
}

/// The lane value at a height in a track row, on the lane's grid. The Repeat
/// steps sit at even heights, so the nearest height picks the step.
fn automation_value(lane: automation::Lane, y: f32, row: Rect) -> f32 {
    let (low, high) = lane.range();
    let inner = row.shrink2(Vec2::new(0.0, 4.0));
    let along = (inner.bottom() - y) / inner.height();
    let value = if lane == automation::Lane::Repeat {
        let steps = &automation::REPEAT_STEPS;
        let last = (steps.len() - 1) as f32;
        steps[(along * last).round().clamp(0.0, last) as usize]
    } else {
        low + along * (high - low)
    };
    lane.snap(value)
}

/// The name of FX bus `bus`'s return lane in the lane menu: "FX 1 return".
pub(in super::super) fn return_lane_label(bus: usize) -> String {
    format!("FX {} return", bus + 1)
}

/// The return lane's row: the visible rows of the arrangement, below its
/// name and 4 points above the bottom.
pub(in super::super) fn return_row(rect: Rect, visible: Rect) -> Rect {
    let top = visible.top() + 22.0;
    let bottom = (visible.bottom() - 4.0).max(top + 8.0);
    Rect::from_x_y_ranges(rect.x_range(), top..=bottom)
}

/// Where a return lane value sits in its row.
pub(in super::super) fn return_y(value: f32, row: Rect) -> f32 {
    row.bottom() - value / automation::RETURN_CEILING * row.height()
}

/// The return lane value at a height in its row, in whole percent. The
/// full return, 100%, holds the pointer near it.
fn return_value(y: f32, row: Rect) -> f32 {
    automation::snap_return((row.bottom() - y) / row.height() * automation::RETURN_CEILING)
}
