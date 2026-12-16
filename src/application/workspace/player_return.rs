//! Return to the read-only view without replacing a saved song's playback.
use super::{Library, Session, files, project_io};
use crate::{
    audio,
    engine::{Editor, Project},
};
use std::{mem, sync::Arc};

impl Session {
    /// Called after the Save or Discard prompt. A discard that needs the
    /// on-disk song stays in the Editor until its open worker succeeds.
    pub fn enter_player(&mut self) -> Result<(), String> {
        self.check_player_switch()?;
        if self.is_player_mode() {
            return Ok(());
        }
        self.restore_folder_locations();
        match self.player_song_path() {
            Some(path) if self.unsaved => {
                // This choice supersedes any other Open queued during setup.
                self.pending_open = None;
                self.start_song(&path, files::OpenAction::Discard)?;
            }
            Some(_) => self.keep_player_song(),
            None => {
                self.stop();
                self.install_player_song(Project::default(), Library::empty(), false);
                self.file = None;
                self.song_source = None;
                self.reset_project_audio();
            }
        }
        Ok(())
    }

    fn player_song_path(&self) -> Option<std::path::PathBuf> {
        let path = std::path::absolute(self.song_source()?).ok()?;
        project_io::is_recent_file_path(&path).then_some(path)
    }

    /// Direct sessions have no startup workspace. Normal windows already
    /// know their roots and update them on each successful folder change.
    pub(super) fn restore_folder_locations(&mut self) {
        if self.window.roots.is_empty()
            && self.window.source_bpm.is_none()
            && let Ok(Some(config)) = project_io::load_wave_config_in(&self.settings_root)
        {
            self.window.set_folders(&config.roots, config.source_bpm);
        }
    }

    fn keep_player_song(&mut self) {
        let mut project = self.project().clone();
        let library = self.library.song_subset(&mut project);
        self.leave_editor_transport();
        self.install_player_song(project, library, true);
        self.sync_cursor_tick();
    }

    fn leave_editor_transport(&mut self) {
        let keep_mix = self.wants_playback && !self.previewing;
        if self.previewing {
            self.previewing = false;
            self.preview_revision = self.preview_revision.wrapping_add(1);
        }
        if let Some(player) = &mut self.player {
            if keep_mix {
                player.release_loop();
            } else {
                // Paused mixes restart from the session cursor. Release the
                // unused voice and any preview PCM without moving that cursor.
                player.stop();
            }
        }
    }

    /// The replacement can have a different tempo and length. Keep musical
    /// position at the moment of handover, after all file work has finished.
    pub(in crate::application) fn restore_player_song(
        &mut self,
        project: Project,
        library: Library,
        prepared: Option<Arc<audio::Mix>>,
    ) {
        self.sync_cursor_tick();
        let end = project.end_tick();
        let tick = self.cursor_tick.min(end);
        let resume = self.wants_playback && tick < end && !project.clips.is_empty();
        if resume {
            self.cancel_playback_request();
            self.master.reset_compressors();
        } else {
            self.stop();
        }
        self.install_player_song(project, library, false);
        self.reset_project_audio();
        self.cursor_tick = tick;
        self.seek_pending = true;
        self.render = prepared.filter(|mix| mix.quality() == self.options.playback_quality());
        self.render_dirty = self.render.is_none();
        if resume {
            self.start_playback();
        } else {
            self.prepare_ahead();
        }
    }

    fn install_player_song(&mut self, project: Project, library: Library, same_song: bool) {
        self.abandon_editor_load();
        self.abandon_stretch();
        self.discard_recorded_take();
        self.render_worker.release_decoded();
        self.window.player = true;
        self.preferred_providers.clear();
        self.song_ended = false;
        self.unsaved = false;
        let bypass = same_song && self.bypass_saved_loop;
        self.clear_editor_controls();
        self.bypass_saved_loop = bypass;
        let old_library = self.library.clone();
        let old_editor = mem::replace(&mut self.editor, Editor::new(project));
        let peaks = mem::take(self.peaks.get_mut());
        self.install_catalog(library);
        self.update_player_map(&old_library, same_song);
        // The last references can own thousands of paths, history steps
        // and waveform tables. Free them away from the first Player frame.
        self.editor_workers.retain(|worker| !worker.is_finished());
        if let Ok(worker) = std::thread::Builder::new()
            .name("mixjam-release-editor".into())
            .spawn(move || drop((old_library, old_editor, peaks)))
        {
            self.editor_workers.push(worker);
        }
    }
}
