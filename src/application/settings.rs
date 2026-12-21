//! Application options, the workspace layout, and the folders that a session remembers.
use super::Session;
use crate::audio::Player;
use std::path::{Path, PathBuf};

impl Session {
    /// Keep settings and the scan cache in `root` instead of the user's data folder.
    #[cfg(any(test, feature = "test-support"))]
    #[doc(hidden)]
    pub fn with_settings_root(mut self, root: PathBuf) -> Self {
        self.settings_root = root;
        self.load_options();
        self
    }
    /// Give UI tests a theme without an options file. `draw` adopts the
    /// session's theme, so a fixture must carry the theme it paints.
    #[cfg(any(test, feature = "test-support"))]
    #[doc(hidden)]
    pub fn set_theme_fixture(&mut self, theme: crate::options::Theme) {
        self.options.theme = theme;
    }
    /// Where a song file dialog starts: the folder of the song last chosen in one.
    pub fn song_folder(&self) -> Option<PathBuf> {
        if self.options.song_folder_mode == crate::options::SongFolderMode::Fixed
            && let Some(folder) = self
                .options
                .fixed_song_folder
                .as_ref()
                .filter(|p| p.is_dir())
        {
            return Some(folder.clone());
        }
        crate::project_io::load_song_folder(&self.settings_root)
    }

    pub fn song_folder_warning(&self) -> Option<String> {
        if self.options.song_folder_mode == crate::options::SongFolderMode::Fixed
            && let Some(folder) = &self.options.fixed_song_folder
            && !folder.is_dir()
        {
            return Some(format!(
                "The fixed song folder {} is unavailable. Song dialogs use the last used folder.",
                folder.display()
            ));
        }
        None
    }
    /// Start later song file dialogs in the folder of `song`. A failed write
    /// only loses that convenience.
    pub fn remember_song_folder(&self, song: &Path) {
        if let Some(folder) = song.parent().filter(|folder| folder.is_dir()) {
            let _ = crate::project_io::save_song_folder(&self.settings_root, folder);
        }
    }
    /// Whether the user wants section bookmarks shown on the arrangement.
    pub fn section_bookmarks_setting(&self) -> bool {
        self.options.show_section_bookmarks
    }
    /// Show or hide section bookmarks, and keep the choice for later sessions.
    /// A failed write only loses that convenience. An invalid or newer
    /// options file stays as it is, and the choice lasts for this session.
    pub fn remember_section_bookmarks(&mut self, visible: bool) -> Result<(), String> {
        if visible == self.options.show_section_bookmarks {
            return Ok(());
        }
        let saved = if self.options_invalid || self.options_future {
            Ok(())
        } else {
            let mut options = self.options.clone();
            options.show_section_bookmarks = visible;
            match self.apply_options(options, self.options_revision, false) {
                Ok(_) => return Ok(()),
                Err(error) => Err(error),
            }
        };
        self.options.show_section_bookmarks = visible;
        self.options_revision = self.options_revision.wrapping_add(1);
        saved
    }

    pub fn layout(&self) -> crate::options::WorkspaceLayout {
        self.layout
    }

    /// Apply the starting module when entering the Editor. Only an explicit
    /// layout change needs to persist the resulting panel choices.
    pub fn set_starting_layout(&mut self, layout: crate::options::WorkspaceLayout) {
        self.layout = layout;
    }
    /// Adopt the layout at once; a failed write only loses it for later sessions.
    pub fn set_layout(&mut self, layout: crate::options::WorkspaceLayout) -> Result<(), String> {
        if layout == self.layout {
            return Ok(());
        }
        self.layout = layout;
        if self.settings_loaded {
            crate::options::save_layout(&self.settings_root, layout)?;
        }
        Ok(())
    }

