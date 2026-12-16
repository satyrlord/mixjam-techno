//! Analyzer mode UI: themed log-frequency spectrum, average/live/max-hold
//! traces, interactive hover readout, and spectral advice hints.

use super::super::HoverHints;
use super::super::theme::{self, roles};
use super::toolbar::{self, Mark};
use super::{VisualizerAction, draw_mode_tabs, draw_transport_group};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, Vec2};
use mixjam_techno::application::analysis::{
    AnalysisHint, ChannelMode, DisplayTilt, HintKind, MAX_HZ, MIN_HZ, SpectrumSmoothing,
    VisualizerSnapshot, tilt_offset_db,
};
use mixjam_techno::application::options::VisualizerOptions;
use std::sync::Arc;

const PLOT_MIN_DB: f32 = -90.0;
const PLOT_MAX_DB: f32 = 6.0;
const DB_TICKS: [f32; 8] = [0.0, -12.0, -24.0, -36.0, -48.0, -60.0, -72.0, -84.0];
const FREQ_TICKS: [(f32, &str); 10] = [
    (20.0, "20"),
    (50.0, "50"),
    (100.0, "100"),
    (200.0, "200"),
    (500.0, "500"),
    (1000.0, "1k"),
    (2000.0, "2k"),
    (5000.0, "5k"),
    (10_000.0, "10k"),
    (20_000.0, "20k"),
];
const NOTE_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

pub(in super::super) struct AnalyzerStageState<'a> {
    pub(in super::super) snapshot: &'a VisualizerSnapshot,
    pub(in super::super) frozen: bool,
    pub(in super::super) playing_mix: bool,
    pub(in super::super) fullscreen: bool,
    pub(in super::super) export_active: Option<bool>,
}

pub(in super::super) fn draw(
    ctx: &egui::Context,
    stage: &AnalyzerStageState<'_>,
    opts: &mut VisualizerOptions,
    opts_changed: &mut bool,
    action: &mut VisualizerAction,
) {
    if !stage.fullscreen {
        toolbar::show(ctx, "visualizer-toolbar", |ui| {
            draw_toolbar(ui, stage, opts, opts_changed, action);
        });
    }

    egui::CentralPanel::default()
        .frame(
            egui::Frame::new()
                .fill(roles().canvas)
                .inner_margin(egui::Margin::symmetric(12, 10)),
        )
        .show(ctx, |ui| {
            let total = ui.available_rect_before_wrap();
            ui.allocate_rect(total, Sense::hover());
            let (plot_rect, hints_rect) = if total.width() >= 760.0 {
                let hints_w = 296.0_f32.min((total.width() * 0.34).max(240.0));
                let plot_right = (total.right() - hints_w - 10.0).max(total.left() + 260.0);
                (
                    Rect::from_min_max(total.min, Pos2::new(plot_right, total.bottom())),
                    Rect::from_min_max(Pos2::new(plot_right + 10.0, total.top()), total.max),
                )
            } else {
                let plot_h = (total.height() * 0.62)
                    .max(200.0)
                    .min(total.height() - 120.0);
                let plot_bottom = total.top() + plot_h;
                (
                    Rect::from_min_max(total.min, Pos2::new(total.right(), plot_bottom)),
                    Rect::from_min_max(Pos2::new(total.left(), plot_bottom + 8.0), total.max),
                )
            };
            ui.scope_builder(egui::UiBuilder::new().max_rect(plot_rect), |ui| {
                draw_spectrum_plot(ui, stage.snapshot, opts, action);
            });
            ui.scope_builder(egui::UiBuilder::new().max_rect(hints_rect), |ui| {
                draw_hints_panel(ui, stage, opts);
            });
        });
}

