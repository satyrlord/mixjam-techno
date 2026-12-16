//! The Player uses the same device-time spectrum as the detached Visualizer.
//! The live band strip continues even when the full Analyzer freezes its traces.
use super::*;
use mixjam_techno::application::{analysis::PLAYER_BINS as COLUMNS, options::MeterDisplayRate};

#[derive(Default)]
pub(super) struct Spectrum {
    levels: [f32; COLUMNS],
    peaks: [f32; COLUMNS],
    hold_until: [f64; COLUMNS],
    previous: Option<f64>,
    revision: u64,
}

impl MixJamApp {
    pub(super) fn player_spectrum(&mut self, ui: &mut egui::Ui, panel: Rect) {
        theme::with_hardware(|| controls::panel(ui, panel));
        let inner = panel.shrink(8.0);
        let mut header = horizontal(ui, inner.with_max_y(inner.top() + 24.0), "spectrum-header");
        header.label(heading("Spectrum", 14.0));
        let key = Rect::from_min_size(
            inner.right_top() - Vec2::new(114.0, 2.0),
            Vec2::new(114.0, 26.0),
        );
        if controls::button_at(
            ui,
            key,
            "visualizer",
            "Visualizer",
            ButtonRole::Secondary,
            true,
        )
        .hover_hint("Open or close the full Visualizer.")
        .clicked()
        {
            self.toggle_visualizer_window(ui.ctx());
        }
        let display = inner.with_min_y(inner.top() + 30.0);
        self.player.spectrum.update(ui, &mut self.session);
        self.player.spectrum.paint(ui, display);
    }
}

impl Spectrum {
    fn update(&mut self, ui: &egui::Ui, session: &mut Session) {
        let revision = session.catalog_revision();
        if self.revision != revision {
            *self = Self {
                revision,
                ..Default::default()
            };
        }
        let interval = match session.options().meter_display_rate {
            MeterDisplayRate::Reduced => Duration::from_millis(67),
            _ => Duration::from_millis(16),
        };
        let playing = session.playing_mix();
        let now = ui.input(|input| input.time);
        if playing {
            let heard = session
                .live_beat_clock()
                .heard(visualizer::display_lead(interval));
            let snapshot = session.visualizer_snapshot();
            let bands = heard.bands.as_ref().unwrap_or(&snapshot.band_features);
            self.follow(now, &bands.player_levels);
        } else {
            self.follow(now, &[0.0; COLUMNS]);
        }
        if playing || self.peaks.iter().any(|peak| *peak > 0.0) {
            ui.ctx().request_repaint_after(interval);
        }
    }

    fn follow(&mut self, now: f64, bins: &[f32; COLUMNS]) {
        let dt = (now - self.previous.replace(now).unwrap_or(now)).max(0.0) as f32;
        for (i, &level) in bins.iter().enumerate() {
            self.levels[i] = level.max(self.levels[i] - dt * 2.8);
            if level >= self.peaks[i] {
                self.peaks[i] = level;
                self.hold_until[i] = now + 0.26;
            } else if now > self.hold_until[i] {
                self.peaks[i] = (self.peaks[i] - dt * 0.85).max(self.levels[i]);
            }
        }
    }

    fn paint(&self, ui: &mut egui::Ui, rect: Rect) {
        controls::well(ui, rect);
        let plot = rect
            .shrink2(Vec2::new(7.0, 7.0))
            .with_max_y(rect.bottom() - 23.0);
        let rows = (plot.height() / 4.0).floor().clamp(2.0, 92.0) as usize;
        let step = Vec2::new(plot.width() / COLUMNS as f32, plot.height() / rows as f32);
        let mut mesh = egui::Mesh::default();
        for row in 0..rows {
            let color = segment_color(row as f32 / (rows - 1) as f32);
            let bottom = (plot.bottom() - row as f32 * step.y).round();
            let top = (bottom - step.y + 1.0).round();
            for col in 0..COLUMNS {
                let left = (plot.left() + col as f32 * step.x).round();
                let right = (plot.left() + (col + 1) as f32 * step.x).round() - 2.0;
                let lit = (self.levels[col] * rows as f32).round() as usize;
                let peak = (self.peaks[col] * rows as f32).round() as usize;
                let ink = if row + 1 == peak {
                    color.lerp_to_gamma(Color32::WHITE, 0.42)
                } else if row < lit {
                    color
                } else {
                    // Unlit segments keep a trace of their colour, faint enough
                    // that the idle grid does not read as a signal.
                    roles().ink.lerp_to_gamma(color, 0.04)
                };
                mesh.add_colored_rect(
                    Rect::from_min_max(Pos2::new(left, top), Pos2::new(right, bottom)),
                    ink,
                );
            }
        }
        ui.painter().add(egui::Shape::mesh(mesh));
        frequency_labels(ui, plot, rect.bottom() - 11.0);
        let response = ui.interact(rect, ui.id().with("spectrum"), Sense::hover());
        named(
            &response,
            egui::WidgetType::Image,
            "Live frequency spectrum, 20 Hz to 16 kHz",
        );
    }
}

fn segment_color(t: f32) -> Color32 {
    let green = Color32::from_rgb(39, 193, 104);
    let yellow = Color32::from_rgb(255, 213, 73);
    let red = Color32::from_rgb(255, 95, 55);
    if t < 0.58 {
        green.lerp_to_gamma(Color32::from_rgb(74, 226, 123), t / 0.58)
    } else if t < 0.8 {
        Color32::from_rgb(74, 226, 123).lerp_to_gamma(yellow, (t - 0.58) / 0.22)
    } else {
        yellow.lerp_to_gamma(red, (t - 0.8) / 0.2)
    }
}

fn frequency_labels(ui: &egui::Ui, plot: Rect, y: f32) {
    for (i, label) in ["31", "63", "125", "250", "500", "1k", "2k", "4k", "8k"]
        .iter()
        .enumerate()
    {
        let hz = 31.25 * (1 << i) as f32;
        let fraction = (hz / 20.0).ln() / (16_000.0_f32 / 20.0).ln();
        ui.painter().text(
            Pos2::new(plot.left() + fraction * plot.width(), y),
            Align2::CENTER_CENTER,
            label,
            FontId::monospace(10.0),
            roles().muted,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn player_spectrum_holds_attacks_and_returns_to_black() {
        let mut spectrum = Spectrum::default();
        let mut bins = [0.0; COLUMNS];
        bins[6] = 0.25;
        bins[COLUMNS - 1] = 1.0;
        spectrum.follow(0.0, &bins);
        assert!((spectrum.levels[6] - 0.25).abs() < 0.001);
        assert_eq!(spectrum.levels[COLUMNS - 1], 1.0);
        assert_eq!(spectrum.levels[5], 0.0);
        spectrum.follow(0.2, &[0.0; COLUMNS]);
        assert!(spectrum.levels[COLUMNS - 1] < 0.5);
        assert_eq!(spectrum.peaks[COLUMNS - 1], 1.0);
        spectrum.follow(2.0, &[0.0; COLUMNS]);
        assert_eq!(spectrum.peaks, [0.0; COLUMNS]);
        assert_eq!(spectrum.levels, [0.0; COLUMNS]);
    }
}
