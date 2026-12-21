//! The status bar at the foot of the window: Recent files, Options and All
//! commands, the notices, the status line, the panel switches, and the version.
use super::*;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// A confirmation shows this long, then the bar goes back to its idle text.
/// Errors stay until another message replaces them.
const STATUS_SETTLE: Duration = Duration::from_secs(8);

/// An error shows in Coral this long, then in Muted after a Coral dot, so an
/// old error does not read as a new one. It stays until it is replaced or
/// cleared.
const STATUS_ERROR_FADE: Duration = Duration::from_secs(60);

/// The idle text where the whole of `DEFAULT_STATUS` does not fit. The
/// command list comes before the drag hint, so it is the last to go.
const IDLE_SHORT: &str = "Space plays. Ctrl+K lists every command. Drag sounds onto the score.";

/// The status line's popup lists this many messages.
const STATUS_HISTORY: usize = 8;

/// The width a message keeps before the notices beside it shorten.
const STATUS_MESSAGE_ROOM: f32 = 280.0;

/// Text size of everything in the bar but the PANELS heading.
const STATUS_TEXT: f32 = 12.0;

/// Space between the panel switches and the version link.
const STATUS_VERSION_GAP: f32 = 14.0;

/// Space between the three icon buttons and the status that follows. The
/// buttons touch, so the status keeps its room at the narrowest window.
const STATUS_ICONS_GAP: f32 = 8.0;
const PLAYER_WIDTH: f32 = 62.0;

/// Space on each side of a notice's text.
const NOTICE_PAD: f32 = 6.0;

/// The repository the version link opens.
const REPOSITORY: &str = "https://github.com/satyrlord/mixjam-techno";

/// The messages the status line showed, newest first, and when each came.
#[derive(Default)]
pub(in super::super) struct StatusLog {
    entries: VecDeque<StatusEntry>,
    /// The status and error flag as last seen, to notice a new one.
    seen: Option<(String, bool)>,
    /// A message was set again, maybe with the same text.
    renewed: bool,
    /// The newest entry is the status that shows now.
    current: bool,
    /// The user cleared the message that shows now.
    cleared: bool,
}

struct StatusEntry {
    text: String,
    error: bool,
    at: Instant,
    /// An error the popup has not shown yet.
    unread: bool,
}

impl StatusLog {
    /// A message or error was set: count it as new even with the same text.
    pub(in super::super) fn renew(&mut self) {
        self.renewed = true;
    }

    /// Note the status of this frame. Give how long it has shown, or None
    /// when it is not a logged message (the idle text or scan progress).
    fn observe(&mut self, text: &str, error: bool, logged: bool, now: Instant) -> Option<Duration> {
        let changed = std::mem::take(&mut self.renewed)
            || self
                .seen
                .as_ref()
                .is_none_or(|(seen, was_error)| seen != text || *was_error != error);
        if changed {
            self.seen = Some((text.to_owned(), error));
            self.current = logged;
            self.cleared = false;
            if logged {
                self.entries.push_front(StatusEntry {
                    text: text.to_owned(),
                    error,
                    at: now,
                    unread: error,
                });
                self.entries.truncate(STATUS_HISTORY);
            }
        }
        self.current
            .then(|| now.saturating_duration_since(self.entries[0].at))
    }

    /// The bar goes back to its idle text until the next message. The
    /// message stays in the log, and the status itself does not change.
    pub(super) fn clear(&mut self) {
        self.cleared = true;
    }

    /// The errors in the log that the popup has not shown yet. With
    /// `showing`, the newest one is on the line in Coral and does not count
    /// until it fades or another message replaces it.
    fn unread_errors(&self, showing: bool) -> usize {
        self.entries
            .iter()
            .skip(usize::from(showing))
            .filter(|entry| entry.unread)
            .count()
    }

    /// The popup shows every message in the log.
    fn mark_read(&mut self) {
        for entry in &mut self.entries {
            entry.unread = false;
        }
    }
}

/// What the notices at the left of the status line report.
struct Notices {
    conflicts: bool,
    details: bool,
    missing: usize,
    reduced: bool,
    update: Option<String>,
}

