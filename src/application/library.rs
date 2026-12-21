//! The sample catalog of a session: its read-only view, the waveform peaks of its sounds,
//! and changes of library folders and providers.
use super::{PeakState, Product, Sample, Session};
use crate::library::Library;
use crate::products::LibraryBinding;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

/// A read-only catalog projection. It cannot decode, register, or remove sources.
#[derive(Clone, Copy)]
pub struct LibraryView<'a> {
    pub samples: &'a [Sample],
    library: &'a Library,
}
impl<'a> LibraryView<'a> {
    pub fn sample_by_id(self, id: u32) -> Option<&'a Sample> {
        self.library.sample_by_id(id)
    }
    pub fn bindings(self) -> &'a [crate::products::LibraryBinding] {
        self.library.bindings()
    }
    /// The library folders of the last folder scan, in order.
    pub fn wav_roots(self) -> &'a [PathBuf] {
        self.library.wav_roots()
    }
    /// Library folders that the last folder scan could not load, with the reason.
    pub fn unloaded_roots(self) -> &'a [(PathBuf, String)] {
        self.library.unloaded_roots()
    }
    /// The library folder that holds `path`, if any.
    pub fn wav_root_of(self, path: &Path) -> Option<&'a Path> {
        self.library.wav_root_of(path)
    }
    pub fn folder_tempos(self) -> &'a [(PathBuf, f64, usize)] {
        self.library.folder_tempos()
    }
    pub fn skipped_waves(self) -> &'a [(PathBuf, String)] {
        self.library.skipped_waves()
    }
    pub fn source_root(self, product: Product) -> Option<&'a Path> {
        self.library.source_root(product)
    }
}

impl Session {
    pub(super) fn set_library(&mut self, library: Library) {
        self.master.reset_compressors();
        self.install_catalog(library);
    }

    pub(super) fn install_catalog(&mut self, library: Library) {
        self.cancel_stretch();
        self.library = Arc::new(library);
        self.catalog_revision += 1;
    }

    /// Adding the Editor palette does not start a new playback run. A
    /// repaired source belongs to the next Play or seek. The device owns
    /// the decoded audio, processors and clock for the current run.
    pub(super) fn attach_editor_library(
        &mut self,
        mut project: super::Project,
        history: crate::engine::PaletteHistory,
        library: Library,
    ) {
        // Save As can rename this mix during a scan without an undo step.
        project.title.clone_from(&self.project().title);
        self.unsaved |= self.project().clips != project.clips;
        self.editor.attach_palette(project, history, |id| {
            library.sample_by_id(id).map(|s| s.sample_rate)
        });
        self.install_catalog(library);
        // A path and its metadata cannot establish PCM equality. Invalidate
        // only the cache for future runs. The device retains its own Arc.
        let pending_play = self.wants_playback && self.requested_revision.is_some();
        self.revision = self.revision.wrapping_add(1);
        self.render = None;
        self.loading_audio_for = None;
        self.requested_revision = None;
        if pending_play {
            self.start_playback();
        } else {
            self.prepare_ahead();
        }
    }
    /// A count that advances whenever the sample catalog is replaced. Views
    /// can keep work derived from `library()` until it changes.
    pub fn catalog_revision(&self) -> u64 {
        self.catalog_revision
    }
    /// The waveform peaks of a library sound. A sound that is not ready reads
    /// as pending; `poll` queues the sounds asked for since the last poll for
    /// a worker thread and collects the results. A new catalog keeps the
    /// tables of sounds whose audio file is unchanged.
    pub fn sample_peaks(&self, id: u32) -> PeakState {
        self.peaks
            .borrow_mut()
            .get(self.catalog_revision, id, &self.library)
    }

    /// Whether this frame used a placeholder while the waveform worker reads a sound.
    pub fn visible_peaks_pending(&self) -> bool {
        self.peaks.borrow().pending_in_frame()
    }

    /// How many sounds' peaks views have asked for in this catalog.
    #[cfg(any(test, feature = "test-support"))]
    #[doc(hidden)]
    pub fn requested_peaks(&self) -> usize {
        self.peaks.borrow().len()
    }