fn draw_toolbar(
    ui: &mut egui::Ui,
    stage: &AnalyzerStageState<'_>,
    opts: &mut VisualizerOptions,
    opts_changed: &mut bool,
    action: &mut VisualizerAction,
) {
    draw_mode_tabs(ui, &mut opts.mode, opts_changed);
    *opts_changed |= options_group(
        ui,
        &mut opts.smoothing,
        SpectrumSmoothing::ALL.map(|smoothing| (smoothing, smoothing.label())),
        "Smoothing: the width of the band that each point averages",
    );
    *opts_changed |= options_group(
        ui,
        &mut opts.tilt,
        DisplayTilt::ALL.map(|tilt| (tilt, tilt.label())),
        "Slope per octave: tilts the picture around 1 kHz. The advice does not change.",
    );
    *opts_changed |= options_group(
        ui,
        &mut opts.channel_mode,
        [(ChannelMode::Mid, "Mid"), (ChannelMode::Side, "Side")],
        "Channel: Mid is what left and right share, Side is how they differ",
    );
    draw_measure_group(ui, stage.frozen, opts, opts_changed, action);
    draw_transport_group(ui, stage.playing_mix, stage.export_active, action);
}

/// Keys that choose one of `choices`. Returns whether a key changed `value`.
fn options_group<T: Copy + PartialEq, const N: usize>(
    ui: &mut egui::Ui,
    value: &mut T,
    choices: [(T, &str); N],
    hint: &str,
) -> bool {
    toolbar::group(ui, &choices.map(|(_, label)| toolbar::key_width(ui, label)));
    let before = *value;
    for (choice, label) in choices {
        if toolbar::option(ui, label, before == choice, Mark::Set)
            .hover_hint(hint)
            .clicked()
        {
            *value = choice;
        }
    }
    *value != before
}

fn draw_measure_group(
    ui: &mut egui::Ui,
    frozen: bool,
    opts: &mut VisualizerOptions,
    opts_changed: &mut bool,
    action: &mut VisualizerAction,
) {
    const RESET: &str = "Reset (R)";
    const FREEZE: &str = "Freeze (F)";
    const RESET_ON_PLAY: &str = "Reset on Play";
    let widths = [RESET, FREEZE, RESET_ON_PLAY].map(|label| toolbar::key_width(ui, label));
    toolbar::group(ui, &widths);
    if toolbar::button(ui, RESET, Mark::Off)
        .hover_hint("Clear the live trace, the average, and Max hold")
        .clicked()
    {
        action.reset = true;
    }
    if toolbar::option(ui, FREEZE, frozen, Mark::Alert)
        .hover_hint("Hold the picture while the song plays on")
        .clicked()
    {
        action.toggle_freeze = true;
    }
    *opts_changed |= toolbar::toggle(ui, RESET_ON_PLAY, &mut opts.reset_on_play)
        .hover_hint("Reset each time playback starts")
        .changed();
}

fn draw_spectrum_plot(
    ui: &mut egui::Ui,
    snapshot: &VisualizerSnapshot,
    opts: &VisualizerOptions,
    action: &mut VisualizerAction,
) {
    let available = ui.available_rect_before_wrap();
    let response = ui.allocate_rect(available, Sense::click());
    if response.double_clicked() {
        action.toggle_fullscreen = true;
    }
    let painter = ui.painter_at(available);
    painter.rect_filled(available, 6.0, roles().panel);
    painter.rect_stroke(
        available,
        6.0,
        Stroke::new(1.0_f32, roles().line),
        egui::StrokeKind::Inside,
    );

    let plot = Rect::from_min_max(
        Pos2::new(available.left() + 42.0, available.top() + 18.0),
        Pos2::new(available.right() - 14.0, available.bottom() - 24.0),
    );
    if !plot.is_positive() {
        return;
    }

    draw_grid(&painter, plot);
    draw_reference_line(&painter, plot, opts);
    draw_curves(&painter, plot, snapshot);
    let legend = draw_legend(&painter, plot);
    let readout = readout_rect(&painter, plot, legend);
    draw_hint_markers(&painter, plot, readout.bottom(), &snapshot.hints);

    if let Some(pos) = response.hover_pos().filter(|pos| plot.contains(*pos)) {
        draw_hover_readout(&painter, plot, pos, readout, snapshot);
    }
}