type NoticeParts = Vec<(Notice, Vec<(String, Color32)>)>;

impl Notices {
    /// Shorten the notices, tighten the gaps after them if a message still
    /// needs room, or shorten the idle hint.
    fn fit(&self, ui: &egui::Ui, status: &str, room: f32) -> (NoticeParts, bool, f32) {
        let gap = ui.spacing().item_spacing.x;
        let wanted = if !status.is_empty() && status != DEFAULT_STATUS {
            text_width(ui, status).min(STATUS_MESSAGE_ROOM)
        } else {
            0.0
        };
        // The first level at which the notices and the message fit, or the
        // shortest. The level's notices are laid out once.
        let mut level = 0;
        let (parts, shown_notices) = loop {
            let parts = self.parts(level);
            let width: f32 = parts
                .iter()
                .map(|(_, parts)| notice_width(ui, parts) + gap)
                .sum();
            if level == 3 || width + wanted <= room {
                break (parts, width);
            }
            level += 1;
        };
        // The idle text takes its short form where the whole does not fit.
        let short_idle = status == DEFAULT_STATUS && text_width(ui, status) > room - shown_notices;
        // Wider version digits can still crowd a long message. Keep the
        // notice hit areas intact and tighten only the gaps after them.
        let notice_gap = if shown_notices + wanted > room {
            gap.min(2.0)
        } else {
            gap
        };
        (parts, short_idle, notice_gap)
    }

    /// The text parts of each shown notice at `level`: 0 is the full form,
    /// and each level after it is shorter, so a message keeps its room.
    fn parts(&self, level: usize) -> Vec<(Notice, Vec<(String, Color32)>)> {
        let mut notices = Vec::new();
        if self.conflicts {
            let text = if level < 3 {
                "Sample conflicts"
            } else {
                "Conflicts"
            };
            notices.push((Notice::Conflicts, vec![(text.to_owned(), roles().warning)]));
        }
        if self.details {
            notices.push((Notice::Details, self.details_parts(level)));
        }
        if self.reduced {
            let text = if level < 3 {
                "Reduced quality"
            } else {
                "Reduced"
            };
            notices.push((Notice::Reduced, vec![(text.to_owned(), roles().warning)]));
        }
        if let Some(ver) = &self.update {
            let text = if level < 2 {
                format!("Update v{ver}")
            } else {
                "Update".to_owned()
            };
            notices.push((Notice::Update, vec![(text, roles().accent)]));
        }
        notices
    }

