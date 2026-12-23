//! The score's lanes: the grid, the clips with their waveforms or notes, the
//! overlays and the playhead, and the clicks, menus, and drags on the lanes.
use super::group_headers::paint_group_timeline_row;
use super::timeline::ScoreFrame;
use super::*;
use crate::lanes::ArrangementRow;
use std::ops::ControlFlow;

impl MixJamApp {
    /// Draw the lanes and handle their input for one frame.
    pub(super) fn score_lanes(
        &mut self,
        ui: &mut egui::Ui,
        frame: &ScoreFrame,
        rect: Rect,
        canvas_clip: Rect,
    ) {
        ui.set_clip_rect(canvas_clip);
        let response = self.lanes_response(ui, rect);
        let painter = ui.painter_at(rect).with_clip_rect(canvas_clip);
        let visible = ui.clip_rect().intersect(rect);
        self.paint_lane_grid(&painter, frame, rect, canvas_clip, visible);
        let shows_handles = self.clip_handles(ui, &response, rect);
        self.paint_clips(&painter, rect, visible, frame.bar_width, shows_handles);
        self.paint_lane_overlays(ui, &response, &painter, frame, rect, visible);
        if let Some(lane) = self.score_tools.automation_lane {
            let rows = &frame.tracks[..frame.occupied_count];
            self.automation_lanes(ui, &response, &painter, rect, lane, rows);
            return;
        }
        if let Some(bus) = self.score_tools.return_lane {
            self.return_lane(ui, &response, &painter, rect, visible, bus);
            return;
        }
        if self.gestures.drag.is_none()
            && self.gestures.handle_drag.is_none()
            && self.gestures.marquee_origin.is_none()
        {
            if self.lane_clicks(ui, &response, rect).is_break() {
                return;
            }
            self.clip_context_menu(&response, rect);
        }
        self.lane_drags(ui, &response, &painter, rect);
    }

    /// The lanes' one widget: its keys, its clip menu key, and the tooltip of a
    /// clip whose sound is missing.
    fn lanes_response(&mut self, ui: &mut egui::Ui, rect: Rect) -> Response {
        let response = name_control(
            ui.interact(rect, ui.id().with("canvas"), Sense::click_and_drag()),
            "Arrangement lanes",
        );
        if response.has_focus() {
            self.lane_keys(ui, &response, rect);
        }
        if std::mem::take(&mut self.clip_menu.by_key) {
            self.open_clip_menu(ui.ctx(), &response, rect);
        }
        self.score.rect = Some(rect);
        // A clip paints its own name, so only a missing sound has a
        // tooltip. The canvas is one widget, so it follows the pointer.
        if response.hovered()
            && let Some(pos) = ui.input(|i| i.pointer.latest_pos())
            && let Some(clip) = self.clip_at(pos, rect)
            && let Some(missing) = self.session.missing_sample(clip.sample_id)
        {
            response.clone().hover_hint_at_pointer(format!(
                "{}\n{}\nRight-click to resolve. Import details has copyable \
                 metadata.",
                missing_sample_details(missing),
                missing_clip_details(clip)
            ));
        }
        self.score.drop_rect = Some(rect.intersect(ui.clip_rect()));
        response
    }

    /// Run a clip handle drag, set the pointer's cursor over a handle, and
    /// return the clip that shows its fade handles: the reshaped or hovered one.
    fn clip_handles(&mut self, ui: &egui::Ui, response: &Response, rect: Rect) -> Option<u64> {
        let pointer = ui.input(|i| i.pointer.latest_pos());
        // Clip handles work while the lanes edit clips.
        let handles = !self.automating() && !self.score_tools.erase;
        if handles {
            self.handle_drag_step(ui, response, rect);
        } else {
            self.gestures.handle_drag = None;
        }
        let hovered_handle = pointer
            .filter(|_| handles && response.hovered() && self.gestures.drag.is_none())
            .and_then(|pos| self.clip_handle_at(pos, rect));
        if let Some(handle) = self
            .gestures
            .handle_drag
            .as_ref()
            .map(|drag| drag.handle)
            .or(hovered_handle.map(|(_, handle)| handle))
        {
            ui.ctx().set_cursor_icon(handle.cursor());
        }
        let preview = self.gestures.handle_drag.as_ref().map(|drag| &drag.preview);
        preview.map(|clip| clip.id).or_else(|| {
            pointer
                .filter(|_| handles && response.hovered())
                .and_then(|pos| self.clip_at(pos, rect))
                .map(|clip| clip.id)
        })
    }