/// Figures wear the value face, so they keep their columns while they change.
fn value_font(size: f32) -> FontId {
    FontId::new(size, theme::value_family())
}

fn freq_to_x(freq: f32, plot: Rect) -> f32 {
    let ratio = (freq.clamp(MIN_HZ, MAX_HZ) / MIN_HZ).ln() / (MAX_HZ / MIN_HZ).ln();
    plot.left() + ratio * plot.width()
}

fn x_to_freq(x: f32, plot: Rect) -> f32 {
    let t = ((x - plot.left()) / plot.width().max(1.0)).clamp(0.0, 1.0);
    MIN_HZ * (MAX_HZ / MIN_HZ).powf(t)
}

fn db_to_y(db: f32, plot: Rect) -> f32 {
    let t = ((db.clamp(PLOT_MIN_DB, PLOT_MAX_DB) - PLOT_MIN_DB) / (PLOT_MAX_DB - PLOT_MIN_DB))
        .clamp(0.0, 1.0);
    plot.bottom() - t * plot.height()
}

fn draw_grid(painter: &egui::Painter, plot: Rect) {
    let grid_stroke = Stroke::new(1.0_f32, roles().grid_line.gamma_multiply(0.35));
    let text_color = roles().muted;
    let font = value_font(10.0);
    for (hz, label) in FREQ_TICKS {
        let x = freq_to_x(hz, plot);
        painter.line_segment(
            [Pos2::new(x, plot.top()), Pos2::new(x, plot.bottom())],
            grid_stroke,
        );
        painter.text(
            Pos2::new(x, plot.bottom() + 4.0),
            Align2::CENTER_TOP,
            label,
            font.clone(),
            text_color,
        );
    }
    for db in DB_TICKS {
        let y = db_to_y(db, plot);
        painter.line_segment(
            [Pos2::new(plot.left(), y), Pos2::new(plot.right(), y)],
            grid_stroke,
        );
        painter.text(
            Pos2::new(plot.left() - 5.0, y),
            Align2::RIGHT_CENTER,
            format!("{db:.0}"),
            font.clone(),
            text_color,
        );
    }
    painter.rect_stroke(
        plot,
        0.0,
        Stroke::new(1.0_f32, roles().line),
        egui::StrokeKind::Inside,
    );
}

/// The curves of the plot, in the order of the legend.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Trace {
    Live,
    Average,
    MaxHold,
    Reference,
}

impl Trace {
    const ALL: [Self; 4] = [Self::Live, Self::Average, Self::MaxHold, Self::Reference];

    fn label(self) -> &'static str {
        match self {
            Self::Live => "Live",
            Self::Average => "Average",
            Self::MaxHold => "Max hold",
            Self::Reference => "Reference",
        }
    }

    /// The plot and the legend draw a curve with the same stroke.
    fn stroke(self) -> Stroke {
        match self {
            Self::Live => Stroke::new(1.8_f32, roles().trace_live),
            Self::Average => Stroke::new(1.8_f32, roles().accent),
            Self::MaxHold => Stroke::new(1.2_f32, roles().trace_hold),
            Self::Reference => Stroke::new(1.0_f32, roles().muted.gamma_multiply(0.8)),
        }
    }

    /// The reference is a target, not a measurement, so its line is broken.
    fn paint(self, painter: &egui::Painter, points: Vec<Pos2>) {
        if points.len() < 2 {
            return;
        }
        if self == Self::Reference {
            painter.extend(egui::Shape::dashed_line(&points, self.stroke(), 2.0, 3.0));
        } else {
            painter.add(egui::Shape::line(points, self.stroke()));
        }
    }
}