    /// Give a sound finished peaks, as if the worker had read its file.
    #[cfg(any(test, feature = "test-support"))]
    #[doc(hidden)]
    pub fn set_sample_peaks(&self, id: u32, peaks: Arc<super::Peaks>) {
        self.peaks
            .borrow_mut()
            .insert(self.catalog_revision, id, peaks);
    }
    pub fn library(&self) -> LibraryView<'_> {
        LibraryView {
            samples: &self.library.samples,
            library: &self.library,
        }
    }

    /// Player keeps the startup locations, including explicit --samples
    /// folders, independently of the current song's subset of the library.
    pub fn saved_library_folders(&self) -> &[PathBuf] {
        if self.is_player_mode() {
            self.window.folders()
        } else {
            self.library.wav_roots()
        }
    }

    fn folders_for_replacement(&self) -> Result<Vec<PathBuf>, String> {
        let folders = self.saved_library_folders();
        if self.is_player_mode() && folders.is_empty() {
            return Ok(crate::project_io::load_wave_config_in(&self.settings_root)?
                .map_or_else(Vec::new, |saved| saved.roots));
        }
        Ok(folders.to_vec())
    }

    /// Build the library folder list with `folder` as Library 1, preserving
    /// any non-overlapping later folders. In Player mode this writes
    /// `sample-folder.json` right away so Editor loads it next time.
    pub fn prepare_library_one_folder(
        &mut self,
        folder: PathBuf,
        fallback_bpm: f64,
    ) -> Result<Vec<PathBuf>, String> {
        if !folder.is_dir() {
            return Err("Select an existing folder for Library 1.".into());
        }
        let existing = self.folders_for_replacement()?;
        let mut roots = Vec::with_capacity(existing.len().max(1));
        roots.push(folder);
        for other in existing.into_iter().skip(1) {
            if !same_folder_path(&roots[0], &other) {
                roots.push(other);
            }
        }
        if self.is_player_mode() {
            crate::project_io::save_wave_config_in(&self.settings_root, &roots, fallback_bpm)?;
            self.window.set_folders(&roots, fallback_bpm);
        } else {
            crate::library::check_library_folders(&roots)?;
        }
        Ok(roots)
    }

    fn commit_library(&mut self, library: Library) -> Result<(), String> {
        let bindings = library.bindings().to_vec();
        let mut checked = self.project().clone();
        checked.libraries = bindings.clone();
        checked.validate()?;
        let persisted: Vec<_> = bindings
            .iter()
            .filter(|binding| optional_provider(&library, binding))
            .cloned()
            .collect();
        crate::project_io::save_library_config(&self.settings_root, &persisted)?;
        self.editor.set_libraries(bindings);
        self.set_library(library);
        self.changed();
        Ok(())
    }
    pub fn add_library(&mut self, product: Product, root: &Path) -> Result<(), String> {
        self.require_library_change_ready()?;
        let mut library = (*self.library).clone();
        library.register(product, root, &crate::project_io::reference_samples_root())?;
        self.commit_library(library)
    }
    pub fn remove_library(&mut self, product: Product) -> Result<(), String> {
        self.require_library_change_ready()?;
        if self.project().clips.iter().any(|clip| {
            Product::sample_key(clip.sample_id).is_some_and(|(source, _)| source == product)
        }) {
            return Err(format!(
                "This mix uses {} samples. Start a new mix before you remove this library.",
                product.label()
            ));
        }
        let mut library = (*self.library).clone();
        library.remove_product(product);
        self.commit_library(library)
    }

    fn require_library_change_ready(&self) -> Result<(), String> {
        if self.is_recording() {
            return Err("Stop recording before you change the sample libraries.".into());
        }
        if self.wave_scan.is_some() || self.editor_loading() {
            return Err(
                "Wait for the sample folder scan to finish before you change the sample libraries."
                    .into(),
            );
        }
        Ok(())
    }

    /// Let these products' providers replace the same products found in a
    /// sample folder. Other providers only fill products the folder lacks.
    pub fn prefer_providers(&mut self, products: &[Product]) {
        self.preferred_providers = products.to_vec();
    }

    /// Replace the library with scanned library folders, keeping the product
    /// providers already in use. Returns the warnings for the status line:
    /// library folders that did not load, unreadable WAVs, and providers that
    /// could not be kept.
    pub(super) fn adopt_wave_folder(
        &mut self,
        mut library: Library,
        roots: &[PathBuf],
        source_bpm: f64,
    ) -> Result<Vec<String>, String> {
        let warnings =
            Self::merge_providers(&mut library, &self.library, &self.preferred_providers);
        let (project, library) = crate::project_io::resolve(self.project().clone(), &library)?;
        crate::project_io::save_wave_config_in(&self.settings_root, roots, source_bpm)?;
        self.window.set_folders(library.wav_roots(), source_bpm);
        self.stop();
        // New sample sources are not an edit: a saved or untouched mix stays
        // so. A resolve that changed the song itself, such as its clips, is a
        // change that Save must keep.
        let mut rebound = self.project().clone();
        rebound.libraries.clone_from(&project.libraries);
        rebound.imported_samples = project.imported_samples.clone();
        let unsaved = self.unsaved || rebound != project;
        self.set_library(library);
        // New sources are not an edit: undo and redo stay while their steps
        // still name the same sounds.
        if let Err(project) = self.editor.rebind_sources(project) {
            self.replace_project(*project);
        }
        self.changed();
        self.unsaved = unsaved;
        self.wave_folder_adopted = true;
        Ok(warnings)
    }

    pub(super) fn merge_providers(
        scanned: &mut Library,
        providers: &Library,
        preferred: &[Product],
    ) -> Vec<String> {
        let mut warnings = scan_warnings(scanned);
        for binding in providers.bindings() {
            if optional_provider(providers, binding)
                && let Err(error) =
                    Self::keep_optional_provider(scanned, providers, binding, preferred)
            {
                warnings.push(error);
            }
        }
        warnings
    }

    fn keep_optional_provider(
        scanned: &mut Library,
        providers: &Library,
        binding: &LibraryBinding,
        preferred: &[Product],
    ) -> Result<(), String> {
        let product = binding.product;
        let scanned_root = scanned.source_root(product);
        let rescanned_original = original_shares_root(providers, binding, scanned);
        if Self::prefer_scanned_provider(scanned, binding, rescanned_original, preferred) {
            return Ok(());
        }
        let mut candidate = scanned.clone();
        if scanned_root.is_some() {
            candidate.remove_product(product);
        }
        // Read the provider from disk only when its folder is gone, to report that.
        let packed_only = rescanned_original || original_shares_root(providers, binding, providers);
        if !candidate.register_loaded(product, providers, packed_only)? {
            candidate.register(
                product,
                &binding.root,
                &crate::project_io::reference_samples_root(),
            )?;
        }
        if rescanned_original {
            candidate.supplement_loaded(product, scanned);
        }
        *scanned = candidate;
        Ok(())
    }

    fn prefer_scanned_provider(
        scanned: &Library,
        binding: &LibraryBinding,
        rescanned_original: bool,
        preferred: &[Product],
    ) -> bool {
        let product = binding.product;
        let competing_wavs = scanned
            .source_root(product)
            .is_some_and(|root| !rescanned_original || root != binding.root);
        // A folder that merely shares some audio with this product does not
        // displace its provider.
        competing_wavs && !preferred.contains(&product) && !scanned.is_sparse_wav_product(product)
    }
}

