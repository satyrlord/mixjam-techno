//! The compact window shares the editor's session, transport and Visualizer.
//! Editor tools and shortcuts never run in a Player frame.
use super::*;
use controls::ButtonRole;
use mixjam_techno::application::{same_recent_file, tick_seconds};
use std::time::Instant;

mod deck;
mod playlist;
mod spectrum;

pub const PLAYER_SIZE: [f32; 2] = [644.0, 436.0];
/// Share narrow windows equally, then give spare width to the spectrum.
const MAX_PLAYLIST_WIDTH: f32 = 420.0;
/// Previous song within this many seconds of the start; later it restarts the song.
const RESTART_AFTER_SECONDS: f64 = 3.0;
const IDLE_STATUS: &str = "Load a song or select Edit.";

#[derive(Default)]
pub(super) struct PlayerView {
    spectrum: spectrum::Spectrum,
    playlist: playlist::Playlist,
    player_size: Option<Vec2>,
    editor_size: Option<Vec2>,
    /// Start this song once its file and audio are ready.
    resume: Option<PathBuf>,
}

#[cfg(test)]
impl PlayerView {
    pub(super) fn songs(&self) -> &[PathBuf] {
        self.playlist.songs()
    }

    pub(super) fn resume(&self) -> Option<&Path> {
        self.resume.as_deref()
    }

    pub(super) fn set_resume(&mut self, song: Option<PathBuf>) {
        self.resume = song;
    }
}

/// What the strip under the deck reports.
enum Notice {
    Error(String),
    Missing(usize),
}

