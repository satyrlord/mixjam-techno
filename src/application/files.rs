//! Songs on disk and renders of the mix: opening, saving, new mixes, and export.
use super::{Project, Session};
use crate::audio;
use std::{
    path::{Path, PathBuf},
    sync::{Arc, mpsc},
};

/// Startup and New mix keep the selected providers and loose WAVs.
pub(super) fn empty_project(library: &crate::library::Library) -> Project {
    Project {
        libraries: library.bindings().to_vec(),
        imported_samples: library.imported_samples().into(),
        ..Project::default()
    }
}

/// Active loading work shown with an animated indicator until the app or song is ready.
#[derive(Clone, Debug, PartialEq)]
pub struct LoadingState {
    pub title: String,
    pub detail: String,
    pub fraction: Option<f32>,
    pub cancellable_scan: bool,
}

/// A song opening on its own thread so the window stays responsive while
/// reading the file and resolving its samples.
pub(super) struct OpenJob {
    pub(super) path: PathBuf,
    pub(super) project_token: (u64, u64),
    pub(super) catalog_revision: u64,
    pub(super) record_recent: bool,
    pub(super) receiver: mpsc::Receiver<Result<(Project, crate::library::Library, bool), String>>,
    pub(super) thread: std::thread::JoinHandle<()>,
}

/// An export running on its own thread. It reports the finished status
/// line, or an error that `failure` introduces.
pub(super) struct Export {
    failure: &'static str,
    receiver: mpsc::Receiver<Result<String, String>>,
    thread: std::thread::JoinHandle<()>,
}

impl Drop for Session {
    /// Let an export or a compatibility import finish publishing its files.
    fn drop(&mut self) {
        if let Some(export) = self.export.take() {
            let _ = export.thread.join();
        }
        if let Some(job) = self.open_job.take() {
            let _ = job.thread.join();
        }
    }
}

fn file_label(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// Switching views must not add a removed song back to Recent files.
/// Edit keeps the loaded arrangement and the import's Save As policy.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum PlayerSong {
    Edit {
        project: Box<Project>,
        replaceable: bool,
    },
    Return,
}

fn read_song(
    path: &Path,
    library: &crate::library::Library,
    roots: Option<Vec<PathBuf>>,
    loaded: Option<PlayerSong>,
) -> Result<(Project, crate::library::Library, bool), String> {
    if let Some(PlayerSong::Edit {
        project,
        replaceable,
    }) = loaded
    {
        let (project, library) = crate::project_io::edit_player_song(*project, library)?;
        return Ok((project, library, replaceable));
    }
    match roots {
        Some(roots) => crate::project_io::open_player_song(path, &roots),
        None => crate::project_io::open_song(path, library),
    }
}

impl Session {
    fn check_open_allowed(&self) -> Result<(), String> {
        if self.open_job.is_some() {
            return Err("Wait for the current song to finish loading.".into());
        }
        self.require_idle_recording()?;
        Ok(())
    }

    fn open_now(&mut self, path: &Path, loaded: Option<PlayerSong>) -> Result<(), String> {
        let record_recent = loaded.is_none();
        let (project, library, song) = read_song(path, &self.library, self.player_roots(), loaded)?;
        self.finish_open(path, project, library, song, record_recent);
        Ok(())
    }

    pub fn open(&mut self, path: &Path) -> Result<(), String> {
        self.check_open_allowed()?;
        self.open_now(path, None)
    }

    /// Open `path` on a background thread when the session prepares audio ahead
    /// of playback, returning `Ok(false)` while loading continues; headless
    /// sessions open synchronously and return `Ok(true)`.
    pub fn start_open(&mut self, path: &Path) -> Result<bool, String> {
        self.start_song(path, None)
    }

