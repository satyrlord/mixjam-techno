//! Library folder scans that run on their own thread, and the catalog reloads that start them.
use super::Session;
use super::files::PlayerSong;
use crate::library::Library;
use std::{
    path::{Path, PathBuf},
    sync::{Arc, mpsc},
};

#[derive(Clone, Debug, PartialEq)]
pub(super) struct PendingOpen {
    pub(super) path: PathBuf,
    pub(super) token: (u64, u64),
    pub(super) player_song: Option<PlayerSong>,
}

/// A library folder scan running on its own thread. The result replaces the
/// library only when it arrives through `poll`; dropping the job abandons it.
pub(super) struct WaveScan {
    pub(super) roots: Vec<PathBuf>,
    pub(super) source_bpm: f64,
    pub(super) progress: Arc<crate::library::ScanProgress>,
    pub(super) receiver: mpsc::Receiver<Result<Library, String>>,
}

impl Drop for WaveScan {
    fn drop(&mut self) {
        self.progress.cancel();
    }
}

/// What a frontend may show about a running library folder scan.
#[derive(Clone, Debug, PartialEq)]
pub struct WaveScanStatus {
    pub roots: Vec<PathBuf>,
    pub files_done: usize,
    pub files_total: usize,
}

impl Session {
    /// Start scanning 1 to 9 library folders on another thread. A scan
    /// already running is abandoned. The library changes only when `poll`
    /// receives the result; `wave_scan` reports progress until then.
    pub fn start_wave_scan(&mut self, roots: &[PathBuf], source_bpm: f64) -> Result<(), String> {
        self.check_wave_scan_request(roots, source_bpm)?;
        self.prepare_wave_scan_replacement();
        self.spawn_wave_scan(roots, source_bpm)
    }

    fn check_wave_scan_request(&self, roots: &[PathBuf], source_bpm: f64) -> Result<(), String> {
        if self.is_player_mode() {
            return Err("Select Edit before you load sample libraries.".into());
        }
        if self.is_recording() {
            return Err("Stop recording before you change the sample folder.".into());
        }
        if self.is_opening_song() {
            return Err(
                "Wait for the current song to finish loading before you change the sample folder."
                    .into(),
            );
        }
        if !source_bpm.is_finite() || source_bpm <= 0.0 {
            return Err("The source tempo must be finite and positive.".into());
        }
        crate::library::check_library_folders(roots)?;
        Ok(())
    }

    fn prepare_wave_scan_replacement(&mut self) {
        if let Some(path) = self.abandon_wave_scan() {
            self.error(format!(
                "{} was not opened because another folder was selected.",
                path.display()
            ));
        }
        // A scan identifies sounds by the catalogs: read changed ones first.
        if let Some(problems) = crate::catalog::refresh() {
            self.catalog_rescan_needed = true;
            self.report_catalog_reload(problems);
        }
    }

    fn spawn_wave_scan(&mut self, roots: &[PathBuf], source_bpm: f64) -> Result<(), String> {
        let progress = Arc::new(crate::library::ScanProgress::default());
        let (sender, receiver) = mpsc::channel();
        let worker_progress = Arc::clone(&progress);
        let worker_roots = roots.to_vec();
        let settings_root = self.settings_root.clone();
        std::thread::Builder::new()
            .name("mixjam-techno-scan".into())
            .spawn(move || {
                let result = crate::project_io::open_wav_folders_cached(
                    &settings_root,
                    &worker_roots,
                    source_bpm,
                    Some(&worker_progress),
                );
                let _ = sender.send(result);
            })
            .map_err(|error| format!("Cannot start the sample folder scan: {error}"))?;
        self.wave_scan = Some(WaveScan {
            roots: roots.to_vec(),
            source_bpm,
            progress,
            receiver,
        });
        Ok(())
    }

    pub fn wave_scan(&self) -> Option<WaveScanStatus> {
        self.wave_scan.as_ref().map(|scan| {
            let (files_done, files_total) = scan.progress.counts();
            WaveScanStatus {
                roots: scan.roots.clone(),
                files_done,
                files_total,
            }
        })
    }

