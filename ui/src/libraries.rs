//! The Libraries page inside Options. Its actions use Session at once, so it
//! has no draft and no Apply: closing Options keeps every library change.
use super::*;
use mixjam_techno::application::WaveScanStatus;

/// The tempo for WAVs whose own tempo cannot be recognized.
const FALLBACK_TEMPO: &str = "Tempo for files without one";
/// The fallback tempos that the page and the agent channel take, in BPM.
pub(super) const FALLBACK_BPM: std::ops::RangeInclusive<f64> = 1.0..=999.0;

/// Sample library state: the provider product picker, scan tempo, startup
/// auto-close flag, and active scan status line.
pub(super) struct LibrariesState {
    pub(super) product: Product,
    /// The tempo for unrecognized WAVs in the next sample folder scan.
    pub(super) fallback_bpm: f64,
    /// Close Options once its empty-library startup scan fills the library,
    /// unless the person switched pages or edited preferences.
    pub(super) close_after_scan: bool,
    /// Edit started without a song. Offer to add a folder only if loading
    /// finishes with no sounds and the user has not already opened Libraries.
    pub(super) offer_folder_after_load: bool,
    /// The scan progress line last written to the status, while a scan runs.
    pub(super) scan_status: Option<String>,
}

impl Default for LibrariesState {
    fn default() -> Self {
        Self {
            product: Product::T1,
            fallback_bpm: SOURCE_BPM,
            close_after_scan: false,
            offer_folder_after_load: false,
            scan_status: None,
        }
    }
}

fn library_button(
    ui: &mut egui::Ui,
    label: &str,
    name: &str,
    role: controls::ButtonRole,
    enabled: bool,
    reason: &str,
) -> Response {
    let response = ui
        .add_enabled_ui(enabled, |ui| controls::button(ui, label, role))
        .inner;
    let response = name_control(response, name).disabled_hint(reason);
    form::register(&response);
    response
}

/// A focused Remove action also announces the folder it removes. A disabled
/// one keeps its reason instead.
fn describe_path(response: &Response, path: &str) {
    if response.enabled() {
        response
            .ctx
            .accesskit_node_builder(response.id, |node| node.set_description(path));
    }
}

fn provider_picker(ui: &mut egui::Ui, selected: &mut Product) {
    let products = egui::ComboBox::from_id_salt("library_product")
        .selected_text(selected.label())
        // The list is short, so it shows all its rows.
        .height(f32::INFINITY)
        .show_ui(ui, |ui| {
            for product in Product::ALL {
                ui.selectable_value(selected, product, product.label());
            }
        })
        .response;
    form::register(&name_control(products, "Provider product"));
}

impl MixJamApp {
    pub(super) fn open_sample_libraries(&mut self, ctx: &egui::Context) {
        self.libraries.close_after_scan = false;
        self.libraries.offer_folder_after_load = false;
        self.open_options_page(ctx, options::Page::Libraries);
    }

    pub(super) fn sample_libraries_open(&self) -> bool {
        self.options
            .as_ref()
            .is_some_and(|window| window.page == options::Page::Libraries)
    }

    pub(super) fn draw_libraries_page(&mut self, ui: &mut egui::Ui) {
        form::section(ui, "Sample libraries");
        if self.session.is_player_mode() {
            self.draw_player_libraries_page(ui);
        } else {
            self.draw_editor_libraries_page(ui);
        }
    }

    fn draw_player_libraries_page(&mut self, ui: &mut egui::Ui) {
        let folders = self.session.saved_library_folders();
        draw_sample_packs_block(ui, folders.is_empty());
        let role = if folders.is_empty() {
            controls::ButtonRole::Primary
        } else {
            controls::ButtonRole::Secondary
        };
        if library_button(
            ui,
            "Choose Library 1 folder…",
            "Choose Library 1 folder…",
            role,
            true,
            "",
        )
        .clicked()
        {
            return self.ask_path(FileRequest::LibraryOneFolder);
        }
        if folders.is_empty() {
            form::help(ui, "Library 1: Not selected.");
        } else {
            for (index, folder) in folders.iter().enumerate() {
                ui.label(format!(
                    "Library {}: {}",
                    index + 1,
                    display_paths(&folder.to_string_lossy())
                ));
            }
            form::help(
                ui,
                "Open Editor to scan or manage additional library folders.",
            );
        }
    }

