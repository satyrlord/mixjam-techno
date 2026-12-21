//! The Updates page inside Options: GitHub Releases auto-updates,
//! post-install 4K Visualizer backdrop pack downloads, and shared sample store
//! links used by the Libraries page.
use super::*;
use mixjam_techno::application::downloads::{
    ARCHIVE_SAMPLES_URL, DownloadService, DownloadSnapshot, DownloadTarget, EJAY_SHOP_URL,
    InstallKind, LaunchAction, MAGIX_STORE_URL, TransferPhase, TransferProgress, UpdateCheckState,
};

pub(super) struct DownloadsState {
    pub(super) service: DownloadService,
    available_landscapes: usize,
    total_landscapes: usize,
}

impl Default for DownloadsState {
    fn default() -> Self {
        let (available_landscapes, total_landscapes) = visualizer::landscape_availability();
        Self {
            service: DownloadService::in_data_folder(),
            available_landscapes,
            total_landscapes,
        }
    }
}

impl DownloadsState {
    pub(super) fn changing_backdrops(&self) -> bool {
        self.service
            .snapshot()
            .active_transfer
            .is_some_and(|job| job.target == DownloadTarget::VisualizerBackdrops)
    }

    pub(super) fn refresh_landscape_count(&mut self) {
        let (avail, total) = visualizer::landscape_availability();
        self.available_landscapes = avail;
        self.total_landscapes = total;
    }

    pub(super) fn available_update_version(&self) -> Option<String> {
        self.service
            .snapshot()
            .available_update_version()
            .map(str::to_owned)
    }

    pub(super) fn backdrop_summary(&self) -> String {
        backdrop_status_text(self.available_landscapes, self.total_landscapes)
    }
}

fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let value = bytes as f64;
    if value >= GB {
        format!("{:.2} GB", value / GB)
    } else if value >= MB {
        format!("{:.1} MB", value / MB)
    } else if value >= KB {
        format!("{:.0} KB", value / KB)
    } else {
        format!("{bytes} B")
    }
}

fn phase_label(phase: TransferPhase) -> &'static str {
    match phase {
        TransferPhase::Checking => "Checking release manifest…",
        TransferPhase::Downloading => "Downloading",
        TransferPhase::Verifying => "Verifying SHA-256…",
        TransferPhase::Extracting => "Extracting 4K backdrops…",
    }
}

fn progress_text(transfer: &TransferProgress) -> (String, Option<f32>) {
    match transfer.phase {
        TransferPhase::Downloading => match transfer.total_bytes {
            Some(total) if total > 0 => {
                let frac = (transfer.downloaded_bytes as f64 / total as f64).clamp(0.0, 1.0) as f32;
                let text = format!(
                    "{} / {} ({:.0}%)",
                    format_bytes(transfer.downloaded_bytes),
                    format_bytes(total),
                    frac * 100.0
                );
                (text, Some(frac))
            }
            _ => (format_bytes(transfer.downloaded_bytes), None),
        },
        other => (phase_label(other).to_owned(), None),
    }
}

fn action_button(
    ui: &mut egui::Ui,
    label: &str,
    role: controls::ButtonRole,
    enabled: bool,
    hint: &str,
) -> Response {
    let response = ui
        .add_enabled_ui(enabled, |ui| controls::button(ui, label, role))
        .inner;
    let response = name_control(response, label).disabled_hint(hint);
    form::register(&response);
    response
}

fn open_link_button(ui: &mut egui::Ui, label: &str, url: &str, hint: &str) {
    let display = format!("{label} ↗");
    let response = controls::button(ui, &display, controls::ButtonRole::Tertiary);
    let response = name_control(response, label).hover_hint(hint);
    form::register(&response);
    if response.clicked() {
        ui.ctx().open_url(egui::OpenUrl::new_tab(url));
    }
}

