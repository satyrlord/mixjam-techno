//! Download Manager backend: GitHub Release update checks, resumable verified
//! app updates, post-install Visualizer 4K backdrop pack downloads, and sample
//! store/collection links.
use std::{
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
};

mod manifest;
#[cfg(feature = "covers")]
mod transfer;
#[cfg(feature = "covers")]
mod zip_extract;

pub use manifest::{
    AssetSpec, InstallKind, InstalledPackState, MANIFEST_SCHEMA, ReleaseManifest, SemVer,
    detect_install_kind, is_newer_version, parse_manifest,
};

/// Direct GitHub Releases manifest URL (avoids GitHub REST API rate limits).
pub const UPDATE_MANIFEST_URL: &str =
    "https://github.com/satyrlord/mixjam-techno/releases/latest/download/update-manifest.json";
/// Official eJay store link shown in Download Manager.
pub const EJAY_SHOP_URL: &str = "https://ejay.com/";
/// Official Magix store link shown in Download Manager.
pub const MAGIX_STORE_URL: &str = "https://www.producerloops.com/MAGIX/";
/// Archive.org audio sample CDs collection search link shown in Download Manager.
pub const ARCHIVE_SAMPLES_URL: &str = "https://archive.org/details/samplecds?tab=collection&sort=-downloads&and%5B%5D=mediatype%3A%22audio%22";

/// What kind of download is currently running.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DownloadTarget {
    AppUpdate,
    VisualizerBackdrops,
}

/// Current stage of an active download job.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransferPhase {
    Checking,
    Downloading,
    Verifying,
    Extracting,
}

/// Live progress snapshot of an active transfer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransferProgress {
    pub target: DownloadTarget,
    pub label: String,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub phase: TransferPhase,
}

/// State of the latest GitHub Releases check.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum UpdateCheckState {
    #[default]
    Idle,
    Checking,
    UpToDate {
        latest: String,
    },
    Available(Box<ReleaseManifest>),
    Failed(String),
}

/// Verified app update artifact staged on disk and ready to install or open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadyUpdate {
    pub version: String,
    pub path: PathBuf,
    pub install_kind: InstallKind,
}

/// Result of launching a verified update.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaunchAction {
    /// Silent per-user installer was started; the window should exit now.
    ExitForInstaller,
    /// Portable archive was highlighted in Explorer; keep the app open.
    RevealedPortable,
}

/// Immutable view polled by the UI on each frame.
#[derive(Clone, Debug)]
pub struct DownloadSnapshot {
    pub current_version: &'static str,
    pub install_kind: InstallKind,
    pub check_state: UpdateCheckState,
    pub manifest: Option<ReleaseManifest>,
    pub active_transfer: Option<TransferProgress>,
    pub ready_update: Option<ReadyUpdate>,
    pub user_pack: Option<InstalledPackState>,
    pub has_user_backdrops: bool,
    pub last_message: Option<String>,
    pub last_error: Option<String>,
}

impl DownloadSnapshot {
    /// Newer version string when an app update is available.
    pub fn available_update_version(&self) -> Option<&str> {
        match &self.check_state {
            UpdateCheckState::Available(manifest) => Some(&manifest.version),
            _ => None,
        }
    }
}

struct SharedState {
    check_state: UpdateCheckState,
    manifest: Option<ReleaseManifest>,
    active_target: Option<DownloadTarget>,
    active_label: String,
    active_total: Option<u64>,
    active_phase: TransferPhase,
    ready_update: Option<ReadyUpdate>,
    user_pack: Option<InstalledPackState>,
    has_user_backdrops: bool,
    last_message: Option<String>,
    last_error: Option<String>,
    backdrops_changed: bool,
}

#[cfg(feature = "covers")]
impl SharedState {
    fn require_idle(&self) -> Result<(), String> {
        if self.active_target.is_some() || matches!(self.check_state, UpdateCheckState::Checking) {
            return Err("Wait for the current check or download to finish.".into());
        }
        Ok(())
    }
}

