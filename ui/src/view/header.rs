//! The top bar: the brand, the song name, the transport buttons, and the
//! position readout, packed tighter in a compact window.
use super::super::hardware;
use super::*;
use mixjam_techno::application::tick_seconds;

/// The song name's size at the left of the transport, and the floor that it
/// shrinks to before an absurdly long name goes below it.
const TRANSPORT_TITLE_SIZE: f32 = 15.0;

const TRANSPORT_TITLE_FLOOR: f32 = 9.0;

/// The transport row inside the panel's 8-point vertical margins.
const TRANSPORT_ROW_HEIGHT: f32 = 48.0;

/// Transport buttons are square. In a compact window they narrow when the song
/// name cannot otherwise keep its full size.
const TRANSPORT_BUTTON: f32 = 42.0;

const TRANSPORT_BUTTON_NARROW: f32 = 34.0;

const TRANSPORT_BUTTON_COUNT: f32 = 8.0;

/// The position readout's container in the top bar, and in a narrow window.
const POSITION_SIZE: Vec2 = Vec2::new(112.0, 42.0);

const POSITION_SIZE_COMPACT: Vec2 = Vec2::new(76.0, 40.0);

const TOP_BAR_MARGIN: i8 = 8;

/// The top bar: the transport row inside its vertical margins.
pub(in super::super) const TOP_BAR_HEIGHT: f32 = TRANSPORT_ROW_HEIGHT + 2.0 * TOP_BAR_MARGIN as f32;

/// Below this width the top bar packs tighter: a stacked brand, narrower
/// buttons, and no bar and beat beside the position.
const TOP_BAR_COMPACT_WIDTH: f32 = 1240.0;

impl MixJamApp {
    /// The top bar across the window: the brand, the song name, the
    /// transport, the recording track, the position, the tempo, and Undo,
    /// Redo and Help at the right end.
    pub(in super::super) fn header(&mut self, ctx: &egui::Context) {
        let icons = self.icons(ctx);
        egui::TopBottomPanel::top("header")
            .exact_height(TOP_BAR_HEIGHT)
            .frame(
                egui::Frame::new()
                    .fill(roles().canvas)
                    .inner_margin(egui::Margin::symmetric(18, TOP_BAR_MARGIN)),
            )
            .show(ctx, |ui| {
                theme::with_hardware(|| {
                    if theme::hardware() {
                        let bar = ui
                            .max_rect()
                            .expand2(Vec2::new(18.0, f32::from(TOP_BAR_MARGIN)));
                        hardware::panel::panel(ui.painter(), bar, 0.0);
                    }
                    ui.horizontal_centered(|ui| {
                        let compact = ui.available_width() < TOP_BAR_COMPACT_WIDTH;
                        ui.spacing_mut().item_spacing.x = if compact { 4.0 } else { 6.0 };
                        if let Some(icons) = &icons {
                            icons.brand_image(ui);
                        }
                        stacked_brand(ui, compact);
                        ui.add_space(6.0);
                        // A narrow bar gives the separator's room to the name.
                        if !compact {
                            header_divider(ui);
                            ui.add_space(2.0);
                        }
                        self.transport(ui, icons.as_deref(), compact);
                    });
                });
            });
    }

    pub(in super::super) fn transport(
        &mut self,
        ui: &mut egui::Ui,
        icons: Option<&RailIcons>,
        compact: bool,
    ) {
        // The controls after the name keep their own widths: the name gets
        // the rest of the row, measured in the previous pass, and is never
        // clipped. Its slot keeps room for the unsaved mark, so the first
        // edit does not move the controls.
        let rest_id = egui::Id::new(("transport-rest-width", compact));
        let rest = ui.ctx().data(|data| data.get_temp::<f32>(rest_id));
        let (name, button) = self.transport_title(ui, rest, compact);
        ui.add_space(if compact { 4.0 } else { 12.0 });
        self.loop_button(ui, button);
        self.playback_controls(ui, button);
        self.recording_controls(ui, button, icons, compact);
        self.position_and_tempo(ui, compact);
        let measured = self.header_actions(ui, icons, compact, name, button);
        if rest.is_none_or(|rest| (rest - measured).abs() > 0.5) {
            ui.ctx()
                .data_mut(|data| data.insert_temp(rest_id, measured));
            ui.ctx().request_discard("The transport layout changed.");
        }
    }

