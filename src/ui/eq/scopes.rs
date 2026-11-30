//! Scope row and response-curve widgets for the 3-theme Channel Strip window
//! and the Track Inspector.
use super::super::*;
use mixjam_techno::application::{
    TrackMeterReading,
    drive::{Drive, sample_drive_curve},
    eq::{ChannelEq, sample_channel_eq_curve},
    options::MeterDisplayRate,
};
use std::time::Duration;

const CURVE_POINTS: usize = 160;
const DRIVE_POINTS: usize = 128;
const GR_HISTORY_LEN: usize = 72;
const EQ_MAX_DB: f32 = 18.0;
const GR_MAX_DB: f32 = 24.0;
const SHARED_GR_SCALE_DB: f32 = 12.0;
const DISPLAY_MUTED: Color32 = Color32::from_rgb(150, 160, 152);
const BAR_OFF: Color32 = Color32::from_rgb(38, 36, 28);

fn display_grid() -> Color32 {
    Color32::from_rgba_unmultiplied(150, 170, 160, 24)
}

fn display_axis() -> Color32 {
    Color32::from_rgba_unmultiplied(150, 170, 160, 56)
}

fn display_divider() -> Color32 {
    Color32::from_rgba_unmultiplied(120, 140, 130, 51)
}

#[derive(Clone, Copy)]
pub(super) struct Dynamics {
    reading: Option<(u32, TrackMeterReading)>,
    interval: Duration,
}

impl Dynamics {
    pub(super) fn read(session: &Session, track: usize) -> Self {
        Self {
            reading: session
                .playing_mix()
                .then(|| (session.master_meters().run, session.track_meters(track))),
            interval: Duration::from_millis(
                if session.options().meter_display_rate == MeterDisplayRate::Reduced {
                    67
                } else {
                    33
                },
            ),
        }
    }

    fn traces(&self, ui: &egui::Ui) -> [[f32; GR_HISTORY_LEN]; 2] {
        let now = ui.input(|input| input.time);
        let id = ui.id().with("track-reduction-history");
        let traces = ui.ctx().data_mut(|data| {
            let history = data.get_temp_mut_or_default::<GrHistory>(id);
            if let Some((run, reading)) = self.reading {
                history.record(run, reading, now, self.interval);
            } else {
                *history = GrHistory::default();
            }
            history.samples
        });
        if self.reading.is_some() {
            ui.ctx().request_repaint_after(self.interval);
        }
        traces
    }

    pub(super) fn show(self, ui: &egui::Ui, rect: Rect, track: usize) {
        let traces = self.traces(ui);

        let gap = 4.0;
        let width = (rect.width() - gap) * 0.5;
        let size = Vec2::new(width, rect.height());
        for (index, (title, processor, accent)) in [
            ("Comp GR", "compressor", roles().sections[4]),
            ("Duck GR", "ducker", roles().sections[2]),
        ]
        .into_iter()
        .enumerate()
        {
            let min = rect.min + Vec2::new(index as f32 * (width + gap), 0.0);
            let history = &traces[index];
            let reduction = history[GR_HISTORY_LEN - 1];
            controls::instrument::gr_history_scope(
                ui,
                Rect::from_min_size(min, size),
                title,
                history,
                GR_MAX_DB,
                reduction,
                accent,
            );
            ui.ctx()
                .accesskit_node_builder(ui.id().with(title), |node| {
                    node.set_role(egui::accesskit::Role::Meter);
                    node.set_label(format!("Track {} {processor} gain reduction", track + 1));
                    node.set_numeric_value(f64::from(reduction));
                });
        }
    }
}

#[derive(Clone)]
struct GrHistory {
    samples: [[f32; GR_HISTORY_LEN]; 2],
    pending: [f32; 2],
    run: Option<u32>,
    next: f64,
    /// The time of the last reading. A window that comes back after a gap,
    /// such as a return to its track, starts a new history.
    seen: Option<f64>,
}

