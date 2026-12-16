//! Prepare the Editor catalog independently of the live song. One worker
//! owns the scan and can resolve a newer edit against it without rescanning.
use super::{Library, Product, SOURCE_BPM, Session, Startup, WindowState, Workspace};
use crate::{
    application::{EditCommand, LoadingState, WaveScanStatus},
    engine::{PaletteHistory, Project},
    library::ScanProgress,
    project_io,
};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, mpsc},
};

const STOPPED: &str = "Loading the sample libraries stopped unexpectedly.";

struct Catalog {
    library: Library,
    source_bpm: f64,
    config: Option<crate::atomic_file::StagedFile>,
    preferred: Vec<Product>,
    warnings: Vec<String>,
}

struct Snapshot {
    project: Project,
    history: PaletteHistory,
    active: Arc<Library>,
}

impl Snapshot {
    fn resolve(self, palette: &Library) -> Result<Box<(Self, Library)>, String> {
        let Self {
            project,
            mut history,
            active,
        } = self;
        let imports = project.imported_samples.clone();
        let last_id = imports
            .iter()
            .map(|s| s.id)
            .chain(project.missing_samples.iter().map(|s| s.id))
            .max()
            .unwrap_or(0)
            .max(history.last_id());
        let (project, library) = project_io::edit_player_song(project, palette, last_id, &active)?;
        history.expand(&imports, &project.imported_samples, last_id);
        Ok(Box::new((
            Self {
                project,
                history,
                active,
            },
            library,
        )))
    }
}

enum Update {
    Scanning(Vec<PathBuf>),
    Ready {
        bpm: f64,
        preferred: Vec<Product>,
        warnings: Vec<String>,
        config: Option<crate::atomic_file::StagedFile>,
    },
    Resolved(Result<Box<(Snapshot, Library)>, String>),
}

pub(in crate::application) struct EditorLoad {
    progress: Arc<ScanProgress>,
    roots: Vec<PathBuf>,
    source_bpm: f64,
    scanning: bool,
    requests: mpsc::Sender<Snapshot>,
    updates: mpsc::Receiver<Result<Update, String>>,
    resolving: Option<((u64, u64), u64)>,
    config: Option<crate::atomic_file::StagedFile>,
    preferred: Vec<Product>,
    warnings: Vec<String>,
}

impl Drop for EditorLoad {
    fn drop(&mut self) {
        self.progress.cancel();
        // Closing requests also wakes a worker waiting for the next snapshot.
    }
}

impl EditorLoad {
    fn start(
        window: WindowState,
        settings: PathBuf,
        workers: &mut Vec<std::thread::JoinHandle<()>>,
    ) -> Result<Self, String> {
        let progress = Arc::new(ScanProgress::background());
        let worker_progress = progress.clone();
        let roots = window.roots.clone();
        let source_bpm = window.source_bpm.unwrap_or(SOURCE_BPM);
        let (requests, projects) = mpsc::channel();
        let (sender, updates) = mpsc::channel();
        #[cfg(any(test, feature = "test-support"))]
        let test_root = project_io::test_data_root_handle();
        workers.retain(|worker| !worker.is_finished());
        let worker = std::thread::Builder::new()
            .name("mixjam-editor-libraries".into())
            .spawn(move || {
                #[cfg(any(test, feature = "test-support"))]
                project_io::inherit_test_data_root(test_root);
                let catalog = load_catalog(&window, &settings, &worker_progress, &sender);
                match catalog {
                    Ok(catalog) => catalog.resolve(projects, sender, &worker_progress),
                    Err(error) => {
                        let _ = sender.send(Err(error));
                    }
                }
            })
            .map_err(|error| format!("Cannot start loading sample libraries: {error}"))?;
        workers.push(worker);
        Ok(Self {
            progress,
            roots,
            source_bpm,
            scanning: false,
            requests,
            updates,
            resolving: None,
            config: None,
            preferred: Vec::new(),
            warnings: Vec::new(),
        })
    }

    pub(in crate::application) fn scan_status(&self) -> WaveScanStatus {
        let (files_done, files_total) = self.progress.counts();
        WaveScanStatus {
            roots: self.roots.clone(),
            files_done,
            files_total,
        }
    }

    fn status(&self, recording: bool) -> LoadingState {
        let (done, total) = self.progress.counts();
        let (detail, fraction) = if recording {
            ("Waiting for recording to finish…".into(), None)
        } else if self.resolving.is_some() {
            ("Resolving song samples…".into(), None)
        } else if !self.scanning {
            ("Reading sample catalogs…".into(), None)
        } else if total == 0 {
            ("Listing files…".into(), None)
        } else {
            (
                format!("{done} of {total} WAVs"),
                Some(done as f32 / total as f32),
            )
        };
        LoadingState {
            title: "Loading libraries".into(),
            detail,
            fraction,
            cancellable_scan: true,
        }
    }

    fn resolve_current(&mut self, session: &Session) -> Result<(), String> {
        self.resolving = Some((session.project_change_token(), session.catalog_revision));
        self.requests
            .send(Snapshot {
                project: session.project().clone(),
                history: session.editor.palette_history(),
                active: session.library.clone(),
            })
            .map_err(|_| STOPPED.to_owned())
    }

    /// Take only a result for the current song and catalog. Save As is
    /// independent of the edit token and keeps the session's current title.
    fn poll(&mut self, session: &mut Session) -> Result<bool, String> {
        let update = match self.updates.try_recv() {
            Err(mpsc::TryRecvError::Empty) => return Ok(false),
            Err(mpsc::TryRecvError::Disconnected) => return Err(STOPPED.into()),
            Ok(update) => update?,
        };
        self.apply_update(session, update)
    }