    /// Abandon a running scan. Its thread stops at the next file; its result
    /// is never adopted. Keep a song that was already open in Player.
    pub fn cancel_wave_scan(&mut self) {
        if self.wave_scan.is_none() {
            return;
        }
        if self
            .pending_open
            .as_ref()
            .is_some_and(|open| open.player_song.is_some())
        {
            self.wave_scan.take();
            let pending = self.pending_open.take();
            let changed = self.queued_project_changed(pending.as_ref());
            let (notice, error) = self.finish_scanned_open(pending, changed);
            self.notice = Some((format!("Sample folder scan cancelled.{notice}"), error));
            return;
        }
        match self.abandon_wave_scan() {
            Some(path) => self.message(format!(
                "Sample folder scan cancelled. {} was not opened.",
                path.display()
            )),
            None => self.message("Sample folder scan cancelled."),
        }
    }

    /// Stop the running scan and return the song that was waiting for it.
    fn abandon_wave_scan(&mut self) -> Option<PathBuf> {
        if let Some(scan) = self.wave_scan.take() {
            scan.progress.cancel();
        }
        self.pending_open.take().map(|pending| pending.path)
    }

    /// Report a successful folder adoption once, so views can discard stale IDs.
    pub fn take_wave_folder_adopted(&mut self) -> bool {
        std::mem::take(&mut self.wave_folder_adopted)
    }

    /// The song opened by the last completed scan, reported once.
    pub fn take_opened_after_scan(&mut self) -> Option<PathBuf> {
        self.opened_after_scan.take()
    }

    /// Read the sample catalogs again if a catalog was added, changed or
    /// removed since they were read, and rescan the saved sample folders so
    /// that a new catalog identifies their sounds. Returns whether a rescan
    /// started; a song to open should then wait for it ([`Self::open_after_scan`]).
    pub fn refresh_catalogs(&mut self) -> bool {
        // A rejected open must not consume the catalog change.
        if self.is_recording() {
            return false;
        }
        let changed = if let Some(problems) = crate::catalog::refresh() {
            self.report_catalog_reload(problems);
            true
        } else {
            false
        };
        self.rescan_changed_catalogs(changed)
    }

    pub(super) fn rescan_changed_catalogs(&mut self, changed: bool) -> bool {
        self.catalog_rescan_needed |= changed;
        if self.wave_scan.is_some() && !changed {
            return true;
        }
        if !self.catalog_rescan_needed {
            return false;
        }
        let config = if let Some(scan) = &self.wave_scan {
            crate::project_io::WaveFolderConfig {
                roots: scan.roots.clone(),
                source_bpm: scan.source_bpm,
            }
        } else {
            match crate::project_io::load_wave_config_in(&self.settings_root) {
                Ok(Some(config)) => config,
                Ok(None) => return false,
                Err(error) => {
                    self.error(error);
                    return false;
                }
            }
        };
        self.restart_scan(config)
    }

    fn restart_scan(&mut self, config: crate::project_io::WaveFolderConfig) -> bool {
        // The same folders scan again, so a song that waits for them still
        // opens after. Only a scan that stopped drops it.
        let pending = self.pending_open.take();
        let started = self.start_wave_scan(&config.roots, config.source_bpm);
        let dropped = if self.wave_scan.is_some() {
            self.pending_open = pending;
            None
        } else {
            pending
        };
        match started {
            Ok(()) => true,
            Err(mut error) => {
                if let Some(pending) = dropped {
                    error.push_str(&format!(" {} was not opened.", pending.path.display()));
                }
                self.error(error);
                false
            }
        }
    }

    fn report_catalog_reload(&mut self, problems: &[(String, String)]) {
        let mut text = String::from("The sample catalogs changed and were read again.");
        for (file, error) in problems {
            text.push_str(&format!(" Sample catalog {file} was not loaded: {error}"));
        }
        self.notice = Some((text, !problems.is_empty()));
    }

    /// Open this song after the running folder scan completes, or now when
    /// no scan is running.
    pub fn open_after_scan(&mut self, path: &Path) -> Result<(), String> {
        if self.wave_scan.is_some() {
            self.start_open(path).map(|_| ())
        } else {
            self.open(path)
        }
    }

