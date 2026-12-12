//! The note that full screen shows for a moment, because it hides the toolbar.

use super::super::theme;
use eframe::egui::{self, Color32, FontId, Rect, Vec2};
use std::time::Duration;

const NOTE: &str = "Esc leaves full screen";
/// How long the note stays, and how long it then takes to fade.
const STAY: f32 = 2.6;
const FADE: f32 = 0.6;

/// How much of the note shows `shown_for` after full screen began.
fn opacity(shown_for: Duration) -> f32 {
    (1.0 - (shown_for.as_secs_f32() - STAY) / FADE).clamp(0.0, 1.0)
}

/// Paint the note at the top of the window.
pub(super) fn paint_hint(ctx: &egui::Context, shown_for: Duration) {
    const PAD: Vec2 = Vec2::new(12.0, 7.0);
    let opacity = opacity(shown_for);
    if opacity < 0.01 {
        return;
    }
    let area = ctx.content_rect();
    let mut painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::new("visualizer-fullscreen-note"),
    ));
    painter.set_opacity(opacity);
    let font = FontId::proportional(theme::type_size::BODY);
    let galley = painter.layout_no_wrap(NOTE.to_owned(), font, Color32::WHITE);
    let size = galley.size() + PAD * 2.0;
    let rect = Rect::from_min_size(
        egui::Pos2::new(area.center().x - size.x / 2.0, area.top() + 20.0),
        size,
    );
    painter.rect_filled(
        rect,
        theme::roles().corner(6.0),
        Color32::from_black_alpha(190),
    );
    painter.galley(rect.min + PAD, galley, Color32::WHITE);
    ctx.request_repaint_after(Duration::from_millis(33));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_note_stays_long_enough_to_read_and_then_goes() {
        let at = |seconds| opacity(Duration::from_secs_f32(seconds));
        assert_eq!(at(0.0), 1.0);
        assert_eq!(at(STAY), 1.0);
        assert!((at(STAY + FADE / 2.0) - 0.5).abs() < 0.01);
        assert!(at(STAY + FADE) < 0.01);
        assert_eq!(at(60.0), 0.0);
    }
}
