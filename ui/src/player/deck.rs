//! Stereo level meters, song display and playback controls for the compact window.
use super::*;
use crate::hardware;
use mixjam_techno::application::Knob;
use std::ops::RangeInclusive;

/// The clock, slider fills and current song share the same light.
pub(super) fn lamp() -> Color32 {
    match theme::current() {
        theme::Theme::Studio => Color32::from_rgb(255, 164, 64),
        _ => roles().accent,
    }
}

impl MixJamApp {
    pub(super) fn player_deck(&mut self, ui: &mut egui::Ui, panel: Rect) {
        controls::panel(ui, panel);
        let inner = panel.shrink2(Vec2::new(10.0, 8.0));
        let top = inner.with_max_y(inner.top() + 56.0);
        let meters = top.with_min_x(top.right() - 206.0);
        self.readout(ui, top.with_max_x(meters.left() - 10.0));
        stereo_meters(ui, meters, &self.session);
        let rail = inner
            .with_min_y(top.bottom() + 3.0)
            .with_max_y(top.bottom() + 25.0);
        self.seek_rail(ui, rail);
        let keys = inner.with_min_y(rail.bottom() + 3.0);
        self.player_transport(ui, keys);
    }

    fn readout(&self, ui: &mut egui::Ui, rect: Rect) {
        controls::well(ui, rect);
        let inner = rect.shrink2(Vec2::new(11.0, 4.0));
        let divider = inner.right() - 109.0;
        let text = inner.with_max_x(divider - 8.0);
        let (title, ink) = self.player_title();
        let mut line = horizontal(ui, text.with_max_y(text.top() + 26.0), "playing-title");
        line.add(
            egui::Label::new(egui::RichText::new(&title).strong().color(ink).size(16.0)).truncate(),
        )
        .hover_hint(&title);
        let mut info = horizontal(ui, text.with_min_y(text.bottom() - 19.0), "playback-info");
        let (state, color) = if self.session.wants_playback() {
            ("PLAYING", lamp())
        } else if self.session.cursor_tick() > 0 {
            ("PAUSED", roles().warning)
        } else {
            ("STOPPED", roles().muted)
        };
        info.painter().circle_filled(
            info.max_rect().left_center() + Vec2::new(3.0, 0.0),
            3.0,
            color,
        );
        info.add_space(11.0);
        info.label(egui::RichText::new(state).size(11.0).strong().color(color));
        if let Some(source) = self.session.song_source() {
            let bpm = self.session.project().bpm;
            // Only a legacy song names its format; a .mixjam song is the norm.
            let text = if source
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("mix"))
            {
                format!("  LEGACY .MIX   ·   {bpm} BPM")
            } else {
                format!("  {bpm} BPM")
            };
            info.label(egui::RichText::new(text).size(12.0).color(roles().muted));
            source_name(&mut info, source, &title);
        }
        ui.painter().vline(
            divider,
            inner.shrink(5.0).y_range(),
            Stroke::new(1.0_f32, roles().line),
        );
        time_display(ui, inner.with_min_x(divider + 5.0), &self.session);
    }

    fn seek_rail(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let end = song_end(&self.session);
        let mut position = f64::from(self.session.cursor_tick().min(end));
        let (slider, fraction) = deck_slider(
            ui,
            rect,
            "player-seek",
            &mut position,
            0.0..=f64::from(end.max(1)),
            1.0,
            end > 0,
        );
        slider.widget_info(|| egui::WidgetInfo::slider(slider.enabled(), position, "Seek"));
        // The time under the pointer, so a jump lands where it was aimed.
        if let Some(fraction) = fraction.filter(|_| end > 0) {
            let tick = (fraction * end as f32).round() as u32;
            let bar = tick / TICKS_PER_BAR + 1;
            let at = format!("{}  ·  bar {bar}", clock(&self.session, tick));
            let _ = slider.clone().hover_hint_at_pointer(at);
        }
        if slider.changed() {
            self.seek(position.round() as u32);
        }
    }

    fn player_transport(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let mut row = horizontal(ui, rect, "player-transport");
        row.spacing_mut().item_spacing.x = 4.0;
        row.add_enabled_ui(!self.session.project().clips.is_empty(), |ui| {
            self.playback_controls(ui, 42.0);
        });
        row.add_space((row.available_width() - 460.0).max(16.0));
        row.label(
            egui::RichText::new("GAIN")
                .size(11.0)
                .strong()
                .color(roles().legend),
        );
        let range = Knob::LimiterGain.range();
        let mut gain = f64::from(self.session.limiter_gain_db());
        row.add_space(8.0);
        let width = (row.available_width() - 87.0).max(80.0);
        let (_, track) = row.allocate_space(Vec2::new(width, 22.0));
        let (slider, _) = deck_slider(
            &mut row,
            track,
            "limiter-gain",
            &mut gain,
            f64::from(range.low)..=f64::from(range.high),
            master::decimal(range.step),
            self.session.song_source().is_some(),
        );
        slider.widget_info(|| egui::WidgetInfo::slider(slider.enabled(), gain, "Limiter gain"));
        if slider.has_focus() {
            controls::lock_arrows(&row, slider.id);
            if slider.changed() {
                row.memory_mut(|memory| memory.move_focus(egui::FocusDirection::None));
            }
        }
        let _ = slider.clone().hover_hint(
            "Limiter gain. Use Up and Down for 1 dB steps. Drag fully left to mute.\n\
             Edit keeps this change for saving or export. Undo restores the original gain.",
        );
        if slider.changed() {
            self.session.set_player_gain_db(gain as f32);
        }
        row.add_space(8.0);
        row.label(
            egui::RichText::new(master::Format::LimiterGain.show(gain))
                .monospace()
                .color(if gain > 0.0 { lamp() } else { roles().legend }),
        );
    }
}