    pub(super) fn start_song(
        &mut self,
        path: &Path,
        loaded: Option<PlayerSong>,
    ) -> Result<bool, String> {
        self.check_open_allowed()?;
        if self.wave_scan.is_some() {
            self.pending_open = Some(super::wave_scan::PendingOpen {
                path: path.to_path_buf(),
                token: self.project_change_token(),
                player_song: loaded,
            });
            return Ok(false);
        }
        if !self.prepares_ahead {
            self.open_now(path, loaded)?;
            return Ok(true);
        }
        self.spawn_open(path, loaded)?;
        Ok(false)
    }

    fn spawn_open(&mut self, path: &Path, loaded: Option<PlayerSong>) -> Result<(), String> {
        let target = path.to_path_buf();
        let project_token = self.project_change_token();
        let catalog_revision = self.catalog_revision;
        let library = self.library.clone();
        let player_roots = self.player_roots();
        let record_recent = loaded.is_none();
        let (sender, receiver) = mpsc::channel();
        let worker_path = target.clone();
        #[cfg(any(test, feature = "test-support"))]
        let test_root = crate::project_io::test_data_root_handle();
        let thread = std::thread::Builder::new()
            .name("mixjam-techno-open".into())
            .spawn(move || {
                #[cfg(any(test, feature = "test-support"))]
                crate::project_io::inherit_test_data_root(test_root);
                let result = read_song(&worker_path, &library, player_roots, loaded);
                let _ = sender.send(result);
            })
            .map_err(|error| format!("Cannot start loading the song: {error}"))?;
        self.open_job = Some(OpenJob {
            path: target,
            record_recent,
            project_token,
            catalog_revision,
            receiver,
            thread,
        });
        Ok(())
    }

    /// Whether a song is currently loading from disk on its worker thread.
    pub fn is_opening_song(&self) -> bool {
        self.open_job.is_some()
    }

    /// The path of a song that finished loading asynchronously, once.
    pub fn take_opened_song(&mut self) -> Option<PathBuf> {
        self.opened_song.take()
    }

    /// Describe any blocking load or background audio preparation that should
    /// display an animated loading state until the app or song is ready.
    pub fn loading_state(&self) -> Option<LoadingState> {
        if let Some(job) = &self.open_job {
            return Some(LoadingState {
                title: format!("Loading {}…", file_label(&job.path)),
                detail: "Reading song and resolving samples…".into(),
                fraction: None,
                cancellable_scan: false,
            });
        }
        if let Some(scan) = self.wave_scan() {
            return Some(self.scan_loading_state(&scan));
        }
        self.audio_loading_state()
    }

    fn audio_loading_state(&self) -> Option<LoadingState> {
        let preparing = self.render_dirty || self.render.is_none();
        if !preparing {
            return None;
        }
        if let Some((path, rev)) = &self.loading_audio_for
            && *rev == self.revision
        {
            return Some(LoadingState {
                title: format!("Preparing {}…", file_label(path)),
                detail: "Rendering tracks and effects until playback is ready…".into(),
                fraction: None,
                cancellable_scan: false,
            });
        }
        self.wants_playback.then(|| LoadingState {
            title: "Preparing mix audio…".into(),
            detail: "Rendering tracks and effects until playback starts…".into(),
            fraction: None,
            cancellable_scan: false,
        })
    }

    fn scan_loading_state(&self, scan: &super::WaveScanStatus) -> LoadingState {
        let fraction =
            (scan.files_total > 0).then(|| scan.files_done as f32 / scan.files_total as f32);
        let progress = if scan.files_total == 0 {
            "Listing audio files…".to_string()
        } else {
            format!("{} of {} WAVs scanned", scan.files_done, scan.files_total)
        };
        if let Some(pending) = &self.pending_open {
            LoadingState {
                title: format!("Loading {}…", file_label(&pending.path)),
                detail: format!("Scanning sample library first ({progress})"),
                fraction,
                cancellable_scan: true,
            }
        } else {
            LoadingState {
                title: "Scanning sample library…".into(),
                detail: progress,
                fraction,
                cancellable_scan: true,
            }
        }
    }

