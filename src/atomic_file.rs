//! Replace a file only after its complete new content is on disk.
//!
//! Every writer stages a uniquely named sibling file. Replacements rename it
//! over the destination; new files publish it only if the path is free.
//! A single-file publication is atomic. A batch keeps backups
//! until every replacement succeeds and attempts rollback on an error. A
//! process interruption, or a backup that cannot be removed after a
//! successful batch, can leave batch backups for manual recovery.
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

/// A file error as a sentence for a message: plain words for the common
/// cases, and never the OS error code.
pub(crate) fn error_text(error: std::io::Error) -> String {
    match error.kind() {
        std::io::ErrorKind::NotFound => "The file or its folder does not exist.".into(),
        std::io::ErrorKind::PermissionDenied => "Access to the file is denied.".into(),
        _ => {
            let text = error.to_string();
            let text = text.split(" (os error").next().unwrap_or(&text);
            format!("{}.", text.trim_end_matches('.'))
        }
    }
}

pub(crate) fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    write_with(path, |file| file.write_all(bytes).map_err(error_text))
}

/// A background writer can stage a setting and let the owner publish it
/// only after it accepts the matching result.
pub(crate) struct StagedFile {
    path: PathBuf,
    temporary: PathBuf,
}

impl StagedFile {
    pub(crate) fn prepare(path: PathBuf, bytes: &[u8]) -> Result<Self, String> {
        check_destinations(std::slice::from_ref(&path))?;
        let (temporary, mut file) = sibling(&path, "tmp")?;
        let staged = Self { path, temporary };
        let result = file.write_all(bytes).and_then(|_| file.sync_all());
        drop(file);
        result.map_err(error_text)?;
        Ok(staged)
    }

    pub(crate) fn publish(self) -> Result<(), String> {
        fs::rename(&self.temporary, &self.path).map_err(error_text)
    }
}

impl Drop for StagedFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.temporary);
    }
}

/// Publish a complete new file without replacing an existing destination.
pub(crate) fn write_new(path: &Path, bytes: &[u8]) -> Result<(), String> {
    check_destinations(&[path.to_path_buf()])?;
    let (stage, mut file) = sibling(path, "tmp")?;
    let result = file.write_all(bytes).and_then(|()| file.sync_all());
    drop(file);
    let result = result
        .map_err(error_text)
        .and_then(|()| publish_new(&stage, path));
    let _ = fs::remove_file(stage);
    result
}

#[cfg(windows)]
fn valid_leaf_name(name: &std::ffi::OsStr) -> Result<(), String> {
    let text = name.to_string_lossy();
    if text.is_empty() || text.ends_with(['.', ' ']) || crate::safe_path::is_device_name(&text) {
        return Err("Select a valid file name.".into());
    }
    Ok(())
}

#[cfg(not(windows))]
fn valid_leaf_name(name: &std::ffi::OsStr) -> Result<(), String> {
    if name.is_empty() {
        return Err("Select a valid file name.".into());
    }
    Ok(())
}

fn canonical_parent_join(file: &Path) -> Result<PathBuf, String> {
    let name = file.file_name().ok_or("Select a file name.")?;
    valid_leaf_name(name)?;
    let parent = file
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::canonicalize(parent)
        .map(|dir| dir.join(name))
        .map_err(error_text)
}

#[cfg(windows)]
pub(crate) fn publish_new(stage: &Path, path: &Path) -> Result<(), String> {
    use windows::{Win32::Storage::FileSystem::MoveFileW, core::HSTRING};
    // Rust's filesystem functions handle long paths. MoveFileW needs the
    // absolute verbatim paths from the canonical parents. Keep the final
    // names so the call does not follow an existing destination link.
    let stage = canonical_parent_join(stage)?;
    let path = canonical_parent_join(path)?;
    // MoveFileW fails if the destination exists, including one created after staging.
    // SAFETY: Both `HSTRING` arguments are valid, null-terminated UTF-16 strings
    // built from canonical paths and live for the duration of the Win32 call.
    unsafe {
        MoveFileW(
            &HSTRING::from(stage.as_path()),
            &HSTRING::from(path.as_path()),
        )
    }
    .map_err(|error| error_text(std::io::Error::from(error)))
}

#[cfg(not(windows))]
pub(crate) fn publish_new(stage: &Path, path: &Path) -> Result<(), String> {
    fs::hard_link(stage, path).map_err(error_text)
}