    /// Paint the clips on screen, each with its waveform or notes, its fades,
    /// and its gain line and handles when it shows them.
    fn paint_clips(
        &mut self,
        painter: &egui::Painter,
        rect: Rect,
        visible: Rect,
        bar_width: f32,
        shows_handles: Option<u64>,
    ) {
        let tick_width = bar_width / TICKS_PER_BAR as f32;
        self.load_step_patterns();
        let preview = self
            .gestures
            .handle_drag
            .as_ref()
            .map(|drag| drag.preview.clone());
        let clips = self.session.project().clips.clone();
        for clip in &clips {
            let clip = preview.as_ref().filter(|p| p.id == clip.id).unwrap_or(clip);
            let clip_rect = self.clip_rect(clip, rect);
            if visible.intersects(clip_rect) {
                self.paint_single_clip(
                    painter,
                    clip,
                    clip_rect,
                    visible,
                    (bar_width, tick_width),
                    shows_handles,
                );
            }
        }
        self.prune_clip_paint_cache(clips.len());
    }

    fn paint_single_clip(
        &mut self,
        painter: &egui::Painter,
        clip: &Clip,
        clip_rect: Rect,
        visible: Rect,
        widths: (f32, f32),
        shows_handles: Option<u64>,
    ) {
        let (bar_width, tick_width) = widths;
        let sample = self.session.library().sample_by_id(clip.sample_id).cloned();
        let missing = self.session.missing_sample(clip.sample_id).cloned();
        let timing = ClipTiming::new(self.session.project(), clip, sample.as_ref());
        let selected = self.selection.clips.contains(&clip.id);
        let body = sample
            .as_ref()
            .filter(|_| missing.is_none())
            .and_then(|s| self.clip_body(clip, s, tick_width, &timing));
        draw_clip(
            painter,
            clip_rect,
            sample.as_ref(),
            missing.as_ref(),
            selected,
            clip.reverse,
            body,
        );
        draw_fades(
            painter,
            clip_rect,
            clip,
            sample.as_ref(),
            bar_width,
            &timing,
        );
        let handles = shows_handles == Some(clip.id);
        if handles || selected {
            draw_gain_line(painter, clip_rect, clip.gain);
        }
        if handles && let Some(sample) = sample.as_ref() {
            draw_fade_handles(painter, clip_rect, clip, sample, bar_width, &timing);
            draw_gain_handle(painter, clip_rect, visible, clip.gain);
        }
    }

