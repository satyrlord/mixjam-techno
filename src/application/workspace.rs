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
    /// Use only the requested sources. An unsuccessful scan is fatal.
    Headless,
    /// Restore saved sources. A failed scan leaves a usable empty workspace.
    Window { defer_scan: bool },
}

pub struct Workspace {
    library: Library,
    pending_folders: Vec<PathBuf>,
    source_bpm: f64,
    explicit_providers: Vec<Product>,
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
            library,
            pending_folders,
            source_bpm,
            explicit_providers,
        })
    }

    pub fn source_bpm(&self) -> f64 {
        self.source_bpm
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
        session.prefer_providers(&self.explicit_providers);
        let scan = (!self.pending_folders.is_empty())
            .then_some((self.pending_folders.as_slice(), self.source_bpm));
        messages.extend(session.start_up(scan, song));
        Ok(session)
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