/// Stage the file through `fill`, then replace `path` with it.
pub(crate) fn write_with(
    path: &Path,
    fill: impl FnOnce(&mut fs::File) -> Result<(), String>,
) -> Result<(), String> {
    write_many(&[path.to_path_buf()], |files| fill(&mut files[0]))
}

/// Stage one file for each path through `fill`, then replace each path with
/// its file. Until every file is complete, no destination changes.
pub(crate) fn write_many(
    paths: &[PathBuf],
    fill: impl FnOnce(&mut [fs::File]) -> Result<(), String>,
) -> Result<(), String> {
    write_many_checked(paths, fill, |_| Ok(()))
}

/// Inspect the complete staged files before publishing any of them.
pub(crate) fn write_many_checked<T>(
    paths: &[PathBuf],
    fill: impl FnOnce(&mut [fs::File]) -> Result<(), String>,
    check: impl FnOnce(&[PathBuf]) -> Result<T, String>,
) -> Result<T, String> {
    check_destinations(paths)?;
    let mut staged = Vec::with_capacity(paths.len());
    let result = fill_stages(paths, &mut staged, fill).and_then(|()| {
        let checked = check(&staged)?;
        commit_staged(paths, &staged)?;
        Ok(checked)
    });
    if result.is_err() {
        for stage in &staged {
            let _ = fs::remove_file(stage);
        }
    }
    result
}

fn fill_stages(
    paths: &[PathBuf],
    staged: &mut Vec<PathBuf>,
    fill: impl FnOnce(&mut [fs::File]) -> Result<(), String>,
) -> Result<(), String> {
    let mut files = Vec::with_capacity(paths.len());
    for path in paths {
        let (stage, file) = sibling(path, "tmp")?;
        staged.push(stage);
        files.push(file);
    }
    fill(&mut files)?;
    files
        .iter()
        .try_for_each(|file| file.sync_all().map_err(error_text))
}

/// The characters of the destination name kept in a sibling name. A sibling
/// adds about 45 characters, so a destination name that is valid on its own
/// must stay valid with them.
const SIBLING_NAME_CHARS: usize = 24;

/// Reserve a sibling name before using it, including backup names: a new,
/// hidden file beside `path` that no other writer in any process can take.
pub(crate) fn sibling(path: &Path, extension: &str) -> Result<(PathBuf, fs::File), String> {
    static WRITES: AtomicU64 = AtomicU64::new(0);
    let name = path.file_name().ok_or("Select a file name.")?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    let prefix: String = name
        .to_string_lossy()
        .chars()
        .take(SIBLING_NAME_CHARS)
        .collect();
    let sibling = path.with_file_name(format!(
        ".{prefix}.{}-{stamp}-{}.{extension}",
        std::process::id(),
        WRITES.fetch_add(1, Ordering::Relaxed)
    ));
    let file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&sibling)
        .map_err(error_text)?;
    Ok((sibling, file))
}

/// Reject aliases and non-file destinations before any rendering or writes.
fn check_destinations(paths: &[PathBuf]) -> Result<(), String> {
    let mut seen = std::collections::HashSet::new();
    for path in paths {
        let canonical = destination_path(path)?;
        #[cfg(windows)]
        let canonical = canonical.to_string_lossy().to_lowercase();
        if !seen.insert(canonical) {
            return Err(format!(
                "The destination {} occurs more than once.",
                path.display()
            ));
        }
    }
    Ok(())
}

/// The final path of an existing file or of a new file in an existing folder.
pub(crate) fn destination_path(path: &Path) -> Result<PathBuf, String> {
    let name = path.file_name().ok_or("Select a file name.")?;
    valid_leaf_name(name)?;
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_file() => return fs::canonicalize(path).map_err(error_text),
        Ok(_) => return Err(format!("{} is not a regular file.", path.display())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error_text(error)),
    }
    canonical_parent_join(path)
}