    fn clip_body(
        &mut self,
        clip: &Clip,
        sample: &Sample,
        tick_width: f32,
        timing: &ClipTiming,
    ) -> Option<waveform::ClipBody<'_>> {
        if self.clip_paint.has_notes(sample.id) {
            self.clip_paint
                .clip_notes(clip, sample, timing)
                .map(|notes| waveform::ClipBody::Notes(notes, tick_width))
        } else {
            clip_wave(
                &mut self.clip_paint.waves,
                &self.session,
                clip,
                sample,
                tick_width,
                timing,
            )
            .map(waveform::ClipBody::Wave)
        }
    }

    fn prune_clip_paint_cache(&mut self, clip_count: usize) {
        if self.clip_paint.waves.len() > clip_count || self.clip_paint.notes.len() > clip_count {
            let ids: BTreeSet<u64> = self
                .session
                .project()
                .clips
                .iter()
                .map(|clip| clip.id)
                .collect();
            self.clip_paint.waves.retain(|id, _| ids.contains(id));
            self.clip_paint.notes.retain(|id, _| ids.contains(id));
        }
    }

    /// Paint over the clips: the dimmed silenced lanes, where an incoming sound
    /// will land, the focus outline, the section lines, and the playhead.
    fn paint_lane_overlays(
        &self,
        ui: &egui::Ui,
        response: &Response,
        painter: &egui::Painter,
        frame: &ScoreFrame,
        rect: Rect,
        visible: Rect,
    ) {
        let bar_width = frame.bar_width;
        self.dim_silenced_rows(painter, frame, rect);
        self.paint_drop_preview(ui, response, painter, rect, visible);
        if response.has_focus() {
            painter.rect_stroke(
                visible.shrink(1.0),
                0.0,
                Stroke::new(1.0_f32, roles().accent),
                egui::StrokeKind::Inside,
            );
        }
        if self.session.options().show_section_bookmarks {
            for (index, section) in self.session.project().sections.iter().enumerate() {
                let x = rect.left() + section.start_tick as f32 / TICKS_PER_BAR as f32 * bar_width;
                painter.line_segment(
                    [Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())],
                    Stroke::new(1.5_f32, section_color(index).gamma_multiply(0.8)),
                );
            }
        }
        let play_x =
            rect.left() + self.session.cursor_tick() as f32 / TICKS_PER_BAR as f32 * bar_width;
        painter.line_segment(
            [
                Pos2::new(play_x, rect.top()),
                Pos2::new(play_x, rect.bottom()),
            ],
            Stroke::new(1.7_f32, roles().accent),
        );
    }

    fn dim_silenced_rows(&self, painter: &egui::Painter, frame: &ScoreFrame, rect: Rect) {
        let project = self.session.project();
        let any_solo = project.any_solo();
        for (row_index, &kind) in frame.rows.iter().enumerate() {
            let silenced = match kind {
                ArrangementRow::GroupHeader(group_index) => {
                    !project.group_sounds(group_index, any_solo)
                }
                ArrangementRow::Track(track) if frame.add_track != Some(track) => {
                    !project.track_sounds(track, any_solo)
                }
                ArrangementRow::Track(_) => false,
            };
            if silenced {
                painter.rect_filled(
                    Rect::from_min_size(
                        Pos2::new(
                            rect.left(),
                            rect.top() + row_index as f32 * frame.row_height,
                        ),
                        Vec2::new(frame.width, frame.row_height),
                    ),
                    0.0,
                    roles().canvas.gamma_multiply(0.6),
                );
            }
        }
    }

    fn incoming_sample(&self, response: &Response) -> Option<&Sample> {
        // Show where a dragged or click-placed sound will land.
        let id = match &self.gestures.drag {
            Some(DragItem::Sample(id)) => Some(*id),
            Some(DragItem::Clip { .. }) => None,
            None => self.selection.sample.filter(|_| {
                self.selection.place_on_click
                    && !self.score_tools.erase
                    && !self.automating()
                    && response.hovered()
            }),
        }?;
        self.session.library().sample_by_id(id)
    }

    fn paint_drop_preview(
        &self,
        ui: &egui::Ui,
        response: &Response,
        painter: &egui::Painter,
        rect: Rect,
        visible: Rect,
    ) {
        if let Some(sample) = self.incoming_sample(response)
            && let Some(pos) = ui.input(|i| i.pointer.latest_pos())
            && visible.contains(pos)
            && let Some((row, _)) = self.timeline_row_at(pos)
            && let Some(length_ticks) = self.session.placement_ticks(sample.id)
            && self.clip_at(pos, rect).is_none()
        {
            let fine = ui.input(|i| i.modifiers.ctrl);
            let tick = self.position_tick(pos.x, rect, fine);
            let ghost = self.row_rect(row, tick, length_ticks, rect);
            painter.rect_filled(
                ghost,
                3.0,
                group_color(&sample.group_name).gamma_multiply(0.3),
            );
            painter.rect_stroke(
                ghost.shrink(0.5),
                3.0,
                Stroke::new(1.0_f32, roles().text),
                egui::StrokeKind::Inside,
            );
        }
    }

    /// A click on a clip selects, previews, or erases it, and a click on an
    /// empty lane places the selected sound or clears the selection. A
    /// placement outside every track ends the frame's lane input.
    fn lane_clicks(&mut self, ui: &egui::Ui, response: &Response, rect: Rect) -> ControlFlow<()> {
        if !(response.clicked() || response.double_clicked()) {
            return ControlFlow::Continue(());
        }
        let Some(pos) = response.interact_pointer_pos() else {
            return ControlFlow::Continue(());
        };
        if let Some(clip) = self.clip_at(pos, rect).cloned() {
            self.handle_clip_click(ui, response.double_clicked(), &clip);
            return ControlFlow::Continue(());
        }
        self.handle_empty_lane_click(ui, response.double_clicked(), rect, pos)
    }

    fn handle_clip_click(&mut self, ui: &egui::Ui, double_clicked: bool, clip: &Clip) {
        if self.score_tools.erase {
            let result = self.session.delete(clip.id);
            self.reconcile_selection();
            self.apply(result);
        } else {
            self.select_clip(clip.id, ui.input(|i| i.modifiers.shift));
            self.selection.place_on_click = false;
            if double_clicked {
                self.preview(clip.sample_id);
            }
        }
    }

    fn handle_empty_lane_click(
        &mut self,
        ui: &egui::Ui,
        double_clicked: bool,
        rect: Rect,
        pos: Pos2,
    ) -> ControlFlow<()> {
        let shift = ui.input(|i| i.modifiers.shift);
        if self.selection.place_on_click
            && !shift
            && let Some(sample) = self.selection.sample
        {
            return self.place_sample_at_row(ui, rect, pos, sample);
        }
        if !shift {
            self.click_empty_row_target(pos, double_clicked);
        }
        ControlFlow::Continue(())
    }

    fn place_sample_at_row(
        &mut self,
        ui: &egui::Ui,
        rect: Rect,
        pos: Pos2,
        sample: u32,
    ) -> ControlFlow<()> {
        let fine = ui.input(|i| i.modifiers.ctrl);
        let tick = self.position_tick(pos.x, rect, fine);
        match self.timeline_row_at(pos) {
            Some((_, ArrangementRow::Track(track))) => self.place(sample, track, tick),
            Some((_, ArrangementRow::GroupHeader(group))) => {
                self.place_in_group_at(sample, group, tick)
            }
            None => return ControlFlow::Break(()),
        }
        ControlFlow::Continue(())
    }

    fn click_empty_row_target(&mut self, pos: Pos2, double_clicked: bool) {
        self.selection.clip = None;
        self.selection.clips.clear();
        self.selection.track = None;
        if let Some((_, ArrangementRow::GroupHeader(group_index))) = self.timeline_row_at(pos) {
            if double_clicked {
                let mut groups = self.session.project().lane_groups.clone();
                if let Some(group) = groups.get_mut(group_index) {
                    group.collapsed = !group.collapsed;
                    let result = self.session.edit(EditCommand::SetLaneGroups(groups));
                    self.apply(result);
                }
            } else {
                self.select_group(group_index);
            }
        } else {
            self.selection.group = None;
        }
    }

    /// A right-click picks the clip under the pointer, and the clip menu opens
    /// there or at the selected clip.
    fn clip_context_menu(&mut self, response: &Response, rect: Rect) {
        if response.secondary_clicked() {
            self.pick_clip_context_menu(response, rect);
        }
        if let Some(id) = self.clip_menu.clip {
            // A context menu that Shift+F10 can also open at the
            // selected clip. Clicks inside it edit the clip's values.
            let open = if response.secondary_clicked() {
                Some(egui::SetOpenCommand::Bool(true))
            } else if response.clicked() {
                Some(egui::SetOpenCommand::Bool(false))
            } else {
                None
            };
            egui::Popup::menu(response)
                .open_memory(open)
                .at_position(self.clip_menu.anchor)
                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                .show(|ui| self.clip_menu_items(ui, id));
        }
    }

    fn pick_clip_context_menu(&mut self, response: &Response, rect: Rect) {
        let pointer = response.interact_pointer_pos();
        let hit = pointer
            .and_then(|pos| self.clip_at(pos, rect))
            .map(|clip| clip.id);
        self.clip_menu.clip = hit;
        if let Some(pos) = pointer {
            self.clip_menu.anchor = pos;
        }
        if let Some(id) = hit.filter(|id| !self.selection.clips.contains(id)) {
            self.select_clip(id, false);
            self.selection.place_on_click = false;
        }
    }

    fn clip_menu_items(&mut self, ui: &mut egui::Ui, id: u64) {
        let Some(clip) = self
            .session
            .project()
            .clips
            .iter()
            .find(|clip| clip.id == id)
        else {
            ui.close();
            return;
        };
        let sample_id = clip.sample_id;
        let missing = self.session.missing_sample(sample_id).is_some();
        if missing && ui.button("Resolve manually").clicked() {
            ui.close();
            self.resolve_missing_sample(sample_id);
        }
        let preview = ui
            .add_enabled(!missing, egui::Button::new("Preview"))
            .disabled_hint("Missing audio cannot be previewed.");
        if preview.clicked() {
            ui.close();
            // The menu's clip need not be the primary one.
            self.preview(sample_id);
        }
        if ui.button("Duplicate (Ctrl+D)").clicked() {
            ui.close();
            self.duplicate_selection();
        }
        if ui.button("Delete (Delete)").clicked() {
            ui.close();
            self.delete_selection();
        }
        self.clip_properties(ui, id);
    }

    /// A drag that starts on a clip moves or copies the selection; one that
    /// starts on an empty lane draws a selection rectangle.
    fn lane_drags(
        &mut self,
        ui: &egui::Ui,
        response: &Response,
        painter: &egui::Painter,
        rect: Rect,
    ) {
        let start = controls::drag_start(ui, response);
        if self.gestures.drag.is_none()
            && self.gestures.handle_drag.is_none()
            && self.gestures.marquee_origin.is_none()
            && let Some((
                button @ (egui::PointerButton::Primary | egui::PointerButton::Secondary),
                pos,
            )) = start
        {
            self.start_lane_drag(ui, rect, pos, button);
        }
        self.update_marquee(ui, painter, rect);
    }

    fn start_lane_drag(
        &mut self,
        ui: &egui::Ui,
        rect: Rect,
        pos: Pos2,
        button: egui::PointerButton,
    ) {
        if let Some(clip) = self.clip_at(pos, rect).cloned() {
            let offset = self
                .position_tick(pos.x, rect, true)
                .saturating_sub(clip.start_tick);
            if !self.selection.clips.contains(&clip.id) {
                self.select_clip(clip.id, false);
            }
            self.gestures.drag = Some(DragItem::Clip {
                id: clip.id,
                offset,
                copy: ui.input(|i| {
                    i.modifiers.alt || i.modifiers.shift || button == egui::PointerButton::Secondary
                }),
                button,
            });
        } else if button == egui::PointerButton::Primary {
            self.gestures.marquee_origin = Some(pos);
            self.gestures.marquee_base = if ui.input(|i| i.modifiers.shift) {
                self.selection.clips.clone()
            } else {
                BTreeSet::new()
            };
        }
    }

    fn update_marquee(&mut self, ui: &egui::Ui, painter: &egui::Painter, rect: Rect) {
        if let Some(origin) = self.gestures.marquee_origin {
            if let Some(pos) = ui.input(|i| i.pointer.latest_pos()) {
                let selection = Rect::from_two_pos(origin, pos).intersect(rect);
                painter.rect_filled(selection, 0.0, roles().text.gamma_multiply(0.12));
                marquee_outline(painter, selection);
                self.selection.clips = self.gestures.marquee_base.clone();
                let hits: Vec<_> = self
                    .session
                    .project()
                    .clips
                    .iter()
                    .filter(|c| self.clip_rect(c, rect).intersects(selection))
                    .map(|c| c.id)
                    .collect();
                self.selection.clips.extend(hits);
                self.selection.clip = self.selection.clips.iter().next().copied();
            }
            if !ui.input(|i| i.pointer.primary_down()) {
                self.gestures.marquee_origin = None;
            }
        }
    }
}