    fn transport_title(&self, ui: &mut egui::Ui, rest: Option<f32>, compact: bool) -> (Rect, f32) {
        let available = ui.available_width();
        let room =
            |button: f32| available - rest.unwrap_or_default() - TRANSPORT_BUTTON_COUNT * button;
        let title = &self.session.project().title;
        let sizing = format!("{title} *");
        let mut button = TRANSPORT_BUTTON;
        let mut fit = transport_title_fit(ui, &sizing, room(button));
        if compact && fit.size < TRANSPORT_TITLE_SIZE {
            button = TRANSPORT_BUTTON_NARROW;
            fit = transport_title_fit(ui, &sizing, room(button));
        }
        let width = room(button);
        let slot = transport_title_galley(ui, &sizing, fit, width).size();
        let shown = if self.session.unsaved() {
            sizing.clone()
        } else {
            title.clone()
        };
        // The saved name lays out in the slot sized for the marked one: alone
        // it could fit one row wider than the slot.
        let galley = transport_title_galley(ui, &shown, fit, (slot.x + 0.5).min(width));
        let name = self.paint_song_title(ui, fit, slot, &shown, galley);
        (name, button)
    }

    fn paint_song_title(
        &self,
        ui: &mut egui::Ui,
        fit: TitleFit,
        slot: Vec2,
        shown: &str,
        galley: std::sync::Arc<egui::Galley>,
    ) -> Rect {
        // Under a name on one line at full size, the song's length, where it
        // fits the name's room.
        let meta = (fit.size >= TRANSPORT_TITLE_SIZE && galley.rows.len() == 1)
            .then(|| song_meta(self.session.project()))
            .flatten()
            .map(|text| {
                ui.painter()
                    .layout_no_wrap(text, FontId::proportional(11.0), roles().muted)
            })
            .filter(|meta| meta.size().x <= slot.x);
        let block = galley.size().y + meta.as_ref().map_or(0.0, |meta| meta.size().y + 1.0);
        let (name, response) =
            ui.allocate_exact_size(Vec2::new(slot.x, slot.y.max(30.0)), Sense::hover());
        let top = name.center().y - block / 2.0;
        let title_height = galley.size().y;
        ui.painter()
            .galley(Pos2::new(name.left(), top), galley, roles().text);
        if let Some(meta) = meta {
            ui.painter().galley(
                Pos2::new(name.left(), top + title_height + 1.0),
                meta,
                roles().muted,
            );
        }
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Label, true, title_text(shown))
        });
        name
    }

    fn loop_button(&mut self, ui: &mut egui::Ui, button: f32) {
        let sections = self.session.options().show_section_bookmarks
            && !self.session.project().sections.is_empty();
        let active = self.session.playback_loop().is_some();
        let saved = self.session.project().loop_region;
        if transport_button(
            ui,
            button,
            TransportIcon::Loop,
            active,
            if !active && saved.is_some() {
                "Activate the saved loop for this playback."
            } else if sections {
                "Loop the section at the playhead. Drag the bar ruler to loop a range."
            } else {
                "Loop the whole song. Drag the bar ruler to loop a range."
            },
        )
        .clicked()
        {
            let project = self.session.project();
            let region = if active {
                None
            } else if saved.is_some() {
                saved
            } else if sections {
                project.section_span(self.session.cursor_tick())
            } else {
                Some(project.song_span())
            };
            let result = self.session.edit(EditCommand::SetLoop(region));
            self.apply(result);
        }
    }

    pub(in super::super) fn playback_controls(&mut self, ui: &mut egui::Ui, button: f32) {
        let player = self.session.is_player_mode();
        let key = if player { player_key } else { transport_button };
        self.previous_or_start(ui, button);
        let (back, forward) = if player {
            ("Back one bar (Left arrow)", "Forward one bar (Right arrow)")
        } else {
            ("Back one bar", "Forward one bar")
        };
        if key(ui, button, TransportIcon::Back, false, back).clicked() {
            self.seek(self.session.cursor_tick().saturating_sub(TICKS_PER_BAR));
        }
        if key(ui, button, TransportIcon::Stop, false, "Stop").clicked() {
            self.stop();
        }
        let playing = self.session.wants_playback();
        let icon = if playing {
            TransportIcon::Pause
        } else {
            TransportIcon::Play
        };
        self.play_pause_button(key(ui, button, icon, playing, "Play / pause (Space)"));
        if key(ui, button, TransportIcon::Forward, false, forward).clicked() {
            self.seek(self.session.cursor_tick().saturating_add(TICKS_PER_BAR));
        }
        self.next_or_end(ui, button);
    }

    fn previous_or_start(&mut self, ui: &mut egui::Ui, button: f32) {
        if self.session.is_player_mode() {
            let hint = "Previous song, or restart after 3 seconds (Page Up)";
            if player_key(ui, button, TransportIcon::Start, false, hint).clicked() {
                self.previous_song(ui.ctx());
            }
        } else if transport_button(ui, button, TransportIcon::Start, false, "Go to start").clicked()
        {
            self.seek(0);
        }
    }

    fn next_or_end(&mut self, ui: &mut egui::Ui, button: f32) {
        if self.session.is_player_mode() {
            let next = ui.add_enabled_ui(self.next_song_path().is_some(), |ui| {
                player_key(
                    ui,
                    button,
                    TransportIcon::End,
                    false,
                    "Next song (Page Down)",
                )
            });
            if next.inner.clicked() {
                self.next_song(ui.ctx());
            }
        } else if transport_button(ui, button, TransportIcon::End, false, "Go to end").clicked() {
            self.seek(self.session.project().end_tick());
        }
    }

    fn play_pause_button(&mut self, play: Response) {
        if self.capture.transport_focus {
            play.request_focus();
            self.capture.focus_ready = play.has_focus();
            if !self.capture.focus_ready {
                play.ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            }
        }
        if play.clicked() {
            self.toggle_play_pause_command();
        }
    }

    fn recording_controls(
        &mut self,
        ui: &mut egui::Ui,
        button: f32,
        icons: Option<&RailIcons>,
        compact: bool,
    ) {
        if transport_button(
            ui,
            button,
            TransportIcon::Record,
            self.session.is_recording(),
            "Record into the armed track",
        )
        .clicked()
        {
            if self.session.is_recording() {
                self.stop();
            } else {
                self.start_recording();
            }
        }
        // The recording track sits beside Record.
        if let Some(icons) = icons {
            icon_heading(
                ui,
                icons,
                RailIcon::Record,
                if compact { 18.0 } else { 24.0 },
            );
        }
        let occupied = self.session.project().occupied_tracks();
        recording_destination(ui, &mut self.recording.track, &occupied);
    }

    fn position_and_tempo(&mut self, ui: &mut egui::Ui, compact: bool) {
        ui.add_space(if compact { 2.0 } else { 10.0 });
        transport_position(
            ui,
            if compact {
                POSITION_SIZE_COMPACT
            } else {
                POSITION_SIZE
            },
            self.session.cursor_tick(),
            self.session.project().bpm,
            !compact,
        );
        ui.add_space(if compact { 2.0 } else { 10.0 });
        let bpm_color = if theme::hardware() {
            theme::HARDWARE_LEGEND_DIM
        } else {
            roles().muted
        };
        ui.label(egui::RichText::new("BPM").color(bpm_color));
        let mut bpm = self.session.project().bpm;
        if bpm_picker(
            ui,
            "Project BPM",
            &mut bpm,
            if compact { 64.0 } else { 88.0 },
        )
        .changed()
        {
            let result = self.session.edit(EditCommand::SetTempo(bpm));
            self.apply(result);
        }
    }

    fn header_actions(
        &mut self,
        ui: &mut egui::Ui,
        icons: Option<&RailIcons>,
        compact: bool,
        name: Rect,
        button: f32,
    ) -> f32 {
        // Undo, Redo and Help against the right edge.
        let action_width = match (icons.is_some(), compact) {
            (true, true) => 32.0,
            (true, false) => 40.0,
            (false, _) => 48.0,
        };
        let help_gap = if compact { 4.0 } else { 8.0 };
        let spacing = ui.spacing().item_spacing.x;
        let actions = 3.0 * action_width + 2.0 * spacing + help_gap;
        // Remember what follows the name, less the transport buttons. A
        // changed width redoes this pass before it is shown.
        let measured = ui.min_rect().right() - name.right() - TRANSPORT_BUTTON_COUNT * button
            + spacing
            + actions;
        ui.add_space((ui.available_width() - actions).max(0.0));
        let (can_undo, can_redo) = (
            self.session.has_history_step(false),
            self.session.has_history_step(true),
        );
        let action = |ui: &mut egui::Ui, icon: RailIcon, label: &str, enabled: bool| {
            header_action_button(ui, icons, icon, label, enabled, action_width)
        };
        if action(ui, RailIcon::Undo, "Undo", can_undo).clicked() {
            self.history_step(false);
        }
        if action(ui, RailIcon::Redo, "Redo", can_redo).clicked() {
            self.history_step(true);
        }
        ui.add_space(help_gap);
        if action(ui, RailIcon::Help, "Help", true).clicked() {
            self.help.main = !self.help.main;
        }
        measured
    }
}