fn backdrop_status_text(avail: usize, total: usize) -> String {
    if avail == total {
        format!("Installed ({avail} of {total} landscape scenes ready).")
    } else if avail == 0 {
        format!("Not installed (0 of {total} landscapes; procedural scenes remain active).")
    } else {
        format!("Partially installed ({avail} of {total} landscape scenes available).")
    }
}

pub(super) fn draw_sample_store_links(ui: &mut egui::Ui) {
    ui.horizontal_wrapped(|ui| {
        open_link_button(
            ui,
            "eJay Shop",
            EJAY_SHOP_URL,
            "Open the eJay shop in your browser.",
        );
        open_link_button(
            ui,
            "Magix Store",
            MAGIX_STORE_URL,
            "Open the Magix store on Producer Loops in your browser.",
        );
        open_link_button(
            ui,
            "Archive.org Sample CDs",
            ARCHIVE_SAMPLES_URL,
            "Browse the Archive.org audio sample CDs collection in your browser.",
        );
    });
}

impl MixJamApp {
    pub(super) fn open_download_manager(&mut self, ctx: &egui::Context) {
        self.downloads.refresh_landscape_count();
        self.open_options_page(ctx, options::Page::Updates);
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        ctx.request_repaint();
    }

    pub(super) fn poll_downloads(&mut self, ctx: &egui::Context) {
        let snapshot = self.downloads.service.snapshot();
        if self.downloads.service.take_backdrops_changed() {
            self.downloads.refresh_landscape_count();
            self.refresh_visualizer_backdrops();
        }
        if snapshot.active_transfer.is_some()
            || matches!(snapshot.check_state, UpdateCheckState::Checking)
        {
            ctx.request_repaint_after(Duration::from_millis(120));
        }
    }

    pub(super) fn draw_updates_page(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        pending: bool,
    ) {
        let snapshot = self.downloads.service.snapshot();
        self.draw_app_updates_section(ui, ctx, &snapshot, pending);
        ui.separator();
        self.draw_backdrops_section(ui, &snapshot);
        if let Some(error) = &snapshot.last_error {
            ui.add_space(6.0);
            form::error(ui, error);
        } else if let Some(msg) = &snapshot.last_message {
            ui.add_space(6.0);
            form::help(ui, msg);
        }
    }

    fn draw_app_updates_section(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        snapshot: &DownloadSnapshot,
        pending: bool,
    ) {
        form::section(ui, "Application updates");
        self.draw_update_status_line(ui, snapshot);
        self.draw_startup_check_toggle(ui);
        self.draw_update_actions(ui, ctx, snapshot, pending);
        if let Some(transfer) = snapshot
            .active_transfer
            .as_ref()
            .filter(|t| t.target == DownloadTarget::AppUpdate)
        {
            self.draw_transfer_progress(ui, transfer);
        }
    }

    fn draw_startup_check_toggle(&mut self, ui: &mut egui::Ui) {
        let mut check = self.session.options().check_updates_on_startup;
        let previous = check;
        form::switch(ui, options::labels::CHECK_UPDATES_ON_STARTUP, &mut check);
        if check != previous
            && let Err(error) = self.session.set_check_updates_on_startup(check)
        {
            self.error(error);
        }
        form::help(
            ui,
            "Checks GitHub Releases quietly in the background. Updates only install when you \
             choose.",
        );
    }

    fn draw_update_status_line(&self, ui: &mut egui::Ui, snapshot: &DownloadSnapshot) {
        let base = format!(
            "v{} ({})",
            snapshot.current_version,
            snapshot.install_kind.label()
        );
        match &snapshot.check_state {
            UpdateCheckState::Idle => {
                ui.label(base);
                form::help(ui, "Check GitHub Releases for a newer version.");
            }
            UpdateCheckState::Checking => {
                ui.horizontal_wrapped(|ui| {
                    ui.label(base);
                    controls::spinner(ui, 6.0);
                    ui.label("Checking GitHub Releases…");
                });
            }
            UpdateCheckState::UpToDate { .. } => {
                ui.label(format!("{base} · Up to date"));
            }
            UpdateCheckState::Available(manifest) => {
                ui.horizontal_wrapped(|ui| {
                    ui.label(base);
                    ui.colored_label(
                        roles().accent,
                        format!("· Update available: v{}", manifest.version),
                    );
                    open_link_button(
                        ui,
                        "Release notes",
                        &manifest.release_notes_url,
                        "Open the GitHub release notes in your browser.",
                    );
                });
            }
            UpdateCheckState::Failed(err) => {
                ui.label(base);
                form::error(ui, err);
            }
        }
    }