/// A gap in readings longer than this starts a new history.
const GR_STALE_SECONDS: f64 = 0.5;

impl Default for GrHistory {
    fn default() -> Self {
        Self {
            samples: [[0.0; GR_HISTORY_LEN]; 2],
            pending: [0.0; 2],
            run: None,
            next: 0.0,
            seen: None,
        }
    }
}

impl GrHistory {
    fn record(&mut self, run: u32, reading: TrackMeterReading, now: f64, interval: Duration) {
        let stale = self.seen.is_some_and(|seen| now - seen > GR_STALE_SECONDS);
        if self.run != Some(run) || stale {
            *self = Self {
                run: Some(run),
                ..Self::default()
            };
        }
        self.seen = Some(now);
        self.pending[0] = self.pending[0].max(reading.compressor_gr_db);
        self.pending[1] = self.pending[1].max(reading.ducker_gr_db);
        if now >= self.next {
            for (samples, peak) in self.samples.iter_mut().zip(self.pending) {
                samples.copy_within(1.., 0);
                samples[GR_HISTORY_LEN - 1] = peak;
            }
            self.pending = [0.0; 2];
            self.next = now + interval.as_secs_f64();
        }
    }
}

fn register_eq_region(ui: &egui::Ui, rect: Rect, name: &str) {
    let a11y_name = format!("{name} response curve");
    let response = ui.interact(rect, ui.id().with(&a11y_name), Sense::hover());
    view::name_region(response, &a11y_name);
}

fn register_drive_region(ui: &egui::Ui, rect: Rect, track: usize) {
    let label = format!("Track {} drive transfer curve", track + 1);
    let response = ui.interact(rect, ui.id().with(&label), Sense::hover());
    view::name_region(response, &label).hover_hint(
        "Static transfer curve with Mix and Output. Focus and level matching act on the audio.",
    );
}

/// Draw the track's frequency-response curve inside `rect` and register its
/// AccessKit region as `"{name} response curve"`. Shared with the Inspector.
pub(in super::super) fn response_curve(ui: &mut egui::Ui, rect: Rect, eq: &ChannelEq, name: &str) {
    let curve = sample_channel_eq_curve(eq, CURVE_POINTS);
    let accent = roles().sections[1];
    controls::instrument::eq_response_scope(ui, rect, "EQ Curve", &curve, EQ_MAX_DB, eq.on, accent);
    register_eq_region(ui, rect, name);
}

/// Draw the static waveshaper transfer curve for `drive` inside `rect`.
pub(super) fn drive_scope(ui: &mut egui::Ui, rect: Rect, drive: &Drive, track: usize) {
    let curve = sample_drive_curve(drive, DRIVE_POINTS);
    let accent = if drive.on {
        roles().sections[5]
    } else {
        roles().disabled_text
    };
    controls::instrument::scope_frame(ui, rect, "Drive Curve", &curve, accent);
    register_drive_region(ui, rect, track);
}

/// Paint the unified 4-pane Channel Strip scope display inside one hardware recess.
pub(super) fn shared_display(
    ui: &egui::Ui,
    rect: Rect,
    name: &str,
    track: usize,
    channel: &super::Channel,
    dynamics: Dynamics,
) {
    let painter = ui.painter();
    hardware::display::recess(painter, rect, hardware::display::SCOPE_RADIUS);
    let sx = rect.width() / 736.0;
    let pane = |x0: f32, x1: f32| {
        Rect::from_min_max(
            Pos2::new(rect.left() + x0 * sx, rect.top()),
            Pos2::new(rect.left() + x1 * sx, rect.bottom()),
        )
    };
    let div_stroke = Stroke::new(1.0_f32, display_divider());
    for d in [332.0, 528.0, 632.0] {
        let x = rect.left() + d * sx;
        painter.line_segment(
            [
                Pos2::new(x, rect.top() + 6.0),
                Pos2::new(x, rect.bottom() - 6.0),
            ],
            div_stroke,
        );
    }
    paint_shared_eq_pane(ui, pane(0.0, 332.0), &channel.eq, name);
    paint_shared_drive_pane(ui, pane(332.0, 528.0), &channel.drive, track);
    let traces = dynamics.traces(ui);
    paint_reduction_pane(
        ui,
        pane(528.0, 632.0),
        ("Comp", "compressor"),
        traces[0][GR_HISTORY_LEN - 1],
        track,
    );
    paint_reduction_pane(
        ui,
        pane(632.0, 736.0),
        ("Duck", "ducker"),
        traces[1][GR_HISTORY_LEN - 1],
        track,
    );
    hardware::display::glass(ui, rect, hardware::display::SCOPE_RADIUS);
}