fn header_divider(ui: &mut egui::Ui) {
    let size = Vec2::new(6.0, ui.available_size_before_wrap().y);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let center = rect.center();
    if theme::hardware() {
        hardware::panel::groove_v(
            ui.painter(),
            center.x,
            (center.y - 18.0)..=(center.y + 18.0),
        );
    } else {
        ui.painter().vline(
            center.x,
            rect.y_range(),
            ui.visuals().widgets.noninteractive.bg_stroke,
        );
    }
}

fn paint_position_text(
    ui: &egui::Ui,
    rect: Rect,
    text: &str,
    mut size: f32,
    align: Align2,
    color: Color32,
) {
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    let layout = |size| painter.layout_no_wrap(text.into(), controls::value_font(size), color);
    let mut galley = layout(size);
    while galley.size().x > rect.width() && size > 1.0 {
        size -= 0.5;
        galley = layout(size);
    }
    let position = align.align_size_within_rect(galley.size(), rect).min;
    painter.galley(position, galley, color);
}

fn transport_position(
    ui: &mut egui::Ui,
    size: Vec2,
    tick: u32,
    bpm: f64,
    bar_and_beat: bool,
) -> Response {
    let bars = tick / TICKS_PER_BAR + 1;
    let beat = (tick % TICKS_PER_BAR) / TICKS_PER_BEAT + 1;
    let seconds = tick_seconds(tick, bpm) as u64;
    let text = format!("{:02} : {:02}", seconds / 60, seconds % 60);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    let window = rect.shrink(1.0);
    let hardware = theme::hardware();
    let color = if hardware {
        hardware::display::recess(ui.painter(), window, hardware::display::WELL_RADIUS);
        theme::HARDWARE_VALUE
    } else if roles().material == theme::Material::Metal {
        // Vintage reads time from an amber display window; the other themes
        // from the header itself.
        ui.painter().rect_filled(rect.shrink(2.0), 4.0, roles().ink);
        ui.painter().rect_stroke(
            rect.shrink(2.0),
            4.0,
            Stroke::new(1.0_f32, roles().line),
            egui::StrokeKind::Inside,
        );
        roles().accent
    } else {
        ui.painter()
            .rect_filled(rect, roles().corner(6.0), roles().canvas);
        roles().text
    };
    paint_position_text(
        ui,
        window,
        &text,
        if bar_and_beat { 22.0 } else { 18.0 },
        Align2::CENTER_CENTER,
        color,
    );
    if hardware {
        hardware::display::glass(ui, window, hardware::display::WELL_RADIUS);
    }
    // Bar and beat beside the time, where the top bar has room.
    if bar_and_beat {
        let (beside, _) = ui.allocate_exact_size(Vec2::new(44.0, size.y), Sense::hover());
        let color = if hardware {
            theme::HARDWARE_LEGEND_DIM
        } else {
            roles().muted
        };
        paint_position_text(
            ui,
            beside,
            &format!("{bars} . {beat}"),
            12.0,
            Align2::LEFT_CENTER,
            color,
        );
    }
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &text));
    response.hover_hint(format!(
        "{text} (minutes : seconds). Bar {bars}, beat {beat}"
    ))
}