fn draw_reference_line(painter: &egui::Painter, plot: Rect, opts: &VisualizerOptions) {
    let combined_slope = opts.reference_slope_db_per_oct + opts.tilt.db_per_oct();
    let base_db = -30.0;
    let y_lo = db_to_y(base_db + tilt_offset_db(MIN_HZ, combined_slope), plot);
    let y_hi = db_to_y(base_db + tilt_offset_db(MAX_HZ, combined_slope), plot);
    Trace::Reference.paint(
        painter,
        vec![Pos2::new(plot.left(), y_lo), Pos2::new(plot.right(), y_hi)],
    );
}

fn draw_curves(painter: &egui::Painter, plot: Rect, snapshot: &VisualizerSnapshot) {
    let points = |levels: &[f32]| curve_points(plot, &snapshot.frequencies_hz, levels);
    let average = points(&snapshot.average_db);
    if average.len() >= 2 {
        let mut mesh = egui::Mesh::default();
        let fill = roles().accent.gamma_multiply(0.22);
        for &pt in &average {
            let idx = mesh.vertices.len() as u32;
            mesh.colored_vertex(pt, fill);
            mesh.colored_vertex(Pos2::new(pt.x, plot.bottom()), fill);
            if idx >= 2 {
                mesh.add_triangle(idx - 2, idx - 1, idx);
                mesh.add_triangle(idx - 1, idx + 1, idx);
            }
        }
        painter.add(mesh);
    }
    Trace::Average.paint(painter, average);
    Trace::MaxHold.paint(painter, points(&snapshot.max_hold_db));
    Trace::Live.paint(painter, points(&snapshot.live_db));
}

fn curve_points(plot: Rect, freqs: &[f32], db_values: &[f32]) -> Vec<Pos2> {
    freqs
        .iter()
        .zip(db_values.iter())
        .map(|(&hz, &db)| Pos2::new(freq_to_x(hz, plot), db_to_y(db, plot)))
        .collect()
}

/// Mark the frequency of each hint. `top` is where the labels may start, under
/// the legend and the readout.
fn draw_hint_markers(painter: &egui::Painter, plot: Rect, top: f32, hints: &[AnalysisHint]) {
    const PAD: Vec2 = Vec2::new(3.0, 1.0);
    let mut marks: Vec<(f32, Color32, Arc<egui::Galley>)> = hints
        .iter()
        .filter(|hint| hint.kind != HintKind::Tilt)
        .map(|hint| {
            let color = hint_color(hint.kind);
            let galley = painter.layout_no_wrap(hint.short_label.clone(), value_font(10.0), color);
            (freq_to_x(hint.freq_hz, plot), color, galley)
        })
        .collect();
    marks.sort_by(|a, b| a.0.total_cmp(&b.0));
    let anchors: Vec<(f32, Vec2)> = marks
        .iter()
        .map(|(x, _, galley)| (*x, galley.size() + PAD * 2.0))
        .collect();
    let area = Rect::from_min_max(Pos2::new(plot.left(), top + 4.0), plot.max);
    for ((x, color, _), _) in marks.iter().zip(&anchors) {
        let line = [Pos2::new(*x, plot.top()), Pos2::new(*x, plot.bottom())];
        let stroke = Stroke::new(1.2_f32, color.gamma_multiply(0.7));
        painter.extend(egui::Shape::dashed_line(&line, stroke, 5.0, 4.0));
    }
    for ((_, color, galley), place) in marks.into_iter().zip(place_labels(area, &anchors)) {
        painter.rect_filled(place, 3.0, roles().ink.gamma_multiply(0.9));
        painter.galley(place.min + PAD, galley, color);
    }
}