/// Imported titles can differ from the file shown in Recent files.
fn source_name(ui: &mut egui::Ui, source: &Path, title: &str) {
    if let Some(file) = source.file_name()
        && file != title
        && source.file_stem() != Some(title.as_ref())
        && ui.available_width() >= 72.0
    {
        let name = format!("File  {}", file.to_string_lossy());
        ui.add(
            egui::Label::new(egui::RichText::new(&name).size(12.0).color(roles().muted)).truncate(),
        )
        .hover_hint(name);
    }
}

fn song_end(session: &Session) -> u32 {
    if session.project().clips.is_empty() {
        0
    } else {
        session.project().end_tick()
    }
}

/// A deck slider: egui's slider keeps the pointer, keys and screen-reader
/// actions, drawn as a recessed slot with a lamp fill and a small lit cap.
/// Returns the response and the pointer's place along the
/// slot while it hovers.
fn deck_slider(
    ui: &mut egui::Ui,
    rect: Rect,
    id: &str,
    value: &mut f64,
    range: RangeInclusive<f64>,
    step: f64,
    enabled: bool,
) -> (Response, Option<f32>) {
    let (low, high) = (*range.start(), *range.end());
    let mut row = horizontal(ui, rect, id);
    hardware::fader::hide_slider_visuals(&mut row);
    row.spacing_mut().slider_width = rect.width();
    row.spacing_mut().interact_size.y = rect.height();
    let response = row.add_enabled(
        enabled,
        egui::Slider::new(value, range)
            // Opening a song must not round a saved gain between dial steps.
            .clamping(egui::SliderClamping::Edits)
            .show_value(false)
            .step_by(step),
    );
    let inset = controls::horizontal_slider_inset(&row, response.rect.height());
    let (left, right) = (response.rect.left() + inset, response.rect.right() - inset);
    let fraction = ((*value - low) / (high - low).max(f64::EPSILON)).clamp(0.0, 1.0) as f32;
    paint_deck_slider(&row, &response, left, right, fraction);
    let pointer = response
        .hover_pos()
        .map(|pos| ((pos.x - left) / (right - left).max(1.0)).clamp(0.0, 1.0));
    (response, pointer)
}