/// How the song name is laid out at the left of the transport.
#[derive(Clone, Copy, Debug, PartialEq)]
struct TitleFit {
    size: f32,
    rows: usize,
    break_anywhere: bool,
}

/// The fits kept from the last frames: the transport asks for two widths in a
/// compact window, and the answer only changes with the name, the width, the
/// theme, or the display scale.
const TITLE_FIT_KEPT: usize = 4;

fn transport_title_galley(
    ui: &egui::Ui,
    text: &str,
    fit: TitleFit,
    width: f32,
) -> Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple(
        title_text(text),
        transport_title_font(fit.size),
        roles().text,
        width.max(1.0),
    );
    job.wrap.max_rows = fit.rows;
    job.wrap.break_anywhere = fit.break_anywhere;
    for section in &mut job.sections {
        section.format.line_height = Some(fit.size * theme::HEADING_LINE);
    }
    ui.fonts_mut(|fonts| fonts.layout_job(job))
}

fn transport_title_font(size: f32) -> FontId {
    FontId::new(size, theme::heading_family())
}

/// The largest layout that shows the whole song name within `width`: from 15
/// points down to the 9-point floor, on one line or two lines wrapped between
/// words, then at the floor in as many lines as the row holds. Only a name too
/// long for that goes below the floor, breaking words if it must, so the name
/// is never clipped.
fn transport_title_fit(ui: &egui::Ui, text: &str, width: f32) -> TitleFit {
    let memory = egui::Id::new("transport-title-fits");
    let key = egui::Id::new((
        text,
        width.to_bits(),
        theme::current(),
        ui.ctx().pixels_per_point().to_bits(),
    ));
    let kept = ui
        .ctx()
        .data(|data| data.get_temp::<Vec<(egui::Id, TitleFit)>>(memory))
        .unwrap_or_default();
    if let Some((_, fit)) = kept.iter().find(|(id, _)| *id == key) {
        return *fit;
    }
    let fit = measure_title_fit(ui, text, width);
    let mut kept = kept;
    kept.insert(0, (key, fit));
    kept.truncate(TITLE_FIT_KEPT);
    ui.ctx().data_mut(|data| data.insert_temp(memory, kept));
    fit
}