fn fill_eq_area(painter: &egui::Painter, poly: &[Pos2], zero_y: f32, fill: Color32) {
    if poly.len() < 2 {
        return;
    }
    let mut mesh = egui::Mesh::default();
    for (i, &p) in poly.iter().enumerate() {
        let top = mesh.vertices.len() as u32;
        mesh.colored_vertex(p, fill);
        mesh.colored_vertex(Pos2::new(p.x, zero_y), fill);
        if i > 0 {
            mesh.add_triangle(top - 2, top - 1, top);
            mesh.add_triangle(top - 1, top + 1, top);
        }
    }
    painter.add(mesh);
}

fn paint_eq_grid(painter: &egui::Painter, rect: Rect, plot: Rect) {
    for (i, frac) in [0.25_f32, 0.5, 0.75].into_iter().enumerate() {
        let y = plot.top() + frac * plot.height();
        let stroke = if i == 1 {
            display_axis()
        } else {
            display_grid()
        };
        painter.line_segment(
            [Pos2::new(plot.left(), y), Pos2::new(plot.right(), y)],
            Stroke::new(1.0_f32, stroke),
        );
    }
    controls::instrument::draw_eq_freq_grid(
        painter,
        plot,
        display_grid(),
        rect.bottom() - 9.0,
        FontId::new(10.0, theme::value_family()),
        DISPLAY_MUTED,
    );
}

fn paint_shared_eq_pane(ui: &egui::Ui, rect: Rect, eq: &ChannelEq, name: &str) {
    let painter = ui.painter();
    hardware::panel::print(
        painter,
        Pos2::new(rect.left() + 10.0, rect.top() + 11.0),
        Align2::LEFT_CENTER,
        "EQ",
        DISPLAY_MUTED,
    );
    let curve = sample_channel_eq_curve(eq, CURVE_POINTS);
    let summary = controls::instrument::eq_summary_text(&curve, eq.on, (!eq.on).then_some("OFF"));
    painter.text(
        Pos2::new(rect.right() - 10.0, rect.top() + 11.0),
        Align2::RIGHT_CENTER,
        &summary,
        FontId::new(10.0, theme::value_family()),
        DISPLAY_MUTED,
    );
    let plot = Rect::from_min_max(
        Pos2::new(rect.left() + 10.0, rect.top() + 22.0),
        Pos2::new(rect.right() - 10.0, rect.bottom() - 18.0),
    );
    paint_eq_grid(painter, rect, plot);
    let poly = controls::instrument::eq_curve_points(plot, &curve, EQ_MAX_DB);
    if eq.on {
        fill_eq_area(
            painter,
            &poly,
            plot.center().y,
            theme::HARDWARE_LIT.gamma_multiply(0.055),
        );
    }
    let trace_color = if eq.on {
        theme::HARDWARE_LIT
    } else {
        theme::HARDWARE_LIT.gamma_multiply(0.45)
    };
    hardware::display::trace(painter, poly, trace_color);
    controls::instrument::hover_access_label(ui, rect, "EQ Curve", summary);
    register_eq_region(ui, rect, name);
}