    fn details_parts(&self, level: usize) -> Vec<(String, Color32)> {
        let mut parts = Vec::new();
        if self.missing > 0 {
            let count = if level == 0 {
                format!("{} missing · silent", self.missing)
            } else {
                format!("{} missing", self.missing)
            };
            parts.push((count, roles().coral));
        }
        if self.missing == 0 || level < 2 {
            parts.push(("Import details".to_owned(), roles().text));
        }
        parts
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Notice {
    Conflicts,
    Details,
    Reduced,
    Update,
}

fn notice_chip_meta(notice: Notice, missing: usize) -> (&'static str, Option<String>, String) {
    match notice {
        Notice::Conflicts => (
            "Sample conflicts",
            None,
            "Sample choices are not confirmed. Opens Sample conflicts.".to_owned(),
        ),
        Notice::Details if missing > 0 => (
            "Import details",
            Some(format!("{} play silence", plural_samples(missing))),
            "Missing samples play silence. Import details shows their saved references.".to_owned(),
        ),
        Notice::Details => (
            "Import details",
            None,
            "Opens the import notices and the song's source details.".to_owned(),
        ),
        Notice::Reduced => (
            "Reduced quality",
            Some(REDUCED.to_owned()),
            format!("{REDUCED}. Opens Options."),
        ),
        Notice::Update => (
            "App update",
            None,
            "A newer version of MixJam Techno is available. Opens Options on Updates.".to_owned(),
        ),
    }
}

/// The full text of the reduced-quality notice.
const REDUCED: &str = "Playback quality reduced; exports use full quality";

/// What the status line says this frame.
struct StatusLine {
    /// The message, or the idle text, or the Step synth board's hint.
    text: String,
    error: bool,
    /// How long the message has shown, None for text that is not logged.
    age: Option<Duration>,
    /// The message has settled back to the idle text.
    settled: bool,
    now: Instant,
}

/// The width of the history mark beside the status.
const STATUS_MARK_WIDTH: f32 = 14.0;

fn status_message_room(left_width: f32, busy_spinner: bool, logged: bool, gap: f32) -> f32 {
    left_width
        - 3.0 * 28.0
        - PLAYER_WIDTH
        - STATUS_ICONS_GAP
        - if busy_spinner { 16.0 + gap } else { 0.0 }
        - if logged { STATUS_MARK_WIDTH + gap } else { 0.0 }
}

impl MixJamApp {
    /// Keep the status bar's row across the whole window, under the rail.
    /// Its controls are drawn by `status_bar` after the rest of the window,
    /// so Tab reaches them last.
    pub(in super::super) fn status_bar_space(&self, ctx: &egui::Context) -> Rect {
        egui::TopBottomPanel::bottom("status")
            .exact_height(30.0)
            .frame(egui::Frame::new().fill(roles().canvas))
            .show(ctx, |_| {})
            .response
            .rect
    }

    fn status_ui(ctx: &egui::Context, rect: Rect) -> egui::Ui {
        let inner = rect - egui::Margin::symmetric(18, 3);
        let mut ui = egui::Ui::new(
            ctx.clone(),
            egui::Id::new("status-bar"),
            egui::UiBuilder::new()
                .layer_id(egui::LayerId::background())
                .max_rect(inner),
        );
        ui.set_clip_rect(rect);
        // The narrowest window still needs room for an error and all three notices.
        if rect.width() < 1024.0 {
            ui.spacing_mut().item_spacing.x = 1.0;
        }
        ui
    }

    pub(in super::super) fn status_bar(&mut self, ctx: &egui::Context, rect: Rect) {
        self.reconcile_step_synth_feedback();
        let ui = &mut Self::status_ui(ctx, rect);
        let inner = ui.max_rect();
        // A group heading, styled like the rail's: small, tracked uppercase,
        // so it never reads as one of the switches beside it.
        let panels = egui::RichText::new("PANELS")
            .size(10.0)
            .extra_letter_spacing(0.6)
            .color(roles().muted);
        let version = format!("v{}", mixjam_techno::application::APP_VERSION);
        let gap = ui.spacing().item_spacing.x;
        // The right-hand group is drawn left to right, after the status, so
        // Tab reads the bar in the order it is seen; its width is measured
        // first to place it against the right edge.
        let group = right_group_width(ui, &panels, &version, gap);
        let split = (inner.right() - group).max(inner.left());
        let left = Rect::from_min_max(inner.min, Pos2::new(split - gap, inner.bottom()));
        let right = Rect::from_min_max(Pos2::new(split, inner.top()), inner.max);

        let missing = self.session.missing_samples().len();
        let line = self.status_line(ctx, missing);
        let status = &line.text;

        // The notices shorten, in steps, before the message loses its room.
        let project = self.session.project();
        let notices = Notices {
            conflicts: !self.session.sample_conflicts().is_empty(),
            details: !project.import_notices.is_empty()
                || !project.source_notices.is_empty()
                || !project.source_settings.is_empty()
                || missing > 0,
            missing,
            reduced: self.session.options().quality_reduced(),
            update: self.downloads.available_update_version(),
        };
        let busy_spinner = self.status_busy();
        // The history mark leads the status once there is a message to show.
        let logged = !self.status_log.entries.is_empty();
        // The clock, or in its place the count of unread errors.
        let room = status_message_room(left.width(), busy_spinner, logged, gap);
        let (parts, short_idle, notice_gap) = notices.fit(ui, status, room);

        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(left)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
            |ui| {
                self.status_icons(ui, ctx);
                ui.spacing_mut().item_spacing.x = notice_gap;
                self.notice_chips(ui, ctx, parts, missing);
                ui.spacing_mut().item_spacing.x = gap;
                if busy_spinner {
                    controls::spinner(ui, 5.5);
                }
                // A clock mark leads to the earlier messages whenever there
                // are any, also when the line itself has nothing to say.
                if !line.text.is_empty() || logged {
                    self.status_history(ui, line, logged, short_idle);
                }
            },
        );
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(right)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
            |ui| self.panel_switches(ui, ctx, panels, &version, gap),
        );
    }