fn measure_title_fit(ui: &egui::Ui, text: &str, width: f32) -> TitleFit {
    let fits = |fit: TitleFit| {
        let galley = transport_title_galley(ui, text, fit, width);
        !galley.elided && galley.size().x <= width + 0.5 && galley.size().y <= TRANSPORT_ROW_HEIGHT
    };
    let rows = |size: f32| {
        let row = size * theme::HEADING_LINE;
        ((TRANSPORT_ROW_HEIGHT / row).floor() as usize).max(1)
    };
    let upper = title_text(text);
    // Shrink the name rather than break one of its words.
    let words = |size: f32| {
        upper.split_whitespace().all(|word| {
            let galley = ui.fonts_mut(|fonts| {
                fonts.layout_no_wrap(word.into(), transport_title_font(size), roles().text)
            });
            galley.size().x <= width + 0.5
        })
    };
    let mut size = TRANSPORT_TITLE_SIZE;
    while size >= TRANSPORT_TITLE_FLOOR {
        let fit = TitleFit {
            size,
            rows: 2,
            break_anywhere: false,
        };
        if words(size) && fits(fit) {
            return fit;
        }
        size -= 1.0;
    }
    // At the floor, a very long name takes as many lines as the row holds.
    size = TRANSPORT_TITLE_FLOOR;
    let fit = TitleFit {
        size,
        rows: rows(size),
        break_anywhere: false,
    };
    if words(size) && fits(fit) {
        return fit;
    }
    loop {
        size -= 0.5;
        let fit = TitleFit {
            size,
            rows: rows(size),
            break_anywhere: true,
        };
        if size <= 1.0 {
            return TitleFit {
                rows: usize::MAX,
                ..fit
            };
        }
        if fits(fit) {
            return fit;
        }
    }
}

