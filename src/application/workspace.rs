//! Resolve startup sources once. The caller can start an interactive session
//! or run file operations without opening devices or changing recent songs.
use super::{Library, LibraryBinding, MAX_LIBRARY_FOLDERS, Product, SOURCE_BPM, Session, files};
pub use crate::{audio::Stems, catalog::Release, engine::ImportNotice};
use crate::{catalog, project_io};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

mod operations;
pub use operations::{Conversion, Fixture, Inspection, RenderError, RenderTarget, Rendered};
#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Default)]
pub struct Sources<'a> {
    pub samples: &'a [PathBuf],
    pub source_bpm: Option<f64>,
    pub development_root: Option<&'a Path>,
    pub providers: &'a [LibraryBinding],
}

#[derive(Clone, Copy)]
pub enum Startup {
    /// Keep only source locations until Edit requests the full workspace.
    Player,
    /// Use only the requested sources. An unsuccessful scan is fatal.
    Headless,
    /// Restore saved sources. A failed scan leaves a usable empty workspace.
    Window { defer_scan: bool },
}

pub struct Workspace {
    window: WindowState,
    library: Library,
    pending_folders: Vec<PathBuf>,
    source_bpm: f64,
    explicit_providers: Vec<Product>,
}

#[derive(Default)]
pub(super) struct WindowState {
    player: bool,
    roots: Vec<PathBuf>,
    source_bpm: Option<f64>,
    development_root: Option<PathBuf>,
    providers: Vec<LibraryBinding>,
}

impl WindowState {
    fn new(sources: Sources<'_>, player: bool) -> Self {
        Self {
            player,
            roots: sources.samples.to_vec(),
            source_bpm: sources.source_bpm,
            development_root: sources.development_root.map(Path::to_owned),
            providers: sources.providers.to_vec(),
        }
    }

    fn sources(&self) -> Sources<'_> {
        Sources {
            samples: &self.roots,
            source_bpm: self.source_bpm,
            development_root: self.development_root.as_deref(),
            providers: &self.providers,
        }
    }
}

impl Workspace {
    /// Deliver nonfatal warnings in order, even if a later provider fails.
    pub fn load(
        sources: Sources<'_>,
        startup: Startup,
        warn: impl FnMut(String),
    ) -> Result<Self, String> {
        Self::load_in(sources, startup, &project_io::data_root(), warn)
    }

    pub(crate) fn load_in(
        sources: Sources<'_>,
        startup: Startup,
        data_root: &Path,
        mut warn: impl FnMut(String),
    ) -> Result<Self, String> {
        validate_sources(sources)?;
        if matches!(startup, Startup::Player) {
            let (roots, source_bpm) = wave_inputs(sources, true, data_root, &mut warn);
            return Ok(Self {
                window: WindowState::new(
                    Sources {
                        samples: &roots,
                        source_bpm: Some(source_bpm),
                        ..sources
                    },
                    true,
                ),
                library: Library::empty(),
                pending_folders: Vec::new(),
                source_bpm,
                explicit_providers: Vec::new(),
            });
        }
        for (file, error) in catalog::catalogs().problems() {
            warn(format!(
                "The application did not load sample catalog {file}: {error}"
            ));
        }
        let window = matches!(startup, Startup::Window { .. });
        let (folders, source_bpm) = wave_inputs(sources, window, data_root, &mut warn);
        let (mut library, pending_folders) = match startup {
            Startup::Window { defer_scan: true } => (Library::empty(), folders),
            _ => (
                scan(&folders, source_bpm, window, data_root, &mut warn)?,
                Vec::new(),
            ),
        };
        if window {
            restore_providers(&mut library, data_root, &mut warn);
        }
        let explicit_providers = apply_providers(&mut library, sources)?;
        Ok(Self {
            window: WindowState::new(sources, false),
            library,
            pending_folders,
            source_bpm,
            explicit_providers,
        })
    }

    pub fn source_bpm(&self) -> f64 {
        self.source_bpm
    }

    pub fn is_player(&self) -> bool {
        self.window.player
    }

    /// Open the device only when the native window is ready. A deferred
    /// scan must finish before the session opens the requested song.
    pub fn start_session(
        self,
        song: Option<&Path>,
        messages: &mut Vec<String>,
    ) -> Result<Session, String> {
        let project = files::empty_project(&self.library);
        let mut session = Session::new(Arc::new(self.library), project)?;
        session.window = self.window;
        session.prefer_providers(&self.explicit_providers);
        let scan = (!self.pending_folders.is_empty())
            .then_some((self.pending_folders.as_slice(), self.source_bpm));
        messages.extend(session.start_up(scan, song));
        Ok(session)
    }
}

impl Session {
    pub fn is_player_mode(&self) -> bool {
        self.window.player
    }

    pub fn song_source(&self) -> Option<&Path> {
        self.song_source.as_deref()
    }

    pub(super) fn player_roots(&self) -> Option<Vec<PathBuf>> {
        self.is_player_mode().then(|| {
            let mut roots = self.window.roots.clone();
            roots.extend(self.window.development_root.iter().cloned());
            roots.extend(
                self.window
                    .providers
                    .iter()
                    .map(|binding| binding.root.clone()),
            );
            roots
        })
    }

