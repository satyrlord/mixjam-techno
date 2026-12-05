//! The Trim range editor: the whole source as a waveform, the kept range lit
//! in the accent and the rest dimmed, with a handle at each end. Drag a
//! handle to move that end; drag anywhere else to select a new range. Every
//! edge sits on a whole pixel, so the handles stay sharp.
use super::*;

/// How far from a handle, in points, a press still takes that handle.
const GRAB: f32 = 8.0;

/// What a drag in the waveform moves.
#[derive(Clone, Copy)]
enum Grab {
    Start,
    End,
    /// A new range from the frame where the drag began.
    New(u64),
}

/// Draw the editor in `rect` and apply the user's drags to `start` and `end`.
pub(super) fn editor(
    ui: &mut egui::Ui,
    rect: Rect,
    source: &Source<'_>,
    start: &mut u64,
    end: &mut u64,
) {
    let accent = if theme::hardware() {
        theme::HARDWARE_LIT
    } else {
        TRIM_ACCENT
    };
    let (_, trace, grid, _) = controls::instrument::scope_well(ui, rect, accent);
    let plot = Rect::from_min_max(
        (rect.min + Vec2::new(6.0, 6.0)).round(),
        (rect.max - Vec2::new(6.0, 6.0)).round(),
    );
    if let Some(notice) = absent_notice(source) {
        paint_notice(ui.painter(), plot, notice, false);
        return;
    }
    let response = ui.interact(rect, ui.id().with("trim-waveform"), Sense::click_and_drag());
    named(&response, egui::WidgetType::Other, "Trim waveform");
    let response = response.hover_hint(
        "Drag a handle to move the start or the end. Drag anywhere else to select a new range.",
    );
    drag(ui, &response, plot, source.frames, start, end);
    let valid = *start < *end && *end <= source.frames;
    let span = valid.then(|| handle_span(plot, source.frames, *start, *end));
    resize_cursor(ui, &response, span);
    let painter = ui.painter().with_clip_rect(plot);
    painter.line_segment(
        [plot.left_center(), plot.right_center()],
        Stroke::new(1.0_f32, grid),
    );
    paint_wave(&painter, plot, &source.peaks, span, trace);
    match span {
        Some((x0, x1)) => paint_range(&painter, plot, x0, x1, trace),
        None => paint_notice(&painter, plot, "Invalid trim range", true),
    }
}

/// The resize cursor while the pointer is over a handle.
fn resize_cursor(ui: &egui::Ui, response: &Response, span: Option<(f32, f32)>) {
    let near = |pointer: Pos2, (x0, x1): (f32, f32)| {
        (pointer.x - x0).abs() <= GRAB || (pointer.x - x1).abs() <= GRAB
    };
    if response.hovered()
        && let (Some(span), Some(pointer)) = (span, response.hover_pos())
        && near(pointer, span)
    {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
    }
}