/// The brand: MixJam over Techno, smaller in a narrow top bar.
fn stacked_brand(ui: &mut egui::Ui, compact: bool) {
    let galley = |text: egui::RichText| {
        egui::WidgetText::from(text).into_galley(
            ui,
            Some(egui::TextWrapMode::Extend),
            f32::INFINITY,
            egui::TextStyle::Body,
        )
    };
    let (large, small) = if compact { (14.0, 9.0) } else { (20.0, 11.0) };
    let top = galley(brand("MixJam", large));
    let bottom = galley(brand("Techno", small).color(roles().muted));
    let size = Vec2::new(
        top.size().x.max(bottom.size().x),
        top.size().y + bottom.size().y,
    );
    let (_, rect) = ui.allocate_space(size);
    // Two labels, so each word keeps its own accessible name.
    let mut stack = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    stack.spacing_mut().item_spacing.y = 0.0;
    stack.label(top);
    stack.label(bottom);
}

/// The song's length under its name: bars and minutes. None for an empty
/// song.
pub(in super::super) fn song_meta(project: &Project) -> Option<String> {
    let end = project.end_tick();
    if end == 0 {
        return None;
    }
    let bars = end.div_ceil(TICKS_PER_BAR);
    let seconds = tick_seconds(end, project.bpm).round() as u64;
    Some(format!(
        "{bars} {}  ·  {}:{:02}",
        if bars == 1 { "bar" } else { "bars" },
        seconds / 60,
        seconds % 60
    ))
}

#[derive(Clone, Copy)]
pub(in super::super) enum TransportIcon {
    Loop,
    Start,
    Back,
    Stop,
    Pause,
    Play,
    Forward,
    End,
    Record,
}

fn transport_key_lit(icon: TransportIcon, active: bool) -> Option<hardware::key::Lit> {
    match icon {
        TransportIcon::Play | TransportIcon::Pause => Some(hardware::key::Lit::Lime),
        TransportIcon::Record => active.then_some(hardware::key::Lit::Coral),
        TransportIcon::Loop => active.then_some(hardware::key::Lit::Lime),
        _ => None,
    }
}

fn paint_hardware_transport_key(
    ui: &egui::Ui,
    response: &Response,
    icon: TransportIcon,
    active: bool,
) -> (Pos2, Color32) {
    let lit = transport_key_lit(icon, active);
    let painted =
        hardware::key::paint_control(ui.painter(), response.rect.shrink(1.5), response, lit);
    (painted.face.center(), painted.ink)
}

fn paint_themed_transport_key(
    ui: &egui::Ui,
    response: &Response,
    rect: Rect,
    icon: TransportIcon,
    active: bool,
) -> (Pos2, Color32) {
    let primary = matches!(icon, TransportIcon::Play | TransportIcon::Pause);
    let fill = if primary {
        roles().accent
    } else if response.hovered() {
        roles().hover
    } else {
        roles().raised
    };
    theme::surface(ui.painter(), rect, roles().corner(6.0), fill);
    let color = if primary {
        roles().on_light
    } else if active {
        roles().accent
    } else {
        roles().text
    };
    if active && matches!(icon, TransportIcon::Loop) {
        ui.painter().rect_stroke(
            rect.shrink(0.5),
            6.0,
            Stroke::new(1.0_f32, roles().accent),
            egui::StrokeKind::Inside,
        );
    }
    if response.has_focus() {
        let focus = if primary {
            roles().on_light
        } else {
            roles().accent
        };
        ui.painter().rect_stroke(
            rect.shrink(2.0),
            6.0,
            Stroke::new(2.0_f32, focus),
            egui::StrokeKind::Inside,
        );
    }
    (rect.center(), color)
}

