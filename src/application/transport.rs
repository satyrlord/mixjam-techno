//! Playback, preview, the prepared mix that the player reads, and playback captures.
use super::render_worker::RenderRequest;
use super::{Knob, MeterReading, Pcm, Session};
use crate::audio::{self, Player};
use std::{path::PathBuf, sync::Arc};

impl Session {
    /// Player and the Editor read the same live limiter.
    pub fn limiter_gain_db(&self) -> f32 {
        self.master.get().limiter.gain
    }

    /// Keep the project untouched until Edit commits the live setting.
    pub fn set_player_gain_db(&self, db: f32) {
        if self.is_player_mode() && self.song_source.is_some() && db.is_finite() {
            let mut chain = self.project().master;
            Knob::LimiterGain.set(&mut chain, db);
            self.master.set(&chain);
        }
    }

    pub fn playing_mix(&self) -> bool {
        !self.previewing && self.player.as_ref().is_some_and(Player::is_playing)
    }
    /// The master meters of the latest mix playback, which hold their last
    /// reading after it stops.
    pub fn master_meters(&self) -> MeterReading {
        self.master.meters()
    }
    /// Live decimated post-board stereo `(left, right)` vectorscope points.
    pub fn master_vectorscope(&self) -> [(f32, f32); crate::master::VECTORSCOPE_POINTS] {
        if self.playing_mix() {
            self.master.master_vectorscope()
        } else {
            [(0.0, 0.0); crate::master::VECTORSCOPE_POINTS]
        }
    }
    /// Live meter and gain reduction readings for the four FX returns.
    pub fn fx_meters(&self) -> [crate::master::FxBusMeterReading; crate::fx::BUSES] {
        if self.playing_mix() {
            self.master.fx_meters()
        } else {
            [Default::default(); crate::fx::BUSES]
        }
    }
    /// Live compressor and ducker gain reduction for `track`.
    pub fn track_meters(&self, track: usize) -> crate::master::TrackMeterReading {
        if self.playing_mix() {
            self.master.track_meters(track)
        } else {
            Default::default()
        }
    }
    /// Whether FX bus `bus` is currently soloed for live monitoring.
    pub fn fx_solo(&self, bus: usize) -> bool {
        self.master.fx_solo(bus)
    }
    /// Toggle transient monitoring solo on FX bus `bus` (never saved in project).
    pub fn toggle_fx_solo(&mut self, bus: usize) {
        self.master.set_fx_solo(bus, !self.master.fx_solo(bus));
    }
    /// Cut the ringing tail on every FX return bus cleanly.
    pub fn clear_all_fx_tails(&self) {
        for bus in 0..crate::fx::BUSES {
            self.master.clear_tail(bus);
        }
    }
    /// Sample the normalized Emberform Drive transfer curve over `[-1.0, 1.0]`.
    pub fn fx_drive_curve(settings: &crate::fx::Emberform, points: &mut [f32]) {
        crate::fx::sample_transfer_curve(settings, points);
    }

    /// Sample normalized `(norm_time, left_amp, right_amp)` echo impulses for Echoform Delay.
    pub fn fx_delay_taps(
        settings: &crate::fx::Echoform,
        bpm: f64,
        taps: &mut [(f32, f32, f32)],
    ) -> usize {
        crate::fx::sample_delay_taps(settings, bpm, taps)
    }
    /// Sample the decay curves and early reflections of an Aetherform Reverb.
    pub fn fx_reverb_profile(settings: &crate::fx::Aetherform) -> crate::fx::ReverbProfile {
        crate::fx::sample_reverb_profile(settings)
    }
    #[cfg(any(test, feature = "test-support"))]
    #[doc(hidden)]
    pub fn enable_preview_fixture(&mut self) {
        self.fixture_preview = true;
    }

    fn fixture_preview_active(&self) -> bool {
        #[cfg(any(test, feature = "test-support"))]
        {
            self.fixture_preview
        }
        #[cfg(not(any(test, feature = "test-support")))]
        {
            false
        }
    }