    pub(crate) fn status_busy(&self) -> bool {
        self.session.loading_state().is_some()
            || self.session.is_exporting()
            || self.is_video_exporting()
    }

    /// The message: a logged one settles back to the idle text after a
    /// while, unless it is an error or reports what is going on now.
    fn status_line(&mut self, ctx: &egui::Context, missing: usize) -> StatusLine {
        let now = Instant::now();
        let idle = self.status == DEFAULT_STATUS;
        let progress = self.libraries.scan_status.as_deref() == Some(self.status.as_str());
        let age = self.status_log.observe(
            &self.status,
            self.status_error,
            !idle && !progress && !self.status.is_empty(),
            now,
        );
        let settled = self.status_settled(ctx, progress, age);
        let (text, error) = self.status_message(idle, settled, missing);
        StatusLine {
            text,
            error,
            age,
            settled,
            now,
        }
    }

    fn status_settled(&self, ctx: &egui::Context, progress: bool, age: Option<Duration>) -> bool {
        let live = progress
            || self.session.playing_mix()
            || self.session.is_previewing()
            || self.session.is_recording();
        let settles = !self.status_error && !live;
        let settled =
            self.status_log.cleared || settles && age.is_some_and(|age| age >= STATUS_SETTLE);
        repaint_status_after(ctx, self.status_error, settles, age);
        settled
    }

    fn status_message(&mut self, idle: bool, settled: bool, missing: usize) -> (String, bool) {
        // At rest, the Step synth board in view gives its own hint.
        // The general idle text would contradict a missing-sound notice.
        let board_hint = self.step_synth.hint.take();
        if !idle && !settled {
            (display_paths(&self.status), self.status_error)
        } else if let Some(hint) = board_hint {
            (hint.to_owned(), false)
        } else if missing > 0 {
            (String::new(), false)
        } else {
            (DEFAULT_STATUS.to_owned(), false)
        }
    }

    /// Recent files, Options and All commands lead the bar, so the rail's
    /// whole height goes to the tools.
    fn status_icons(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let icons = self.icons(ctx);
        let spacing = std::mem::replace(&mut ui.spacing_mut().item_spacing.x, 0.0);
        let art = |icon: RailIcon| {
            let icons = &icons;
            move |ui: &egui::Ui, centre: Pos2, color: Color32| {
                if let Some(icons) = icons {
                    icons.paint(ui, icon, centre, color);
                }
            }
        };
        if status_icon_button(
            ui,
            RailIcon::Recent.label(),
            RailIcon::Recent.hint(),
            None,
            art(RailIcon::Recent),
        )
        .clicked()
        {
            self.run_command(commands::Command::RecentFiles, ctx);
        }
        let options = status_icon_button(
            ui,
            RailIcon::Options.label(),
            RailIcon::Options.hint(),
            Some(self.options.is_some()),
            art(RailIcon::Options),
        );
        if options.clicked() {
            self.run_command(commands::Command::Options, ctx);
        }
        if status_icon_button(
            ui,
            commands::ALL_COMMANDS,
            commands::ALL_COMMANDS_HINT,
            None,
            |ui, centre, color| commands::paint_magnifier(ui.painter(), centre, color),
        )
        .clicked()
        {
            self.commands = Some(commands::CommandList::default());
        }
        let (rect, _) = ui.allocate_exact_size(Vec2::new(PLAYER_WIDTH, 24.0), Sense::hover());
        if controls::button_at(
            ui,
            rect,
            "player",
            "Player",
            controls::ButtonRole::Secondary,
            !self.status_busy(),
        )
        .hover_hint("Return to the read-only Player.")
        .clicked()
        {
            self.run_command(commands::Command::Player, ctx);
        }
        ui.add_space(STATUS_ICONS_GAP);
        ui.spacing_mut().item_spacing.x = spacing;
    }

