//! The Recent files list: the songs opened or saved most recently, to open
//! one again.
use super::*;

/// The window's identity and title.
pub(super) const TITLE: &str = "Recent files";
pub(super) const EMPTY: &str = "No recent songs. A song that you open or save is listed here.";
pub(super) const MISSING: &str = "File not found";
pub(super) const CLEAR: &str = "Clear list";

/// The list while it is open.
pub(super) struct RecentList {
    /// Each song, and whether its file was there when the list opened. A
    /// check on every frame would stall the window on a slow drive.
    songs: Vec<(PathBuf, bool)>,
}

impl MixJamApp {
    pub(super) fn show_recent_files(&mut self, ctx: &egui::Context) {
        // A collapsed blocking modal is no longer the active blocker. The
        // status button can reopen it, so restore its body before refreshing.
        dialog::expand(ctx, TITLE);
        let songs = self
            .session
            .recent_files()
            .iter()
            .map(|path| (path.clone(), path.is_file()))
            .collect();
        self.recent_files = Some(RecentList { songs });
    }

    pub(super) fn recent_files_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut list) = self.recent_files.take() else {
            return;
        };
        if !dialog::is_collapsed(ctx, TITLE) && self.file_modal(ctx).is_some() {
            // A file or confirmation dialog now owns input.
            return;
        }
        let mut choice = None;
        let modal = dialog::modal(ctx, TITLE, TITLE, |ui| {
            let row = song_rows(ui, &list.songs);
            let button = list_buttons(ui, !list.songs.is_empty());
            choice = row.or(button);
        });
        match choice {
            Some(Choice::Open(path)) => {
                self.request_action(PendingAction::OpenPath(path), ctx);
                return;
            }
            Some(Choice::Cancel) => return,
            Some(Choice::Clear) => self.clear_recent_list(&mut list),
            None => {}
        }
        if !modal.should_close() {
            self.recent_files = Some(list);
        }
    }
    fn clear_recent_list(&mut self, list: &mut RecentList) {
        match self.session.clear_recent_files() {
            Ok(()) => list.songs.clear(),
            Err(error) => self.error(format!("Cannot clear the recent files: {error}")),
        }
    }
}

/// What the user chose in the list.
enum Choice {
    Open(PathBuf),
    Clear,
    Cancel,
}

fn song_rows(ui: &mut egui::Ui, songs: &[(PathBuf, bool)]) -> Option<Choice> {
    if songs.is_empty() {
        ui.label(EMPTY);
    }
    let mut chosen = None;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        for (path, found) in songs {
            let row = ui.add_enabled_ui(*found, |ui| recent_row(ui, path)).inner;
            if row.clicked() {
                chosen = Some(Choice::Open(path.clone()));
            }
        }
    });
    chosen
}

fn list_buttons(ui: &mut egui::Ui, can_clear: bool) -> Option<Choice> {
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        let clear = ui
            .add_enabled_ui(can_clear, |ui| {
                controls::button(ui, CLEAR, controls::ButtonRole::Secondary)
            })
            .inner;
        let cancel = controls::button(ui, "Cancel", controls::ButtonRole::Secondary);
        if clear.clicked() {
            Some(Choice::Clear)
        } else {
            cancel.clicked().then_some(Choice::Cancel)
        }
    })
    .inner
}

/// The file name and the folder that a row shows.
fn row_names(path: &Path) -> (String, String) {
    let name = path.file_name().map_or_else(
        || path.to_string_lossy().into_owned(),
        |name| name.to_string_lossy().into_owned(),
    );
    let folder = path
        .parent()
        .map(|folder| display_paths(&folder.to_string_lossy()))
        .unwrap_or_default();
    (name, folder)
}

/// One song: its file name over its folder. The accessible name holds both,
/// so two songs with one file name stay apart.
fn recent_row(ui: &mut egui::Ui, path: &Path) -> Response {
    let (response, name, folder) = song_row(ui, path, None, 38.0);
    paint_row_text(ui, response.rect, response.enabled(), &name, folder);
    response
}

pub(super) fn song_row(
    ui: &mut egui::Ui,
    path: &Path,
    selected: Option<bool>,
    height: f32,
) -> (Response, String, String) {
    let enabled = ui.is_enabled();
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::click());
    if response.gained_focus() {
        response.scroll_to_me(None);
    }
    let (name, folder) = row_names(path);
    let label = format!("{name} in {folder}");
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, &label));
    if let Some(selected) = selected {
        ui.ctx()
            .accesskit_node_builder(response.id, |node| node.set_selected(selected));
    }
    if selected == Some(true) {
        ui.painter().rect_filled(rect, 4.0, roles().selection);
    } else if enabled && (response.hovered() || response.has_focus()) {
        ui.painter().rect_filled(rect, 4.0, roles().hover);
    }
    focus_outline(ui, &response, roles().accent);
    // The tooltip holds a path that the row had to cut short.
    let full = display_paths(&path.to_string_lossy());
    (
        response.disabled_hint(full.clone()).hover_hint(full),
        name,
        folder,
    )
}

/// The two lines of a row. A song whose file is gone is faded and says so.
fn paint_row_text(ui: &egui::Ui, rect: Rect, found: bool, name: &str, folder: String) {
    let faded = roles().muted.gamma_multiply(0.7);
    let (name_color, detail_color, detail) = if found {
        (roles().text, roles().muted, folder)
    } else {
        (faded, faded, format!("{MISSING} · {folder}"))
    };
    let width = rect.width() - 16.0;
    for (text, size, color, top) in [
        (name, 13.0, name_color, 4.0),
        (detail.as_str(), 11.0, detail_color, 21.0),
    ] {
        let galley = ui.painter().layout_job(elided(text, size, color, width, 1));
        ui.painter()
            .galley(rect.min + Vec2::new(8.0, top), galley, color);
    }
}