    fn apply_update(&mut self, session: &mut Session, update: Update) -> Result<bool, String> {
        match update {
            Update::Scanning(roots) => {
                self.roots = roots;
                self.scanning = true;
            }
            Update::Ready {
                bpm,
                preferred,
                warnings,
                config,
            } => {
                self.source_bpm = bpm;
                self.config = config;
                self.preferred = preferred;
                self.warnings = warnings;
                self.resolve_current(session)?;
            }
            Update::Resolved(result) => {
                let current = (session.project_change_token(), session.catalog_revision);
                if self.resolving == Some(current) {
                    let (snapshot, library) = *result?;
                    self.attach(session, snapshot, library)?;
                    return Ok(true);
                }
                self.resolve_current(session)?;
            }
        }
        Ok(false)
    }

    fn attach(
        &mut self,
        session: &mut Session,
        snapshot: Snapshot,
        library: Library,
    ) -> Result<(), String> {
        if let Some(config) = self.config.take() {
            config.publish()?;
        }
        if !library.wav_roots().is_empty() {
            session
                .window
                .set_folders(library.wav_roots(), self.source_bpm);
        }
        session.attach_editor_library(snapshot.project, snapshot.history, library);
        session.prefer_providers(&self.preferred);
        Ok(())
    }
}

fn load_catalog(
    window: &WindowState,
    settings: &Path,
    progress: &ScanProgress,
    sender: &mpsc::Sender<Result<Update, String>>,
) -> Result<Catalog, String> {
    crate::catalog::refresh();
    let mut warnings = Vec::new();
    let workspace = Workspace::load_in(
        window.sources(),
        Startup::Window { defer_scan: true },
        settings,
        |warning| warnings.push(warning),
    )?;
    let mut library = workspace.library;
    let preferred = workspace.explicit_providers;
    let roots = workspace.pending_folders;
    let bpm = workspace.source_bpm;
    let mut config = None;
    if !roots.is_empty() && !progress.is_cancelled() {
        let _ = sender.send(Ok(Update::Scanning(roots.clone())));
        let mut scanned =
            project_io::open_wav_folders_cached(settings, &roots, bpm, Some(progress))?;
        warnings.extend(Session::merge_providers(&mut scanned, &library, &preferred));
        config = prepare_folder_setting(settings, &roots, bpm, progress)?;
        library = scanned;
    }
    Ok(Catalog {
        library,
        source_bpm: bpm,
        config,
        preferred,
        warnings,
    })
}

fn prepare_folder_setting(
    settings: &Path,
    roots: &[PathBuf],
    bpm: f64,
    progress: &ScanProgress,
) -> Result<Option<crate::atomic_file::StagedFile>, String> {
    if progress.is_cancelled() || project_io::wave_config_matches(settings, roots, bpm) {
        return Ok(None);
    }
    project_io::stage_wave_config(settings, roots, bpm).map(Some)
}

impl Catalog {
    fn resolve(
        self,
        requests: mpsc::Receiver<Snapshot>,
        updates: mpsc::Sender<Result<Update, String>>,
        progress: &ScanProgress,
    ) {
        if updates
            .send(Ok(Update::Ready {
                bpm: self.source_bpm,
                preferred: self.preferred,
                warnings: self.warnings,
                config: self.config,
            }))
            .is_err()
        {
            return;
        }
        for project in requests {
            if progress.is_cancelled() {
                break;
            }
            let result = project.resolve(&self.library);
            if updates.send(Ok(Update::Resolved(result))).is_err() {
                break;
            }
        }
    }
}

impl Session {
    /// Switch the view immediately. Catalog work starts only after Edit.
    pub fn enter_editor(&mut self) -> Result<(f64, Vec<String>), String> {
        if !self.is_player_mode() || self.is_opening_song() {
            return Err("Wait for Player to finish opening the song.".into());
        }
        self.require_idle_recording()?;
        self.restore_folder_locations();
        let load = EditorLoad::start(
            self.window.clone(),
            self.settings_root.clone(),
            &mut self.editor_workers,
        )?;
        self.enter_editor_song()?;
        self.editor_load = Some(load);
        Ok((self.window.source_bpm.unwrap_or(SOURCE_BPM), Vec::new()))
    }

    fn enter_editor_song(&mut self) -> Result<(), String> {
        if self.song_source.is_none() {
            self.new_mix()?;
        }
        self.window.player = false;
        let live = self.master.get();
        if live != self.project().master
            && let Err(error) = self.edit_discrete(EditCommand::SetMaster(live))
        {
            self.window.player = true;
            return Err(error);
        }
        self.bypass_saved_loop |=
            self.project().loop_region.is_some() && (self.wants_playback || self.cursor_tick != 0);
        Ok(())
    }

    pub fn editor_loading(&self) -> bool {
        self.editor_load.is_some()
    }

    pub fn editor_progress(&self) -> Option<LoadingState> {
        self.editor_load
            .as_ref()
            .map(|load| load.status(self.is_recording()))
    }

    pub(in crate::application) fn abandon_editor_load(&mut self) {
        if self.editor_load.take().is_some() {
            self.pending_open = None;
        }
    }

    pub(in crate::application) fn poll_editor_load(&mut self) -> Option<u64> {
        if self.is_recording() || self.is_opening_song() {
            return Some(100);
        }
        let mut load = self.editor_load.take()?;
        let changed = self.queued_project_changed(self.pending_open.as_ref());
        match load.poll(self) {
            Ok(false) => {
                self.editor_load = Some(load);
                return Some(30);
            }
            Ok(true) => {
                let pending = self.pending_open.take();
                self.finish_scan_success(std::mem::take(&mut load.warnings), pending, changed);
            }
            Err(error) => {
                let pending = self.pending_open.take();
                self.finish_scan_failure(error, pending);
            }
        }
        None
    }
}