fn paint_loop_glyph(painter: &egui::Painter, center: Pos2, color: Color32) {
    // Two opposed arrows around a rounded rectangle; the second half is the
    // first turned half a circle.
    for side in [1.0_f32, -1.0] {
        let at = |x: f32, y: f32| center + Vec2::new(x, y) * side;
        let mut points = vec![at(-7.0, 0.5)];
        points.extend((0..=6).map(|i| {
            let a = std::f32::consts::PI * (1.0 + i as f32 / 12.0);
            at(-4.0 + 3.0 * a.cos(), -2.0 + 3.0 * a.sin())
        }));
        points.push(at(4.5, -5.0));
        painter.add(egui::Shape::line(points, Stroke::new(2.2_f32, color)));
        painter.add(egui::Shape::convex_polygon(
            vec![at(10.0, -5.0), at(4.0, -9.5), at(4.0, -0.5)],
            color,
            Stroke::NONE,
        ));
    }
}

fn paint_triangle_glyph(painter: &egui::Painter, center: Pos2, x: f32, dir: f32, color: Color32) {
    // Snapped corners keep the flat edge on a pixel boundary; a fractional
    // edge leaves a faint ghost column beside the glyph.
    painter.add(egui::Shape::convex_polygon(
        [
            Vec2::new(x - dir * 5.0, -9.0),
            Vec2::new(x - dir * 5.0, 9.0),
            Vec2::new(x + dir * 7.0, 0.0),
        ]
        .map(|offset| {
            egui::emath::GuiRounding::round_to_pixels(center + offset, painter.pixels_per_point())
        })
        .to_vec(),
        color,
        Stroke::NONE,
    ));
}

fn paint_pause_glyph(painter: &egui::Painter, center: Pos2, color: Color32) {
    for x in [-5.0, 5.0] {
        painter.rect_filled(
            Rect::from_center_size(center + Vec2::new(x, 0.0), Vec2::new(5.0, 18.0)),
            0.0,
            color,
        );
    }
}

fn paint_end_stop_glyph(painter: &egui::Painter, center: Pos2, dir: f32, color: Color32) {
    paint_triangle_glyph(painter, center, -dir * 3.0, dir, color);
    painter.line_segment(
        [
            center + Vec2::new(dir * 10.0, -10.0),
            center + Vec2::new(dir * 10.0, 10.0),
        ],
        Stroke::new(3.0_f32, color),
    );
}

fn paint_record_glyph(painter: &egui::Painter, center: Pos2, active: bool, hardware_mode: bool) {
    let dot = if hardware_mode {
        if active {
            theme::HARDWARE_KEY_INK
        } else {
            theme::HARDWARE_CORAL
        }
    } else {
        roles().coral
    };
    let radius = if hardware_mode && active { 9.0 } else { 10.0 };
    painter.circle_filled(center, radius, dot);
    if active {
        let (radius, width, ring) = if hardware_mode {
            (12.5, 1.2_f32, theme::HARDWARE_KEY_INK)
        } else {
            (13.0, 1.0, roles().text)
        };
        painter.circle_stroke(center, radius, Stroke::new(width, ring));
    }
}

fn paint_double_triangle(painter: &egui::Painter, center: Pos2, dir: f32, color: Color32) {
    paint_triangle_glyph(painter, center, -7.0 * dir, dir, color);
    paint_triangle_glyph(painter, center, 5.0 * dir, dir, color);
}