    pub(super) fn load_options(&mut self) {
        self.layout = crate::options::load_layout(&self.settings_root);
        self.recent_files = crate::project_io::load_recent_files(&self.settings_root);
        self.settings_loaded = true;
        let loaded = crate::options::load(&self.settings_root);
        self.options = loaded.values;
        self.options_error = loaded.error;
        self.options_invalid = loaded.invalid;
        self.options_future = loaded.future;
        if let Some(error) = self.options_error.clone() {
            self.error(error);
        }
        self.set_visualizer_config(self.options.visualizer.analyzer_config());
    }

    pub fn options(&self) -> &crate::options::AppOptions {
        &self.options
    }
    pub fn options_revision(&self) -> u64 {
        self.options_revision
    }
    pub fn options_error(&self) -> Option<&str> {
        self.options_error.as_deref()
    }
    /// The loaded options file was invalid; a restored draft may replace it.
    pub fn options_invalid(&self) -> bool {
        self.options_invalid
    }

    pub fn audio_options_blocked_reason(&self) -> Option<&'static str> {
        (self.wants_playback
            || self.playing_mix()
            || self.is_previewing()
            || self.player.as_ref().is_some_and(Player::is_auditioning)
            || self.is_recording())
        .then_some("Stop playback, previews, and recording to apply audio options.")
    }

    pub fn buffer_status(&self) -> String {
        self.player.as_ref().map_or_else(
            || {
                "Audio output is unavailable. Buffer capacity and callback period are unavailable."
                    .into()
            },
            Player::output_status,
        )
    }

    pub fn buffer_target_error(
        &self,
        target: crate::options::PlaybackBufferTarget,
    ) -> Option<String> {
        self.player
            .as_ref()
            .and_then(|player| player.buffer_target_error(target))
    }

    /// Validate and prepare first. Publish the file before adopting active values.
    /// A no-op neither writes settings nor invalidates playback preparation.
    pub fn apply_options(
        &mut self,
        mut draft: crate::options::AppOptions,
        expected_revision: u64,
        restore_invalid: bool,
    ) -> Result<bool, String> {
        // The Options window owns the Visualizer page's settings; the
        // Visualizer window owns the rest, which can change while a draft is
        // open. The Updates page owns `check_updates_on_startup` immediately.
        draft.visualizer = self
            .options
            .visualizer
            .with_page_settings(&draft.visualizer);
        draft.check_updates_on_startup = self.options.check_updates_on_startup;
        if !self.validate_options_draft(&draft, expected_revision, restore_invalid)? {
            return Ok(false);
        }
        let replacement = self.prepare_buffer_replacement(&draft)?;
        crate::options::save(&self.settings_root, &draft)?;
        self.commit_options(draft, replacement);
        Ok(true)
    }

    fn prepare_buffer_replacement(
        &self,
        draft: &crate::options::AppOptions,
    ) -> Result<Option<crate::audio::PlaybackOutput>, String> {
        if self.options.playback_buffer_target == draft.playback_buffer_target {
            return Ok(None);
        }
        let player = self
            .player
            .as_ref()
            .ok_or("Audio output is unavailable. The buffer target was not changed.")?;
        player
            .prepare_output(draft.playback_buffer_target)
            .map(Some)
    }

    fn commit_options(
        &mut self,
        draft: crate::options::AppOptions,
        replacement: Option<crate::audio::PlaybackOutput>,
    ) {
        let quality_changed = self.options.playback_quality() != draft.playback_quality();
        self.options = draft;
        self.options_revision = self.options_revision.wrapping_add(1);
        self.options_error = None;
        self.options_invalid = false;
        if let Some(player) = &mut self.player {
            if let Some(output) = replacement {
                player.adopt_output(output);
            }
            player.set_preview_gain(self.options.preview_gain());
        }
        self.sync_visualizer_transport();
        self.set_visualizer_config(self.options.visualizer.analyzer_config());
        self.set_visualizer_reduced_rate(
            self.options.meter_display_rate == crate::options::MeterDisplayRate::Reduced,
        );
        if quality_changed {
            self.invalidate_quality_render();
        }
    }

    /// Keep Visualizer preferences, and save them in `options.json` without
    /// affecting audio playback. When the write fails, they last for this
    /// session. An invalid or newer options file stays as it is.
    pub fn remember_visualizer_options(
        &mut self,
        visualizer: crate::options::VisualizerOptions,
    ) -> Result<(), String> {
        visualizer.validate()?;
        if visualizer == self.options.visualizer {
            return Ok(());
        }
        self.set_visualizer_config(visualizer.analyzer_config());
        // A setting that the Options window also shows makes an open draft
        // stale, as the Sections button does.
        if self.options.visualizer.page_settings_differ(&visualizer) {
            self.options_revision = self.options_revision.wrapping_add(1);
        }
        self.options.visualizer = visualizer;
        if self.options_invalid || self.options_future {
            return Ok(());
        }
        crate::options::save(&self.settings_root, &self.options)
    }

    /// Save the startup update-check toggle immediately from Options -> Updates.
    /// Does not make an open Options draft stale, and preserves an invalid or
    /// future options file on disk.
    pub fn set_check_updates_on_startup(&mut self, enabled: bool) -> Result<(), String> {
        if enabled == self.options.check_updates_on_startup {
            return Ok(());
        }
        self.validate_options_version_and_changes(true, false)?;
        let mut next = self.options.clone();
        next.check_updates_on_startup = enabled;
        crate::options::save(&self.settings_root, &next)?;
        self.options = next;
        Ok(())
    }

    fn validate_options_draft(
        &self,
        draft: &crate::options::AppOptions,
        expected_revision: u64,
        restore_invalid: bool,
    ) -> Result<bool, String> {
        if !self.validate_options_state(draft, expected_revision, restore_invalid)? {
            return Ok(false);
        }
        // An already accepted folder can disappear after Apply. Keep its
        // fallback usable for unrelated preferences, including Sections.
        let folder_changed = draft.song_folder_mode != self.options.song_folder_mode
            || draft.fixed_song_folder != self.options.fixed_song_folder;
        if folder_changed {
            draft.validate_apply()?;
        }
        if self.options.audio_changed(draft)
            && let Some(reason) = self.audio_options_blocked_reason()
        {
            return Err(reason.into());
        }
        Ok(true)
    }

    fn validate_options_state(
        &self,
        draft: &crate::options::AppOptions,
        expected_revision: u64,
        restore_invalid: bool,
    ) -> Result<bool, String> {
        if expected_revision != self.options_revision {
            return Err(super::options::STALE_DRAFT.into());
        }
        draft.validate()?;
        self.validate_options_version_and_changes(*draft != self.options, restore_invalid)
    }

    fn validate_options_version_and_changes(
        &self,
        changed: bool,
        restore_invalid: bool,
    ) -> Result<bool, String> {
        if self.options_future && (changed || restore_invalid) {
            return Err(
                "This options file needs a newer application. Persistent writes are blocked."
                    .into(),
            );
        }
        if !changed && !(self.options_invalid && restore_invalid) {
            return Ok(false);
        }
        if self.options_invalid && !restore_invalid {
            return Err(
                "The options file is invalid. Select Restore all defaults before Apply.".into(),
            );
        }
        Ok(true)
    }

    fn invalidate_quality_render(&mut self) {
        // The render revision also rejects an old job which completes after Apply.
        let revision = self.revision.wrapping_add(1);
        // The song did not change, so a song that waits for a scan still opens.
        if let Some(queued) = &mut self.pending_open
            && queued.token.0 == self.revision
        {
            queued.token.0 = revision;
        }
        if let Some(job) = &mut self.open_job
            && job.project_token == (self.revision, self.editor.generation())
        {
            job.project_token.0 = revision;
        }
        self.revision = revision;
        self.render_dirty = true;
        self.render = None;
        self.failed_revision = None;
        self.cancel_playback_request();
        self.prepare_ahead();
    }
}
