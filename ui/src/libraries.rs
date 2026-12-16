//! The Sample libraries tool window. Its actions use Session at once, so it
//! has no draft and no Apply: closing it keeps every change.
use super::*;
use mixjam_techno::application::WaveScanStatus;

/// The window's title and identity.
pub(super) const TITLE: &str = "Sample libraries";

/// The tempo for WAVs whose own tempo cannot be recognized.
const FALLBACK_TEMPO: &str = "Tempo for files without one";
/// The fallback tempos that the window and the agent channel take, in BPM.
pub(super) const FALLBACK_BPM: std::ops::RangeInclusive<f64> = 1.0..=999.0;

/// The sample libraries window: whether it is open, the provider to add,
/// the scan tempo, and the scan's status line.
pub(super) struct LibrariesState {
    pub(super) open: bool,
    pub(super) product: Product,
    /// The tempo for unrecognized WAVs in the next sample folder scan.
    pub(super) fallback_bpm: f64,
    /// Close the window that opened at startup once its scan fills the
    /// library, unless the person used it first.
    pub(super) close_after_scan: bool,
    /// Edit started without a song. Offer to add a folder only if loading
    /// finishes with no sounds and the user has not already opened this tool.
    pub(super) offer_folder_after_load: bool,
    /// The scan progress line last written to the status, while a scan runs.
    pub(super) scan_status: Option<String>,
}

impl Default for LibrariesState {
    fn default() -> Self {
        Self {
            open: false,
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
    enabled: bool,
    reason: &str,
) -> Response {
    let response = ui
        .add_enabled_ui(enabled, |ui| {
            controls::button(ui, label, controls::ButtonRole::Secondary)
        })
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
        if !self.libraries.open && self.options.is_some() {
            // A previous standalone opening must not keep its centered
            // position when the Files page opens this window beside Options.
            dialog::forget_geometry(ctx, TITLE);
        }
        self.libraries.open = true;
        self.libraries.close_after_scan = false;
        self.libraries.offer_folder_after_load = false;
        dialog::expand(ctx, TITLE);
        ctx.move_to_top(egui::LayerId::new(
            egui::Order::Middle,
            egui::Id::new(TITLE),
        ));
    }

    pub(super) fn sample_libraries_open(&self) -> bool {
        self.libraries.open
    }

    pub(super) fn sample_libraries_window(&mut self, ctx: &egui::Context) {
        if !self.libraries.open {
            return;
        }
        let mut open = true;
        let anchor = self
            .options
            .as_ref()
            .and_then(|_| dialog::window_rect(ctx, options::labels::WINDOW));
        form::ring::begin(ctx, TITLE);
        dialog::window(TITLE)
            .open(&mut open)
            .anchor(anchor)
            .default_width(560.0)
            .default_height(420.0)
            .fit(true)
            .focus_controls(form::register)
            .show(ctx, |ui| self.sample_libraries_page(ui));
        form::ring::end(ctx);
        if !open {
            self.libraries.open = false;
            self.libraries.close_after_scan = false;
        }
    }

    fn sample_libraries_page(&mut self, ui: &mut egui::Ui) {
        ui.label(
            egui::RichText::new("Changes take effect right away.")
                .size(theme::type_size::CLIP)
                .color(roles().help),
        );
        let scan = self.session.wave_scan();
        let folders = self.session.library().wav_roots().to_vec();
        if scan.is_none() && folders.is_empty() {
            ui.label("Add a folder of WAV files to fill the Sounds panel.");
        }
        let idle = !self.session.is_recording() && scan.is_none();
        let busy = if scan.is_some() {
            "Wait for the current scan to finish or cancel it."
        } else {
            "Stop recording before you change the library folders."
        };
        self.folder_scan_controls(ui, &folders, idle, busy);
        if let Some(scan) = scan {
            self.scan_progress(ui, &scan);
        }
        let remove = self.library_folders(ui, &folders, idle, busy);
        self.scan_details(ui);
        if let Some(index) = remove {
            self.remove_library_folder(index);
        }
        self.optional_providers(ui, idle, busy);
    }

    fn folder_scan_controls(
        &mut self,
        ui: &mut egui::Ui,
        folders: &[PathBuf],
        idle: bool,
        busy: &str,
    ) {
        ui.horizontal_wrapped(|ui| {
            let room = folders.len() < MAX_LIBRARY_FOLDERS;
            let full = format!(
                "The browser holds up to {MAX_LIBRARY_FOLDERS} library \
                 folders. Remove one first."
            );
            if library_button(
                ui,
                "Add library folder",
                "Add library folder",
                idle && room,
                if room { busy } else { &full },
            )
            .clicked()
            {
                self.ask_path(FileRequest::LibraryFolder(None));
            }
            if !folders.is_empty()
                && library_button(ui, "Scan again", "Scan again", idle, busy)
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
            if library_button(ui, "Cancel library scan", "Cancel library scan", true, "").clicked()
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
        &self,
        ui: &mut egui::Ui,
        folders: &[PathBuf],
        idle: bool,
        busy: &str,
    ) -> Option<usize> {
        let library = self.session.library();
        let mut remove = None;
        for (index, folder) in folders.iter().enumerate() {
            let path = display_paths(&folder.to_string_lossy());
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("Library {}", index + 1));
                let reason = if folders.len() > 1 {
                    busy
                } else {
                    "Add another library folder before you remove this one."
                };
                let response = library_button(
                    ui,
                    "Remove",
                    &format!("Remove library {}", index + 1),
                    idle && folders.len() > 1,
                    reason,
                );
                describe_path(&response, &path);
                if response.clicked() {
                    remove = Some(index);
                }
            });
            // Paths wrap in full; nothing depends on a hover.
            ui.add(egui::Label::new(&path).wrap());
            if let Some((_, error)) = library
                .unloaded_roots()
                .iter()
                .find(|(root, _)| root == folder)
            {
                ui.colored_label(roles().coral, format!("Not loaded: {error}"));
            }
            ui.add_space(4.0);
        }
        remove
    }

    fn scan_details(&self, ui: &mut egui::Ui) {
        let library = self.session.library();
        if !library.folder_tempos().is_empty() {
            form::disclosure(
                ui,
                controls::disclosure(format!("Folder tempos ({})", library.folder_tempos().len()))
                    .default_open(self.capture_view_is("library-tempos")),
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
                    if library_button(ui, "Choose folder", "Choose provider folder", idle, busy)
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