    /// Start a window's session: scan the library folders of `scan` on
    /// another thread, and open `song` after that scan, or now when no scan
    /// runs. The startup status stays. Returns the errors to show with it.
    pub fn start_up(
        &mut self,
        scan: Option<(&[PathBuf], f64)>,
        song: Option<&Path>,
    ) -> Vec<String> {
        let mut errors = Vec::new();
        if let Some((roots, source_bpm)) = scan
            && let Err(error) = self.start_wave_scan(roots, source_bpm)
        {
            errors.push(error);
        }
        if let Some(path) = song {
            // Opening stops the transport, which is no news at startup.
            let notice = self.notice.take();
            let result = if std::env::var_os("MIXJAM_TECHNO_CAPTURE_TO").is_some() {
                // Capture views configure track and clip state before their first frame.
                self.open_after_scan(path)
            } else {
                self.start_open(path).map(|_| ())
            };
            if let Err(error) = result {
                errors.push(format!("Cannot open {}: {error}", path.display()));
            }
            self.notice = notice;
        }
        errors
    }

    pub(super) fn poll_wave_scan(&mut self) -> Option<u64> {
        let scan = self.wave_scan.as_ref()?;
        if self.is_recording() {
            // Adopting the folder stops the transport; let the take finish first.
            return Some(100);
        }
        let result = match scan.receiver.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => return Some(100),
            Err(mpsc::TryRecvError::Disconnected) => {
                Err("The sample folder scan stopped unexpectedly.".into())
            }
        };
        let scan = self.wave_scan.take()?;
        self.finish_wave_scan(scan, result);
        None
    }

    fn queued_project_changed(&self, pending: Option<&PendingOpen>) -> bool {
        pending.is_some_and(|queued| {
            // Pedalboard and FX bus edits change editor history without
            // invalidating the dry mix.
            queued.token != self.project_change_token() || self.has_recorded_take()
        })
    }

    fn finish_wave_scan(&mut self, scan: WaveScan, result: Result<Library, String>) {
        let pending = self.pending_open.take();
        let project_changed = self.queued_project_changed(pending.as_ref());
        let result = result
            .and_then(|library| self.adopt_wave_folder(library, &scan.roots, scan.source_bpm));
        match result {
            Ok(warnings) => self.finish_scan_success(warnings, pending, project_changed),
            Err(error) => self.finish_scan_failure(error, pending, project_changed),
        }
    }

    fn finish_scan_success(
        &mut self,
        warnings: Vec<String>,
        pending: Option<PendingOpen>,
        project_changed: bool,
    ) {
        self.catalog_rescan_needed = false;
        let mut notice = format!(
            "Sample libraries loaded: {} sounds.",
            self.library.samples.len()
        );
        let mut error = !warnings.is_empty();
        if !warnings.is_empty() {
            notice.push_str(&format!(" {}", warnings.join(" ")));
        }
        let (open_notice, open_error) = self.finish_scanned_open(pending, project_changed);
        notice.push_str(&open_notice);
        error |= open_error;
        self.notice = Some((notice, error));
    }

    fn finish_scanned_open(
        &mut self,
        pending: Option<PendingOpen>,
        project_changed: bool,
    ) -> (String, bool) {
        let Some(PendingOpen {
            path, player_song, ..
        }) = pending
        else {
            return (String::new(), false);
        };
        if project_changed {
            return (
                format!(
                    " {} was not opened because the current mix changed or has an unsaved take.",
                    path.display()
                ),
                false,
            );
        }
        match self.start_song(&path, player_song) {
            Ok(true) => {
                self.opened_after_scan = Some(path);
                (String::new(), false)
            }
            Ok(false) => (String::new(), false),
            Err(cause) => (format!(" Cannot open {}: {cause}", path.display()), true),
        }
    }

    fn finish_scan_failure(&mut self, error: String, pending: Option<PendingOpen>, changed: bool) {
        match pending {
            Some(request) if request.player_song.is_some() => {
                let (notice, _) = self.finish_scanned_open(Some(request), changed);
                self.error(format!("{error}{notice}"));
            }
            Some(request) => self.error(format!(
                "{error} {} was not opened.",
                request.path.display()
            )),
            None => self.error(error),
        }
    }
}