    fn draw_update_actions(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        snapshot: &DownloadSnapshot,
        pending: bool,
    ) {
        let checking = matches!(snapshot.check_state, UpdateCheckState::Checking);
        let busy = snapshot.active_transfer.is_some();
        ui.horizontal_wrapped(|ui| {
            if action_button(
                ui,
                "Check for updates",
                controls::ButtonRole::Secondary,
                !checking && !busy,
                "Wait for the current check or download to finish.",
            )
            .clicked()
            {
                self.downloads.service.check_updates(false);
            }
            if let Some(ready) = &snapshot.ready_update {
                if !busy && !checking {
                    self.draw_ready_update_button(
                        ui,
                        ctx,
                        ready.install_kind,
                        &ready.version,
                        pending,
                    );
                }
            } else if let UpdateCheckState::Available(manifest) = &snapshot.check_state {
                let Some(asset) = manifest.update_asset(snapshot.install_kind) else {
                    form::help(ui, "This release has no package for this installation.");
                    return;
                };
                self.draw_app_download(ui, asset.size, busy);
            }
        });
    }

    fn draw_app_download(&mut self, ui: &mut egui::Ui, size: u64, busy: bool) {
        let label = format!("Download update ({})", format_bytes(size));
        if action_button(
            ui,
            &label,
            controls::ButtonRole::Primary,
            !busy,
            "Wait for the current download to finish.",
        )
        .clicked()
            && let Err(error) = self.downloads.service.start_app_update_download()
        {
            self.error(error);
        }
    }

    fn draw_ready_update_button(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        kind: InstallKind,
        version: &str,
        pending: bool,
    ) {
        let blocker = self.update_install_blocker(kind, pending);
        let label = match kind {
            InstallKind::Installed => format!("Restart and install v{version}"),
            InstallKind::Portable => format!("Open v{version} archive folder"),
        };
        if action_button(
            ui,
            &label,
            controls::ButtonRole::Primary,
            blocker.is_none(),
            blocker.as_deref().unwrap_or(""),
        )
        .clicked()
        {
            self.apply_ready_update(ctx);
        }
    }

    fn update_install_blocker(&self, kind: InstallKind, pending: bool) -> Option<String> {
        if kind == InstallKind::Portable {
            return None;
        }
        if pending {
            return Some("Apply or discard your Options changes before restarting.".into());
        }
        if self.session.needs_save_confirmation() {
            return Some("Save or discard song changes before installing the update.".into());
        }
        if self.session.is_recording() || self.session.playing_mix() || self.status_busy() {
            return Some(
                "Stop playback, recording, and exports before installing the update.".into(),
            );
        }
        None
    }