    fn draw_editor_libraries_page(&mut self, ui: &mut egui::Ui) {
        let scan = self.session.wave_scan();
        let folders = self.session.library().wav_roots().to_vec();
        let empty = scan.is_none() && folders.is_empty();
        if empty {
            draw_sample_packs_block(ui, true);
        }
        let (idle, busy, lock_note) = self.library_lock_state(scan.as_ref());
        self.folder_scan_controls(ui, &folders, idle, busy, empty);
        if let Some(note) = lock_note {
            form::help(ui, note);
        }
        if let Some(scan) = scan {
            self.scan_progress(ui, &scan);
        }
        let remove = self.library_folders(ui, &folders, idle, busy);
        self.scan_details(ui);
        if let Some(index) = remove {
            self.remove_library_folder(index);
        }
        if !empty {
            draw_sample_packs_block(ui, false);
        }
        self.advanced_scan_settings(ui);
        self.optional_providers(ui, idle, busy);
    }

    fn library_lock_state(
        &self,
        scan: Option<&WaveScanStatus>,
    ) -> (bool, &'static str, Option<&'static str>) {
        if scan.is_some() {
            (
                false,
                "Wait for the current scan to finish or cancel it.",
                Some("Folder changes are paused while scanning."),
            )
        } else if self.session.is_recording() {
            (
                false,
                "Stop recording before you change the library folders.",
                Some("Stop recording before changing library folders."),
            )
        } else {
            (true, "", None)
        }
    }

    fn folder_scan_controls(
        &mut self,
        ui: &mut egui::Ui,
        folders: &[PathBuf],
        idle: bool,
        busy: &str,
        empty: bool,
    ) {
        ui.horizontal_wrapped(|ui| {
            let room = folders.len() < MAX_LIBRARY_FOLDERS;
            let full = format!(
                "The browser holds up to {MAX_LIBRARY_FOLDERS} library \
                 folders. Remove one first."
            );
            let add_role = if empty {
                controls::ButtonRole::Primary
            } else {
                controls::ButtonRole::Secondary
            };
            if library_button(
                ui,
                "Add library folder",
                "Add library folder",
                add_role,
                idle && room,
                if room { busy } else { &full },
            )
            .clicked()
            {
                self.ask_path(FileRequest::LibraryFolder(None));
            }
            if !folders.is_empty()
                && library_button(
                    ui,
                    "Scan again",
                    "Scan again",
                    controls::ButtonRole::Secondary,
                    idle,
                    busy,
                )
                .hover_hint("Read every library folder again.")
                .clicked()
            {
                self.scan_library_folders(folders.to_vec());
            }
        });
        form::help(
            ui,
            format!("Subfolders are included, up to {MAX_LIBRARY_FOLDERS} folders."),
        );
    }