fn paint_shared_drive_pane(ui: &egui::Ui, rect: Rect, drive: &Drive, track: usize) {
    let painter = ui.painter();
    hardware::panel::print(
        painter,
        Pos2::new(rect.left() + 10.0, rect.top() + 11.0),
        Align2::LEFT_CENTER,
        "Drive",
        DISPLAY_MUTED,
    );
    if !drive.on {
        painter.text(
            Pos2::new(rect.right() - 10.0, rect.top() + 11.0),
            Align2::RIGHT_CENTER,
            "OFF",
            FontId::new(10.0, theme::value_family()),
            DISPLAY_MUTED,
        );
    }
    let plot = Rect::from_min_max(
        Pos2::new(rect.left() + 10.0, rect.top() + 24.0),
        Pos2::new(rect.right() - 10.0, rect.bottom() - 12.0),
    );
    let y_of = |v: f32| plot.center().y - v.clamp(-1.2, 1.2) * (plot.height() * 0.4);
    painter.line_segment(
        [plot.left_center(), plot.right_center()],
        Stroke::new(1.0_f32, display_grid()),
    );
    painter.line_segment(
        [plot.center_top(), plot.center_bottom()],
        Stroke::new(1.0_f32, display_grid()),
    );
    painter.line_segment(
        [
            Pos2::new(plot.left(), y_of(-1.0)),
            Pos2::new(plot.right(), y_of(1.0)),
        ],
        Stroke::new(1.0_f32, display_axis()),
    );
    let curve = sample_drive_curve(drive, DRIVE_POINTS);
    let denom = (curve.len() - 1).max(1) as f32;
    let poly: Vec<Pos2> = curve
        .iter()
        .enumerate()
        .map(|(i, &v)| Pos2::new(plot.left() + (i as f32 / denom) * plot.width(), y_of(v)))
        .collect();
    let trace_color = if drive.on {
        theme::HARDWARE_LIT
    } else {
        theme::HARDWARE_LIT.gamma_multiply(0.45)
    };
    hardware::display::trace(painter, poly, trace_color);
    let summary =
        controls::instrument::transfer_summary_text(drive.on, (!drive.on).then_some("Off"));
    controls::instrument::hover_access_label(ui, rect, "Drive Curve", summary);
    register_drive_region(ui, rect, track);
}

fn paint_reduction_pane(
    ui: &egui::Ui,
    rect: Rect,
    names: (&str, &str),
    reduction_db: f32,
    track: usize,
) {
    let (title, processor) = names;
    let painter = ui.painter();
    hardware::panel::print(
        painter,
        Pos2::new(rect.left() + 10.0, rect.top() + 11.0),
        Align2::LEFT_CENTER,
        title,
        DISPLAY_MUTED,
    );
    let active = reduction_db >= 0.05;
    let readout = controls::instrument::reduction_text(reduction_db);
    let readout_color = if active {
        theme::HARDWARE_AMBER
    } else {
        DISPLAY_MUTED
    };
    painter.text(
        Pos2::new(rect.right() - 8.0, rect.top() + 11.0),
        Align2::RIGHT_CENTER,
        &readout,
        FontId::new(10.0, theme::value_family()),
        readout_color,
    );
    let lit = if active {
        ((reduction_db / SHARED_GR_SCALE_DB).clamp(0.0, 1.0) * 12.0)
            .ceil()
            .min(12.0) as usize
    } else {
        0
    };
    let bar_w = (rect.width() - 44.0).max(20.0);
    for i in 0..12 {
        let color = if i < lit {
            theme::HARDWARE_AMBER
        } else {
            BAR_OFF
        };
        let bar = Rect::from_min_size(
            Pos2::new(rect.left() + 34.0, rect.top() + 24.0 + i as f32 * 6.0),
            Vec2::new(bar_w, 4.0),
        );
        painter.rect_filled(bar, 1.0, color);
    }
    for (n, mark) in [(0, "0"), (3, "3"), (6, "6"), (9, "9"), (11, "12")] {
        painter.text(
            Pos2::new(rect.left() + 26.0, rect.top() + 26.0 + n as f32 * 6.0),
            Align2::RIGHT_CENTER,
            mark,
            FontId::new(9.0, theme::value_family()),
            DISPLAY_MUTED,
        );
    }
    let a11y_label = format!("Track {} {processor} gain reduction", track + 1);
    let response = ui.interact(rect, ui.id().with(&a11y_label), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &a11y_label));
    response.ctx.accesskit_node_builder(response.id, |node| {
        node.set_role(egui::accesskit::Role::Meter);
        node.set_label(a11y_label);
        node.set_numeric_value(f64::from(reduction_db));
        node.set_value(format!("Current reduction {readout}"));
    });
    response.hover_hint(format!("{title} GR: Current reduction {readout}"));
}