    /// The notices that the song and the options raise, each a chip that
    /// opens what it reports.
    fn notice_chips(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        notices: Vec<(Notice, Vec<(String, Color32)>)>,
        missing: usize,
    ) {
        for (notice, parts) in notices {
            let (name, value, hint) = notice_chip_meta(notice, missing);
            if notice_chip(ui, &parts, name, value.as_deref())
                .hover_hint(hint)
                .clicked()
            {
                self.activate_notice(notice, ctx);
            }
        }
    }

    fn activate_notice(&mut self, notice: Notice, ctx: &egui::Context) {
        match notice {
            Notice::Conflicts => {
                self.conflicts.open = true;
                self.conflicts.error = None;
            }
            Notice::Details => self.sample_import.details_open = true,
            Notice::Reduced => self.run_command(commands::Command::Options, ctx),
            Notice::Update => self.open_download_manager(ctx),
        }
    }

    /// The history mark, the status line, and the popup of earlier messages.
    /// The mark counts the errors the popup has not shown yet.
    fn status_history(
        &mut self,
        ui: &mut egui::Ui,
        line: StatusLine,
        logged: bool,
        short_idle: bool,
    ) {
        let showing = line.error && line.age.is_some_and(|age| age < STATUS_ERROR_FADE);
        let unread = self.status_log.unread_errors(showing);
        let popup_id = ui.make_persistent_id("status-history-popup");
        let response = status_history_trigger(ui, &line, popup_id, logged, unread, short_idle);
        self.show_status_history(ui, &response, popup_id, &line);
    }

    fn show_status_history(
        &mut self,
        ui: &mut egui::Ui,
        response: &egui::Response,
        popup_id: egui::Id,
        line: &StatusLine,
    ) {
        let shown = !line.settled && line.age.is_some();
        let current = (!line.text.is_empty()).then_some((line.text.as_str(), line.error));
        let popup_width = 440.0_f32.min((ui.ctx().content_rect().width() - 24.0).max(200.0));
        let popup = egui::Popup::from_toggle_button_response(response)
            .id(popup_id)
            .align(egui::RectAlign::TOP_START)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .width(popup_width)
            .show(|ui| {
                let recent = egui::ScrollArea::vertical()
                    .id_salt("status-history")
                    .max_height(ui.ctx().content_rect().height() * 0.65)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        self.status_log.show_recent(ui, current, shown, line.now)
                    });
                name_scroll_area(ui, "status-history", "Recent messages");
                recent.inner
            });
        if let Some(popup) = popup {
            self.status_log.mark_read();
            if popup.inner {
                self.status_log.clear();
            }
        }
    }

    /// The right-hand group: the PANELS heading, the panel switches, and the
    /// version link.
    fn panel_switches(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        panels: egui::RichText,
        version: &str,
        gap: f32,
    ) {
        ui.label(panels);
        // In a maximised score all read off but Overview; each switch
        // restores the score with the previous panel choices.
        for (command, label, hint) in PANEL_SWITCHES {
            if panel_switch(ui, label, self.command_active(command))
                .hover_hint(hint)
                .clicked()
            {
                self.run_command(command, ctx);
            }
        }
        // A short rule keeps the version apart from the switches. The item
        // spacing on each side makes up the rest of the gap.
        let (rule, _) = ui.allocate_exact_size(
            Vec2::new((STATUS_VERSION_GAP - gap).max(1.0), 12.0),
            Sense::hover(),
        );
        ui.painter().vline(
            rule.center().x.round() + 0.5,
            rule.y_range(),
            egui::Stroke::new(1.0_f32, roles().line),
        );
        version_link(ui, version).hover_hint("Open MixJam Techno on GitHub");
    }
}