/// Where the labels of the lines at each `x` sit in `area`: beside their own
/// line, in the highest row where no other label is.
fn place_labels(area: Rect, labels: &[(f32, Vec2)]) -> Vec<Rect> {
    const GAP: f32 = 4.0;
    let mut placed: Vec<Rect> = Vec::with_capacity(labels.len());
    for &(x, size) in labels {
        let last = (area.right() - size.x).max(area.left());
        let right = (x + GAP).min(last);
        let left = (x - GAP - size.x).max(area.left());
        let row_height = size.y + 2.0;
        let rows = (area.height() / row_height).floor().max(1.0) as usize;
        let free = (0..rows)
            .flat_map(|row| [(right, row), (left, row)])
            .map(|(x, row)| {
                Rect::from_min_size(Pos2::new(x, area.top() + row as f32 * row_height), size)
            })
            .find(|rect| {
                placed
                    .iter()
                    .all(|other| !other.expand(1.0).intersects(*rect))
            });
        placed.push(free.unwrap_or(Rect::from_min_size(Pos2::new(right, area.top()), size)));
    }
    placed
}

fn hint_color(kind: HintKind) -> Color32 {
    match kind {
        HintKind::Tilt => roles().warning,
        HintKind::Resonance => roles().coral,
        HintKind::Spiky => roles().lamp_warn,
        HintKind::BroadBuildup => roles().warning,
    }
}

/// Draw the legend at the upper right of the plot, and return its place.
fn draw_legend(painter: &egui::Painter, plot: Rect) -> Rect {
    const HEIGHT: f32 = 18.0;
    const SAMPLE: f32 = 14.0;
    let font = FontId::proportional(11.0);
    let entries = Trace::ALL.map(|trace| {
        let label = trace.label().to_owned();
        let galley = painter.layout_no_wrap(label, font.clone(), roles().text);
        (trace, galley)
    });
    // A line sample, its name, and the room before the next entry.
    let width = |galley: &egui::Galley| SAMPLE + 5.0 + galley.size().x + 10.0;
    let total: f32 = entries.iter().map(|(_, galley)| width(galley)).sum();
    let rect = Rect::from_min_size(
        Pos2::new(plot.right() - total - 4.0, plot.top() + 5.0),
        Vec2::new(total, HEIGHT),
    );
    painter.rect_filled(rect, 3.0, roles().ink.gamma_multiply(0.8));
    let mut x = rect.left() + 5.0;
    let y = rect.center().y;
    for (trace, galley) in entries {
        let next = x + width(&galley);
        trace.paint(painter, vec![Pos2::new(x, y), Pos2::new(x + SAMPLE, y)]);
        let at = Pos2::new(x + SAMPLE + 5.0, y - galley.size().y / 2.0);
        painter.galley(at, galley, roles().text);
        x = next;
    }
    rect
}

fn readout_text(hz: f32, levels: [f32; 3]) -> String {
    let [live, average, hold] = levels;
    let note = freq_to_note(hz);
    format!("{hz:.0} Hz {note}  Live {live:.1}  Avg {average:.1}  Max {hold:.1} dB")
}

/// Where the hover readout sits: at the upper left of the plot, or under the
/// `legend` in a plot that is too narrow for both. The place does not depend on
/// the values, so nothing moves while the pointer does.
fn readout_rect(painter: &egui::Painter, plot: Rect, legend: Rect) -> Rect {
    let widest = readout_text(18_500.0, [-100.0; 3]);
    let size = painter
        .layout_no_wrap(widest, value_font(11.0), roles().text)
        .size()
        + Vec2::new(10.0, 5.0);
    let mut rect = Rect::from_min_size(plot.left_top() + Vec2::new(5.0, 5.0), size);
    if rect.right() + 6.0 > legend.left() {
        rect = rect.translate(Vec2::new(0.0, legend.height() + 3.0));
    }
    rect
}