fn paint_deck_slider(ui: &egui::Ui, response: &Response, left: f32, right: f32, fraction: f32) {
    let painter = ui.painter();
    let y = response.rect.center().y;
    hardware::fader::horizontal_slot(painter, left, right, y, 1.0);
    let x = egui::lerp(left..=right, fraction);
    let enabled = response.enabled();
    if enabled && x > left {
        painter.rect_filled(
            Rect::from_min_max(Pos2::new(left - 3.0, y - 1.0), Pos2::new(x, y + 1.0)),
            1.0,
            lamp(),
        );
    }
    let center = Pos2::new(x, y);
    let radius = 8.0;
    painter.circle_filled(center, radius, roles().ink);
    let color = if !enabled {
        roles().line
    } else if response.hovered() || response.dragged() {
        lamp().lerp_to_gamma(Color32::WHITE, 0.27)
    } else {
        lamp()
    };
    cap(painter, center, radius - 2.0, color);
    if response.has_focus() {
        painter.circle_stroke(center, radius + 1.0, Stroke::new(2.0_f32, roles().text));
    }
}

/// A song position as minutes and seconds.
fn clock(session: &Session, tick: u32) -> String {
    let sec = tick_seconds(tick, session.project().bpm) as u64;
    format!("{:02}:{:02}", sec / 60, sec % 60)
}

fn time_display(ui: &mut egui::Ui, rect: Rect, session: &Session) {
    let end = song_end(session);
    let clock = |tick| clock(session, tick);
    let elapsed = clock(session.cursor_tick().min(end));
    let size = (146.0 / elapsed.len() as f32).min(26.0);
    let mut time = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("player-clock")
            .max_rect(rect)
            .layout(egui::Layout::top_down(egui::Align::Max)),
    );
    time.spacing_mut().item_spacing.y = 0.0;
    time.label(
        egui::RichText::new(elapsed)
            .monospace()
            .size(size)
            .color(lamp()),
    );
    time.label(
        egui::RichText::new(format!("/ {}", clock(end)))
            .size(12.0)
            .monospace()
            .color(roles().muted),
    );
}

fn stereo_level(points: &[(f32, f32)], index: usize, live: bool) -> f32 {
    if !live {
        return 0.0;
    }
    let sum = points
        .iter()
        .map(|pair| [pair.0, pair.1][index].powi(2))
        .sum::<f32>();
    let rms = (sum / points.len() as f32).sqrt();
    master::vu_position(20.0 * rms.log10() + 12.0)
}

fn stereo_meters(ui: &egui::Ui, rect: Rect, session: &Session) {
    let reduced = session.options().meter_display_rate
        == mixjam_techno::application::options::MeterDisplayRate::Reduced;
    let live = session.playing_mix() && session.master_meters().run > 0;
    let points = session.master_vectorscope();
    for (index, label) in ["L", "R"].iter().enumerate() {
        let position = stereo_level(&points, index, live);
        let needle = master::display_needle(
            ui.ctx(),
            ui.id().with(("player-vu", index)),
            position,
            reduced,
        );
        let face = Rect::from_min_size(
            rect.min + Vec2::new(106.0 * index as f32, 0.0),
            Vec2::new(100.0, 56.0),
        );
        master::vu_meter(ui, face, needle);
        ui.painter().text(
            face.left_top() + Vec2::new(6.0, 4.0),
            Align2::LEFT_TOP,
            label,
            FontId::proportional(10.0),
            roles().ink,
        );
    }
}

/// A shallow curved face with a bright upper rim and a shaded lower lip.
fn cap(painter: &egui::Painter, center: Pos2, r: f32, color: Color32) {
    painter.circle_filled(center, r, color.gamma_multiply(0.57));
    painter.circle_filled(center - Vec2::Y, r - 1.0, color);
    let arc = |a: f32| center + Vec2::new(a.sin(), -a.cos()) * (r - 2.0);
    let rim = (-9..=9).map(|i| arc(i as f32 * 0.1)).collect();
    painter.add(egui::Shape::line(
        rim,
        Stroke::new(1.3_f32, Color32::from_white_alpha(150)),
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stereo_level_drops_to_zero_when_playback_stops_or_pauses() {
        let loud = [(0.5, 0.25); 32];
        assert!(stereo_level(&loud, 0, true) > 0.5);
        assert!(stereo_level(&loud, 1, true) > 0.2);
        assert_eq!(stereo_level(&loud, 0, false), 0.0);
        assert_eq!(stereo_level(&loud, 1, false), 0.0);
    }
}