    pub fn is_previewing(&self) -> bool {
        self.previewing
            && (self.player.as_ref().is_some_and(Player::is_playing)
                || self.fixture_preview_active())
    }
    /// Changes when a preview starts or the transport replaces or stops it.
    pub fn preview_revision(&self) -> u64 {
        self.preview_revision
    }

    fn tick_to_frame(&self, tick: u32, rate: u32) -> u64 {
        (tick as f64 * self.editor.project().frames_per_tick(rate)).round() as u64
    }

    pub fn start_playback(&mut self) {
        if self.player.is_none() {
            self.error("Audio output is unavailable. You can still edit and export your mix.");
            return;
        }
        if self.editor.project().clips.is_empty() {
            self.pause();
            self.message("Add a sound to a track before you press Play.");
            return;
        }
        self.wants_playback = true;
        self.song_ended = false;
        // A queued mix playback supersedes a pending tool audition even before
        // the render worker has produced its first playback buffer.
        self.preview_revision = self.preview_revision.wrapping_add(1);
        if self.render_dirty || self.render.is_none() {
            // The revision may be preparing already, ahead of Play.
            if self.requested_revision != Some(self.revision)
                && let Err(error) = self.request_render()
            {
                self.fail_playback_request();
                self.error(error);
                return;
            }
            self.message("Preparing mix audio.");
            return;
        }
        self.apply_playback_buffer();
    }

    /// Prepare the current revision before Play asks for it, so that Play
    /// does not wait for the sources to load and their pitched copies.
    /// Play itself reports a failure, so a failed revision waits for it.
    pub(super) fn prepare_ahead(&mut self) {
        if self.prepares_ahead
            && !self.wants_playback
            && (self.render_dirty || self.render.is_none())
            && self.requested_revision != Some(self.revision)
            && self.failed_revision != Some(self.revision)
            && !self.project().clips.is_empty()
        {
            // Wait for Play to retry if a worker could not be started.
            if self.request_render().is_err() {
                self.failed_revision = Some(self.revision);
                self.loading_audio_for = None;
            }
        }
    }

    /// Queue a render of the current revision. `poll_render` stores the result.
    pub(super) fn request_render(&mut self) -> Result<(), String> {
        self.render_worker.request(RenderRequest {
            revision: self.revision,
            quality: self.options.playback_quality(),
            project: self.editor.project().clone(),
            library: self.library.clone(),
        })?;
        self.requested_revision = Some(self.revision);
        Ok(())
    }

    pub(super) fn cancel_playback_request(&mut self) {
        self.drop_playback_request();
        self.render_worker.cancel_pending();
        self.requested_revision = None;
    }

    /// Playback does not start. The next Play is a run of its own, also after
    /// a seek that did not play.
    fn drop_playback_request(&mut self) {
        self.wants_playback = false;
        self.visualizer.preserve_run = false;
    }

    /// A failed seek after a catalog switch can leave the original source
    /// running. Follow its device clock again instead of showing a stuck seek.
    fn fail_playback_request(&mut self) {
        self.seek_pending = false;
        if self.playing_mix() && !self.render_dirty {
            self.visualizer.preserve_run = false;
            self.sync_cursor_tick();
        } else {
            self.pause();
        }
    }

    /// Player plays the whole song once and preserves the Editor's selection.
    pub fn playback_loop(&self) -> Option<[u32; 2]> {
        self.project()
            .loop_region
            .filter(|_| !self.is_player_mode() && !self.bypass_saved_loop)
    }