    /// Keep the playing arrangement and source identities through the scan.
    pub fn enter_editor(&mut self) -> Result<(f64, Vec<String>), String> {
        if !self.is_player_mode() || self.is_opening_song() {
            return Err("Wait for Player to finish opening the song.".into());
        }
        let song = self.song_source.clone().map(|path| {
            (
                path,
                files::PlayerSong::Edit {
                    project: Box::new(self.project().clone()),
                    replaceable: self.file.is_some(),
                },
            )
        });
        let mut messages = Vec::new();
        let workspace = Workspace::load_in(
            self.window.sources(),
            Startup::Window { defer_scan: true },
            &self.settings_root,
            |warning| messages.push(warning),
        )?;
        self.stop();
        self.set_player_volume(1.0);
        self.window.player = false;
        self.set_library(workspace.library);
        self.prefer_providers(&workspace.explicit_providers);
        self.new_mix()?;
        let scan = (!workspace.pending_folders.is_empty())
            .then_some((workspace.pending_folders.as_slice(), workspace.source_bpm));
        messages.extend(self.start_up(scan, None));
        if let Some((path, loaded)) = song
            && let Err(error) = self.start_song(&path, Some(loaded))
        {
            messages.push(error);
        }
        Ok((workspace.source_bpm, messages))
    }

    /// Called after the editor's Save or Discard flow. Retain the source
    /// path only, so neither unsaved edits nor catalog audio enter Player.
    pub fn enter_player(&mut self) -> Result<(), String> {
        self.check_player_switch()?;
        let song = self
            .song_source
            .clone()
            .filter(|path| project_io::is_recent_file_path(path));
        if let Ok(Some(config)) = project_io::load_wave_config_in(&self.settings_root) {
            self.window.roots = config.roots;
            self.window.source_bpm = Some(config.source_bpm);
        }
        self.window.player = true;
        self.set_library(Library::empty());
        self.preferred_providers.clear();
        self.new_mix()?;
        if let Some(path) = song
            && let Err(error) = self.start_song(&path, Some(files::PlayerSong::Return))
        {
            self.error(format!("Cannot open {}. {error}", path.display()));
        }
        Ok(())
    }

    fn check_player_switch(&self) -> Result<(), String> {
        if self.is_opening_song() || self.wave_scan.is_some() || self.is_exporting() {
            return Err("Wait for loading or export to finish before you open Player.".into());
        }
        self.require_idle_recording()
    }
}

fn validate_sources(sources: Sources<'_>) -> Result<(), String> {
    if sources
        .source_bpm
        .is_some_and(|bpm| !bpm.is_finite() || bpm <= 0.0)
    {
        return Err("The source tempo must be finite and positive.".into());
    }
    if sources.samples.len() > MAX_LIBRARY_FOLDERS {
        return Err(format!(
            "The Sounds panel holds up to {MAX_LIBRARY_FOLDERS} library folders."
        ));
    }
    Ok(())
}

fn wave_inputs(
    sources: Sources<'_>,
    window: bool,
    data_root: &Path,
    warn: &mut impl FnMut(String),
) -> (Vec<PathBuf>, f64) {
    if window && sources.samples.is_empty() {
        match project_io::load_wave_config_in(data_root) {
            Ok(Some(saved)) => {
                return (saved.roots, sources.source_bpm.unwrap_or(saved.source_bpm));
            }
            Ok(None) => {}
            Err(error) => warn(error),
        }
    }
    (
        sources.samples.to_vec(),
        sources.source_bpm.unwrap_or(SOURCE_BPM),
    )
}

fn scan(
    folders: &[PathBuf],
    bpm: f64,
    window: bool,
    data_root: &Path,
    warn: &mut impl FnMut(String),
) -> Result<Library, String> {
    if folders.is_empty() {
        return Ok(Library::empty());
    }
    match project_io::open_wav_folders_cached(data_root, folders, bpm, None) {
        Ok(loaded) => {
            for (root, error) in loaded.unloaded_roots() {
                warn(format!(
                    "The application did not load library {}: {error}",
                    root.display()
                ));
            }
            Ok(loaded)
        }
        Err(error) if window => {
            warn(error);
            Ok(Library::empty())
        }
        Err(error) => Err(error),
    }
}

fn restore_providers(library: &mut Library, data_root: &Path, warn: &mut impl FnMut(String)) {
    let bindings = match project_io::load_library_config(data_root) {
        Ok(bindings) => bindings,
        Err(error) => return warn(error),
    };
    for binding in bindings {
        let product = binding.product;
        if library.source_root(product).is_some() && !library.is_sparse_wav_product(product) {
            continue;
        }
        if let Err(error) = replace_provider(library, product, &binding.root) {
            warn(error);
        }
    }
}

fn apply_providers(library: &mut Library, sources: Sources<'_>) -> Result<Vec<Product>, String> {
    let mut preferred: Vec<_> = sources
        .providers
        .iter()
        .map(|binding| binding.product)
        .collect();
    // An explicit library for T2 takes precedence over the development root.
    if let Some(root) = sources.development_root {
        replace_provider(library, Product::T2, root)?;
        preferred.push(Product::T2);
    }
    for binding in sources.providers {
        replace_provider(library, binding.product, &binding.root)?;
    }
    Ok(preferred)
}

fn replace_provider(library: &mut Library, product: Product, root: &Path) -> Result<(), String> {
    let mut candidate = library.clone();
    if candidate.source_root(product).is_some() {
        candidate.remove_product(product);
    }
    candidate.register(product, root, &project_io::reference_samples_root())?;
    *library = candidate;
    Ok(())
}
