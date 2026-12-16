use super::*;
use std::sync::mpsc;

/// How long Undo stays offered after Remove or Clear.
const UNDO_SECONDS: u64 = 10;

/// A disconnected drive must not stall the first frame or the transport.
#[derive(Default)]
pub(super) struct Playlist {
    recent: Vec<PathBuf>,
    /// The Player's own order. Opening a song moves it to the top of Recent
    /// files, but the Player keeps its rows in place, so the previous and next
    /// song stay where they were.
    order: Vec<PathBuf>,
    available: Vec<PathBuf>,
    pending: Option<mpsc::Receiver<Vec<PathBuf>>>,
    checked: Option<Instant>,
    /// Selection follows the file through refreshes, independently of playback.
    selected: Option<PathBuf>,
    last_row_click: Option<f64>,
    undo: Option<Undo>,
}

/// The record and the Player's order before the last Remove or Clear.
struct Undo {
    recent: Vec<PathBuf>,
    order: Vec<PathBuf>,
    until: Instant,
}

enum Action {
    Play(PathBuf),
    Add,
    Remove(PathBuf),
    Clear,
    Undo,
}

impl MixJamApp {
    pub(super) fn player_playlist(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let escape_free =
            self.blocking_modal(ui.ctx()).is_none() && !egui::Popup::is_any_open(ui.ctx());
        let playlist = &mut self.player.playlist;
        let Some(action) = playlist.show(ui, rect, self.session.song_source(), escape_free) else {
            return;
        };
        let before = Undo {
            recent: self.session.recent_files().to_vec(),
            order: playlist.order.clone(),
            until: Instant::now() + Duration::from_secs(UNDO_SECONDS),
        };
        let result = match action {
            Action::Play(path) => return self.activate_playlist_song(path, ui.ctx()),
            Action::Add => return self.ask_path(FileRequest::Song(SongFile::AddRecent)),
            Action::Undo => return self.undo_playlist(),
            Action::Remove(path) => self.session.remove_recent_file(&path),
            Action::Clear => self.session.clear_recent_files(),
        };
        self.finish_playlist_edit(result, before, ui.ctx());
    }

    fn finish_playlist_edit(
        &mut self,
        result: Result<(), String>,
        before: Undo,
        ctx: &egui::Context,
    ) {
        match result {
            Ok(()) => {
                self.player.playlist.clear_selection();
                self.player.playlist.undo = Some(before);
                self.message("Recent files updated.");
            }
            Err(error) => self.error(format!("Cannot update Recent files. {error}")),
        }
        ctx.request_repaint();
    }

    /// Put back the songs that the last Remove or Clear took off the list.
    pub(super) fn undo_playlist(&mut self) {
        let Some(undo) = self.player.playlist.take_undo() else {
            return;
        };
        self.player.playlist.order = undo.order;
        match self.session.restore_recent_files(&undo.recent) {
            Ok(()) => self.message("Recent files restored."),
            Err(error) => self.error(format!("Cannot restore Recent files. {error}")),
        }
    }
}

/// The new songs first, then the listed songs in the order they had.
fn stable_order(order: &[PathBuf], recent: &[PathBuf]) -> Vec<PathBuf> {
    fn find_in<'a>(list: &'a [PathBuf], wanted: &Path) -> Option<&'a PathBuf> {
        list.iter().find(|path| same_recent_file(path, wanted))
    }
    recent
        .iter()
        .filter(|path| find_in(order, path).is_none())
        .cloned()
        .chain(order.iter().filter_map(|old| find_in(recent, old).cloned()))
        .collect()
}

fn keep_listed(paths: &mut Vec<PathBuf>, recent: &[PathBuf]) {
    paths.retain(|path| recent.iter().any(|item| same_recent_file(item, path)));
}

/// The last two folders of a long path, so rows from one parent folder still
/// differ where they differ. The tooltip keeps the whole path.
fn folder_tail(folder: &str) -> String {
    let parts: Vec<&str> = folder
        .split(['\\', '/'])
        .filter(|part| !part.is_empty())
        .collect();
    match parts.as_slice() {
        [_, _, .., parent, last] => {
            format!("…{0}{parent}{0}{last}", std::path::MAIN_SEPARATOR)
        }
        _ => folder.to_owned(),
    }
}

/// A file name without the usual `.mixjam`; a legacy `.mix` keeps its mark.
fn song_name(name: &str) -> &str {
    match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() && ext.eq_ignore_ascii_case("mixjam") => stem,
        _ => name,
    }
}

impl Playlist {
    fn clear_selection(&mut self) {
        self.selected = None;
        self.last_row_click = None;
    }