fn status_history_trigger(
    ui: &mut egui::Ui,
    line: &StatusLine,
    popup_id: egui::Id,
    logged: bool,
    unread: usize,
    short_idle: bool,
) -> egui::Response {
    let alone = line.text.is_empty();
    let mark = logged.then(|| status_history_mark(ui, alone, unread));
    let message = status_message(ui, line, short_idle, unread);
    let response = match (message, &mark) {
        (Some(message), Some((_, mark))) => message | mark.clone(),
        (Some(message), None) => message,
        (None, Some((_, mark))) => mark.clone(),
        (None, None) => unreachable!("the status or the log has text"),
    }
    .on_hover_cursor(egui::CursorIcon::PointingHand);
    if let Some((rect, _)) = mark {
        paint_history_mark(ui, rect.center(), unread, &response, popup_id);
    }
    focus_outline(ui, &response, roles().accent);
    response.hover_hint(if alone {
        "Click for recent messages.".to_owned()
    } else {
        format!("{}\n\nClick for recent messages.", line.text)
    })
}

fn status_history_mark(ui: &mut egui::Ui, alone: bool, unread: usize) -> (Rect, egui::Response) {
    // The mark shares the status's Tab stop when the status is visible.
    let sense = if alone { Sense::click() } else { Sense::CLICK };
    let (rect, mark) = ui.allocate_exact_size(Vec2::new(STATUS_MARK_WIDTH, 24.0), sense);
    let name = match unread {
        0 => "Recent messages".to_owned(),
        1 => "Recent messages, 1 unread error".to_owned(),
        count => format!("Recent messages, {count} unread errors"),
    };
    mark.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &name));
    (rect, mark)
}

fn paint_history_mark(
    ui: &egui::Ui,
    center: Pos2,
    unread: usize,
    response: &egui::Response,
    popup_id: egui::Id,
) {
    // Unread errors take the clock's place until the user sees the popup.
    if unread > 0 {
        paint_count(ui, center, unread);
    } else {
        let lit = response.hovered()
            || response.has_focus()
            || egui::Popup::is_id_open(ui.ctx(), popup_id);
        paint_clock(
            ui.painter(),
            center,
            if lit { roles().text } else { roles().muted },
        );
    }
}

fn status_message_color(ui: &mut egui::Ui, line: &StatusLine, unread: usize) -> Color32 {
    // An old error keeps a Coral dot unless the history mark counts it.
    let faded = line.error && line.age.is_some_and(|age| age >= STATUS_ERROR_FADE);
    if faded && unread == 0 {
        let (dot, _) = ui.allocate_exact_size(Vec2::splat(6.0), Sense::hover());
        ui.painter().circle_filled(dot.center(), 3.0, roles().coral);
    }
    if line.error && !faded {
        roles().coral
    } else {
        roles().muted
    }
}

fn status_message(
    ui: &mut egui::Ui,
    line: &StatusLine,
    short_idle: bool,
    unread: usize,
) -> Option<egui::Response> {
    let color = status_message_color(ui, line, unread);
    if line.text.is_empty() {
        return None;
    }
    let text = if short_idle { IDLE_SHORT } else { &line.text };
    // Keep the focus ID when the faded-error dot or notices appear.
    let message = ui
        .scope_builder(egui::UiBuilder::new().id("status-bar-message"), |ui| {
            ui.add(
                egui::Label::new(egui::RichText::new(text).size(STATUS_TEXT).color(color))
                    .truncate()
                    .sense(Sense::click()),
            )
        })
        .inner;
    name_status_message(ui, &message, line, unread);
    Some(message)
}

fn name_status_message(ui: &egui::Ui, message: &egui::Response, line: &StatusLine, unread: usize) {
    let spoken = if line.error {
        format!("Error: {}", line.text)
    } else {
        line.text.clone()
    };
    ui.ctx().accesskit_node_builder(message.id, |node| {
        node.set_role(egui::accesskit::Role::Button);
        node.set_label("Status");
        node.set_value(spoken);
        node.set_live(egui::accesskit::Live::Polite);
        match unread {
            0 => {}
            1 => node.set_description("1 unread error"),
            count => node.set_description(format!("{count} unread errors")),
        }
    });
}

#[path = "status_bar/widgets.rs"]
mod widgets;
use widgets::*;

#[cfg(test)]
#[path = "status_bar_tests.rs"]
mod tests;