    fn apply_ready_update(&mut self, ctx: &egui::Context) {
        match self.downloads.service.launch_ready_update() {
            Ok(LaunchAction::ExitForInstaller) => {
                self.files.allow_close = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Ok(LaunchAction::RevealedPortable) => {
                self.message("Opened the downloaded portable archive in Explorer.");
            }
            Err(error) => self.error(error),
        }
    }

    fn draw_backdrops_section(&mut self, ui: &mut egui::Ui, snapshot: &DownloadSnapshot) {
        form::section(ui, "Visualizer 4K backdrops");
        ui.label(backdrop_status_text(
            self.downloads.available_landscapes,
            self.downloads.total_landscapes,
        ));
        let busy = snapshot.active_transfer.is_some()
            || self.is_video_exporting()
            || matches!(snapshot.check_state, UpdateCheckState::Checking);
        ui.horizontal_wrapped(|ui| {
            self.draw_backdrop_download_button(ui, snapshot, busy);
            self.draw_backdrop_remove_button(ui, snapshot, busy);
        });
        if let Some(transfer) = snapshot
            .active_transfer
            .as_ref()
            .filter(|t| t.target == DownloadTarget::VisualizerBackdrops)
        {
            self.draw_transfer_progress(ui, transfer);
        }
    }

    fn backdrop_download_label(&self, snapshot: &DownloadSnapshot) -> Option<String> {
        let remote_pack = snapshot
            .manifest
            .as_ref()
            .and_then(|m| m.visualizer_backdrops.as_ref());
        let needs_update = remote_pack.is_some_and(|remote| {
            snapshot
                .user_pack
                .as_ref()
                .is_some_and(|local| local.needs_update(remote))
        });
        if self.downloads.available_landscapes >= self.downloads.total_landscapes && !needs_update {
            return None;
        }
        let size_hint = remote_pack
            .map(|pack| format!(" ({})", format_bytes(pack.size)))
            .unwrap_or_else(|| " (~816 MB)".into());
        let verb = if needs_update { "Update" } else { "Download" };
        Some(format!("{verb} 4K backdrops{size_hint}"))
    }

    fn draw_backdrop_download_button(
        &mut self,
        ui: &mut egui::Ui,
        snapshot: &DownloadSnapshot,
        busy: bool,
    ) {
        let Some(label) = self.backdrop_download_label(snapshot) else {
            return;
        };
        if action_button(
            ui,
            &label,
            controls::ButtonRole::Primary,
            !busy,
            "Wait for the check, download, or video export to finish.",
        )
        .clicked()
            && let Err(error) = self.downloads.service.start_backdrops_download()
        {
            self.error(error);
        }
    }

    fn draw_backdrop_remove_button(
        &mut self,
        ui: &mut egui::Ui,
        snapshot: &DownloadSnapshot,
        busy: bool,
    ) {
        if !snapshot.has_user_backdrops {
            return;
        }
        if action_button(
            ui,
            "Remove downloaded backdrops",
            controls::ButtonRole::Secondary,
            !busy,
            "Wait for the check, download, or video export to finish.",
        )
        .hover_hint("Delete downloaded landscape PNGs from your user data folder.")
        .clicked()
        {
            match self.downloads.service.remove_downloaded_backdrops() {
                Ok(_) => ui.ctx().request_repaint(),
                Err(error) => self.error(error),
            }
        }
    }

    fn draw_transfer_progress(&self, ui: &mut egui::Ui, transfer: &TransferProgress) {
        let (text, fraction) = progress_text(transfer);
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            let width = (ui.available_width() - 110.0).clamp(120.0, 340.0);
            controls::spinner(ui, 6.0);
            controls::progress(ui, &text, fraction, width);
            if action_button(
                ui,
                "Cancel download",
                controls::ButtonRole::Secondary,
                true,
                "",
            )
            .clicked()
            {
                self.downloads.service.cancel_active();
            }
        });
    }

    pub(super) fn set_library_one_folder(&mut self, path: &Path) {
        match self
            .session
            .prepare_library_one_folder(path.to_path_buf(), self.libraries.fallback_bpm)
        {
            Ok(roots) => {
                if self.session.is_player_mode() {
                    self.message(format!(
                        "Library 1 set to {}. It will load when you open Editor.",
                        display_paths(&path.to_string_lossy())
                    ));
                } else {
                    self.scan_library_folders(roots);
                }
            }
            Err(error) => self.error(error),
        }
    }
}

#[cfg(test)]
#[path = "downloads_tests.rs"]
mod tests;
