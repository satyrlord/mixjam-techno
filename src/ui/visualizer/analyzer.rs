//! Analyzer mode UI: themed log-frequency spectrum, average/live/max-hold
//! traces, interactive hover readout, and spectral advice hints.

use super::super::theme::{self, roles};
use super::super::{controls, hardware};
use super::{
    VisualizerAction, draw_mode_tabs, select_toolbar_option, show_toolbar_panel, toolbar_divider,
    toolbar_key, toolbar_key_size,
};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, Vec2};
use mixjam_techno::application::analysis::{
    AnalysisHint, ChannelMode, DisplayTilt, HintKind, MAX_HZ, MIN_HZ, SpectrumSmoothing,
    VisualizerSnapshot, tilt_offset_db,
};
use mixjam_techno::application::options::VisualizerOptions;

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

pub(in super::super) fn draw(
    ctx: &egui::Context,
    snapshot: &VisualizerSnapshot,
    opts: &mut VisualizerOptions,
    frozen: bool,
    fullscreen: bool,
    opts_changed: &mut bool,
    action: &mut VisualizerAction,
) {
    theme::with_hardware(|| {
        show_toolbar_panel(ctx, "visualizer-toolbar", |ui| {
            draw_toolbar(ui, opts, frozen, fullscreen, opts_changed, action);
        });
    });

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
                draw_spectrum_plot(ui, snapshot, opts, action);
            });
            ui.scope_builder(egui::UiBuilder::new().max_rect(hints_rect), |ui| {
                draw_hints_panel(ui, snapshot, opts);
            });
        });
}

fn draw_hardware_toolbar_actions(
    ui: &mut egui::Ui,
    opts: &mut VisualizerOptions,
    frozen: bool,
    fs_label: &str,
    fullscreen: bool,
    opts_changed: &mut bool,
    action: &mut VisualizerAction,
) {
    if toolbar_key(ui, "Reset (R)", None, None).clicked() {
        action.reset = true;
    }
    let freeze_lit = frozen.then_some(hardware::key::Lit::Amber);
    if toolbar_key(ui, "Freeze (F)", freeze_lit, Some(frozen)).clicked() {
        action.toggle_freeze = true;
    }
    let label = "Reset on Play";
    let (_, rect) = ui.allocate_space(toolbar_key_size(ui, label));
    let reset = controls::toggle_at(ui, rect, label, label, &mut opts.reset_on_play);
    controls::reveal_focus(ui, &reset);
    *opts_changed |= reset.changed();
    let fs_lit = fullscreen.then_some(hardware::key::Lit::Lime);
    if toolbar_key(ui, fs_label, fs_lit, None).clicked() {
        action.toggle_fullscreen = true;
    }
}

fn draw_toolbar_actions(
    ui: &mut egui::Ui,
    opts: &mut VisualizerOptions,
    frozen: bool,
    fullscreen: bool,
    opts_changed: &mut bool,
    action: &mut VisualizerAction,
) {
    let fs_label = if fullscreen {
        "Exit full (F11)"
    } else {
        "Full (F11)"
    };
    if theme::hardware() {
        draw_hardware_toolbar_actions(ui, opts, frozen, fs_label, fullscreen, opts_changed, action);
        return;
    }
    if ui.button("Reset (R)").clicked() {
        action.reset = true;
    }
    if ui.selectable_label(frozen, "Freeze (F)").clicked() {
        action.toggle_freeze = true;
    }
    if ui
        .checkbox(&mut opts.reset_on_play, "Reset on Play")
        .changed()
    {
        *opts_changed = true;
    }
    if ui.button(fs_label).clicked() {
        action.toggle_fullscreen = true;
    }
}

fn draw_toolbar(
    ui: &mut egui::Ui,
    opts: &mut VisualizerOptions,
    frozen: bool,
    fullscreen: bool,
    opts_changed: &mut bool,
    action: &mut VisualizerAction,
) {
    if theme::hardware() {
        ui.spacing_mut().item_spacing = Vec2::splat(6.0);
    }
    ui.horizontal_wrapped(|ui| {
        draw_mode_tabs(ui, &mut opts.mode, opts_changed);
        toolbar_divider(ui);
        draw_smoothing_buttons(ui, &mut opts.smoothing, opts_changed);
        toolbar_divider(ui);
        draw_tilt_buttons(ui, &mut opts.tilt, opts_changed);
        toolbar_divider(ui);
        draw_channel_buttons(ui, &mut opts.channel_mode, opts_changed);
        toolbar_divider(ui);
        draw_toolbar_actions(ui, opts, frozen, fullscreen, opts_changed, action);
    });
}

fn draw_smoothing_buttons(
    ui: &mut egui::Ui,
    smoothing: &mut SpectrumSmoothing,
    changed: &mut bool,
) {
    for candidate in SpectrumSmoothing::ALL {
        let selected = *smoothing == candidate;
        if select_toolbar_option(ui, candidate.label(), selected) && !selected {
            *smoothing = candidate;
            *changed = true;
        }
    }
}