    fn keep_visible_selection(&mut self) {
        if let Some(selected) = &self.selected
            && !self
                .available
                .iter()
                .any(|path| same_recent_file(path, selected))
        {
            self.clear_selection();
        }
    }

    /// The songs in the Player's order, those found on disk only.
    pub(super) fn songs(&self) -> &[PathBuf] {
        &self.available
    }

    fn take_undo(&mut self) -> Option<Undo> {
        self.undo.take().filter(|undo| Instant::now() < undo.until)
    }

    pub(super) fn refresh(&mut self, ctx: &egui::Context, recent: &[PathBuf]) {
        if recent != self.recent {
            self.pending = None;
            keep_listed(&mut self.available, recent);
            self.keep_visible_selection();
        }
        if !self.check_finished() {
            return;
        }
        let delay = Duration::from_secs(5);
        if recent == self.recent && self.checked.is_some_and(|time| time.elapsed() < delay) {
            ctx.request_repaint_after(delay);
            return;
        }
        self.recent = recent.to_vec();
        self.order = stable_order(&self.order, recent);
        if !recent.is_empty() {
            self.begin_check(ctx);
        }
    }

    fn check_finished(&mut self) -> bool {
        if let Some(job) = &self.pending {
            match job.try_recv() {
                Ok(paths) => self.available = paths,
                Err(mpsc::TryRecvError::Empty) => return false,
                Err(mpsc::TryRecvError::Disconnected) => {}
            }
            self.keep_visible_selection();
            self.pending = None;
            self.checked = Some(Instant::now());
        }
        true
    }

    fn begin_check(&mut self, ctx: &egui::Context) {
        let mut paths = self.order.clone();
        let wake = ctx.clone();
        let (sender, receiver) = mpsc::channel();
        if std::thread::Builder::new()
            .name("mixjam-recent".into())
            .spawn(move || {
                paths.retain(|path| path.is_file());
                let _ = sender.send(paths);
                wake.request_repaint();
            })
            .is_ok()
        {
            self.pending = Some(receiver);
        }
    }