#[cfg(test)]
#[test]
fn reduced_history_keeps_both_peaks_and_resets_on_a_new_run() {
    let mut history = GrHistory::default();
    let interval = Duration::from_millis(67);
    let both = |compressor_gr_db, ducker_gr_db| TrackMeterReading {
        compressor_gr_db,
        ducker_gr_db,
    };
    let last = GR_HISTORY_LEN - 1;
    history.record(1, both(4.0, 2.0), 0.0, interval);
    history.record(1, both(7.0, 3.0), 0.03, interval);
    history.record(1, both(6.0, 5.0), 0.06, interval);
    assert_eq!(
        [history.samples[0][last], history.samples[1][last]],
        [4.0, 2.0]
    );
    history.record(1, both(1.0, 1.0), 0.07, interval);
    assert_eq!(
        [history.samples[0][last], history.samples[1][last]],
        [7.0, 5.0]
    );
    history.record(2, both(1.5, 0.5), 0.08, interval);
    assert_eq!(
        [history.samples[0][last], history.samples[1][last]],
        [1.5, 0.5]
    );
    assert_eq!(
        [history.samples[0][last - 1], history.samples[1][last - 1]],
        [0.0, 0.0]
    );
    // A window that was not drawn for a while drops its old trace.
    history.record(2, both(2.5, 1.5), 1.0, interval);
    assert_eq!(
        [history.samples[0][last], history.samples[1][last]],
        [2.5, 1.5]
    );
    assert_eq!(
        [history.samples[0][last - 1], history.samples[1][last - 1]],
        [0.0, 0.0]
    );
}

#[cfg(test)]
#[test]
fn reduction_is_amber_only_when_active() {
    let ctx = egui::Context::default();
    configure_style(&ctx);
    let paint_for = |reduction_db: f32| {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(120.0, 112.0))),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    theme::with_hardware(|| {
                        paint_reduction_pane(
                            ui,
                            Rect::from_min_size(Pos2::ZERO, Vec2::new(104.0, 104.0)),
                            ("Comp", "compressor"),
                            reduction_db,
                            0,
                        );
                    });
                });
            },
        )
    };
    let amber_counts = |output: &egui::FullOutput| {
        let rects = output
            .shapes
            .iter()
            .filter(|shape| match &shape.shape {
                egui::Shape::Rect(rect) => rect.fill == theme::HARDWARE_AMBER,
                _ => false,
            })
            .count();
        let texts = output
            .shapes
            .iter()
            .filter(|shape| match &shape.shape {
                egui::Shape::Text(text) => text
                    .galley
                    .job
                    .sections
                    .iter()
                    .any(|section| section.format.color == theme::HARDWARE_AMBER),
                _ => false,
            })
            .count();
        (rects, texts)
    };
    for idle_db in [0.0_f32, 0.02] {
        let output = paint_for(idle_db);
        assert_eq!(
            amber_counts(&output),
            (0, 0),
            "idle reduction {idle_db} dB must show no amber"
        );
    }
    let active = paint_for(4.5);
    let (rects, texts) = amber_counts(&active);
    assert!(rects >= 4, "active reduction must light amber segments");
    assert_eq!(texts, 1, "active reduction readout must be amber");
}
