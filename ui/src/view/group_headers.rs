//! Collapsible role-based lane group headers and timeline summary rows.

use super::timeline::{HeaderChanges, ScoreFrame};
use super::track_headers::interact_lane_switch;
use super::*;

impl MixJamApp {
    /// Draw the collapsible header for lane group `group_index` in the score's
    /// left column and collect collapse/mute/solo changes into `headers`.
    pub(super) fn group_header(
        &mut self,
        ui: &mut egui::Ui,
        frame: &ScoreFrame,
        group_index: usize,
        headers: &mut HeaderChanges,
    ) {
        let (rect, _) = ui.allocate_exact_size(
            Vec2::new(frame.label_width, frame.row_height),
            Sense::hover(),
        );
        let Some(group) = self.session.project().lane_groups.get(group_index).cloned() else {
            return;
        };
        let accent = group_color(group.role.name());
        ui.painter()
            .rect_filled(rect.shrink(1.0), 4.0, roles().raised);
        ui.painter().rect_filled(
            Rect::from_x_y_ranges(
                rect.left() + 1.0..=rect.left() + 4.0,
                rect.top() + 2.0..=rect.bottom() - 2.0,
            ),
            1.5,
            accent,
        );
        let collapse_rect = Rect::from_center_size(
            Pos2::new(rect.left() + 15.0, rect.center().y),
            Vec2::splat((frame.row_height - 8.0).clamp(14.0, 20.0)),
        );
        self.group_collapse_button(ui, collapse_rect, group_index, &group, headers);
        paint_role_badge(
            ui.painter(),
            Rect::from_center_size(
                Pos2::new(rect.left() + 34.0, rect.center().y),
                Vec2::new(20.0, 14.0),
            ),
            group.role.badge(),
            accent,
        );
        self.group_name_button(ui, frame, rect, group_index, &group);
        self.group_switches(ui, frame, rect, group_index, &group, headers);
    }

    fn group_collapse_button(
        &self,
        ui: &egui::Ui,
        rect: Rect,
        group_index: usize,
        group: &LaneGroup,
        headers: &mut HeaderChanges,
    ) {
        let glyph = if group.collapsed { "▶" } else { "▼" };
        let label = if group.collapsed {
            format!("Expand lane group {}", group.name)
        } else {
            format!("Collapse lane group {}", group.name)
        };
        let response = ui.interact(
            rect,
            ui.id().with(("group-collapse", group_index)),
            Sense::click(),
        );
        response.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::WidgetType::Button,
                ui.is_enabled(),
                group.collapsed,
                &label,
            )
        });
        if response.hovered() || response.has_focus() {
            ui.painter().rect_filled(rect, 3.0, roles().hover);
        }
        focus_outline(ui, &response, roles().accent);
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            glyph,
            FontId::proportional(9.5),
            roles().text,
        );
        if response.clicked() {
            let groups = next_groups(&self.session, headers);
            if let Some(target) = groups.get_mut(group_index) {
                target.collapsed = !target.collapsed;
            }
        }
        response.hover_hint(label);
    }

    fn group_name_button(
        &mut self,
        ui: &mut egui::Ui,
        frame: &ScoreFrame,
        rect: Rect,
        group_index: usize,
        group: &LaneGroup,
    ) {
        let name_rect = Rect::from_x_y_ranges(
            rect.left() + 46.0..=rect.left() + lanes::NAME_SPAN.1,
            rect.top() + 1.0..=rect.bottom() - 1.0,
        );
        let picked = self.inspector_page() == inspector::Page::Group(group_index);
        let response = ui.interact(
            name_rect,
            ui.id().with(("group-name", group_index)),
            Sense::click(),
        );
        let label = format!("Show lane group {} in the Inspector", group.name);
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::WidgetType::Button, ui.is_enabled(), picked, &label)
        });
        paint_group_name_bg(ui, name_rect, picked, &response);
        if response.clicked() {
            self.toggle_group_selection(group_index, picked);
        }
        paint_group_name_label(ui, name_rect, frame.row_height, group);
        response.hover_hint("Show this lane group in the Inspector");
    }

    fn toggle_group_selection(&mut self, group_index: usize, picked: bool) {
        if picked && self.panels.room.inspector {
            self.selection.group = None;
            return;
        }
        self.select_group(group_index);
        if !self.panels.room.inspector {
            self.open_inspector();
        }
    }

    fn group_switches(
        &self,
        ui: &egui::Ui,
        frame: &ScoreFrame,
        rect: Rect,
        group_index: usize,
        group: &LaneGroup,
        headers: &mut HeaderChanges,
    ) {
        let side = (frame.row_height - 6.0).clamp(14.0, 20.0);
        for (switch, x, on) in [
            (TrackSwitch::Mute, lanes::SWITCH_X[0], group.muted),
            (TrackSwitch::Solo, lanes::SWITCH_X[1], group.solo),
        ] {
            let button = Rect::from_center_size(
                Pos2::new(rect.left() + x, rect.center().y),
                Vec2::splat(side),
            );
            let mut next_on = on;
            let label = format!("Arrangement group {} {}", group.name, switch.name());
            if interact_lane_switch(
                ui,
                button,
                ui.id().with(("group-switch", group_index, switch)),
                &label,
                switch,
                &mut next_on,
            ) {
                let groups = next_groups(&self.session, headers);
                if let Some(target) = groups.get_mut(group_index) {
                    set_group_switch(target, switch, next_on);
                }
            }
        }
    }
}