fn original_shares_root(providers: &Library, binding: &LibraryBinding, wavs: &Library) -> bool {
    wavs.is_wav_root(&binding.root) && providers.has_original_provider(binding.product)
}

fn optional_provider(library: &Library, binding: &LibraryBinding) -> bool {
    // An original installation can also be selected as a WAV folder.
    !library.is_wav_root(&binding.root) || library.has_original_provider(binding.product)
}

fn scan_warnings(library: &Library) -> Vec<String> {
    let mut warnings: Vec<String> = library
        .unloaded_roots()
        .iter()
        .map(|(root, error)| format!("Library {} was not loaded: {error}", root.display()))
        .collect();
    if let Some((path, error)) = library.skipped_waves().first() {
        let count = library.skipped_waves().len();
        let files = if count == 1 { "WAV" } else { "WAVs" };
        warnings.push(format!(
            "Skipped {count} unreadable {files}, listed in Libraries. First: {}: {error}",
            path.display()
        ));
    }
    warnings
}

fn same_folder_path(a: &Path, b: &Path) -> bool {
    let norm = |path: &Path| {
        std::fs::canonicalize(path)
            .unwrap_or_else(|_| path.to_path_buf())
            .to_string_lossy()
            .to_ascii_lowercase()
    };
    norm(a) == norm(b)
}