impl MixJamApp {
    /// Paint the lane rows, group summary bands, bar lines, and add-row hint.
    fn paint_lane_grid(
        &self,
        painter: &egui::Painter,
        frame: &ScoreFrame,
        rect: Rect,
        canvas_clip: Rect,
        visible: Rect,
    ) {
        let (width, row_height) = (frame.width, frame.row_height);
        painter.rect_filled(rect, 0.0, roles().canvas);
        let mut alternating = 0usize;
        for (row_index, &kind) in frame.rows.iter().enumerate() {
            let row = Rect::from_min_size(
                Pos2::new(rect.left(), rect.top() + row_index as f32 * row_height),
                Vec2::new(width, row_height),
            );
            self.paint_grid_row(painter, frame, row, visible, kind, &mut alternating);
        }
        paint_bar_lines(painter, frame, rect, visible);
        if frame.add_track.is_some() {
            let row_index = frame.rows.len() - 1;
            paint_add_track_hint(painter, rect, canvas_clip, row_index, width, row_height);
        }
    }

    fn paint_grid_row(
        &self,
        painter: &egui::Painter,
        frame: &ScoreFrame,
        row: Rect,
        visible: Rect,
        kind: ArrangementRow,
        alternating: &mut usize,
    ) {
        match kind {
            ArrangementRow::GroupHeader(group_index) => {
                paint_group_timeline_row(
                    painter,
                    row,
                    visible,
                    self.session.project(),
                    group_index,
                    frame.bar_width,
                );
            }
            ArrangementRow::Track(track) if frame.add_track != Some(track) => {
                let fill = if (*alternating).is_multiple_of(2) {
                    roles().canvas
                } else {
                    roles().row_alternate
                };
                *alternating += 1;
                painter.rect_filled(row, 0.0, fill);
                painter.line_segment(
                    [row.left_bottom(), row.right_bottom()],
                    Stroke::new(1.0_f32, roles().line.gamma_multiply(0.6)),
                );
            }
            ArrangementRow::Track(_) => {}
        }
    }
}

