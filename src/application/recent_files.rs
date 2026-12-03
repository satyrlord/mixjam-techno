//! The record of the songs opened or saved most recently, saved in `recent-files.json`.
use super::Session;
use crate::project_io;
use std::path::{Path, PathBuf};

impl Session {
    /// The `.mixjam` and `.mix` songs opened or saved most recently, newest first.
    pub fn recent_files(&self) -> &[PathBuf] {
        &self.recent_files
    }

    /// Forget every recorded song. The files themselves stay.
    pub fn clear_recent_files(&mut self) -> Result<(), String> {
        if self.settings_loaded {
            crate::project_io::clear_recent_files(&self.settings_root)?;
        }
        self.recent_files.clear();
        Ok(())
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
        if self.settings_loaded
            && let Ok(files) = crate::project_io::record_recent_file(&self.settings_root, &path)
        {
            self.recent_files = files;
        } else {
            project_io::add_recent_file(&mut self.recent_files, path);
        }
    }
}