    fn apply_playback_buffer(&mut self) {
        let Some(mix) = self.render.clone() else {
            return;
        };
        let rate = audio::Mix::SAMPLE_RATE;
        self.playback_frames_per_tick = self.editor.project().frames_per_tick(rate);
        let start = self.tick_to_frame(self.cursor_tick, rate);
        let region = self
            .playback_loop()
            .map(|[a, b]| [self.tick_to_frame(a, rate), self.tick_to_frame(b, rate)]);
        // A seek or replay must keep the live Gain chosen in Player.
        self.master.set_levels(self.project());
        let master = Some(self.master.clone());
        let Some(player) = self.player.as_mut() else {
            return;
        };
        match player.play_with_quality(mix, start, region, master, self.options.playback_quality())
        {
            Ok(()) => {
                self.previewing = false;
                self.preview_revision = self.preview_revision.wrapping_add(1);
                self.seek_pending = false;
                self.sync_visualizer_transport();
                self.message("Playing mix.");
            }
            Err(error) => {
                self.fail_playback_request();
                self.error(format!("Cannot start audio: {error}"));
            }
        }
    }

    pub(super) fn sync_cursor_tick(&mut self) {
        if self.playing_mix()
            && !self.seek_pending
            && let Some(player) = &self.player
        {
            self.cursor_tick =
                (player.position_frames() as f64 / self.playback_frames_per_tick) as u32;
        }
    }

    pub(super) fn poll_render(&mut self) {
        let Some(result) = self.render_worker.poll() else {
            return;
        };
        if result.revision != self.revision {
            return;
        }
        self.requested_revision = None;
        self.loading_audio_for = None;
        match result.mix {
            Ok(mix) => {
                self.sync_cursor_tick();
                self.render = Some(mix);
                self.render_dirty = false;
                if self.wants_playback {
                    self.apply_playback_buffer();
                }
            }
            Err(error) => {
                self.failed_revision = Some(result.revision);
                if self.wants_playback {
                    self.fail_playback_request();
                    self.error(format!("Cannot render this mix: {error}"));
                }
            }
        }
    }

    pub fn pause(&mut self) {
        if self.is_player_mode() && self.wants_playback {
            self.bypass_saved_loop = self.project().loop_region.is_some();
        }
        self.cancel_playback_request();
        if let Some(player) = &mut self.player {
            player.pause();
        }
        self.previewing = false;
        self.preview_revision = self.preview_revision.wrapping_add(1);
        self.sync_visualizer_transport();
        self.message("Paused.");
    }

    pub fn seek(&mut self, tick: u32) {
        self.master.reset_compressors();
        let was_playing = self.wants_playback;
        self.cursor_tick = tick;
        self.seek_pending = true;
        self.visualizer.preserve_run = was_playing;
        if was_playing {
            self.start_playback();
        }
    }

    pub fn preview(&mut self, sample_id: u32) {
        self.cancel_playback_request();
        let Some(sample) = self.library.sample_by_id(sample_id) else {
            return;
        };
        let name = sample.name.clone();
        match self.library.read_pcm(sample_id) {
            Ok(pcm) => self.start_preview(Arc::new(pcm), &format!("Listening: {name}")),
            Err(error) => self.error(format!("Cannot open {name}: {error}")),
        }
    }

    pub fn play_pcm(&mut self, pcm: Pcm, label: &str) {
        self.play_shared_pcm(Arc::new(pcm), label);
    }
    pub(super) fn play_shared_pcm(&mut self, pcm: Arc<Pcm>, label: &str) {
        self.cancel_playback_request();
        self.start_preview(pcm, label);
    }

    fn play_preview_audio(&mut self, pcm: Arc<Pcm>) -> Result<(), String> {
        #[cfg(any(test, feature = "test-support"))]
        if self.fixture_preview && self.player.is_none() {
            return pcm.validate();
        }
        self.player
            .as_mut()
            .ok_or("Audio output is unavailable.".to_string())
            .and_then(|p| pcm.validate().and_then(|()| p.play(pcm, 0, None, None)))
    }