/// Commit a completed batch. Backups remain recoverable if rollback fails.
fn commit_staged(paths: &[PathBuf], staged: &[PathBuf]) -> Result<(), String> {
    if paths.len() == 1 {
        return fs::rename(&staged[0], &paths[0]).map_err(error_text);
    }
    let mut backups = vec![None; paths.len()];
    let mut committed = 0;
    let result = (|| {
        for (index, path) in paths.iter().enumerate() {
            backups[index] = back_up_existing(path)?;
        }
        for (stage, path) in staged.iter().zip(paths) {
            fs::rename(stage, path).map_err(error_text)?;
            committed += 1;
        }
        Ok(())
    })();
    if let Err(error) = result {
        let mut errors = vec![error];
        errors.extend(restore_originals(paths, &backups, committed));
        return Err(errors.join(" "));
    }
    // Every file is in place, so the write succeeded. A backup that cannot
    // be removed stays as a hidden sibling file.
    for backup in backups.into_iter().flatten() {
        let _ = fs::remove_file(&backup);
    }
    Ok(())
}

fn back_up_existing(path: &Path) -> Result<Option<PathBuf>, String> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_file() => {
            let (backup, reservation) = sibling(path, "bak")?;
            drop(reservation);
            if let Err(error) = fs::rename(path, &backup) {
                let _ = fs::remove_file(&backup);
                return Err(error_text(error));
            }
            Ok(Some(backup))
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Ok(_) => Err(format!("{} is not a regular file.", path.display())),
        Err(error) => Err(error_text(error)),
    }
}