/// Background worker controller for update checks, app updates, and Visualizer
/// backdrop pack downloads.
pub struct DownloadService {
    #[cfg(feature = "covers")]
    data_root: PathBuf,
    install_kind: InstallKind,
    #[cfg(feature = "covers")]
    manifest_url: String,
    #[cfg(feature = "covers")]
    allow_loopback_http: bool,
    state: Arc<Mutex<SharedState>>,
    cancel: Arc<AtomicBool>,
    progress_bytes: Arc<AtomicU64>,
    #[cfg(feature = "covers")]
    worker: Mutex<Option<std::thread::JoinHandle<()>>>,
}

impl DownloadService {
    pub fn in_data_folder() -> Self {
        Self::new(crate::project_io::data_root())
    }

    pub fn new(data_root: PathBuf) -> Self {
        let user_pack = manifest::load_pack_state(&data_root);
        let has_user_backdrops = manifest::has_user_backdrop_pngs(&data_root);
        #[cfg(not(feature = "covers"))]
        let _ = data_root;
        Self {
            #[cfg(feature = "covers")]
            data_root,
            install_kind: detect_install_kind(),
            #[cfg(feature = "covers")]
            manifest_url: UPDATE_MANIFEST_URL.to_owned(),
            #[cfg(feature = "covers")]
            allow_loopback_http: false,
            state: Arc::new(Mutex::new(SharedState {
                check_state: UpdateCheckState::Idle,
                manifest: None,
                active_target: None,
                active_label: String::new(),
                active_total: None,
                active_phase: TransferPhase::Checking,
                ready_update: None,
                user_pack,
                has_user_backdrops,
                last_message: None,
                last_error: None,
                backdrops_changed: false,
            })),
            cancel: Arc::new(AtomicBool::new(false)),
            progress_bytes: Arc::new(AtomicU64::new(0)),
            #[cfg(feature = "covers")]
            worker: Mutex::new(None),
        }
    }

    pub fn snapshot(&self) -> DownloadSnapshot {
        let guard = lock_state(&self.state);
        let downloaded_bytes = self.progress_bytes.load(Ordering::Relaxed);
        let active_transfer = guard.active_target.map(|target| TransferProgress {
            target,
            label: guard.active_label.clone(),
            downloaded_bytes,
            total_bytes: guard.active_total,
            phase: match guard.active_phase {
                TransferPhase::Downloading if guard.active_total == Some(downloaded_bytes) => {
                    TransferPhase::Verifying
                }
                phase => phase,
            },
        });
        DownloadSnapshot {
            current_version: crate::APP_VERSION,
            install_kind: self.install_kind,
            check_state: guard.check_state.clone(),
            manifest: guard.manifest.clone(),
            active_transfer,
            ready_update: guard.ready_update.clone(),
            user_pack: guard.user_pack.clone(),
            has_user_backdrops: guard.has_user_backdrops,
            last_message: guard.last_message.clone(),
            last_error: guard.last_error.clone(),
        }
    }

    /// Returns `true` once after backdrops are installed or removed so the UI
    /// refreshes Visualizer scene availability.
    pub fn take_backdrops_changed(&self) -> bool {
        let mut guard = lock_state(&self.state);
        std::mem::take(&mut guard.backdrops_changed)
    }