fn paint_group_name_bg(ui: &egui::Ui, rect: Rect, picked: bool, response: &Response) {
    if picked {
        ui.painter().rect_filled(rect, 3.0, roles().hover);
    } else if response.hovered() || response.has_focus() {
        ui.painter()
            .rect_filled(rect, 3.0, ui.visuals().widgets.hovered.weak_bg_fill);
    }
    focus_outline(ui, response, roles().accent);
}

fn paint_group_name_label(ui: &egui::Ui, rect: Rect, row_height: f32, group: &LaneGroup) {
    let text = format!("{} ({})", group.name, group.tracks.len());
    let size = if row_height < 30.0 { 11.0 } else { 12.0 };
    let color = if group.muted {
        roles().muted
    } else {
        roles().text
    };
    let galley = ui
        .painter()
        .layout_job(elided(&text, size, color, rect.width() - 4.0, 1));
    ui.painter().galley(
        Pos2::new(rect.left() + 2.0, rect.center().y - galley.size().y / 2.0),
        galley,
        roles().text,
    );
}

fn next_groups<'a>(session: &Session, headers: &'a mut HeaderChanges) -> &'a mut Vec<LaneGroup> {
    headers
        .groups
        .get_or_insert_with(|| session.project().lane_groups.clone())
}

fn set_group_switch(group: &mut LaneGroup, switch: TrackSwitch, on: bool) {
    match switch {
        TrackSwitch::Mute => group.muted = on,
        TrackSwitch::Solo => group.solo = on,
        _ => {}
    }
}

fn paint_role_badge(painter: &egui::Painter, rect: Rect, code: &str, accent: Color32) {
    painter.rect_filled(rect, 2.5, accent.gamma_multiply(0.18));
    painter.rect_stroke(
        rect,
        2.5,
        Stroke::new(1.0_f32, accent.gamma_multiply(0.75)),
        egui::StrokeKind::Inside,
    );
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        code,
        FontId::proportional(9.5),
        roles().text,
    );
}

/// Paint a role group's timeline row band and aggregated member clip summary
/// bars (brighter when the group is collapsed).
pub(super) fn paint_group_timeline_row(
    painter: &egui::Painter,
    row_rect: Rect,
    visible: Rect,
    project: &Project,
    group_index: usize,
    bar_width: f32,
) {
    let Some(group) = project.lane_groups.get(group_index) else {
        return;
    };
    let accent = group_color(group.role.name());
    let band_fill = roles().panel.lerp_to_gamma(accent, 0.08);
    painter.rect_filled(row_rect.intersect(visible), 0.0, band_fill);
    painter.line_segment(
        [row_rect.left_bottom(), row_rect.right_bottom()],
        Stroke::new(1.0_f32, accent.gamma_multiply(0.45)),
    );
    let summary_alpha = if group.collapsed { 0.85 } else { 0.38 };
    let bar_fill = accent.gamma_multiply(summary_alpha);
    let tick_w = bar_width / TICKS_PER_BAR as f32;
    let margin_y = (row_rect.height() * 0.24).max(3.0);
    let band_top = row_rect.top() + margin_y;
    let band_bottom = (row_rect.bottom() - margin_y).max(band_top + 2.0);
    for clip in &project.clips {
        if !group.tracks.contains(&clip.track) {
            continue;
        }
        let left = row_rect.left() + clip.start_tick as f32 * tick_w;
        let width = (clip.length_ticks as f32 * tick_w - 1.0).max(3.0);
        let summary = Rect::from_min_max(
            Pos2::new(left, band_top),
            Pos2::new(left + width, band_bottom),
        );
        if visible.intersects(summary) {
            painter.rect_filled(summary, 2.5, bar_fill);
        }
    }
}