impl MixJamApp {
    pub(super) fn draw_player(&mut self, ctx: &egui::Context) {
        if let Err(error) = self.session.open_visualizer() {
            self.error(error);
        }
        if self.blocking_modal(ctx).is_none()
            && !egui::Popup::is_any_open(ctx)
            && !self.utility_keyboard(ctx)
        {
            self.player_keys(ctx);
        }
        self.file_drop(ctx);
        self.player
            .playlist
            .refresh(ctx, self.session.recent_files());
        if self.session.take_song_end() {
            self.play_following_song(ctx);
        }
        self.resume_after_load();
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(roles().canvas).inner_margin(10))
            .show(ctx, |ui| self.player_body(ui, ctx));
        self.path_prompt_dialog(ctx);
        self.options_window(ctx);
        self.loading_overlay(ctx);
        self.draw_visualizer(ctx);
        self.agent_keep_alive(ctx);
        self.capture(ctx);
    }

    /// Space plays, the arrows move one bar or step the gain, Home and End
    /// jump, Page Up and Page Down change the song, and Ctrl+Z puts back the
    /// last Remove or Clear. A focused control keeps its own keys.
    fn player_keys(&mut self, ctx: &egui::Context) {
        if self.player_command_keys(ctx) {
            return;
        }
        let focused = ctx.memory(|memory| memory.focused());
        if !(focused.is_none() || focused == controls::arrow_key_focus(ctx)) {
            return;
        }
        if !self.session.project().clips.is_empty() {
            self.player_transport_keys(ctx);
        }
        self.player_gain_keys(ctx);
        self.player_song_keys(ctx);
    }

    fn player_command_keys(&mut self, ctx: &egui::Context) -> bool {
        let command = |key| ctx.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, key));
        if command(egui::Key::O) {
            self.request_action(PendingAction::Open, ctx);
        } else if command(egui::Key::Comma) {
            self.open_options(ctx);
        } else if command(egui::Key::Z) {
            self.undo_playlist();
        } else {
            return false;
        }
        true
    }

    fn player_song_keys(&mut self, ctx: &egui::Context) {
        if input::pressed_once(ctx, egui::Key::PageUp) {
            self.previous_song(ctx);
        } else if input::pressed_once(ctx, egui::Key::PageDown) {
            self.next_song(ctx);
        }
    }

    fn player_transport_keys(&mut self, ctx: &egui::Context) {
        if input::pressed_once(ctx, egui::Key::Space) {
            self.toggle_play_pause_command();
        }
        if ctx.memory(|memory| memory.focused().is_none()) {
            self.player_seek_keys(ctx);
        }
    }

    fn player_seek_keys(&mut self, ctx: &egui::Context) {
        let key = |key| ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, key));
        let cursor = self.session.cursor_tick();
        if key(egui::Key::ArrowLeft) {
            self.seek(cursor.saturating_sub(TICKS_PER_BAR));
        } else if key(egui::Key::ArrowRight) {
            self.seek(cursor.saturating_add(TICKS_PER_BAR));
        } else if key(egui::Key::Home) {
            self.seek(0);
        } else if key(egui::Key::End) {
            self.seek(self.session.project().end_tick());
        }
    }

    fn player_gain_keys(&mut self, ctx: &egui::Context) {
        let key = |key| ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, key));
        let step = f32::from(key(egui::Key::ArrowUp)) - f32::from(key(egui::Key::ArrowDown));
        if step != 0.0 {
            // egui queues navigation before the focused slider consumes the key.
            ctx.memory_mut(|memory| memory.move_focus(egui::FocusDirection::None));
            self.session
                .set_player_gain_db(self.session.limiter_gain_db() + step);
        }
    }

    fn player_body(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let bounds = ui.max_rect();
        let row = |y, height| {
            Rect::from_min_size(
                bounds.min + Vec2::new(0.0, y),
                Vec2::new(bounds.width(), height),
            )
        };
        let mut edit = self.player_header(ui, row(0.0, 32.0), ctx);
        theme::with_hardware(|| self.player_deck(ui, row(38.0, 142.0)));
        let mut top = 188.0;
        let mut find_samples = false;
        if let Some(notice) = self.player_notice() {
            find_samples = self.notice_strip(ui, row(186.0, 30.0), notice);
            top = 222.0;
        }
        let panels = row(top, bounds.height() - top);
        let list_width = ((panels.width() - 8.0) / 2.0).min(MAX_PLAYLIST_WIDTH);
        let list = panels.with_max_x(panels.left() + list_width);
        self.player_playlist(ui, list);
        self.player_spectrum(ui, panels.with_min_x(list.right() + 8.0));
        edit |= find_samples;
        if edit {
            self.edit_from_player(ctx);
            if find_samples && !self.session.is_player_mode() {
                self.open_sample_libraries(ctx);
            }
        }
    }

    fn player_notice(&self) -> Option<Notice> {
        let missing = self.session.missing_samples().len();
        if self.status_error {
            Some(Notice::Error(self.status.clone()))
        } else if missing > 0 && self.session.song_source().is_some() {
            Some(Notice::Missing(missing))
        } else {
            None
        }
    }

    /// An error or a missing-sample warning in its own strip, with room for two
    /// lines and the action that resolves it. True when Find samples was chosen.
    fn notice_strip(&mut self, ui: &mut egui::Ui, rect: Rect, notice: Notice) -> bool {
        let (ink, action, hint) = match &notice {
            Notice::Error(_) => (roles().coral, "Dismiss", "Hide this message."),
            Notice::Missing(_) => (
                roles().warning,
                "Find samples",
                "Open the Editor with Libraries to find the missing samples.",
            ),
        };
        theme::with_hardware(|| controls::well(ui, rect));
        ui.painter().rect_stroke(
            rect,
            3.0,
            Stroke::new(1.0_f32, ink),
            egui::StrokeKind::Inside,
        );
        let width = controls::button_width(ui, action).max(76.0);
        let key = Rect::from_min_size(
            rect.right_top() + Vec2::new(-width - 4.0, 3.0),
            Vec2::new(width, rect.height() - 6.0),
        );
        let area = rect
            .with_max_x(key.left() - 6.0)
            .shrink2(Vec2::new(9.0, 2.0));
        notice.label(ui, area, ink);
        let clicked = theme::with_hardware(|| {
            controls::button_at(
                ui,
                key,
                "player-notice-action",
                action,
                ButtonRole::Secondary,
                true,
            )
            .hover_hint(hint)
            .clicked()
        });
        match notice {
            Notice::Error(_) if clicked => {
                self.message(IDLE_STATUS);
                false
            }
            Notice::Missing(_) => clicked,
            Notice::Error(_) => false,
        }
    }

    /// Back to the start; within the first seconds, the song before it in the list.
    pub(super) fn previous_song(&mut self, ctx: &egui::Context) {
        let elapsed = tick_seconds(self.session.cursor_tick(), self.session.project().bpm);
        let songs = self.player.playlist.songs();
        let index = self
            .session
            .song_source()
            .and_then(|source| songs.iter().position(|song| same_recent_file(song, source)));
        match index {
            Some(index) if index > 0 && elapsed < RESTART_AFTER_SECONDS => {
                let song = songs[index - 1].clone();
                self.play_song(song, ctx);
            }
            _ => self.seek(0),
        }
    }

    pub(super) fn next_song(&mut self, ctx: &egui::Context) {
        if let Some(song) = self.next_song_path() {
            self.play_song(song, ctx);
        }
    }

    /// The song after the open one in the list, or the first when the open
    /// song is not listed.
    pub(super) fn next_song_path(&self) -> Option<PathBuf> {
        let songs = self.player.playlist.songs();
        match self
            .session
            .song_source()
            .and_then(|source| songs.iter().position(|song| same_recent_file(song, source)))
        {
            Some(index) => songs.get(index + 1).cloned(),
            None => songs.first().cloned(),
        }
    }

    /// Double-click and Enter always play from the beginning. Seeking a
    /// running song already restarts playback using its prepared mix.
    fn activate_playlist_song(&mut self, song: PathBuf, ctx: &egui::Context) {
        if self
            .session
            .song_source()
            .is_some_and(|open| same_recent_file(open, &song))
        {
            self.player.resume = None;
            let playing = self.session.wants_playback();
            self.seek(0);
            if !playing && !self.session.project().clips.is_empty() {
                self.start_playback();
            }
        } else {
            self.start_player_song(song, true, ctx);
        }
    }

    /// Previous and Next preserve the current playback state.
    fn play_song(&mut self, song: PathBuf, ctx: &egui::Context) {
        self.start_player_song(song, self.session.wants_playback(), ctx);
    }

    /// A song played to its end: the next row opens and plays. The last row,
    /// or a song that is not listed, stays stopped at its start.
    fn play_following_song(&mut self, ctx: &egui::Context) {
        if self.session.is_opening_song() {
            return;
        }
        let Some(source) = self.session.song_source() else {
            return;
        };
        let songs = self.player.playlist.songs();
        let Some(next) = songs
            .iter()
            .position(|song| same_recent_file(song, source))
            .and_then(|index| songs.get(index + 1))
            .cloned()
        else {
            return;
        };
        self.start_player_song(next, true, ctx);
    }

    fn start_player_song(&mut self, song: PathBuf, resume: bool, ctx: &egui::Context) {
        if self.session.is_opening_song() {
            return self.error("Cannot open mix: Wait for the current song to finish loading.");
        }
        self.request_action(PendingAction::OpenPath(song.clone()), ctx);
        let accepted = self.session.is_opening_song()
            || self
                .session
                .song_source()
                .is_some_and(|source| same_recent_file(source, &song));
        if !self.status_error && accepted {
            self.player.resume = resume.then_some(song);
            self.resume_after_load();
        }
    }

    fn resume_after_load(&mut self) {
        let Some(song) = &self.player.resume else {
            return;
        };
        if self.session.loading_state().is_some() {
            return;
        }
        if self
            .session
            .song_source()
            .is_some_and(|source| same_recent_file(source, song))
            && !self.session.wants_playback()
            && !self.session.project().clips.is_empty()
        {
            self.toggle_play_pause_command();
        }
        self.player.resume = None;
    }

    fn player_header(&mut self, ui: &mut egui::Ui, row: Rect, ctx: &egui::Context) -> bool {
        let mut ui = horizontal(ui, row, "player-header");
        ui.label(brand("MixJam Techno", 16.0));
        ui.label(heading("Player", 13.0).color(roles().accent));
        let key = |offset, width| {
            Rect::from_min_size(
                row.right_top() - Vec2::new(offset, 0.0),
                Vec2::new(width, 31.0),
            )
        };
        let ready = self.files.path_prompt.is_none() && !self.session.is_opening_song();
        self.player_options_button(&mut ui, ctx, key(344.0, 96.0), ready);
        self.player_theme(&mut ui, key(240.0, 96.0));
        if controls::button_at(
            &mut ui,
            key(144.0, 74.0),
            "load",
            "Load",
            ButtonRole::Primary,
            ready,
        )
        .hover_hint("Open a .mix or .mixjam song (Ctrl+O).")
        .clicked()
        {
            self.request_action(PendingAction::Open, ctx);
        }
        controls::button_at(
            &mut ui,
            key(64.0, 64.0),
            "edit",
            "Edit",
            ButtonRole::Secondary,
            ready,
        )
        .hover_hint("Open the Editor and load sample libraries.")
        .clicked()
    }

    fn player_options_button(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        rect: Rect,
        ready: bool,
    ) {
        let update_ver = self.downloads.available_update_version();
        let (label, role) = if update_ver.is_some() {
            ("Update", ButtonRole::Primary)
        } else {
            ("Options", ButtonRole::Secondary)
        };
        let hint = update_ver
            .as_deref()
            .map(|ver| format!("MixJam Techno v{ver} is available. Open Options on Updates."))
            .unwrap_or_else(|| {
                "Open Options for audio, workspace, sample libraries, visualizer, and updates \
                 (Ctrl+,)."
                    .into()
            });
        if controls::button_at(ui, rect, "player-options", label, role, ready)
            .hover_hint(hint)
            .clicked()
        {
            if update_ver.is_some() {
                self.open_options_page(ctx, options::Page::Updates);
            } else {
                self.open_options(ctx);
            }
        }
    }

    /// The song's title. Errors and missing samples have their own strip.
    fn player_title(&self) -> (String, Color32) {
        if self.session.song_source().is_some() {
            (self.session.project().title.clone(), roles().text)
        } else {
            ("No song loaded".into(), roles().muted)
        }
    }

    /// A rarely changed setting: a small menu beside Load, named by its hint.
    fn player_theme(&mut self, ui: &mut egui::Ui, rect: Rect) {
        use options::labels::{THEME, theme as label};
        let mut row = horizontal(ui, rect, "player-theme");
        let mut choice = self.session.options().theme;
        let current = label(choice);
        let combo = egui::ComboBox::from_id_salt("theme")
            .selected_text(current)
            .width(rect.width() - 8.0)
            .height(120.0)
            .show_ui(&mut row, |ui| {
                for item in theme::Theme::ALL {
                    ui.selectable_value(&mut choice, item, label(item));
                }
            });
        form::choice_named(&combo.response, THEME, current);
        let _ = combo.response.hover_hint("Theme");
        if choice != self.session.options().theme {
            let mut options = self.session.options().clone();
            options.theme = choice;
            match self
                .session
                .apply_options(options, self.session.options_revision(), false)
            {
                Ok(_) => ui.ctx().request_repaint(),
                Err(error) => self.error(error),
            }
        }
    }

    fn edit_from_player(&mut self, ctx: &egui::Context) {
        let empty = self.session.song_source().is_none();
        let (bpm, mut messages) = match self.session.enter_editor() {
            Ok(state) => state,
            Err(error) => return self.error(error),
        };
        if !self.visualizer.open {
            self.session.close_visualizer();
        }
        self.player.spectrum = Default::default();
        self.player.playlist = Default::default();
        self.forget_song_views();
        self.overview.target = (!empty).then(|| self.session.cursor_tick() as f32);
        self.message(DEFAULT_STATUS);
        self.set_fallback_bpm(bpm);
        self.libraries.offer_folder_after_load = empty;
        if let Err(error) = apply_starting_module(&mut self.session, "") {
            messages.push(error);
        }
        self.set_startup_messages(&messages);
        self.resolve_room();
        self.player.player_size = Some(ctx.viewport_rect().size());
        let size = self.player.editor_size.unwrap_or(Vec2::new(1440.0, 1000.0));
        resize(ctx, Vec2::new(960.0, 720.0), size);
    }

    pub(super) fn return_to_player(&mut self, ctx: &egui::Context) {
        if self.is_video_exporting() {
            return self.error("Wait for loading or export to finish before you open Player.");
        }
        if let Err(error) = self.session.enter_player() {
            return self.error(error);
        }
        if self.session.is_player_mode() {
            self.show_player(ctx);
        }
    }

    pub(super) fn show_player(&mut self, ctx: &egui::Context) {
        self.player.resume = None;
        self.sounds.cache = None;
        self.player.editor_size = Some(ctx.viewport_rect().size());
        self.forget_song_views();
        if self
            .options
            .as_ref()
            .is_some_and(|window| !window.pending(&options::facts(&self.session)))
        {
            self.options = None;
        }
        self.libraries.close_after_scan = false;
        self.libraries.offer_folder_after_load = false;
        self.libraries.scan_status = None;
        self.score = Default::default();
        self.gestures = Default::default();
        self.commands = None;
        self.recent_files = None;
        self.sample_edit = Default::default();
        self.effects = Default::default();
        self.stretch = Default::default();
        self.sample_import = Default::default();
        self.fx_deep_edit = None;
        self.master_deep_edit = None;
        self.visualizer.export_dialog.open = false;
        self.status_error = false;
        self.sync_notice();
        let size = self.player.player_size.unwrap_or(PLAYER_SIZE.into());
        resize(ctx, PLAYER_SIZE.into(), size);
    }
}

