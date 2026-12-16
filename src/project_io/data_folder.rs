//! The application's data folder and the settings files it holds.
#[cfg(any(test, feature = "test-support"))]
use crate::test_folder::TestFolder;
use crate::{
    library::Library,
    products::{LibraryBinding, Product},
};
#[cfg(any(test, feature = "test-support"))]
use std::{cell::OnceCell, sync::Arc};
use std::{
    collections::HashSet,
    fs,
    io::Read,
    path::{Path, PathBuf},
};

#[cfg(any(test, feature = "test-support"))]
thread_local! {
    static TEST_DATA_ROOT: OnceCell<Arc<TestFolder>> = const { OnceCell::new() };
}

#[cfg(not(any(test, feature = "test-support")))]
pub fn data_root() -> PathBuf {
    std::env::var_os("MIXJAM_TECHNO_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(default_data_root)
}

#[cfg(not(any(test, feature = "test-support")))]
fn default_data_root() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(|p| PathBuf::from(p).join("MixJam Techno"))
        .unwrap_or_else(|| std::env::temp_dir().join("mixjam-techno"))
}

/// Tests never touch the user's data folder: their imports and settings go
/// to a folder of their own in the system temporary folder. The frontend
/// tests get the same folder through the `test-support` feature.
#[cfg(any(test, feature = "test-support"))]
pub fn data_root() -> PathBuf {
    test_data_root_handle().to_path_buf()
}

/// Keep the test data folder alive for an open worker.
#[cfg(any(test, feature = "test-support"))]
pub(crate) fn test_data_root_handle() -> Arc<TestFolder> {
    TEST_DATA_ROOT
        .with(|root| Arc::clone(root.get_or_init(|| Arc::new(TestFolder::new("mixjam-test-data")))))
}

/// Make a new open worker publish its imported audio in the caller's folder.
#[cfg(any(test, feature = "test-support"))]
pub(crate) fn inherit_test_data_root(root: Arc<TestFolder>) {
    TEST_DATA_ROOT.with(|slot| {
        assert!(
            slot.set(root).is_ok(),
            "The worker already has a test data root."
        );
    });
}

/// The library folders that the Sounds panel merges, in order, and the
/// fallback tempo of their scans. Stored in `sample-folder.json`.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct WaveFolderConfig {
    pub roots: Vec<PathBuf>,
    pub source_bpm: f64,
}

/// The largest `sample-folder.json`: room for dozens of folder paths. The file
/// is a setting, and the bound stops a file that is not one from being read.
const MAX_WAVE_CONFIG_BYTES: u64 = 16 * 1024;

/// `sample-folder.json` as written by every version: earlier versions wrote
/// one `root`, later ones a `roots` list.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredWaveConfig {
    root: Option<PathBuf>,
    roots: Option<Vec<PathBuf>>,
    source_bpm: f64,
}

pub fn load_wave_config() -> Result<Option<WaveFolderConfig>, String> {
    load_wave_config_in(&data_root())
}