fn paint_shuttle_glyph(painter: &egui::Painter, center: Pos2, icon: TransportIcon, color: Color32) {
    match icon {
        TransportIcon::Back => paint_double_triangle(painter, center, -1.0, color),
        TransportIcon::Forward => paint_double_triangle(painter, center, 1.0, color),
        TransportIcon::Start => paint_end_stop_glyph(painter, center, -1.0, color),
        TransportIcon::End => paint_end_stop_glyph(painter, center, 1.0, color),
        TransportIcon::Loop => paint_loop_glyph(painter, center, color),
        _ => {}
    }
}

fn paint_transport_glyph(
    painter: &egui::Painter,
    center: Pos2,
    icon: TransportIcon,
    active: bool,
    color: Color32,
    hardware_mode: bool,
) {
    match icon {
        TransportIcon::Play => paint_triangle_glyph(painter, center, 0.0, 1.0, color),
        TransportIcon::Pause => paint_pause_glyph(painter, center, color),
        TransportIcon::Stop => {
            painter.rect_filled(
                Rect::from_center_size(center, Vec2::splat(17.0)),
                0.0,
                color,
            );
        }
        TransportIcon::Record => paint_record_glyph(painter, center, active, hardware_mode),
        other => paint_shuttle_glyph(painter, center, other, color),
    }
}

pub(in super::super) fn transport_button(
    ui: &mut egui::Ui,
    size: f32,
    icon: TransportIcon,
    active: bool,
    tooltip: &str,
) -> Response {
    let (response, center, color) = transport_face(ui, Vec2::splat(size), icon, active, tooltip);
    paint_transport_glyph(ui.painter(), center, icon, active, color, theme::hardware());
    response
}

/// Keep the Player's song, bar and playback actions on the Editor's key faces.
fn player_key(
    ui: &mut egui::Ui,
    size: f32,
    icon: TransportIcon,
    active: bool,
    tooltip: &str,
) -> Response {
    if matches!(icon, TransportIcon::Stop | TransportIcon::Forward) {
        ui.add_space(6.0);
    }
    let width = match icon {
        TransportIcon::Back | TransportIcon::Forward => 70.0,
        _ => size,
    };
    let (response, center, ink) = transport_face(ui, Vec2::new(width, size), icon, active, tooltip);
    let painter = ui.painter();
    // Align the ink to whole pixels on the painted face, including when pressed.
    let center = egui::emath::GuiRounding::round_to_pixels(center, painter.pixels_per_point());
    match icon {
        TransportIcon::Back | TransportIcon::Forward => {
            let dir = if matches!(icon, TransportIcon::Back) {
                -1.0
            } else {
                1.0
            };
            paint_triangle_glyph(painter, center, dir * 20.0, dir, ink);
            painter.text(
                center - Vec2::X * (dir * 9.0),
                Align2::CENTER_CENTER,
                "1 bar",
                FontId::proportional(12.0),
                ink,
            );
        }
        TransportIcon::Stop => {
            painter.rect_filled(Rect::from_center_size(center, Vec2::splat(16.0)), 0.0, ink);
        }
        TransportIcon::Play => paint_triangle_glyph(painter, center, 1.0, 1.0, ink),
        _ => paint_transport_glyph(painter, center, icon, active, ink, theme::hardware()),
    }
    response
}

fn transport_face(
    ui: &mut egui::Ui,
    size: Vec2,
    icon: TransportIcon,
    active: bool,
    tooltip: &str,
) -> (Response, Pos2, Color32) {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let (center, color) = if theme::hardware() {
        paint_hardware_transport_key(ui, &response, icon, active)
    } else {
        paint_themed_transport_key(ui, &response, rect, icon, active)
    };
    response.widget_info(|| {
        if matches!(icon, TransportIcon::Loop | TransportIcon::Record) {
            egui::WidgetInfo::selected(egui::WidgetType::Button, ui.is_enabled(), active, tooltip)
        } else {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), tooltip)
        }
    });
    (response.hover_hint(tooltip), center, color)
}
