//! The record of the songs opened or saved most recently, saved in `recent-files.json`.
use super::Session;
use crate::project_io;
use std::path::{Path, PathBuf};

impl Session {
    /// The `.mixjam` and `.mix` songs opened, added or saved most recently, newest first.
    pub fn recent_files(&self) -> &[PathBuf] {
        &self.recent_files
    }

    fn update_recent(&mut self, change: impl FnOnce(&mut Vec<PathBuf>)) -> Result<(), String> {
        if self.settings_loaded {
            self.recent_files = project_io::update_recent_files(&self.settings_root, change)?;
        } else {
            change(&mut self.recent_files);
        }
        Ok(())
    }

    /// Add a selection in picker order without opening a song or changing playback.
    pub fn add_recent_files(&mut self, paths: &[PathBuf]) -> Result<(), String> {
        if paths.len() > project_io::RECENT_FILES_LIMIT {
            return Err(format!(
                "Select up to {} songs at a time.",
                project_io::RECENT_FILES_LIMIT
            ));
        }
        for path in paths {
            if !project_io::is_recent_file_path(path) || !path.is_file() {
                return Err("Select existing .mix or .mixjam files.".into());
            }
        }
        self.update_recent(|files| {
            for path in paths.iter().rev() {
                project_io::add_recent_file(files, path.clone());
            }
        })
    }

    /// Forget one entry. The song and any active playback stay open.
    pub fn remove_recent_file(&mut self, path: &Path) -> Result<(), String> {
        self.update_recent(|files| project_io::remove_recent_file(files, path))
    }

    /// Forget every recorded song. The files themselves stay.
    pub fn clear_recent_files(&mut self) -> Result<(), String> {
        self.update_recent(Vec::clear)
    }

    /// Put back a record that Remove or Clear changed. Songs recorded since
    /// then stay on top, and the record keeps its usual limit.
    pub fn restore_recent_files(&mut self, earlier: &[PathBuf]) -> Result<(), String> {
        self.update_recent(|files| {
            files.retain(|path| {
                !earlier
                    .iter()
                    .any(|item| project_io::same_recent_file(item, path))
            });
            for path in earlier {
                if !files
                    .iter()
                    .any(|item| project_io::same_recent_file(item, path))
                {
                    files.push(path.clone());
                }
            }
            files.truncate(project_io::RECENT_FILES_LIMIT);
        })
    }

    /// Put an opened or saved song at the top of the record. A failed write only
    /// loses the record for later sessions.
    pub(super) fn record_recent_file(&mut self, path: &Path) {
        // An absolute path still opens after the working folder changes.
        let Ok(path) = std::path::absolute(path) else {
            return;
        };
        if !project_io::is_recent_file_path(&path) {
            return;
        }
        if self
            .update_recent(|files| project_io::add_recent_file(files, path.clone()))
            .is_err()
        {
            project_io::add_recent_file(&mut self.recent_files, path);
        }
    }
}