fn open_if_present(path: &Path) -> Result<Option<fs::File>, std::io::Error> {
    match fs::File::open(path) {
        Ok(file) => Ok(Some(file)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// Read the library folders. A file with the earlier single `root` reads as
/// a list of that one folder; the next save writes the list.
pub fn load_wave_config_in(data_root: &Path) -> Result<Option<WaveFolderConfig>, String> {
    let path = data_root.join("sample-folder.json");
    let Some(file) = open_if_present(&path).map_err(|e| e.to_string())? else {
        return Ok(None);
    };
    read_wave_config(file).map(Some)
}

fn read_wave_config(file: fs::File) -> Result<WaveFolderConfig, String> {
    let mut bytes = Vec::new();
    file.take(MAX_WAVE_CONFIG_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_WAVE_CONFIG_BYTES {
        return Err("The sample folder settings exceed the size limit.".into());
    }
    let stored: StoredWaveConfig = serde_json::from_slice(&bytes)
        .map_err(|e| format!("Cannot read sample folder settings: {e}"))?;
    parse_wave_config(stored)
}

fn parse_wave_config(stored: StoredWaveConfig) -> Result<WaveFolderConfig, String> {
    let source_bpm = stored.source_bpm;
    let roots = stored.into_roots()?;
    if roots.iter().any(|root| !root.is_absolute()) || !source_bpm.is_finite() || source_bpm <= 0.0
    {
        return Err(
            "The sample folder settings need absolute paths and a positive source tempo.".into(),
        );
    }
    crate::library::check_library_folders(&roots)
        .map_err(|error| format!("Cannot use the sample folder settings: {error}"))?;
    Ok(WaveFolderConfig { roots, source_bpm })
}

impl StoredWaveConfig {
    fn into_roots(self) -> Result<Vec<PathBuf>, String> {
        match (self.root, self.roots) {
            (Some(root), None) => Ok(vec![root]),
            (None, Some(roots)) => Ok(roots),
            _ => Err("The sample folder settings need either one root or a list of roots.".into()),
        }
    }
}

/// The probe cache of earlier folder scans. A missing, oversized, or
/// unreadable cache is an empty one: scans then decode every file again.
pub fn load_scan_cache(data_root: &Path) -> crate::library::ScanCache {
    let path = data_root.join("wav-scan-cache.json");
    let Ok(file) = fs::File::open(path) else {
        return Default::default();
    };
    let mut bytes = Vec::new();
    // About 260 bytes an entry: room for every entry that the cache keeps.
    const LIMIT: u64 = 1024 * 1024 * 1024;
    if file.take(LIMIT + 1).read_to_end(&mut bytes).is_err() || bytes.len() as u64 > LIMIT {
        return Default::default();
    }
    serde_json::from_slice(&bytes).unwrap_or_default()
}

pub fn save_scan_cache(data_root: &Path, cache: &crate::library::ScanCache) -> Result<(), String> {
    let bytes = serde_json::to_vec(cache).map_err(|e| e.to_string())?;
    fs::create_dir_all(data_root).map_err(|e| e.to_string())?;
    crate::atomic_file::write(&data_root.join("wav-scan-cache.json"), &bytes)
}

/// Open library folders through the probe cache in `data_root`. The probes
/// of a failed or cancelled scan are kept for the next one; a cache that
/// cannot be written only costs the next scan time.
pub fn open_wav_folders_cached(
    data_root: &Path,
    roots: &[PathBuf],
    source_bpm: f64,
    progress: Option<&crate::library::ScanProgress>,
) -> Result<Library, String> {
    let mut cache = load_scan_cache(data_root);
    let result = Library::open_wav_folders_with(roots, source_bpm, progress, Some(&mut cache));
    if cache.has_changes() {
        let _ = save_scan_cache(data_root, &cache);
    }
    result
}

/// Save the library folders, in order. A folder that exists is saved as its
/// canonical path; one that is unavailable now keeps its absolute path.
pub fn save_wave_config_in(
    data_root: &Path,
    roots: &[PathBuf],
    source_bpm: f64,
) -> Result<(), String> {
    stage_wave_config(data_root, roots, source_bpm)?.publish()
}

pub(crate) fn stage_wave_config(
    data_root: &Path,
    roots: &[PathBuf],
    source_bpm: f64,
) -> Result<crate::atomic_file::StagedFile, String> {
    let bytes = wave_config_bytes(roots, source_bpm)?;
    fs::create_dir_all(data_root).map_err(|e| e.to_string())?;
    crate::atomic_file::StagedFile::prepare(data_root.join("sample-folder.json"), &bytes)
}

pub(crate) fn wave_config_matches(data_root: &Path, roots: &[PathBuf], source_bpm: f64) -> bool {
    let Ok(roots) = canonical_wave_roots(roots) else {
        return false;
    };
    load_wave_config_in(data_root)
        .is_ok_and(|saved| saved.is_some_and(|s| s.roots == roots && s.source_bpm == source_bpm))
}

fn wave_config_bytes(roots: &[PathBuf], source_bpm: f64) -> Result<Vec<u8>, String> {
    if !source_bpm.is_finite() || source_bpm <= 0.0 {
        return Err("The source tempo must be finite and positive.".into());
    }
    let roots = canonical_wave_roots(roots)?;
    let bytes = serde_json::to_vec_pretty(&WaveFolderConfig { roots, source_bpm })
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_WAVE_CONFIG_BYTES {
        return Err("The sample folder settings exceed the size limit.".into());
    }
    Ok(bytes)
}

fn canonical_wave_roots(roots: &[PathBuf]) -> Result<Vec<PathBuf>, String> {
    crate::library::check_library_folders(roots)?;
    let roots = roots
        .iter()
        .map(|root| {
            fs::canonicalize(root)
                .or_else(|_| std::path::absolute(root))
                .map_err(|error| error.to_string())
        })
        .collect::<Result<Vec<_>, _>>()?;
    crate::library::check_library_folders(&roots)?;
    Ok(roots)
}

/// The folder of the song last chosen in a file dialog, while that folder exists.
pub fn load_song_folder(data_root: &Path) -> Option<PathBuf> {
    let file = fs::File::open(data_root.join("song-folder.json")).ok()?;
    let mut bytes = Vec::new();
    // One folder path: a settings file that is longer is not one.
    file.take(1024 * 1024).read_to_end(&mut bytes).ok()?;
    let folder: PathBuf = serde_json::from_slice(&bytes).ok()?;
    folder.is_dir().then_some(folder)
}

pub fn save_song_folder(data_root: &Path, folder: &Path) -> Result<(), String> {
    fs::create_dir_all(data_root).map_err(|e| e.to_string())?;
    let bytes = serde_json::to_vec(folder).map_err(|e| e.to_string())?;
    crate::atomic_file::write(&data_root.join("song-folder.json"), &bytes)
}

/// The most songs that the recent files record keeps.
pub const RECENT_FILES_LIMIT: usize = 10;
const MAX_RECENT_FILES_BYTES: u64 = 1024 * 1024;
const RECENT_FILES_LOCK: &str = "recent-files.lock";

/// The songs opened or saved most recently, newest first. A missing, oversized, or
/// unreadable record is an empty one.
pub fn load_recent_files(data_root: &Path) -> Vec<PathBuf> {
    let Ok(file) = fs::File::open(data_root.join("recent-files.json")) else {
        return Vec::new();
    };
    let mut bytes = Vec::new();
    // A settings file that exceeds the bound is not one, even when its first
    // MiB happens to contain a complete JSON value.
    if file
        .take(MAX_RECENT_FILES_BYTES + 1)
        .read_to_end(&mut bytes)
        .is_err()
        || bytes.len() as u64 > MAX_RECENT_FILES_BYTES
    {
        return Vec::new();
    }
    let files: Vec<PathBuf> = serde_json::from_slice(&bytes).unwrap_or_default();
    sanitize_recent_files(files)
}

/// Path comparison treats both Windows separators and verbatim prefixes alike.
/// Fold case too, without accessing a drive that might no longer be connected.
fn recent_file_key(path: &Path) -> PathBuf {
    let folded = path.to_string_lossy().to_lowercase();
    if let Some(unc) = folded.strip_prefix(r"\\?\unc\") {
        PathBuf::from(format!(r"\\{unc}"))
    } else if let Some(disk) = folded
        .strip_prefix(r"\\?\")
        .filter(|rest| rest.as_bytes().get(1) == Some(&b':'))
    {
        PathBuf::from(disk)
    } else {
        PathBuf::from(folded)
    }
}

/// Whether two recent-song paths refer to the same file spelling without disk I/O.
pub fn same_recent_file(a: &Path, b: &Path) -> bool {
    recent_file_key(a) == recent_file_key(b)
}

fn sanitize_recent_files(files: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut seen = HashSet::new();
    files
        .into_iter()
        .filter(|path| is_recent_file_path(path))
        .filter(|path| seen.insert(recent_file_key(path)))
        .take(RECENT_FILES_LIMIT)
        .collect()
}

pub(crate) fn is_recent_file_path(path: &Path) -> bool {
    path.is_absolute()
        && path.extension().is_some_and(|extension| {
            extension.eq_ignore_ascii_case("mixjam") || extension.eq_ignore_ascii_case("mix")
        })
}

pub(crate) fn remove_recent_file(files: &mut Vec<PathBuf>, path: &Path) {
    let key = recent_file_key(path);
    files.retain(|other| recent_file_key(other) != key);
}

pub(crate) fn add_recent_file(files: &mut Vec<PathBuf>, path: PathBuf) {
    remove_recent_file(files, &path);
    files.insert(0, path);
    files.truncate(RECENT_FILES_LIMIT);
}

/// Merge one change with other windows' updates under the same lock.
pub(crate) fn update_recent_files(
    data_root: &Path,
    change: impl FnOnce(&mut Vec<PathBuf>),
) -> Result<Vec<PathBuf>, String> {
    let _lock = lock_recent_files(data_root)?;
    let mut files = load_recent_files(data_root);
    change(&mut files);
    write_recent_files(data_root, &files)?;
    Ok(files)
}

fn lock_recent_files(data_root: &Path) -> Result<fs::File, String> {
    fs::create_dir_all(data_root).map_err(|e| e.to_string())?;
    let file = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(data_root.join(RECENT_FILES_LOCK))
        .map_err(crate::atomic_file::error_text)?;
    file.lock().map_err(crate::atomic_file::error_text)?;
    Ok(file)
}

fn write_recent_files(data_root: &Path, files: &[PathBuf]) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(files).map_err(|e| e.to_string())?;
    crate::atomic_file::write(&data_root.join("recent-files.json"), &bytes)
}

/// Whether the arrangement shows section bookmarks. They show until the user
/// hides them; an unreadable setting shows them.
pub fn load_section_bookmarks(data_root: &Path) -> bool {
    let Ok(file) = fs::File::open(data_root.join("section-bookmarks.json")) else {
        return true;
    };
    let mut bytes = Vec::new();
    if file.take(1024).read_to_end(&mut bytes).is_err() {
        return true;
    }
    serde_json::from_slice(&bytes).unwrap_or(true)
}

/// The setting's earlier file, which only the migration test still writes.
#[cfg(test)]
pub(crate) fn save_section_bookmarks(data_root: &Path, visible: bool) -> Result<(), String> {
    fs::create_dir_all(data_root).map_err(|e| e.to_string())?;
    let bytes = serde_json::to_vec(&visible).map_err(|e| e.to_string())?;
    crate::atomic_file::write(&data_root.join("section-bookmarks.json"), &bytes)
}

/// An optional folder of extracted WAVs with a `metadata.json`: `samples`
/// beside the executable, or the folder that `MIXJAM_TECHNO_REFERENCE_SAMPLES`
/// names. A provider registers without it.
pub fn reference_samples_root() -> PathBuf {
    let beside = std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(|parent| parent.join("samples")))
        .unwrap_or_default();
    [
        Some(beside.clone()),
        std::env::var_os("MIXJAM_TECHNO_REFERENCE_SAMPLES").map(PathBuf::from),
    ]
    .into_iter()
    .flatten()
    .find(|path| path.join("metadata.json").is_file())
    .unwrap_or(beside)
}

pub fn load_library_config(data_root: &Path) -> Result<Vec<LibraryBinding>, String> {
    // A few hundred bytes a library: a file past a megabyte is not the settings.
    const LIMIT: u64 = 1024 * 1024;
    let file = match fs::File::open(data_root.join("libraries.json")) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(format!("Cannot read the library settings: {error}")),
    };
    let mut bytes = Vec::new();
    file.take(LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| format!("Cannot read the library settings: {error}"))?;
    if bytes.len() as u64 > LIMIT {
        return Err("The library settings exceed the 1 MiB limit.".into());
    }
    let bindings: Vec<LibraryBinding> = serde_json::from_slice(&bytes)
        .map_err(|e| format!("Cannot read the library settings: {e}"))?;
    validate_library_config(&bindings)?;
    Ok(bindings)
}

fn validate_library_config(bindings: &[LibraryBinding]) -> Result<(), String> {
    let mut products = HashSet::new();
    if bindings.len() > Product::ALL.len()
        || bindings
            .iter()
            .any(|b| !products.insert(b.product) || !b.root.is_absolute())
    {
        return Err("Library settings require distinct products and absolute folder paths.".into());
    }
    Ok(())
}

pub fn save_library_config(data_root: &Path, bindings: &[LibraryBinding]) -> Result<(), String> {
    validate_library_config(bindings)?;
    fs::create_dir_all(data_root).map_err(|e| e.to_string())?;
    let bytes = serde_json::to_vec_pretty(bindings).map_err(|e| e.to_string())?;
    crate::atomic_file::write(&data_root.join("libraries.json"), &bytes)
}

#[cfg(test)]
mod isolation_tests {
    use super::*;

    #[test]
    fn test_data_roots_belong_to_their_threads() {
        let own = data_root();
        let other = std::thread::spawn(|| {
            let path = data_root();
            fs::write(path.join("fixture"), b"private").unwrap();
            path
        })
        .join()
        .unwrap();
        assert_ne!(own, other);
        assert!(!other.exists());
        assert_eq!(own, data_root());
    }
}