fn restore_originals(
    paths: &[PathBuf],
    backups: &[Option<PathBuf>],
    committed: usize,
) -> Vec<String> {
    let mut errors = Vec::new();
    for (index, (path, backup)) in paths.iter().zip(backups).enumerate().rev() {
        if let Some(backup) = backup {
            if let Err(error) = fs::rename(backup, path) {
                errors.push(format!(
                    "Cannot restore {}: {} The original file remains at {}.",
                    path.display(),
                    error_text(error),
                    backup.display()
                ));
            }
        } else if index < committed
            && let Err(error) = fs::remove_file(path)
        {
            errors.push(format!(
                "Cannot remove the new file {}: {}",
                path.display(),
                error_text(error)
            ));
        }
    }
    errors
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_folder::TestFolder;

    #[test]
    fn typed_file_error_reasons_use_plain_sentences_without_os_codes() {
        use std::io::{Error, ErrorKind};

        assert_eq!(
            error_text(Error::from(ErrorKind::NotFound)),
            "The file or its folder does not exist."
        );
        assert_eq!(
            error_text(Error::from(ErrorKind::PermissionDenied)),
            "Access to the file is denied."
        );
        assert_eq!(
            error_text(Error::other("The device is unavailable. (os error 31)")),
            "The device is unavailable."
        );
        assert_eq!(
            error_text(Error::other("The device is unavailable")),
            "The device is unavailable."
        );
        assert!(!error_text(Error::from_raw_os_error(32)).contains("(os error"));
    }

    fn folder(name: &str) -> TestFolder {
        TestFolder::new(&format!("mixjam-atomic-{name}"))
    }

    #[test]
    fn a_failed_write_keeps_the_destination_and_leaves_no_staging_file() {
        let folder = folder("failed");
        let path = folder.join("song.json");
        fs::write(&path, b"saved").unwrap();
        assert!(
            write_with(&path, |file| {
                file.write_all(b"partial").unwrap();
                Err("The disk is full.".into())
            })
            .is_err()
        );
        assert_eq!(fs::read(&path).unwrap(), b"saved");
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);
    }

    #[test]
    fn a_long_destination_name_is_written_and_replaced() {
        let folder = folder("long-name");
        let path = folder.join(format!("{}.json", "n".repeat(240)));
        write(&path, b"old").unwrap();
        write(&path, b"new").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"new");
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);
    }

    #[cfg(windows)]
    #[test]
    fn a_new_file_can_be_published_at_a_long_path() {
        let folder = folder("long-new-path");
        let parent = folder.join("n".repeat(220));
        fs::create_dir(&parent).unwrap();
        let path = parent.join("new-song.json");
        assert!(path.as_os_str().len() > 260);
        write_new(&path, b"saved").unwrap();
        assert!(write_new(&path, b"replacement").is_err());
        assert_eq!(fs::read(&path).unwrap(), b"saved");
        assert_eq!(fs::read_dir(&parent).unwrap().count(), 1);

        let canonical_dir = fs::canonicalize(&parent).unwrap();
        let verbatim = canonical_dir.join("verbatim-song.json");
        write_new(&verbatim, b"verbatim").unwrap();
        assert_eq!(fs::read(&verbatim).unwrap(), b"verbatim");
        assert!(write_new(&canonical_dir.join("trailing."), b"bad").is_err());
        assert!(write_new(&canonical_dir.join("trailing "), b"bad").is_err());
    }

    #[test]
    fn a_write_replaces_the_destination_beside_unrelated_staging_files() {
        let folder = folder("replaced");
        let path = folder.join("song.json");
        let stale = folder.join(format!(".song.json.{}.tmp", std::process::id()));
        fs::write(&path, b"old").unwrap();
        fs::write(&stale, b"left by a killed process").unwrap();
        write(&path, b"new").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"new");
        assert_eq!(fs::read(&stale).unwrap(), b"left by a killed process");
    }

    #[test]
    fn concurrent_new_writes_publish_one_complete_file_without_replacement() {
        let folder = folder("new-race");
        let path = folder.join("review.json");
        let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
        let writes: Vec<_> = [b"first".as_slice(), b"second".as_slice()]
            .into_iter()
            .map(|bytes| {
                let path = path.clone();
                let barrier = barrier.clone();
                std::thread::spawn(move || {
                    barrier.wait();
                    (write_new(&path, bytes), bytes)
                })
            })
            .collect();
        let results: Vec<_> = writes
            .into_iter()
            .map(|thread| thread.join().unwrap())
            .collect();
        assert_eq!(
            results.iter().filter(|(result, _)| result.is_ok()).count(),
            1
        );
        let winner = results.iter().find(|(result, _)| result.is_ok()).unwrap().1;
        assert_eq!(fs::read(&path).unwrap(), winner);
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);
    }

    #[test]
    fn a_failed_batch_keeps_every_original_destination() {
        let folder = folder("failed-batch");
        let paths = [folder.join("first.wav"), folder.join("second.wav")];
        fs::write(&paths[0], b"original").unwrap();
        fs::create_dir(&paths[1]).unwrap();
        assert!(
            write_many(&paths, |files| {
                for file in files {
                    file.write_all(b"replacement").unwrap();
                }
                Ok(())
            })
            .is_err()
        );
        assert_eq!(fs::read(&paths[0]).unwrap(), b"original");
        assert!(paths[1].is_dir());
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 2);
    }

    #[test]
    fn duplicate_batch_destinations_are_rejected_before_fill() {
        let folder = folder("duplicate-batch");
        let path = folder.join("song.wav");
        fs::write(&path, b"original").unwrap();
        let alias = folder.join(".").join("song.wav");
        let error = write_many(&[path.clone(), alias], |_| {
            panic!("Invalid batch reached fill")
        })
        .unwrap_err();
        assert!(error.contains("more than once"), "{error}");
        assert_eq!(fs::read(path).unwrap(), b"original");
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);
    }

    #[test]
    fn a_commit_failure_restores_replaced_files_and_removes_new_files() {
        let folder = folder("rollback");
        let paths = [
            folder.join("old.wav"),
            folder.join("new.wav"),
            folder.join("last.wav"),
        ];
        fs::write(&paths[0], b"first original").unwrap();
        fs::write(&paths[2], b"last original").unwrap();
        let stages = [
            folder.join("stage1"),
            folder.join("stage2"),
            folder.join("absent-stage"),
        ];
        fs::write(&stages[0], b"first replacement").unwrap();
        fs::write(&stages[1], b"new file").unwrap();
        // The missing final stage forces failure after two successful commits.
        assert!(commit_staged(&paths, &stages).is_err());
        assert_eq!(fs::read(&paths[0]).unwrap(), b"first original");
        assert!(!paths[1].exists());
        assert_eq!(fs::read(&paths[2]).unwrap(), b"last original");
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 2);
    }

    #[test]
    fn failed_rollback_retains_the_original_and_reports_its_backup_path() {
        let folder = folder("rollback-recovery");
        let path = folder.join("song.wav");
        let backup = folder.join("saved.bak");
        fs::write(&backup, b"original").unwrap();
        // A destination replaced by a directory cannot receive the saved file.
        fs::create_dir(&path).unwrap();
        let errors = restore_originals(std::slice::from_ref(&path), &[Some(backup.clone())], 1);
        assert_eq!(errors.len(), 1);
        assert!(errors[0].contains(&backup.display().to_string()));
        assert_eq!(fs::read(backup).unwrap(), b"original");
        assert!(path.is_dir());
    }
}