    pub(super) fn poll_open_job(&mut self) -> Option<u64> {
        let job = self.open_job.as_ref()?;
        let result = match job.receiver.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => return Some(20),
            Err(mpsc::TryRecvError::Disconnected) => {
                Err("Loading the song stopped unexpectedly.".into())
            }
        };
        let job = self.open_job.take()?;
        let OpenJob {
            path,
            record_recent,
            project_token,
            catalog_revision,
            thread,
            ..
        } = job;
        let _ = thread.join();
        self.finish_open_result(path, project_token, catalog_revision, record_recent, result);
        None
    }

    fn finish_open_result(
        &mut self,
        path: PathBuf,
        project_token: (u64, u64),
        catalog_revision: u64,
        record_recent: bool,
        result: Result<(Project, crate::library::Library, bool), String>,
    ) {
        match result {
            Ok((project, library, song)) => {
                if project_token != self.project_change_token()
                    || catalog_revision != self.catalog_revision
                    || self.is_recording()
                    || self.has_recorded_take()
                {
                    self.error(format!(
                        "{} was not opened because the current mix changed or has an unsaved take.",
                        path.display()
                    ));
                } else {
                    self.finish_open(&path, project, library, song, record_recent);
                    self.opened_song = Some(path);
                }
            }
            Err(error) => self.error(format!("Cannot open mix: {error}")),
        }
    }

    fn finish_open(
        &mut self,
        path: &Path,
        project: Project,
        library: crate::library::Library,
        song: bool,
        record_recent: bool,
    ) {
        self.stop();
        self.set_library(library);
        self.replace_project(project);
        self.unsaved = false;
        if self.prepares_ahead && !self.project().clips.is_empty() {
            self.loading_audio_for = Some((path.to_path_buf(), self.revision));
        }
        self.prepare_ahead();
        // Save replaces a song. An import or earlier JSON project asks for a new file.
        self.file = song.then(|| path.to_path_buf());
        self.song_source = Some(path.to_path_buf());
        if record_recent {
            self.record_recent_file(path);
        }
    }
    pub fn save(&mut self, path: &Path) -> Result<(), String> {
        if self.is_player_mode() {
            return Err("Select Edit before you save a song.".into());
        }
        // A new song, or one named after its earlier file, takes the new
        // file's name. An imported title stays.
        let previous = self.project().title.clone();
        let file_named = self
            .file
            .as_deref()
            .and_then(Path::file_stem)
            .is_some_and(|stem| stem.to_string_lossy() == previous);
        if (previous.is_empty() || previous == crate::engine::DEFAULT_TITLE || file_named)
            && let Some(stem) = path.file_stem()
        {
            self.editor.set_title(stem.to_string_lossy().into_owned());
        }
        let rates =
            match crate::project_io::save_with_library_rates(self.project(), &self.library, path) {
                Ok(rates) => rates,
                Err(error) => {
                    self.editor.set_title(previous);
                    return Err(error);
                }
            };
        self.editor.record_import_rates(&rates);
        // An edit after Save must be undoable back to the saved state.
        self.gesture = None;
        self.file = Some(path.to_path_buf());
        self.song_source = self.file.clone();
        self.unsaved = false;
        self.record_recent_file(path);
        Ok(())
    }
    /// A current prepared mix that meets the export quality requirements.
    fn reusable_render(&self) -> Option<Arc<audio::Mix>> {
        self.render.clone().filter(|mix| {
            !self.render_dirty
                && mix.has_levels(self.project())
                && mix.quality() == crate::playback_quality::PlaybackQuality::FULL
                && mix.render_quality() == crate::fx::RenderQuality::Offline
        })
    }

    /// The offline mix for the project as it is now.
    pub(super) fn current_mix(&self) -> Result<Arc<audio::Mix>, String> {
        match self.reusable_render() {
            Some(mix) => Ok(mix),
            None => audio::prepare_project(self.project(), &self.library).map(Arc::new),
        }
    }

    /// Render and write the mix on this thread. Headless callers use this;
    /// the GUI calls `start_export` so that the window stays responsive.
    pub fn export(&self, path: &Path) -> Result<(), String> {
        let (master, fx) = (&self.project().master, &self.project().fx);
        self.current_mix()?.write_wav(path, master, fx)
    }

    /// Export each track and each FX return as its own WAV file in
    /// `folder`, on this thread, and count the files. The folder is made
    /// when it does not exist. The files are the premaster: the master
    /// pedalboard is skipped.
    pub fn export_tracks(&self, folder: &Path) -> Result<audio::Stems, String> {
        let mix = self.current_mix()?;
        std::fs::create_dir_all(folder)
            .map_err(|error| format!("Cannot create {}: {error}", folder.display()))?;
        mix.write_stems(folder, &self.project().title, &self.project().fx)
    }

    /// Export the mix as it is now on another thread. `poll` reports the
    /// result as a notice. Later edits do not change the exported audio.
    pub fn start_export(&mut self, path: &Path) -> Result<(), String> {
        let (master, fx) = (self.project().master, self.project().fx);
        let target = path.to_path_buf();
        self.start_export_job("Cannot export mix", move |mix| {
            mix.write_wav(&target, &master, &fx)
                .map(|()| format!("Exported {}.", target.display()))
        })?;
        self.message(format!("Exporting {}.", path.display()));
        Ok(())
    }

    /// Export each track and each FX return as its own WAV file in `folder`
    /// on another thread, as `export_tracks` does.
    pub fn start_track_export(&mut self, folder: &Path) -> Result<(), String> {
        let (title, fx) = (self.project().title.clone(), self.project().fx);
        let target = folder.to_path_buf();
        self.start_export_job("Cannot export tracks", move |mix| {
            mix.write_stems(&target, &title, &fx)
                .map(|stems| format!("Exported {stems} to {}.", target.display()))
        })?;
        self.message(format!("Exporting tracks to {}.", folder.display()));
        Ok(())
    }

    /// Run `write` on the mix as it is now on the export thread. One export
    /// runs at a time.
    fn start_export_job(
        &mut self,
        failure: &'static str,
        write: impl FnOnce(&audio::Mix) -> Result<String, String> + Send + 'static,
    ) -> Result<(), String> {
        if self.export.is_some() {
            return Err("Wait for the current export to finish.".into());
        }
        let rendered = self.reusable_render();
        let project = self.project().clone();
        let library = self.library.clone();
        let (sender, receiver) = mpsc::channel();
        let thread = std::thread::Builder::new()
            .name("mixjam-techno-export".into())
            .spawn(move || {
                let result = match rendered {
                    Some(mix) => write(&mix),
                    None => audio::prepare_project(&project, &library).and_then(|mix| write(&mix)),
                };
                let _ = sender.send(result);
            })
            .map_err(|error| format!("Cannot start the export: {error}"))?;
        self.export = Some(Export {
            failure,
            receiver,
            thread,
        });
        Ok(())
    }

    /// Start preparing audio analysis and `ffmpeg` encoding for an offline
    /// Visualizer video export.
    pub fn prepare_video_export(
        &self,
        config: crate::video_export::VideoExportConfig,
    ) -> Result<crate::video_export::VideoExportPrep, String> {
        self.prepare_video_export_with_replacement(config, true)
    }

    /// Control whether successful video export may replace an existing destination.
    pub fn prepare_video_export_with_replacement(
        &self,
        config: crate::video_export::VideoExportConfig,
        replace_existing: bool,
    ) -> Result<crate::video_export::VideoExportPrep, String> {
        self.prepare_directed_video_export(config, replace_existing, false)
    }

    /// Semantic exports analyze the supplied recording on the preparation
    /// worker. A project mix uses its placed samples instead.
    pub fn prepare_directed_video_export(
        &self,
        config: crate::video_export::VideoExportConfig,
        replace_existing: bool,
        semantic: bool,
    ) -> Result<crate::video_export::VideoExportPrep, String> {
        let project = self.project();
        let bpm = project.bpm;
        let sections = project.sections.clone();
        let source = match &config.audio {
            Some(path) => crate::video_export::AudioSource::ExternalWav {
                path: path.clone(),
                analyze: semantic.then_some(super::DirectorAudio::analyze_recording),
            },
            None => crate::video_export::AudioSource::ProjectMix(Box::new(
                crate::video_export::ProjectMixSource {
                    rendered: self.reusable_render(),
                    project: project.clone(),
                    library: self.library.clone(),
                    master: project.master,
                    fx: project.fx,
                },
            )),
        };
        crate::video_export::start_preparation(config, bpm, sections, source, replace_existing)
    }

    pub fn is_exporting(&self) -> bool {
        self.export.is_some()
    }

    pub(super) fn poll_export(&mut self) -> Option<u64> {
        let export = self.export.as_ref()?;
        let result = match export.receiver.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => return Some(100),
            Err(mpsc::TryRecvError::Disconnected) => Err("The export stopped unexpectedly.".into()),
        };
        let export = self.export.take()?;
        let _ = export.thread.join();
        match result {
            Ok(status) => self.message(status),
            Err(error) => self.error(format!("{}: {error}", export.failure)),
        }
        None
    }
    pub fn new_mix(&mut self) -> Result<(), String> {
        self.require_idle_recording()?;
        self.stop();
        self.cancel_stretch();
        self.replace_project(empty_project(&self.library));
        self.file = None;
        self.song_source = None;
        self.unsaved = false;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        engine::{Editor, ImportedSample, MissingSample, SOURCE_BPM, TICKS_PER_BAR},
        library::Library,
        products::{IMPORTED_ID_START, Product},
        test_folder::TestFolder,
    };
    use std::time::{Duration, Instant};

    #[test]
    fn a_background_open_keeps_restored_audio_after_the_worker_exits() {
        let folder = TestFolder::new("mixjam-background-open");
        let packed = folder.join("source.pxd");
        // A D2 source with one opcode repeating the initial predictor.
        std::fs::write(&packed, b"tPxD\0T\x05\0\0\0\xa9\x03\0").unwrap();
        let source = ImportedSample {
            id: IMPORTED_ID_START,
            name: "Packed source".into(),
            group_name: "Imported".into(),
            path: packed,
            source_bpm: SOURCE_BPM,
            source_sample_rate: None,
            origin: Some(Product::D2),
        };
        let mut editor = Editor::new(Project {
            missing_samples: vec![MissingSample::external(
                &source,
                TICKS_PER_BAR,
                "The source was missing.".into(),
            )],
            ..Project::default()
        });
        editor.place(source.id, 0, 0, TICKS_PER_BAR).unwrap();
        let song = folder.join("song.json");
        editor.into_project().save(&song).unwrap();

        let mut session =
            Session::headless(Arc::new(Library::empty()), Project::default()).unwrap();
        session.prepares_ahead = true;
        assert!(!session.start_open(&song).unwrap());
        let deadline = Instant::now() + Duration::from_secs(2);
        while session.is_opening_song() && Instant::now() < deadline {
            session.poll_open_job();
            std::thread::sleep(Duration::from_millis(1));
        }

        assert_eq!(session.take_opened_song(), Some(song));
        assert!(session.project().missing_samples.is_empty());
        let retained = &session.project().imported_samples[0].path;
        assert!(retained.starts_with(crate::project_io::data_root()));
        assert_eq!(session.library.read_pcm(source.id).unwrap().frames(), 6);
    }
}