/// The message that stands in for the waveform when there is no audio.
fn absent_notice(source: &Source<'_>) -> Option<&'static str> {
    if source.missing {
        Some("Missing audio")
    } else if !source.available {
        Some("No sound selected")
    } else if source.frames == 0 {
        Some("No audio in this sound")
    } else {
        None
    }
}

/// The whole-pixel x of the start and end handles.
fn handle_span(plot: Rect, frames: u64, start: u64, end: u64) -> (f32, f32) {
    let at = |frame: u64| (plot.left() + frame as f32 / frames as f32 * plot.width()).round();
    let x0 = at(start);
    (x0, at(end).max(x0 + 1.0))
}

fn frame_at(plot: Rect, frames: u64, x: f32) -> u64 {
    let fraction = ((x - plot.left()) / plot.width()).clamp(0.0, 1.0);
    ((f64::from(fraction) * frames as f64).round() as u64).min(frames)
}

fn drag(
    ui: &egui::Ui,
    response: &Response,
    plot: Rect,
    frames: u64,
    start: &mut u64,
    end: &mut u64,
) {
    let grab_id = response.id.with("grab");
    if response.drag_started()
        && let Some(pointer) = ui.input(|input| input.pointer.press_origin())
    {
        let grab = pick_grab(plot, frames, *start, *end, pointer.x);
        ui.ctx().data_mut(|data| data.insert_temp(grab_id, grab));
    }
    if !response.dragged() {
        return;
    }
    let (Some(grab), Some(pointer)) = (
        ui.ctx().data(|data| data.get_temp::<Grab>(grab_id)),
        response.interact_pointer_pos(),
    ) else {
        return;
    };
    let frame = frame_at(plot, frames, pointer.x);
    (*start, *end) = moved(grab, frame, frames, *start, *end);
}

fn pick_grab(plot: Rect, frames: u64, start: u64, end: u64, x: f32) -> Grab {
    if start < end && end <= frames {
        let (x0, x1) = handle_span(plot, frames, start, end);
        let (to_start, to_end) = ((x - x0).abs(), (x - x1).abs());
        if to_end <= GRAB && to_end <= to_start {
            return Grab::End;
        }
        if to_start <= GRAB {
            return Grab::Start;
        }
    }
    Grab::New(frame_at(plot, frames, x))
}

/// The range after a drag of `grab` to `frame`: always at least one frame.
fn moved(grab: Grab, frame: u64, frames: u64, start: u64, end: u64) -> (u64, u64) {
    let last = frames.saturating_sub(1);
    match grab {
        Grab::Start => (frame.min(end.saturating_sub(1)).min(last), end),
        Grab::End => (start, frame.max(start + 1).min(frames)),
        Grab::New(anchor) => {
            let (low, high) = (anchor.min(frame), anchor.max(frame));
            let low = low.min(last);
            (low, high.max(low + 1).min(frames))
        }
    }
}

fn paint_notice(painter: &egui::Painter, plot: Rect, message: &str, error: bool) {
    let hw = theme::hardware();
    let color = match (error, hw) {
        (true, true) => theme::HARDWARE_CORAL,
        (true, false) => roles().coral,
        (false, true) => theme::HARDWARE_LEGEND_DIM,
        (false, false) => roles().legend.gamma_multiply(0.7),
    };
    painter.text(
        plot.center(),
        Align2::CENTER_CENTER,
        message,
        FontId::proportional(11.5),
        color,
    );
}

/// The waveform, one column per point, lit inside the kept range.
fn paint_wave(
    painter: &egui::Painter,
    plot: Rect,
    peaks: &PeakState,
    span: Option<(f32, f32)>,
    trace: Color32,
) {
    let peaks = match peaks {
        PeakState::Ready(peaks) => peaks,
        PeakState::Pending => {
            paint_notice(painter, plot, "Reading waveform…", false);
            return;
        }
        PeakState::Unavailable => {
            paint_notice(painter, plot, "Waveform not available", false);
            return;
        }
    };
    let dim = if theme::hardware() {
        theme::HARDWARE_LEGEND_DIM.gamma_multiply(0.55)
    } else {
        roles().legend.gamma_multiply(0.32)
    };
    let (columns, scale) =
        super::super::sounds::wave_columns(peaks, plot.width(), plot.height() / 2.0 - 1.0);
    let center = plot.center().y.round();
    let mut mesh = egui::Mesh::default();
    for (index, (low, high)) in columns.into_iter().enumerate() {
        let x = plot.left() + index as f32;
        let top = (center - high * scale).round();
        let bottom = (center - low * scale).round().max(top + 1.0);
        let lit = span.is_some_and(|(x0, x1)| x >= x0 && x < x1);
        mesh.add_colored_rect(
            Rect::from_min_max(Pos2::new(x, top), Pos2::new(x + 1.0, bottom)),
            if lit { trace } else { dim },
        );
    }
    painter.add(mesh);
}

/// The kept range: a faint wash, and a handle at each end with a tab that
/// points into the range.
fn paint_range(painter: &egui::Painter, plot: Rect, x0: f32, x1: f32, trace: Color32) {
    painter.rect_filled(
        Rect::from_min_max(Pos2::new(x0, plot.top()), Pos2::new(x1, plot.bottom())),
        0.0,
        Color32::from_rgba_unmultiplied(trace.r(), trace.g(), trace.b(), 26),
    );
    for (x, inward) in [(x0, 1.0), (x1, -1.0)] {
        let line = Rect::from_min_max(
            Pos2::new(x - 1.0, plot.top()),
            Pos2::new(x + 1.0, plot.bottom()),
        );
        painter.rect_filled(line, 0.0, trace);
        let tab_x = if inward > 0.0 { x + 1.0 } else { x - 7.0 };
        for y in [plot.top(), plot.bottom() - 6.0] {
            painter.rect_filled(
                Rect::from_min_size(Pos2::new(tab_x, y), Vec2::new(6.0, 6.0)),
                0.0,
                trace,
            );
        }
    }
}
