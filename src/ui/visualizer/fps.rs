//! The frame counter: the frames that the window drew in the last second.

use eframe::egui::{self, Color32, FontId, Pos2, Rect, Vec2};
use mixjam_techno::application::options::ScreenCorner;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// The frames that the count holds.
const SPAN: Duration = Duration::from_secs(1);
/// How often the number on the screen changes, so it can be read.
const REFRESH: Duration = Duration::from_millis(500);
/// Shortest history that forms a rate, so a back-to-back layout pair at
/// open or restore does not flash a thousand-FPS spike.
const MIN_SPAN: Duration = Duration::from_millis(250);

#[derive(Default)]
pub(super) struct FpsMeter {
    frames: VecDeque<Instant>,
    shown: Option<u32>,
    shown_at: Option<Instant>,
}

impl FpsMeter {
    /// Count a frame that starts at `now`, and return the rate to show.
    pub(super) fn frame(&mut self, now: Instant) -> Option<u32> {
        self.frames.push_back(now);
        while self
            .frames
            .front()
            .is_some_and(|&first| now.duration_since(first) > SPAN)
        {
            self.frames.pop_front();
        }
        let due = self
            .shown_at
            .is_none_or(|at| now.duration_since(at) >= REFRESH);
        if let Some(&first) = self.frames.front()
            && due
            && self.frames.len() >= 2
            && now.duration_since(first) >= MIN_SPAN
        {
            let span = now.duration_since(first).as_secs_f64();
            self.shown = Some(((self.frames.len() - 1) as f64 / span).round() as u32);
            self.shown_at = Some(now);
        }
        self.shown
    }
}

/// Paint the rate in `corner` of the part of the window that the toolbar
/// leaves.
pub(super) fn paint(ctx: &egui::Context, corner: ScreenCorner, fps: Option<u32>) {
    const MARGIN: f32 = 8.0;
    const PAD: Vec2 = Vec2::new(6.0, 3.0);
    let area = ctx.available_rect();
    let text = fps.map_or_else(|| "-- FPS".to_owned(), |fps| format!("{fps} FPS"));
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::new("visualizer-fps"),
    ));
    let galley = painter.layout_no_wrap(text, FontId::monospace(12.0), Color32::from_gray(225));
    let size = galley.size() + PAD * 2.0;
    let min = match corner {
        ScreenCorner::TopLeft => area.left_top() + Vec2::splat(MARGIN),
        ScreenCorner::TopRight => Pos2::new(area.right() - MARGIN - size.x, area.top() + MARGIN),
        ScreenCorner::BottomLeft => {
            Pos2::new(area.left() + MARGIN, area.bottom() - MARGIN - size.y)
        }
        ScreenCorner::BottomRight => area.right_bottom() - Vec2::splat(MARGIN) - size,
    };
    let rect = Rect::from_min_size(min, size);
    painter.rect_filled(rect, 3.0, Color32::from_black_alpha(160));
    painter.galley(rect.min + PAD, galley, Color32::WHITE);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_counter_shows_the_frames_of_the_last_second_twice_a_second() {
        let start = Instant::now();
        let mut meter = FpsMeter::default();
        assert_eq!(meter.frame(start), None, "one frame has no rate");
        let at = |ms: u64| start + Duration::from_millis(ms);
        assert_eq!(
            meter.frame(at(1)),
            None,
            "an immediate second layout pass does not invent a 1000-FPS spike"
        );
        meter = FpsMeter::default();
        let _ = meter.frame(start);
        let mut shown = None;
        // 60 frames a second for two seconds.
        for frame in 1..=120 {
            shown = meter.frame(at(frame * 1000 / 60));
        }
        assert_eq!(shown, Some(60));
        // At 30 FPS the number changes at most once in each refresh time.
        let mut changed_at: Vec<u64> = Vec::new();
        let mut last = shown;
        for frame in 1..=60 {
            let ms = 2000 + frame * 1000 / 30;
            let now = meter.frame(at(ms));
            if now != last {
                changed_at.push(ms);
            }
            last = now;
        }
        assert_eq!(last, Some(30));
        assert!(!changed_at.is_empty());
        assert!(
            changed_at.windows(2).all(|pair| pair[1] - pair[0] >= 500),
            "{changed_at:?}"
        );
        // After a long pause, a two-frame wake burst keeps the previous reading
        // instead of dividing by a 1 ms gap.
        let _ = meter.frame(at(6000));
        assert_eq!(meter.frame(at(6001)), Some(30));
    }
}