fn paint_add_track_hint(
    painter: &egui::Painter,
    rect: Rect,
    canvas_clip: Rect,
    row_index: usize,
    width: f32,
    row_height: f32,
) {
    let target = Rect::from_min_size(
        Pos2::new(rect.left(), rect.top() + row_index as f32 * row_height),
        Vec2::new(width, row_height),
    )
    .intersect(canvas_clip);
    // The longest hint that fits the visible lanes, so a narrow score
    // never cuts it; none when even the shortest does not fit.
    let hint = [
        "Drop a sound here for a new track",
        "Drop a sound for a new track",
        "Drop a sound here",
    ]
    .into_iter()
    .map(|text| painter.layout_no_wrap(text.into(), FontId::proportional(13.0), roles().muted))
    .find(|hint| hint.size().x + 12.0 <= target.width());
    if let Some(hint) = hint
        && target.height() >= hint.size().y + 2.0
    {
        // Clear the bar lines behind the hint.
        let area = Rect::from_center_size(target.center(), hint.size());
        painter.rect_filled(area.expand2(Vec2::new(6.0, 1.0)), 0.0, roles().canvas);
        painter.galley(area.min, hint, roles().muted);
    }
}

/// Paint the bars across the visible horizontal slice of the score grid.
fn paint_bar_lines(painter: &egui::Painter, frame: &ScoreFrame, rect: Rect, visible: Rect) {
    let bar_width = frame.bar_width;
    let first_bar = ((visible.left() - rect.left()) / bar_width)
        .floor()
        .max(0.0) as u32;
    let last_bar = ((visible.right() - rect.left()) / bar_width)
        .ceil()
        .min(frame.bars as f32) as u32;
    let step = super::timeline::bar_step(bar_width, super::timeline::BAR_LINE_SPACING);
    for bar in (first_bar..=last_bar).filter(|bar| bar % step == 0) {
        let x = rect.left() + bar as f32 * bar_width;
        let color = if bar % (4 * step) == 0 {
            roles().line
        } else {
            roles().bar_line
        };
        painter.line_segment(
            [Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())],
            Stroke::new(1.0_f32, color),
        );
    }
}

fn marquee_outline(painter: &egui::Painter, rect: Rect) {
    let stroke = Stroke::new(1.0_f32, roles().text);
    painter.line_segment([rect.left_top(), rect.right_top()], stroke);
    painter.line_segment([rect.right_top(), rect.right_bottom()], stroke);
    painter.line_segment([rect.right_bottom(), rect.left_bottom()], stroke);
    painter.line_segment([rect.left_bottom(), rect.left_top()], stroke);
}