    fn update_controls(&mut self, ui: &egui::Ui, escape_free: bool) {
        if self.selected.is_some()
            && escape_free
            && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            self.clear_selection();
        }
        if let Some(undo) = &self.undo {
            match undo.until.checked_duration_since(Instant::now()) {
                Some(left) => ui.ctx().request_repaint_after(left),
                None => self.undo = None,
            }
        }
    }

    fn show(
        &mut self,
        ui: &mut egui::Ui,
        rect: Rect,
        source: Option<&Path>,
        escape_free: bool,
    ) -> Option<Action> {
        self.update_controls(ui, escape_free);
        theme::with_hardware(|| controls::panel(ui, rect));
        let inner = rect.shrink(8.0);
        let undo = self.header(ui, inner.with_max_y(inner.top() + 22.0));
        let body = inner
            .with_min_y(inner.top() + 26.0)
            .with_max_y(inner.bottom() - 34.0);
        let row = self.list(ui, body, source);
        let footer = inner.with_min_y(inner.bottom() - 28.0);
        let action = theme::with_hardware(|| self.buttons(ui, footer));
        row.or(action).or(undo)
    }

    fn header(&self, ui: &mut egui::Ui, top: Rect) -> Option<Action> {
        let mut header = horizontal(ui, top, "playlist-header");
        header.label(heading("Recent files", 14.0));
        if self.undo.is_some() {
            let key = Rect::from_min_size(
                top.right_top() + Vec2::new(-62.0, 0.0),
                Vec2::new(62.0, 22.0),
            );
            theme::with_hardware(|| {
                controls::button_at(
                    ui,
                    key,
                    "playlist-undo",
                    "Undo",
                    ButtonRole::Secondary,
                    true,
                )
                .hover_hint("Put back the songs that you removed (Ctrl+Z).")
                .clicked()
            })
            .then_some(Action::Undo)
        } else {
            let count = match self.available.len() {
                0 => String::new(),
                1 => "1 song".into(),
                count => format!("{count} songs"),
            };
            header.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(egui::RichText::new(count).size(12.0).color(roles().muted));
            });
            None
        }
    }

    fn buttons(&self, ui: &mut egui::Ui, rect: Rect) -> Option<Action> {
        let width = (rect.width() - 8.0) / 3.0;
        let key = |n: f32| {
            Rect::from_min_size(
                rect.min + Vec2::new(n * (width + 4.0), 0.0),
                Vec2::new(width, rect.height()),
            )
        };
        let add = controls::button_at(
            ui,
            key(0.0),
            "playlist-add",
            "Add",
            ButtonRole::Secondary,
            true,
        )
        .hover_hint("Add up to ten songs without opening them.");
        let remove = controls::button_at(
            ui,
            key(1.0),
            "playlist-remove",
            "Remove",
            ButtonRole::Secondary,
            !self.available.is_empty(),
        )
        .hover_hint("Remove the selected song from Recent files. The file stays on disk.");
        let clear = controls::button_at(
            ui,
            key(2.0),
            "playlist-clear",
            "Clear",
            ButtonRole::Secondary,
            !self.recent.is_empty(),
        )
        .hover_hint("Clear Recent files. The songs stay on disk.");
        if add.clicked() {
            Some(Action::Add)
        } else if remove.clicked() {
            self.selected.clone().map(Action::Remove)
        } else {
            clear.clicked().then_some(Action::Clear)
        }
    }

    fn list(&mut self, ui: &mut egui::Ui, body: Rect, source: Option<&Path>) -> Option<Action> {
        controls::well(ui, body);
        let mut list = ui.new_child(
            egui::UiBuilder::new()
                .id_salt("recent-player")
                .max_rect(body.shrink(3.0)),
        );
        if self.available.is_empty() {
            list.centered_and_justified(|ui| {
                ui.label(
                    egui::RichText::new(if self.pending.is_some() {
                        "Checking recent files…"
                    } else {
                        "Load or drop a .mix or .mixjam song."
                    })
                    .color(roles().muted),
                );
            });
            return None;
        }
        self.rows(&mut list, source)
    }

    fn rows(&mut self, list: &mut egui::Ui, source: Option<&Path>) -> Option<Action> {
        let mut choice = None;
        egui::ScrollArea::vertical()
            .id_salt("playlist")
            .auto_shrink([false, false])
            .show(list, |ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                for (index, path) in self.available.iter().enumerate() {
                    let active = source.is_some_and(|open| same_recent_file(path, open));
                    let row = ui
                        .push_id(path, |ui| self.row(ui, path, index, active))
                        .inner;
                    if row.clicked() {
                        choice = Some((path.clone(), row));
                    }
                }
            });
        name_scroll_area(list, "playlist", "Recent files");
        let previous = self.last_row_click;
        if list.input(|i| i.pointer.any_click()) {
            self.last_row_click = None;
        }
        let (path, row) = choice?;
        self.select_row(path, &row, previous)
    }

    fn is_selected(&self, path: &Path) -> bool {
        self.selected
            .as_deref()
            .is_some_and(|p| same_recent_file(p, path))
    }

    fn select_row(
        &mut self,
        path: PathBuf,
        row: &Response,
        previous: Option<f64>,
    ) -> Option<Action> {
        // egui counts clicks across widgets. Only consecutive clicks on
        // the same file form a double-click in the playlist.
        let now = row.ctx.input(|i| i.time);
        let delay = row.ctx.options(|o| o.input_options.max_double_click_delay);
        let pointer = row.clicked_by(egui::PointerButton::Primary);
        let double =
            pointer && self.is_selected(&path) && previous.is_some_and(|at| now - at < delay);
        let enter = row.has_focus() && input::pressed_once(&row.ctx, egui::Key::Enter);
        self.last_row_click = (pointer && !double).then_some(now);
        self.selected = Some(path.clone());
        row.ctx.request_repaint();
        (double || enter).then_some(Action::Play(path))
    }

    fn row(&self, ui: &mut egui::Ui, path: &Path, index: usize, active: bool) -> Response {
        let selected = self.is_selected(path);
        let (row, name, folder) = recent_files::song_row(ui, path, Some(selected), 33.0);
        // The song that plays shares the deck's lamp, as its clock and keys do.
        let lit = super::deck::lamp();
        let ink = if active { lit } else { roles().text };
        let rect = row.rect;
        if active && !selected {
            ui.painter()
                .rect_filled(rect.shrink(1.0), 2.0, lit.gamma_multiply(0.11));
        }
        if active {
            ui.painter()
                .circle_filled(rect.left_center() + Vec2::new(7.0, 0.0), 3.0, lit);
        }
        let (name, folder) = (song_name(&name).to_owned(), folder_tail(&folder));
        let number = format!("{:02}", index + 1);
        ui.painter().text(
            rect.left_center() + Vec2::new(24.0, 0.0),
            Align2::CENTER_CENTER,
            number,
            FontId::monospace(11.0),
            if active { ink } else { roles().muted },
        );
        for (text, size, color, y) in [(name, 13.0, ink, 1.0), (folder, 11.0, roles().muted, 17.0)]
        {
            let galley =
                ui.painter()
                    .layout_job(elided(&text, size, color, rect.width() - 44.0, 1));
            ui.painter()
                .galley(rect.min + Vec2::new(38.0, y), galley, color);
        }
        row
    }
}

#[cfg(test)]
#[path = "playlist_tests.rs"]
mod tests;
