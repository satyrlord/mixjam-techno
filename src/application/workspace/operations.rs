//! Headless operations share the resolved workspace. Formatting, argument
//! validation, and process exit codes belong to the executable.
use super::{ImportNotice, Product, Release, Stems, Workspace};
use crate::{application::Session, audio, catalog, legacy_mix, project_io};
use std::{
    collections::HashMap,
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

/// Read-only inspection data. Large path lists borrow the workspace.
pub struct Inspection<'a> {
    pub samples: usize,
    pub mapped: usize,
    pub archive: &'a Path,
    pub folders: &'a [PathBuf],
    pub unloaded: &'a [(PathBuf, String)],
    pub verified: usize,
    pub tempos: &'a [(PathBuf, f64, usize)],
    pub unverified: Vec<(u32, &'a Path)>,
    pub skipped: &'a [(PathBuf, String)],
    pub duplicates: &'a [PathBuf],
    pub catalog_folder: Option<&'a Path>,
    pub releases: &'a [Release],
    pub catalog_problems: &'a [(String, String)],
    pub providers: Vec<(Product, usize)>,
}

pub struct Conversion {
    pub tracks: usize,
    pub clips: usize,
    pub bpm: f64,
    pub import_notices: Vec<ImportNotice>,
    pub source_notices: Vec<String>,
}

pub struct Fixture {
    pub name: OsString,
    pub clips: usize,
    pub ticks: u32,
    pub unmapped: usize,
}

pub enum RenderTarget<'a> {
    Mix(&'a Path),
    Stems(&'a Path),
}

#[derive(Debug)]
pub struct Rendered<'a> {
    pub path: &'a Path,
    pub stems: Option<Stems>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum RenderError {
    Failed(String),
    NoTrackSounds(String),
}

impl From<String> for RenderError {
    fn from(message: String) -> Self {
        Self::Failed(message)
    }
}

impl RenderError {
    // Only the stems writer can report a silent export. Other failures
    // keep the ordinary error category, including failures opening a song.
    fn from_stems(message: String) -> Self {
        if message == audio::NO_TRACK_SOUNDS {
            Self::NoTrackSounds(message)
        } else {
            Self::Failed(message)
        }
    }
}

impl Workspace {
    pub fn inspect(&self) -> Inspection<'_> {
        let library = &self.library;
        let catalogs = catalog::catalogs();
        let mut mapped = 0;
        let mut counts = HashMap::new();
        for sample in &library.samples {
            mapped += usize::from(sample.wav_path.is_some());
            if let Some((product, _)) = Product::sample_key(sample.id) {
                *counts.entry(product).or_default() += 1;
            }
        }
        let providers = library
            .bindings()
            .iter()
            .map(|binding| {
                (
                    binding.product,
                    counts.get(&binding.product).copied().unwrap_or(0),
                )
            })
            .collect();
        Inspection {
            samples: library.samples.len(),
            mapped,
            archive: &library.archive_path,
            folders: library.wav_roots(),
            unloaded: library.unloaded_roots(),
            verified: library.verified_count(),
            tempos: library.folder_tempos(),
            unverified: library.unverified_waves().collect(),
            skipped: library.skipped_waves(),
            duplicates: library.duplicate_copies(),
            catalog_folder: catalogs.folder(),
            releases: catalogs.releases(),
            catalog_problems: catalogs.problems(),
            providers,
        }
    }

    /// Save using the sources resolved for this song, including any imports.
    pub fn convert(&self, source: &Path, output: &Path) -> Result<Conversion, String> {
        let (project, library) = project_io::open(source, &self.library)?;
        project_io::save_with_library(&project, &library, output)?;
        Ok(Conversion {
            tracks: project.tracks.len(),
            clips: project.clips.len(),
            bpm: project.bpm,
            import_notices: project.import_notices,
            source_notices: project.source_notices,
        })
    }

    /// Deliver tempo notices before session creation or export can fail.
    pub fn render<'a>(
        &self,
        source: &Path,
        target: RenderTarget<'a>,
        mut notify: impl FnMut(&ImportNotice),
    ) -> Result<Rendered<'a>, RenderError> {
        let (project, library) = project_io::open(source, &self.library)?;
        for notice in &project.import_notices {
            notify(notice);
        }
        let session = Session::headless(Arc::new(library), project)?;
        match target {
            RenderTarget::Mix(path) => {
                session.export(path)?;
                Ok(Rendered { path, stems: None })
            }
            RenderTarget::Stems(path) => {
                let stems = session
                    .export_tracks(path)
                    .map_err(RenderError::from_stems)?;
                Ok(Rendered {
                    path,
                    stems: Some(stems),
                })
            }
        }
    }

    /// Report completed demos in path order, including those before a bad file.
    pub fn verify_fixtures(
        &self,
        root: &Path,
        mut report: impl FnMut(Fixture),
    ) -> Result<usize, String> {
        let paths = demo_paths(root).map_err(|error| error.to_string())?;
        if paths.is_empty() {
            return Err("Found no demo mixes.".into());
        }
        for path in &paths {
            report(self.inspect_fixture(path)?);
        }
        Ok(paths.len())
    }

    fn inspect_fixture(&self, path: &Path) -> Result<Fixture, String> {
        let project = legacy_mix::load(path, &self.library)?;
        let unmapped = project
            .clips
            .iter()
            .filter(|clip| {
                self.library
                    .sample_by_id(clip.sample_id)
                    .is_none_or(|sample| sample.wav_path.is_none())
            })
            .count();
        Ok(Fixture {
            name: path.file_name().unwrap_or(path.as_os_str()).to_owned(),
            clips: project.clips.len(),
            ticks: project.end_tick(),
            unmapped,
        })
    }
}

fn demo_paths(root: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut paths = Vec::new();
    for entry in fs::read_dir(root.join("\x65Jay").join("mix"))? {
        let path = entry?.path();
        if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("mix"))
        {
            paths.push(path);
        }
    }
    paths.sort();
    Ok(paths)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixture_discovery_sorts_only_mix_paths_and_rejects_empty_folders() {
        let root = crate::test_folder::TestFolder::new("workspace-demos");
        let folder = root.join("\x65Jay").join("mix");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("ignore.txt"), []).unwrap();
        let workspace =
            Workspace::load(Default::default(), super::super::Startup::Headless, |_| {}).unwrap();
        let error = workspace
            .verify_fixtures(&root, |_| panic!("no mixes"))
            .unwrap_err();
        assert_eq!(error, "Found no demo mixes.");
        let first = folder.join("a.MIX");
        let last = folder.join("z.mix");
        fs::write(&last, []).unwrap();
        fs::write(&first, []).unwrap();
        assert_eq!(demo_paths(&root).unwrap(), [first, last]);
        assert!(
            workspace
                .verify_fixtures(&root, |_| panic!("invalid mix"))
                .is_err()
        );
    }
}