    pub fn cancel_active(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    /// Start a background check against GitHub Releases. When `silent_errors`
    /// is true (startup auto-check), offline/network failures stay quiet.
    pub fn check_updates(&self, silent_errors: bool) {
        #[cfg(not(feature = "covers"))]
        {
            let _ = silent_errors;
            let mut guard = lock_state(&self.state);
            guard.check_state =
                UpdateCheckState::Failed("Network downloads are disabled in this build.".into());
        }
        #[cfg(feature = "covers")]
        {
            {
                let mut guard = lock_state(&self.state);
                if guard.require_idle().is_err() {
                    return;
                }
                guard.check_state = UpdateCheckState::Checking;
                guard.last_message = None;
                if !silent_errors {
                    guard.last_error = None;
                }
            }
            let state = Arc::clone(&self.state);
            let url = self.manifest_url.clone();
            let allow_loopback = self.allow_loopback_http;
            if let Err(error) = std::thread::Builder::new()
                .name("mixjam-update-check".into())
                .spawn(move || {
                    let result = transfer::fetch_manifest(&url, allow_loopback);
                    apply_manifest_result(&state, result, silent_errors);
                })
            {
                apply_manifest_result(&self.state, Err(error.to_string()), silent_errors);
            }
        }
    }

    /// Download and verify the app update (installer or portable archive).
    pub fn start_app_update_download(&self) -> Result<(), String> {
        #[cfg(not(feature = "covers"))]
        {
            Err("Network downloads are disabled in this build.".into())
        }
        #[cfg(feature = "covers")]
        {
            let (asset, version) = self.claim_app_update_transfer()?;
            self.spawn_app_update_worker(asset, version)
        }
    }

    #[cfg(feature = "covers")]
    fn claim_app_update_transfer(&self) -> Result<(AssetSpec, String), String> {
        let mut guard = lock_state(&self.state);
        guard.require_idle()?;
        let UpdateCheckState::Available(manifest) = &guard.check_state else {
            return Err("Check for a newer version first.".into());
        };
        let asset = manifest
            .update_asset(self.install_kind)
            .cloned()
            .ok_or_else(|| "This release does not list a Windows update package.".to_string())?;
        let version = manifest.version.clone();
        begin_transfer(
            &mut guard,
            &self.cancel,
            &self.progress_bytes,
            DownloadTarget::AppUpdate,
            format!("Downloading MixJam Techno v{version}"),
            Some(asset.size),
        );
        drop(guard);
        Ok((asset, version))
    }

    /// Download, verify, and extract the 4K Visualizer backdrop pack into
    /// `<data_root>/assets/visualizer/`. Fetches the manifest first if needed.
    pub fn start_backdrops_download(&self) -> Result<(), String> {
        #[cfg(not(feature = "covers"))]
        {
            Err("Network downloads are disabled in this build.".into())
        }
        #[cfg(feature = "covers")]
        {
            let existing_manifest = self.claim_backdrops_transfer()?;
            self.spawn_backdrops_worker(existing_manifest)
        }
    }

    #[cfg(feature = "covers")]
    fn claim_backdrops_transfer(&self) -> Result<Option<ReleaseManifest>, String> {
        let mut guard = lock_state(&self.state);
        guard.require_idle()?;
        let manifest = guard.manifest.clone();
        let total = manifest
            .as_ref()
            .and_then(|m| m.visualizer_backdrops.as_ref())
            .map(|a| a.size);
        begin_transfer(
            &mut guard,
            &self.cancel,
            &self.progress_bytes,
            DownloadTarget::VisualizerBackdrops,
            "Downloading Visualizer 4K backdrops".into(),
            total,
        );
        drop(guard);
        Ok(manifest)
    }

    /// Remove user-downloaded backdrop PNGs from `<data_root>/assets/visualizer/`.
    pub fn remove_downloaded_backdrops(&self) -> Result<usize, String> {
        #[cfg(not(feature = "covers"))]
        {
            Err("Backdrop pack management is disabled in this build.".into())
        }
        #[cfg(feature = "covers")]
        {
            let mut guard = lock_state(&self.state);
            if guard.active_target.is_some() {
                return Err(
                    "Wait for the current download to finish before removing backdrops.".into(),
                );
            }
            let result = zip_extract::remove_user_backdrops(&self.data_root);
            guard.user_pack = manifest::load_pack_state(&self.data_root);
            guard.has_user_backdrops = manifest::has_user_backdrop_pngs(&self.data_root);
            guard.backdrops_changed = true;
            let removed = result?;
            guard.last_error = None;
            guard.last_message = Some(format!(
                "Removed {removed} downloaded Visualizer backdrop files."
            ));
            Ok(removed)
        }
    }

    #[cfg(feature = "covers")]
    fn verified_update(&self) -> Result<(ReadyUpdate, std::fs::File), String> {
        let mut guard = lock_state(&self.state);
        guard.require_idle()?;
        let ready = guard
            .ready_update
            .clone()
            .ok_or("No downloaded update is ready yet.")?;
        let asset = guard
            .manifest
            .as_ref()
            .and_then(|manifest| manifest.update_asset(ready.install_kind))
            .ok_or("Check for updates again.")?;
        let verified = transfer::verified_package(&ready.path, asset).inspect_err(|error| {
            guard.ready_update = None;
            guard.last_message = None;
            guard.last_error = Some(error.clone());
        })?;
        drop(guard);
        Ok((ready, verified))
    }

    /// Run the verified installer (Installed mode) or reveal the archive (Portable mode).
    pub fn launch_ready_update(&self) -> Result<LaunchAction, String> {
        #[cfg(not(feature = "covers"))]
        {
            Err("Updates are disabled in this build.".into())
        }
        #[cfg(feature = "covers")]
        {
            let (ready, _verified) = self.verified_update()?;
            match ready.install_kind {
                InstallKind::Installed => {
                    transfer::launch_silent_installer(&ready.path)?;
                    Ok(LaunchAction::ExitForInstaller)
                }
                InstallKind::Portable => {
                    transfer::reveal_in_explorer(&ready.path)?;
                    Ok(LaunchAction::RevealedPortable)
                }
            }
        }
    }

    #[cfg(feature = "covers")]
    fn spawn_transfer(
        &self,
        name: &str,
        run: impl FnOnce() + Send + 'static,
    ) -> Result<(), String> {
        let worker = std::thread::Builder::new()
            .name(name.into())
            .spawn(run)
            .map_err(|error| {
                let message = format!("Cannot start the download. {error}");
                let mut guard = lock_state(&self.state);
                guard.active_target = None;
                guard.last_error = Some(message.clone());
                message
            })?;
        *self
            .worker
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(worker);
        Ok(())
    }

    #[cfg(feature = "covers")]
    fn spawn_app_update_worker(&self, asset: AssetSpec, version: String) -> Result<(), String> {
        let state = Arc::clone(&self.state);
        let cancel = Arc::clone(&self.cancel);
        let progress = Arc::clone(&self.progress_bytes);
        let dest = self.data_root.join("updates").join(&asset.file);
        let install_kind = self.install_kind;
        self.spawn_transfer("mixjam-app-update", move || {
            let job = transfer::DownloadJob {
                url: &asset.url,
                dest: &dest,
                expected_size: asset.size,
                expected_sha256: &asset.sha256,
                required_space: asset.size.saturating_add(32 * 1024 * 1024),
                cancel: &cancel,
                progress_bytes: &progress,
            };
            let result = transfer::download_verified(&job);
            finish_app_update(&state, result, version, dest, install_kind, &cancel);
        })
    }

    #[cfg(feature = "covers")]
    fn spawn_backdrops_worker(
        &self,
        cached_manifest: Option<ReleaseManifest>,
    ) -> Result<(), String> {
        let state = Arc::clone(&self.state);
        let cancel = Arc::clone(&self.cancel);
        let progress = Arc::clone(&self.progress_bytes);
        let data_root = self.data_root.clone();
        let url = self.manifest_url.clone();
        let allow_loopback = self.allow_loopback_http;
        self.spawn_transfer("mixjam-backdrops-download", move || {
            let result = run_backdrops_job(
                &state,
                cached_manifest,
                &url,
                allow_loopback,
                &data_root,
                &cancel,
                &progress,
            );
            finish_backdrops(&state, result, &data_root, &cancel);
        })
    }
}

#[cfg(feature = "covers")]
impl Drop for DownloadService {
    fn drop(&mut self) {
        self.cancel_active();
        // The atomic batch must finish publishing or rolling back before exit.
        // A pending network read can stop later, before it enters extraction.
        let extracting = lock_state(&self.state).active_phase == TransferPhase::Extracting;
        if extracting
            && let Some(worker) = self
                .worker
                .get_mut()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .take()
        {
            let _ = worker.join();
        }
    }
}

fn lock_state(state: &Mutex<SharedState>) -> std::sync::MutexGuard<'_, SharedState> {
    state
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[cfg(feature = "covers")]
fn begin_transfer(
    guard: &mut SharedState,
    cancel: &AtomicBool,
    progress: &AtomicU64,
    target: DownloadTarget,
    label: String,
    total: Option<u64>,
) {
    cancel.store(false, Ordering::Relaxed);
    progress.store(0, Ordering::Relaxed);
    guard.active_target = Some(target);
    guard.active_label = label;
    guard.active_total = total;
    guard.active_phase = TransferPhase::Downloading;
    guard.last_error = None;
    guard.last_message = None;
}

#[cfg(feature = "covers")]
fn apply_manifest_result(
    state: &Mutex<SharedState>,
    result: Result<ReleaseManifest, String>,
    silent_errors: bool,
) {
    let mut guard = lock_state(state);
    match result {
        Ok(manifest) => record_manifest(&mut guard, manifest),
        Err(error) => {
            guard.check_state = if silent_errors {
                UpdateCheckState::Idle
            } else {
                UpdateCheckState::Failed(error)
            };
        }
    }
}

#[cfg(feature = "covers")]
fn record_manifest(guard: &mut SharedState, manifest: ReleaseManifest) {
    let newer = is_newer_version(crate::APP_VERSION, &manifest.version);
    if guard.ready_update.as_ref().is_some_and(|ready| {
        !newer
            || ready.version != manifest.version
            || guard
                .manifest
                .as_ref()
                .and_then(|old| old.update_asset(ready.install_kind))
                != manifest.update_asset(ready.install_kind)
    }) {
        guard.ready_update = None;
        guard.last_message = None;
    }
    guard.manifest = Some(manifest.clone());
    guard.check_state = if newer {
        UpdateCheckState::Available(Box::new(manifest))
    } else {
        UpdateCheckState::UpToDate {
            latest: manifest.version,
        }
    };
}

#[cfg(feature = "covers")]
fn finish_app_update(
    state: &Mutex<SharedState>,
    result: Result<(), String>,
    version: String,
    dest: PathBuf,
    install_kind: InstallKind,
    cancel: &AtomicBool,
) {
    let mut guard = lock_state(state);
    guard.active_target = None;
    match result {
        Ok(()) => {
            guard.ready_update = Some(ReadyUpdate {
                version: version.clone(),
                path: dest,
                install_kind,
            });
            guard.last_error = None;
            guard.last_message = Some(format!("Update v{version} verified and ready."));
        }
        Err(_) if cancel.load(Ordering::Relaxed) => {
            guard.last_message = Some("Update download cancelled.".into());
        }
        Err(error) => {
            guard.last_error = Some(error);
        }
    }
}

#[cfg(feature = "covers")]
fn resolve_backdrops_manifest(
    state: &Mutex<SharedState>,
    cached: Option<ReleaseManifest>,
    manifest_url: &str,
    allow_loopback: bool,
) -> Result<ReleaseManifest, String> {
    if let Some(manifest) = cached {
        return Ok(manifest);
    }
    lock_state(state).active_phase = TransferPhase::Checking;
    let fetched = transfer::fetch_manifest(manifest_url, allow_loopback)?;
    record_manifest(&mut lock_state(state), fetched.clone());
    Ok(fetched)
}

#[cfg(feature = "covers")]
fn run_backdrops_job(
    state: &Mutex<SharedState>,
    cached_manifest: Option<ReleaseManifest>,
    manifest_url: &str,
    allow_loopback: bool,
    data_root: &std::path::Path,
    cancel: &AtomicBool,
    progress: &AtomicU64,
) -> Result<(String, usize, InstalledPackState), String> {
    let manifest =
        resolve_backdrops_manifest(state, cached_manifest, manifest_url, allow_loopback)?;
    let asset = manifest.visualizer_backdrops.as_ref().ok_or_else(|| {
        "The latest release does not list a Visualizer backdrop pack.".to_string()
    })?;
    {
        let mut guard = lock_state(state);
        guard.active_total = Some(asset.size);
        guard.active_phase = TransferPhase::Downloading;
    }
    let zip_path = data_root.join("updates").join(&asset.file);
    let job = transfer::DownloadJob {
        url: &asset.url,
        dest: &zip_path,
        expected_size: asset.size,
        expected_sha256: &asset.sha256,
        required_space: asset.size.saturating_mul(2),
        cancel,
        progress_bytes: progress,
    };
    transfer::download_verified(&job)?;
    {
        let mut guard = lock_state(state);
        if cancel.load(Ordering::Relaxed) {
            return Err("Cancelled.".into());
        }
        guard.active_phase = TransferPhase::Extracting;
    }
    let pack = InstalledPackState {
        version: manifest.version.clone(),
        sha256: asset.sha256.clone(),
        content_sha256: asset.content_sha256.clone(),
    };
    let count = zip_extract::extract_visualizer_pack(&zip_path, data_root, cancel, &pack)?;
    let _ = std::fs::remove_file(&zip_path);
    Ok((manifest.version, count, pack))
}

#[cfg(feature = "covers")]
fn finish_backdrops(
    state: &Mutex<SharedState>,
    result: Result<(String, usize, InstalledPackState), String>,
    data_root: &std::path::Path,
    cancel: &AtomicBool,
) {
    let mut guard = lock_state(state);
    guard.active_target = None;
    match result {
        Ok((version, count, pack)) => {
            guard.user_pack = Some(pack);
            guard.has_user_backdrops = manifest::has_user_backdrop_pngs(data_root);
            guard.backdrops_changed = true;
            guard.last_error = None;
            guard.last_message = Some(format!(
                "Installed Visualizer 4K backdrops v{version} ({count} files)."
            ));
        }
        Err(_) if cancel.load(Ordering::Relaxed) => {
            guard.last_message = Some("Backdrop download cancelled.".into());
        }
        Err(error) => {
            guard.last_error = Some(error);
        }
    }
}

#[cfg(all(test, feature = "covers"))]
mod tests {
    use super::*;

