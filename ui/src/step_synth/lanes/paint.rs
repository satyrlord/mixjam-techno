//! A single scale per lane. Signed values grow from the zero line.
use super::*;

impl LaneRow {
    pub(super) fn paint(
        &self,
        ui: &egui::Ui,
        state: &StepSynthState,
        editor: &Editor,
        focused: bool,
    ) {
        let accent = if theme::hardware() {
            theme::HARDWARE_LIT
        } else {
            controls::Palette::Olive.accent()
        };
        let length = self.target.length(state);
        for step in self.columns.first..self.columns.end() {
            let cell = self
                .columns
                .span(step, step + 1, self.bounds.top(), self.bounds.bottom())
                .shrink(2.0);
            if editor.selected(step) {
                ui.painter()
                    .rect_filled(cell.expand(1.0), 1.0, accent.gamma_multiply(0.3));
            }
            let enabled = self.target.enabled(state, step);
            let value = self.target.value(state, step);
            let alpha = if step < length { 1.0 } else { 0.45 };
            if self.target.lane.is_flag() {
                flag(ui.painter(), cell.center(), enabled, value, alpha);
            } else if enabled {
                numeric(ui.painter(), cell, self.target.lane, value, accent, alpha);
            }
            if focused && editor.step == step {
                ui.painter().rect_stroke(
                    cell.expand(1.0),
                    1.0,
                    Stroke::new(1.0_f32, roles().legend),
                    egui::StrokeKind::Inside,
                );
            }
        }
    }
}

fn flag(painter: &egui::Painter, center: Pos2, enabled: bool, value: i32, alpha: f32) {
    if !enabled {
        painter.circle_filled(center, 1.5, roles().legend.gamma_multiply(0.25));
    } else if value != 0 {
        painter.circle_filled(center, 5.0, roles().coral.gamma_multiply(alpha));
    } else {
        painter.circle_stroke(
            center,
            4.5,
            Stroke::new(1.0_f32, roles().legend.gamma_multiply(0.6 * alpha)),
        );
    }
}

fn numeric(
    painter: &egui::Painter,
    mut cell: Rect,
    lane: Lane,
    value: i32,
    accent: Color32,
    alpha: f32,
) {
    let range = lane.range();
    let level = value as f32 / *range.end() as f32;
    let fill = accent.gamma_multiply(alpha);
    if *range.start() < 0 {
        stem(painter, cell, level, fill);
        return;
    }
    if matches!(lane, Lane::Flam | Lane::Roll) && value > 0 {
        let (font, ink) = well_text_style(11.0);
        painter.text(
            cell.center_top() + Vec2::new(0.0, 7.0),
            Align2::CENTER_CENTER,
            value_text(lane, value),
            font,
            ink.gamma_multiply(alpha),
        );
        cell.min.y += 14.0;
    }
    let height = (cell.height() * level).round().max(1.0);
    let bar = cell
        .shrink2(Vec2::new(2.0, 0.0))
        .with_min_y(cell.bottom() - height);
    let color = if value == 0 {
        fill.gamma_multiply(0.45)
    } else {
        fill
    };
    painter.rect_filled(bar, 1.0, color);
}

fn stem(painter: &egui::Painter, cell: Rect, level: f32, fill: Color32) {
    let center = cell.center();
    painter.hline(
        cell.x_range(),
        center.y,
        Stroke::new(1.0_f32, fill.gamma_multiply(0.45)),
    );
    if level == 0.0 {
        return;
    }
    let height = (cell.height() * 0.5 * level.abs()).round().max(2.0);
    let tip = center.y - height * level.signum();
    let stem = Rect::from_two_pos(center - Vec2::new(1.5, 0.0), Pos2::new(center.x + 1.5, tip));
    painter.rect_filled(stem, 0.0, fill);
    let cap = Pos2::new(center.x, tip + level.signum());
    painter.rect_filled(Rect::from_center_size(cap, Vec2::new(10.0, 2.0)), 1.0, fill);
}