impl Notice {
    fn label(&self, ui: &mut egui::Ui, area: Rect, ink: Color32) {
        let text = match self {
            Self::Error(text) => text.clone(),
            Self::Missing(1) => "1 sample is missing, so part of this song is silent.".to_owned(),
            Self::Missing(count) => {
                format!("{count} samples are missing, so parts of this song are silent.")
            }
        };
        let galley =
            ui.painter()
                .layout(text.clone(), FontId::proportional(12.0), ink, area.width());
        let y = area.center().y - galley.size().y.min(area.height()) / 2.0;
        ui.painter_at(area)
            .galley(Pos2::new(area.left(), y), galley, ink);
        let label = ui.interact(area, ui.id().with("player-notice"), Sense::hover());
        let spoken = match self {
            Self::Error(_) => format!("Error: {text}"),
            Self::Missing(_) => text.clone(),
        };
        label.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &spoken));
        ui.ctx().accesskit_node_builder(label.id, |node| {
            node.set_live(egui::accesskit::Live::Polite)
        });
        let _ = label.hover_hint(text);
    }
}

fn horizontal(ui: &mut egui::Ui, rect: Rect, id: &str) -> egui::Ui {
    ui.new_child(
        egui::UiBuilder::new()
            .id_salt(id)
            .max_rect(rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    )
}

fn resize(ctx: &egui::Context, minimum: Vec2, requested: Vec2) {
    use egui::ViewportCommand;
    let available = ctx
        .input(|i| i.viewport().monitor_size)
        .map(|screen| screen - Vec2::new(16.0, 78.0))
        .unwrap_or(requested);
    let size = requested.min(available).max(minimum);
    ctx.send_viewport_cmd(ViewportCommand::Maximized(false));
    ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(minimum));
    ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
    ctx.request_repaint();
}