    fn release(version: &str) -> ReleaseManifest {
        ReleaseManifest {
            schema: 1,
            version: version.into(),
            tag: format!("v{version}"),
            release_notes_url: String::new(),
            core_portable: Some(AssetSpec {
                file: "update.zip".into(),
                url: String::new(),
                size: 3,
                sha256: "a".repeat(64),
                content_sha256: None,
            }),
            installer: None,
            visualizer_backdrops: None,
        }
    }

    #[test]
    fn a_replaced_package_cannot_remain_ready() {
        let root = crate::test_folder::TestFolder::new("mixjam-ready-update");
        let service = DownloadService::new(root.to_path_buf());
        let mut state = lock_state(&service.state);
        let mut manifest = release("999.0.0");
        record_manifest(&mut state, manifest.clone());
        state.ready_update = Some(ReadyUpdate {
            version: manifest.version.clone(),
            path: root.join("update.zip"),
            install_kind: InstallKind::Portable,
        });
        manifest.core_portable.as_mut().unwrap().sha256 = "b".repeat(64);
        record_manifest(&mut state, manifest);
        assert!(state.ready_update.is_none());
        drop(state);
    }

    #[test]
    fn a_changed_or_missing_archive_allows_a_fresh_download() {
        let root = crate::test_folder::TestFolder::new("mixjam-verify-handoff");
        let service = DownloadService::new(root.to_path_buf());
        let path = root.join("update.zip");
        record_manifest(&mut lock_state(&service.state), release("999.0.0"));
        for changed in [false, true] {
            if changed {
                std::fs::write(&path, b"bad").unwrap();
            }
            lock_state(&service.state).ready_update = Some(ReadyUpdate {
                version: "999.0.0".into(),
                path: path.clone(),
                install_kind: InstallKind::Portable,
            });
            assert!(service.launch_ready_update().is_err());
            assert!(service.snapshot().ready_update.is_none());
        }
    }

    #[test]
    fn transfers_require_a_settled_check_and_an_upgrade_for_the_app() {
        let root = crate::test_folder::TestFolder::new("mixjam-check-update");
        let service = DownloadService::new(root.to_path_buf());
        record_manifest(&mut lock_state(&service.state), release(crate::APP_VERSION));
        assert!(service.claim_app_update_transfer().is_err());
        lock_state(&service.state).check_state = UpdateCheckState::Checking;
        assert!(service.claim_backdrops_transfer().is_err());
    }
}