fn draw_hover_readout(
    painter: &egui::Painter,
    plot: Rect,
    pos: Pos2,
    readout: Rect,
    snapshot: &VisualizerSnapshot,
) {
    let hz = x_to_freq(pos.x, plot);
    let guide = Stroke::new(1.0_f32, roles().text.gamma_multiply(0.35));
    painter.vline(pos.x, plot.y_range(), guide);
    painter.hline(plot.x_range(), pos.y, guide);
    let text = readout_text(hz, sample_curves_at(snapshot, hz));
    let galley = painter.layout_no_wrap(text, value_font(11.0), roles().text);
    painter.rect_filled(readout, 4.0, roles().ink.gamma_multiply(0.9));
    let at = Pos2::new(
        readout.left() + 5.0,
        readout.center().y - galley.size().y / 2.0,
    );
    painter.galley(at, galley, roles().text);
}

/// The live, average, and held levels at `hz`.
fn sample_curves_at(snapshot: &VisualizerSnapshot, hz: f32) -> [f32; 3] {
    let idx = snapshot
        .frequencies_hz
        .partition_point(|&f| f < hz)
        .min(snapshot.frequencies_hz.len().saturating_sub(1));
    [
        &snapshot.live_db,
        &snapshot.average_db,
        &snapshot.max_hold_db,
    ]
    .map(|levels| levels.get(idx).copied().unwrap_or(PLOT_MIN_DB))
}

fn freq_to_note(hz: f32) -> String {
    if hz <= 0.0 {
        return String::from("-");
    }
    let midi = 69.0 + 12.0 * (hz / 440.0).log2();
    let nearest = midi.round() as i32;
    let cents = ((midi - nearest as f32) * 100.0).round() as i32;
    let name = NOTE_NAMES[nearest.rem_euclid(12) as usize];
    let octave = nearest.div_euclid(12) - 1;
    format!("{name}{octave} {cents:+}c")
}

/// What the advice says before it has measured anything: what to do next.
fn empty_advice(frozen: bool, playing_mix: bool) -> &'static str {
    match (frozen, playing_mix) {
        (true, _) => "Freeze holds an empty picture. Select Freeze (F) again to measure the mix.",
        (false, true) => "Listening. The first advice comes in a moment.",
        (false, false) => {
            "Play the mix to measure its balance and highlight any peaks or buildups."
        }
    }
}

fn wrapped(ui: &mut egui::Ui, text: impl Into<String>, size: f32, color: Color32) {
    let text = egui::RichText::new(text).size(size).color(color);
    ui.add(egui::Label::new(text).wrap());
}

fn draw_hints_panel(ui: &mut egui::Ui, stage: &AnalyzerStageState<'_>, opts: &VisualizerOptions) {
    let snapshot = stage.snapshot;
    let available = ui.available_size();
    egui::Frame::new()
        .fill(roles().panel)
        .corner_radius(6.0)
        .stroke(Stroke::new(1.0_f32, roles().line))
        .inner_margin(10)
        .show(ui, |ui| {
            ui.set_width((available.x - 22.0).max(160.0));
            ui.set_min_height((available.y - 22.0).max(80.0));
            ui.label(
                egui::RichText::new("MIX ADVICE")
                    .font(FontId::new(13.0, theme::heading_family()))
                    .color(roles().text),
            );
            let summary = format!(
                "Slope {:.1} dB/oct, reference {:.1}",
                snapshot.fitted_slope_db_per_oct, opts.reference_slope_db_per_oct
            );
            ui.add(
                egui::Label::new(
                    egui::RichText::new(summary)
                        .font(value_font(10.5))
                        .color(roles().muted),
                )
                .wrap(),
            );
            ui.separator();
            egui::ScrollArea::vertical()
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    if snapshot.frames_analyzed == 0 {
                        let advice = empty_advice(stage.frozen, stage.playing_mix);
                        wrapped(ui, advice, 13.0, roles().muted);
                        return;
                    }
                    if snapshot.hints.is_empty() {
                        let clear = "No resonance, spike, or tilt issues detected.";
                        wrapped(ui, clear, 13.0, roles().lamp_good);
                        return;
                    }
                    for hint in &snapshot.hints {
                        draw_hint_card(ui, hint);
                        ui.add_space(6.0);
                    }
                });
        });
}