    fn start_preview(&mut self, pcm: Arc<Pcm>, label: &str) {
        match self.play_preview_audio(pcm) {
            Ok(()) => {
                self.previewing = true;
                self.preview_revision = self.preview_revision.wrapping_add(1);
                self.message(label);
            }
            Err(error) => self.error(error),
        }
    }
    pub fn stop(&mut self) {
        self.bypass_saved_loop = false;
        self.master.reset_compressors();
        self.cancel_playback_request();
        if let Some(player) = &mut self.player {
            player.stop();
        }
        self.previewing = false;
        self.preview_revision = self.preview_revision.wrapping_add(1);
        self.cursor_tick = 0;
        if let Some(recorder) = self.recorder.take() {
            match recorder.finish() {
                Ok((pcm, error)) => {
                    self.recorded_take = Some(Arc::new(pcm));
                    if let Some(error) = error {
                        self.error(format!(
                            "{error} Recording stopped. You can save the audio \
                             recorded before it stopped."
                        ));
                    }
                }
                Err(error) => self.error(error),
            }
        } else {
            self.message("Stopped.");
        }
    }
    /// What a playback capture records of the session: the song, the
    /// transport, and the settings that shape playback.
    pub(super) fn capture_context(&self) -> serde_json::Value {
        let project = self.editor.project();
        let ticks = crate::engine::TICKS_PER_BAR;
        let position = self.player.as_ref().map(Player::position_frames);
        serde_json::json!({
            "song": {
                "title": project.title,
                "path": self.file,
                "unsaved_changes": self.unsaved,
                "bpm": project.bpm,
                "tracks": project.tracks.len(),
                "clips": project.clips.len(),
                "loop_region": project.loop_region,
                "revision": self.revision,
            },
            "transport": {
                "player_mode": self.is_player_mode(),
                "loop_region": self.playback_loop(),
                "limiter_gain_db": self.limiter_gain_db(),
                "playing_mix": self.playing_mix(),
                "previewing": self.is_previewing(),
                "recording": self.is_recording(),
                "wants_playback": self.wants_playback,
                "seek_pending": self.seek_pending,
                "cursor_tick": self.cursor_tick,
                "bar": self.cursor_tick / ticks + 1,
                "tick_in_bar": self.cursor_tick % ticks,
                "position_frames": position,
                "frames_per_tick": self.playback_frames_per_tick,
                "mix_prepared": self.render.is_some() && !self.render_dirty,
            },
            "options": self.options,
            "master": project.master,
            "fx": project.fx,
        })
    }

    /// Save the last half minute that the device played, and the state of
    /// the song and the output, to `diagnostics/<local time>/` in the data
    /// folder. Shows the folder in the status line.
    pub fn save_playback_capture(
        &mut self,
        reason: &str,
    ) -> Result<(PathBuf, serde_json::Value), String> {
        let result = match &self.player {
            None => Err("Audio output is unavailable, so there is nothing to capture.".to_owned()),
            Some(player) => {
                player.save_capture(reason, &self.settings_root, self.capture_context())
            }
        };
        match result {
            Ok(saved) => {
                self.message(format!(
                    "Saved an audio capture to {}",
                    saved.folder.display()
                ));
                Ok((saved.folder, saved.state))
            }
            Err(error) => {
                self.error(format!("Cannot save an audio capture: {error}"));
                Err(error)
            }
        }
    }

    /// Keep the watcher's context current and report its captures.
    pub(super) fn poll_capture(&mut self) {
        if self.player.is_none() {
            return;
        }
        audio::flight::publish_context(std::time::Duration::from_secs(1), || {
            audio::flight::Context {
                data_root: self.settings_root.clone(),
                state: self.capture_context(),
            }
        });
        match audio::flight::take_automatic() {
            Some(Ok(folder)) => self.error(format!(
                "Playback sounded wrong, so an audio capture was saved to {}",
                folder.display()
            )),
            Some(Err(error)) => self.error(format!("Cannot save an audio capture: {error}")),
            None => {}
        }
    }
}