    fn advanced_scan_settings(&mut self, ui: &mut egui::Ui) {
        form::disclosure(
            ui,
            controls::disclosure("Advanced scan settings").default_open(false),
            |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(FALLBACK_TEMPO);
                    let fallback = controls::number(
                        ui,
                        &mut self.libraries.fallback_bpm,
                        FALLBACK_BPM,
                        FALLBACK_TEMPO,
                    )
                    .hover_hint(
                        "Recognized product audio keeps its original tempo. Folders \
                         use matching original audio when enough sources agree, then \
                         loop lengths, then this tempo. Unresolved half/double \
                         matches prefer 88–176 BPM unless this tempo selects the \
                         other one.",
                    );
                    form::register(&fallback);
                    ui.label("BPM");
                });
                form::help(ui, "Applies to the next Add library folder or Scan again.");
            },
        );
    }

    fn scan_progress(&mut self, ui: &mut egui::Ui, scan: &WaveScanStatus) {
        ui.horizontal_wrapped(|ui| {
            let (text, fraction) = if let Some(load) = self.session.editor_progress() {
                (load.detail, load.fraction)
            } else if scan.files_total == 0 {
                ("Listing files…".to_string(), None)
            } else {
                (
                    format!("{} of {} WAVs", scan.files_done, scan.files_total),
                    Some(scan.files_done as f32 / scan.files_total as f32),
                )
            };
            let width = (ui.available_width() - 196.0).clamp(80.0, 300.0);
            controls::spinner(ui, 8.0);
            controls::progress(ui, &text, fraction, width);
            if library_button(
                ui,
                "Cancel library scan",
                "Cancel library scan",
                controls::ButtonRole::Secondary,
                true,
                "",
            )
            .clicked()
            {
                self.session.cancel_wave_scan();
                self.sync_notice();
            }
        });
        if !scan.roots.is_empty() {
            ui.small(format!(
                "Scanning {}",
                display_paths(&scan_subject(&scan.roots))
            ));
        }
    }

    fn library_folders(
        &mut self,
        ui: &mut egui::Ui,
        folders: &[PathBuf],
        idle: bool,
        busy: &str,
    ) -> Option<usize> {
        let unloaded: Vec<(PathBuf, String)> = self.session.library().unloaded_roots().to_vec();
        let mut remove = None;
        let mut replace_first = false;
        for (index, folder) in folders.iter().enumerate() {
            let (changed, removed) =
                draw_library_folder_row(ui, index, folder, folders.len(), idle, busy, &unloaded);
            replace_first |= changed;
            if removed {
                remove = Some(index);
            }
        }
        if replace_first {
            self.ask_path(FileRequest::LibraryOneFolder);
        }
        remove
    }

    fn scan_details(&self, ui: &mut egui::Ui) {
        let library = self.session.library();
        if !library.folder_tempos().is_empty() {
            form::disclosure(
                ui,
                controls::disclosure(format!("Folder tempos ({})", library.folder_tempos().len()))
                    .default_open(
                        self.capture_view_is("library-tempos")
                            || self.capture_view_is("library-expanded"),
                    ),
                |ui| {
                    for (folder, bpm, count) in library.folder_tempos() {
                        let name = library_relative(library, folder);
                        ui.small(format!("{name}: {bpm} BPM, {count} WAVs"));
                    }
                },
            );
        }
        if !library.skipped_waves().is_empty() {
            form::disclosure(
                ui,
                controls::disclosure(format!("Skipped WAVs ({})", library.skipped_waves().len())),
                |ui| {
                    for (path, error) in library.skipped_waves() {
                        ui.small(format!("{}: {error}", library_relative(library, path)));
                    }
                },
            );
        }
    }

    fn optional_providers(&mut self, ui: &mut egui::Ui, idle: bool, busy: &str) {
        form::disclosure(
            ui,
            controls::disclosure("Optional product providers")
                .default_open(self.capture_view_is("library-providers")),
            |ui| {
                ui.horizontal_wrapped(|ui| {
                    provider_picker(ui, &mut self.libraries.product);
                    if library_button(
                        ui,
                        "Choose folder",
                        "Choose provider folder",
                        controls::ButtonRole::Secondary,
                        idle,
                        busy,
                    )
                    .clicked()
                    {
                        self.ask_path(FileRequest::LibraryFolder(Some(self.libraries.product)));
                    }
                });
                ui.separator();
                let bindings = self.session.library().bindings().to_vec();
                if bindings.is_empty() {
                    ui.label("No providers");
                }
                for binding in bindings {
                    let path = display_paths(&binding.root.to_string_lossy());
                    ui.horizontal_wrapped(|ui| {
                        ui.label(binding.product.label());
                        let response = library_button(
                            ui,
                            "Remove",
                            &format!("Remove {} provider", binding.product.label()),
                            controls::ButtonRole::Secondary,
                            idle,
                            busy,
                        );
                        describe_path(&response, &path);
                        if response.clicked() {
                            self.remove_library(binding.product);
                        }
                    });
                    ui.add(egui::Label::new(&path).wrap());
                    ui.add_space(6.0);
                }
            },
        );
    }
}

fn draw_library_folder_row(
    ui: &mut egui::Ui,
    index: usize,
    folder: &Path,
    total: usize,
    idle: bool,
    busy: &str,
    unloaded: &[(PathBuf, String)],
) -> (bool, bool) {
    let path = display_paths(&folder.to_string_lossy());
    let mut replace_first = false;
    let mut removed = false;
    ui.horizontal_wrapped(|ui| {
        ui.label(format!("Library {}", index + 1));
        if index == 0
            && library_button(
                ui,
                "Change…",
                "Change Library 1 folder",
                controls::ButtonRole::Secondary,
                idle,
                busy,
            )
            .hover_hint("Replace Library 1 while keeping any other library folders.")
            .clicked()
        {
            replace_first = true;
        }
        let reason = if total > 1 {
            busy
        } else {
            "Add another library folder before you remove this one."
        };
        let response = library_button(
            ui,
            "Remove",
            &format!("Remove library {}", index + 1),
            controls::ButtonRole::Secondary,
            idle && total > 1,
            reason,
        );
        describe_path(&response, &path);
        removed = response.clicked();
    });
    // Paths wrap in full; nothing depends on a hover.
    ui.add(egui::Label::new(&path).wrap());
    if let Some((_, error)) = unloaded.iter().find(|(root, _)| root == folder) {
        ui.colored_label(roles().coral, format!("Not loaded: {error}"));
    }
    ui.add_space(4.0);
    (replace_first, removed)
}

fn draw_sample_packs_block(ui: &mut egui::Ui, expanded_inline: bool) {
    let hint = "Get WAV sample packs from official stores or public collections, extract them to \
                a folder, then add that folder below.";
    if expanded_inline {
        form::help(ui, hint);
        downloads::draw_sample_store_links(ui);
        ui.add_space(4.0);
    } else {
        form::disclosure(
            ui,
            controls::disclosure("Get sample packs").default_open(false),
            |ui| {
                form::help(ui, hint);
                downloads::draw_sample_store_links(ui);
            },
        );
    }
}