fn draw_hint_card(ui: &mut egui::Ui, hint: &AnalysisHint) {
    let accent = hint_color(hint.kind);
    egui::Frame::new()
        .fill(roles().raised)
        .corner_radius(4.0)
        .stroke(Stroke::new(1.0_f32, accent.gamma_multiply(0.55)))
        .inner_margin(8)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    egui::RichText::new(hint.kind.badge())
                        .strong()
                        .size(10.5)
                        .color(accent),
                );
                ui.label(
                    egui::RichText::new(&hint.short_label)
                        .font(value_font(10.5))
                        .color(roles().text),
                );
            });
            wrapped(ui, &hint.message, 11.5, roles().text);
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marker_labels_stay_in_the_plot_and_never_cover_each_other() {
        let area = Rect::from_min_size(Pos2::new(40.0, 50.0), Vec2::new(420.0, 160.0));
        let size = Vec2::new(86.0, 14.0);
        // A cluster, a pair at the right edge, and one at the left edge.
        let labels: Vec<(f32, Vec2)> = [40.0, 200.0, 204.0, 206.0, 210.0, 214.0, 452.0, 459.0]
            .map(|x| (x, size))
            .to_vec();
        let placed = place_labels(area, &labels);
        assert_eq!(placed.len(), labels.len());
        for (index, rect) in placed.iter().enumerate() {
            assert!(area.contains_rect(*rect), "{index}: {rect:?}");
            for other in &placed[index + 1..] {
                assert!(!rect.intersects(*other), "{rect:?} covers {other:?}");
            }
            let x = labels[index].0;
            assert!(
                (rect.left() - x).abs() <= 8.0
                    || (rect.right() - x).abs() <= 8.0
                    || rect.x_range().contains(x),
                "{index}: {rect:?} is not beside its line at {x}"
            );
        }
    }

    #[test]
    fn the_empty_advice_names_the_way_out_of_freeze() {
        assert!(empty_advice(true, true).contains("Freeze (F)"));
        assert!(empty_advice(true, false).contains("Freeze (F)"));
        assert!(empty_advice(false, false).contains("Play"));
        assert!(!empty_advice(false, true).contains("Play"));
    }

    /// Every pair of curves differs in color, and each curve and marker has at
    /// least 3:1 against the plot.
    #[test]
    fn each_theme_tells_the_curves_apart() {
        use super::super::super::controls::contrast;
        let far = |a: Color32, b: Color32| {
            let channels = [(a.r(), b.r()), (a.g(), b.g()), (a.b(), b.b())];
            channels
                .into_iter()
                .map(|(a, b)| f32::from(a.abs_diff(b)).powi(2))
                .sum::<f32>()
                .sqrt()
        };
        for theme in [
            theme::Theme::Studio,
            theme::Theme::Aero,
            theme::Theme::Vintage,
        ] {
            theme::paint_as(theme);
            let traces = [Trace::Live, Trace::Average, Trace::MaxHold];
            let [live, average, hold] = traces.map(|trace| trace.stroke().color);
            let markers = [HintKind::Resonance, HintKind::Spiky].map(hint_color);
            for color in [live, average, hold].into_iter().chain(markers) {
                let against = contrast(color, roles().panel);
                assert!(against >= 3.0, "{theme:?} {color:?}: {against:.2}:1");
            }
            // A marker is dashed, upright, and labelled, so only Max hold,
            // the other thin warning colour, must keep clear of it.
            let pairs = [(live, average), (live, hold), (average, hold)];
            for (a, b) in pairs.into_iter().chain(markers.map(|mark| (mark, hold))) {
                assert!(far(a, b) >= 60.0, "{theme:?}: {a:?} {b:?}");
            }
        }
        theme::paint_as(theme::Theme::Studio);
    }
}
