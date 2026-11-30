//! The Visualizer window's place on the desktop, which the options keep.

use super::*;

const DEFAULT_SIZE: [f32; 2] = [1040.0, 660.0];
const MIN_SIZE: [f32; 2] = [560.0, 360.0];
/// A move or a resize goes into the options this long after the last one.
const SAVE_DELAY: Duration = Duration::from_millis(400);

/// Where the window opened, and a place that the options do not hold yet.
#[derive(Default)]
pub(super) struct Placement {
    pub(super) initial: Option<[f32; 4]>,
    moved: Option<([f32; 4], Instant)>,
}

impl Placement {
    /// How long until `rect` goes into the options, which hold `saved`, or
    /// `None` when they have it.
    fn due_in(
        &mut self,
        rect: Option<[f32; 4]>,
        saved: Option<[f32; 4]>,
        now: Instant,
    ) -> Option<Duration> {
        let Some(rect) = rect.filter(|&rect| differs(saved, rect)) else {
            self.moved = None;
            return None;
        };
        let since = match self.moved {
            Some((last, since)) if last == rect => since,
            _ => now,
        };
        self.moved = Some((rect, since));
        Some(SAVE_DELAY.saturating_sub(now.duration_since(since)))
    }
}

impl MixJamApp {
    /// Put the window's place in the options when it has settled.
    pub(super) fn save_settled_visualizer_rect(&mut self, ctx: &egui::Context) {
        let rect = self.visualizer_rect();
        let saved = self.session.options().visualizer.window_rect;
        match self
            .visualizer
            .placement
            .due_in(rect, saved, Instant::now())
        {
            Some(Duration::ZERO) => self.commit_visualizer_rect(),
            Some(delay) => ctx.request_repaint_after(delay),
            None => {}
        }
    }

    /// Put the window's place in the options now.
    pub(super) fn commit_visualizer_rect(&mut self) {
        let mut options = self.session.options().visualizer.clone();
        if let Some(rect) = self.visualizer_rect()
            && differs(options.window_rect, rect)
        {
            options.window_rect = Some(rect);
            self.remember_visualizer(options);
        }
    }

    fn visualizer_rect(&self) -> Option<[f32; 4]> {
        let shared = self.visualizer.shared.lock().ok()?;
        shared.window_rect
    }
}

/// The window's outer corner and inner size, as the builder takes them. A
/// window that fills the screen or is minimized keeps its last place.
pub(super) fn window_rect(viewport: &egui::ViewportInfo) -> Option<[f32; 4]> {
    if [viewport.fullscreen, viewport.maximized, viewport.minimized].contains(&Some(true)) {
        return None;
    }
    let corner = viewport.outer_rect?.min;
    let size = viewport.inner_rect?.size();
    (size.x >= 480.0 && size.y >= 320.0).then_some([corner.x, corner.y, size.x, size.y])
}

/// Whether `rect` is another place than `saved`, beyond rounding.
pub(super) fn differs(saved: Option<[f32; 4]>, rect: [f32; 4]) -> bool {
    saved.is_none_or(|saved| {
        saved
            .iter()
            .zip(rect)
            .any(|(saved, now)| (saved - now).abs() >= 2.0)
    })
}

pub(super) fn viewport_builder(rect: Option<[f32; 4]>) -> egui::ViewportBuilder {
    let builder = egui::ViewportBuilder::default()
        .with_title("Visualizer")
        .with_min_inner_size(MIN_SIZE);
    match rect {
        Some([x, y, w, h]) => builder.with_position([x, y]).with_inner_size([w, h]),
        None => builder.with_inner_size(DEFAULT_SIZE),
    }
}

/// The saved place, if a monitor still shows its title bar. A window that
/// opens where a monitor was cannot be seen or moved.
pub(super) fn on_a_monitor(rect: [f32; 4]) -> bool {
    let [x, y, w, _] = rect;
    monitor_shows(x as i32, y as i32, (x + w) as i32, y as i32 + 32)
}

#[cfg(windows)]
fn monitor_shows(left: i32, top: i32, right: i32, bottom: i32) -> bool {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONULL, MonitorFromRect};
    let rect = RECT {
        left,
        top,
        right,
        bottom,
    };
    // SAFETY: The call only reads the rectangle, which outlives it.
    let monitor = unsafe { MonitorFromRect(&raw const rect, MONITOR_DEFAULTTONULL) };
    !monitor.is_invalid()
}

#[cfg(not(windows))]
fn monitor_shows(_left: i32, _top: i32, _right: i32, _bottom: i32) -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, h))
    }

    #[test]
    fn a_place_is_the_outer_corner_and_the_inner_size() {
        let normal = egui::ViewportInfo {
            outer_rect: Some(rect(100.0, 50.0, 816.0, 639.0)),
            inner_rect: Some(rect(108.0, 81.0, 800.0, 600.0)),
            ..Default::default()
        };
        assert_eq!(window_rect(&normal), Some([100.0, 50.0, 800.0, 600.0]));
        let builder = viewport_builder(window_rect(&normal));
        assert_eq!(builder.position, Some(Pos2::new(100.0, 50.0)));
        assert_eq!(builder.inner_size, Some(Vec2::new(800.0, 600.0)));

        let on = Some(true);
        for filled in [
            egui::ViewportInfo {
                fullscreen: on,
                ..normal.clone()
            },
            egui::ViewportInfo {
                maximized: on,
                ..normal.clone()
            },
            egui::ViewportInfo {
                minimized: on,
                ..normal.clone()
            },
        ] {
            assert_eq!(window_rect(&filled), None);
        }
    }

    #[test]
    fn a_place_goes_into_the_options_when_it_settles() {
        let mut placement = Placement::default();
        let start = Instant::now();
        let saved = Some([0.0, 0.0, 800.0, 600.0]);
        assert_eq!(placement.due_in(saved, saved, start), None);
        assert_eq!(
            placement.due_in(Some([1.0, 0.0, 800.0, 600.0]), saved, start),
            None,
            "rounding is not a move"
        );
        // While the window moves, the wait starts again.
        let mut at = start;
        for x in [40.0, 80.0, 120.0] {
            let delay = placement.due_in(Some([x, 0.0, 800.0, 600.0]), saved, at);
            assert_eq!(delay, Some(SAVE_DELAY));
            at += Duration::from_millis(300);
        }
        let rest = Some([120.0, 0.0, 800.0, 600.0]);
        assert_eq!(
            placement.due_in(rest, saved, at),
            Some(Duration::from_millis(100))
        );
        at += Duration::from_millis(100);
        assert_eq!(placement.due_in(rest, saved, at), Some(Duration::ZERO));
        assert_eq!(placement.due_in(rest, rest, at), None);
    }

    #[cfg(windows)]
    #[test]
    fn a_place_outside_every_monitor_is_not_used() {
        assert!(!on_a_monitor([-200_000.0, -200_000.0, 800.0, 600.0]));
    }
}