fn draw_tilt_buttons(ui: &mut egui::Ui, tilt: &mut DisplayTilt, changed: &mut bool) {
    for candidate in DisplayTilt::ALL {
        let selected = *tilt == candidate;
        if select_toolbar_option(ui, candidate.label(), selected) && !selected {
            *tilt = candidate;
            *changed = true;
        }
    }
}

fn draw_channel_buttons(ui: &mut egui::Ui, mode: &mut ChannelMode, changed: &mut bool) {
    for (candidate, label) in [(ChannelMode::Mid, "Mid"), (ChannelMode::Side, "Side")] {
        let selected = *mode == candidate;
        if select_toolbar_option(ui, label, selected) && !selected {
            *mode = candidate;
            *changed = true;
        }
    }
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
    draw_hint_markers(&painter, plot, &snapshot.hints);
    draw_legend(&painter, plot);

    if let Some(pos) = response.hover_pos().filter(|pos| plot.contains(*pos)) {
        draw_hover_readout(&painter, plot, pos, snapshot);
    }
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
    let font = FontId::monospace(10.0);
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

fn draw_reference_line(painter: &egui::Painter, plot: Rect, opts: &VisualizerOptions) {
    let combined_slope = opts.reference_slope_db_per_oct + opts.tilt.db_per_oct();
    let base_db = -30.0;
    let y_lo = db_to_y(base_db + tilt_offset_db(MIN_HZ, combined_slope), plot);
    let y_hi = db_to_y(base_db + tilt_offset_db(MAX_HZ, combined_slope), plot);
    painter.line_segment(
        [Pos2::new(plot.left(), y_lo), Pos2::new(plot.right(), y_hi)],
        Stroke::new(1.0_f32, roles().muted.gamma_multiply(0.45)),
    );
}

fn draw_curves(painter: &egui::Painter, plot: Rect, snapshot: &VisualizerSnapshot) {
    let avg_pts = curve_points(plot, &snapshot.frequencies_hz, &snapshot.average_db);
    let live_pts = curve_points(plot, &snapshot.frequencies_hz, &snapshot.live_db);
    let max_pts = curve_points(plot, &snapshot.frequencies_hz, &snapshot.max_hold_db);

    if avg_pts.len() >= 2 {
        let mut mesh = egui::Mesh::default();
        let fill = roles().accent.gamma_multiply(0.22);
        for &pt in &avg_pts {
            let idx = mesh.vertices.len() as u32;
            mesh.colored_vertex(pt, fill);
            mesh.colored_vertex(Pos2::new(pt.x, plot.bottom()), fill);
            if idx >= 2 {
                mesh.add_triangle(idx - 2, idx - 1, idx);
                mesh.add_triangle(idx - 1, idx + 1, idx);
            }
        }
        painter.add(mesh);
        painter.add(egui::Shape::line(
            avg_pts,
            Stroke::new(1.8_f32, roles().accent),
        ));
    }
    if max_pts.len() >= 2 {
        painter.add(egui::Shape::line(
            max_pts,
            Stroke::new(1.0_f32, roles().coral.gamma_multiply(0.75)),
        ));
    }
    if live_pts.len() >= 2 {
        painter.add(egui::Shape::line(
            live_pts,
            Stroke::new(1.8_f32, roles().primary),
        ));
    }
}

fn curve_points(plot: Rect, freqs: &[f32], db_values: &[f32]) -> Vec<Pos2> {
    freqs
        .iter()
        .zip(db_values.iter())
        .map(|(&hz, &db)| Pos2::new(freq_to_x(hz, plot), db_to_y(db, plot)))
        .collect()
}

fn draw_hint_markers(painter: &egui::Painter, plot: Rect, hints: &[AnalysisHint]) {
    let font = FontId::monospace(10.0);
    for (idx, hint) in hints.iter().enumerate() {
        if hint.kind == HintKind::Tilt {
            continue;
        }
        let x = freq_to_x(hint.freq_hz, plot);
        let color = hint_color(hint.kind);
        painter.line_segment(
            [Pos2::new(x, plot.top()), Pos2::new(x, plot.bottom())],
            Stroke::new(1.2_f32, color.gamma_multiply(0.65)),
        );
        let y = plot.top() + 26.0 + (idx % 3) as f32 * 16.0;
        let galley = painter.layout_no_wrap(hint.short_label.clone(), font.clone(), color);
        let bg = Rect::from_min_size(
            Pos2::new((x + 4.0).min(plot.right() - galley.size().x - 8.0), y),
            galley.size() + Vec2::new(6.0, 2.0),
        );
        painter.rect_filled(bg, 3.0, roles().ink.gamma_multiply(0.85));
        painter.galley(bg.left_top() + Vec2::new(3.0, 1.0), galley, color);
    }
}

fn hint_color(kind: HintKind) -> Color32 {
    match kind {
        HintKind::Tilt => roles().warning,
        HintKind::Resonance => roles().coral,
        HintKind::Spiky => roles().lamp_warn,
        HintKind::BroadBuildup => roles().warning,
    }
}

fn draw_legend(painter: &egui::Painter, plot: Rect) {
    let items = [
        ("Live", roles().primary),
        ("Average", roles().accent),
        ("Max hold", roles().coral),
        ("Ref", roles().muted),
    ];
    let font = FontId::proportional(11.0);
    let mut x = plot.right() - 6.0;
    let y = plot.top() + 8.0;
    for (label, color) in items.into_iter().rev() {
        let galley = painter.layout_no_wrap(label.to_owned(), font.clone(), roles().text);
        let w = galley.size().x + 22.0;
        x -= w;
        let box_rect = Rect::from_min_size(Pos2::new(x, y - 4.0), Vec2::new(w - 4.0, 16.0));
        painter.rect_filled(box_rect, 3.0, roles().ink.gamma_multiply(0.75));
        painter.line_segment(
            [Pos2::new(x + 4.0, y + 4.0), Pos2::new(x + 14.0, y + 4.0)],
            Stroke::new(2.0_f32, color),
        );
        painter.galley(Pos2::new(x + 17.0, y - 3.0), galley, roles().text);
    }
}

fn draw_hover_readout(
    painter: &egui::Painter,
    plot: Rect,
    pos: Pos2,
    snapshot: &VisualizerSnapshot,
) {
    let hz = x_to_freq(pos.x, plot);
    let guide = Stroke::new(1.0_f32, roles().text.gamma_multiply(0.35));
    painter.line_segment(
        [
            Pos2::new(pos.x, plot.top()),
            Pos2::new(pos.x, plot.bottom()),
        ],
        guide,
    );
    painter.line_segment(
        [
            Pos2::new(plot.left(), pos.y),
            Pos2::new(plot.right(), pos.y),
        ],
        guide,
    );
    let (live_db, avg_db) = sample_curve_at(snapshot, hz);
    let note = freq_to_note(hz);
    let text = format!(
        "{:.1} Hz ({note}) | Live {live_db:.1} dB | Avg {avg_db:.1} dB",
        hz
    );
    let font = FontId::monospace(11.0);
    let galley = painter.layout_no_wrap(text, font, roles().text);
    let box_pos = Pos2::new(plot.left() + 8.0, plot.top() + 6.0);
    let bg = Rect::from_min_size(box_pos, galley.size() + Vec2::new(10.0, 6.0));
    painter.rect_filled(bg, 4.0, roles().ink.gamma_multiply(0.9));
    painter.galley(box_pos + Vec2::new(5.0, 3.0), galley, roles().text);
}

fn sample_curve_at(snapshot: &VisualizerSnapshot, hz: f32) -> (f32, f32) {
    let idx = snapshot
        .frequencies_hz
        .partition_point(|&f| f < hz)
        .min(snapshot.frequencies_hz.len().saturating_sub(1));
    let live = snapshot.live_db.get(idx).copied().unwrap_or(PLOT_MIN_DB);
    let avg = snapshot.average_db.get(idx).copied().unwrap_or(PLOT_MIN_DB);
    (live, avg)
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

fn draw_hints_panel(ui: &mut egui::Ui, snapshot: &VisualizerSnapshot, opts: &VisualizerOptions) {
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
            ui.add(
                egui::Label::new(
                    egui::RichText::new(format!(
                        "Frames: {} | Slope: {:.1} dB/oct (Ref {:.1})",
                        snapshot.frames_analyzed,
                        snapshot.fitted_slope_db_per_oct,
                        opts.reference_slope_db_per_oct
                    ))
                    .size(11.0)
                    .color(roles().muted),
                )
                .wrap(),
            );
            ui.separator();
            egui::ScrollArea::vertical().show(ui, |ui| {
                if snapshot.frames_analyzed == 0 {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(
                                "Play the mix to measure its balance and highlight any peaks or \
                                 buildups.",
                            )
                            .color(roles().muted),
                        )
                        .wrap(),
                    );
                    return;
                }
                if snapshot.hints.is_empty() {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new("No resonance, spike, or tilt issues detected.")
                                .color(roles().lamp_good),
                        )
                        .wrap(),
                    );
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
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    egui::RichText::new(hint.kind.badge())
                        .strong()
                        .size(10.5)
                        .color(accent),
                );
                ui.label(
                    egui::RichText::new(&hint.short_label)
                        .size(11.0)
                        .color(roles().text),
                );
            });
            ui.add(
                egui::Label::new(
                    egui::RichText::new(&hint.message)
                        .size(11.5)
                        .color(roles().text),
                )
                .wrap(),
            );
        });
}
