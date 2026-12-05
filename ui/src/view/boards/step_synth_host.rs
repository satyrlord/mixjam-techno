use super::*;

impl MixJamApp {
    pub(crate) fn reconcile_step_synth_feedback(&mut self) {
        let palette_source = self
            .source_id()
            .filter(|_| self.step_synth.state.source.is_none());
        if self.step_synth.feedback.source != palette_source {
            if self.step_synth.feedback.message.as_ref() == Some(&self.status) {
                self.message(DEFAULT_STATUS);
            }
            self.step_synth.feedback = StepSynthFeedback {
                source: palette_source,
                ..Default::default()
            };
        }
    }

    /// The Step synth source: its name, and whether it is available, missing,
    /// or an explicit file.
    pub(super) fn step_synth_source(&self) -> (String, bool, bool, bool) {
        let explicit_file = self.step_synth.state.source.is_some();
        let source_id = self.source_id();
        let name = self.step_synth.state.source.as_ref().map_or_else(
            || self.source_name(),
            |path| {
                path.file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned()
            },
        );
        let missing =
            !explicit_file && source_id.is_some_and(|id| self.session.missing_sample(id).is_some());
        let available = explicit_file
            || source_id.is_some_and(|id| self.session.library().sample_by_id(id).is_some());
        (name, available, missing, explicit_file)
    }

    pub(super) fn step_synth_source_key(&self) -> (u64, SourceKey) {
        if let Some(path) = &self.step_synth.state.source {
            (0, SourceKey::File(path.clone()))
        } else {
            (
                self.session.catalog_revision(),
                SourceKey::Palette(self.source_id()),
            )
        }
    }

    pub(super) fn apply_new_source_defaults(&mut self, source: &Pcm) {
        let start = pattern::first_hit(source);
        let looped = self.step_synth.state.loop_source;
        if self.step_synth.state.start_ms == start && !looped {
            return;
        }
        self.step_synth.grid.edit("the source change");
        self.step_synth.state.start_ms = start;
        self.step_synth.state.loop_source = false;
        let msg = if looped {
            format!(
                "New source: Start set to its first hit, {start:.0} ms, and Loop source turned off."
            )
        } else {
            format!("New source: Start set to its first hit, {start:.0} ms.")
        };
        self.step_synth_say(msg, false);
    }

    pub(super) fn step_synth_length_ms(pcm: &Pcm) -> Option<f64> {
        (pcm.sample_rate > 0).then(|| pcm.frames() as f64 * 1000.0 / f64::from(pcm.sample_rate))
    }

    pub(super) fn cached_step_synth_length(
        &self,
        revision: u64,
        key: &SourceKey,
    ) -> Option<Option<f64>> {
        let (adopted, length) = self.step_synth.adopted.as_ref()?;
        (adopted == key && self.step_synth.adopted_revision == revision).then_some(*length)
    }

    pub(super) fn adopt_step_synth_source_pcm(
        &mut self,
        revision: u64,
        key: SourceKey,
        source: Option<Pcm>,
    ) -> Option<f64> {
        let length = source.as_ref().and_then(Self::step_synth_length_ms);
        let first = self.step_synth.adopted.is_none();
        let audio = source.as_ref().map(source_audio_signature);
        let key_changed = matches!(&self.step_synth.adopted, Some((adopted, _)) if *adopted != key);
        let changed = key_changed || self.step_synth.adopted_audio != audio;
        self.step_synth.adopted = Some((key, length));
        self.step_synth.adopted_revision = revision;
        self.step_synth.adopted_audio = audio;
        if let Some(pcm) = source
            && !first
            && changed
        {
            self.apply_new_source_defaults(&pcm);
        }
        length
    }

    /// Set Start and Loop source for a new source: a new sound starts from
    /// its own first hit, and does not loop until asked. The change is one
    /// undo step. The first source after a load or a start keeps the pattern's
    /// settings. Returns the source's length in ms, when it can be read.
    pub(super) fn step_synth_adopt_source(&mut self) -> Option<f64> {
        if self.step_synth.state.source_mode == pattern::SourceMode::Synth {
            return None;
        }
        let (revision, key) = self.step_synth_source_key();
        if let Some(length) = self.cached_step_synth_length(revision, &key) {
            return length;
        }
        let source = self
            .session
            .step_synth_source(self.source_id(), &self.step_synth.state)
            .ok();
        self.adopt_step_synth_source_pcm(revision, key, source)
    }

    pub(super) fn save_step_synth_sound(&mut self) {
        match self.step_synth_pcm() {
            Ok((pcm, note)) => {
                self.step_synth_say("Choose a WAV path to save the sound.", false);
                self.step_synth.save_note = note;
                self.save_pcm(
                    pcm,
                    "Step synth sound",
                    "Step synth",
                    self.step_synth.state.bpm,
                );
            }
            Err(error) => self.step_synth_say(error, true),
        }
    }

    pub(super) fn handle_step_synth_io_action(&mut self, action: step_synth::Action) -> bool {
        match action {
            step_synth::Action::SaveSound => self.save_step_synth_sound(),
            step_synth::Action::SavePattern => {
                self.ask_path(FileRequest::Pattern(PatternFile::Save))
            }
            step_synth::Action::LoadPattern => {
                self.ask_path(FileRequest::Pattern(PatternFile::Load))
            }
            step_synth::Action::Details => self.sample_import.details_open = true,
            step_synth::Action::Undo => self.step_synth_undo(false),
            step_synth::Action::Redo => self.step_synth_undo(true),
            _ => return false,
        }
        true
    }

    pub(super) fn handle_step_synth_action(&mut self, action: step_synth::Action) {
        if self.handle_step_synth_io_action(action) {
            return;
        }
        match action {
            step_synth::Action::ChooseSource => {
                self.ask_path(FileRequest::Pattern(PatternFile::Source))
            }
            step_synth::Action::PaletteSource => {
                self.step_synth.grid.edit("the source change");
                self.step_synth.state.source = None;
                self.step_synth.feedback = Default::default();
                self.message(DEFAULT_STATUS);
            }
            step_synth::Action::FindStart => self.step_synth_find_start(),
            step_synth::Action::Listen | step_synth::Action::Stop => self.step_synth_listen(),
            _ => {}
        }
    }

    /// The Step synth board of the lower panel, and what its controls ask for.
    pub(super) fn step_synth_board(&mut self, ui: &mut egui::Ui) {
        let (name, available, missing, explicit_file) = self.step_synth_source();
        let length_ms = self.step_synth_adopt_source();
        let playing = self
            .step_synth_playing()
            .inspect(|_| ui.ctx().request_repaint());
        let icons = self.icons(ui.ctx());
        let action = step_synth::show(
            ui,
            step_synth::Source {
                name: &name,
                available,
                missing,
                explicit_file,
                synth_mode: self.step_synth.state.source_mode == pattern::SourceMode::Synth,
                length_ms,
            },
            &mut self.step_synth.state,
            &mut self.step_synth.bar,
            self.step_synth.effects_expanded,
            &mut self.step_synth.grid,
            playing,
            icons.as_deref(),
        );
        if let Some(notice) = self.step_synth.grid.take_notice() {
            self.step_synth_say(notice, false);
        }
        self.handle_step_synth_action(action);
    }

    /// The pattern step Listen is playing, while its preview lasts.
    pub(super) fn step_synth_playing(&mut self) -> Option<usize> {
        if self.step_synth.listening.as_ref().is_some_and(|heard| {
            !heard.is_current(
                self.session.is_previewing(),
                self.session.preview_revision(),
            )
        }) {
            self.step_synth.listening = None;
            // The preview ended on its own: its Listening text is stale.
            if !self.status_error && self.status.starts_with("Listening to the Step synth") {
                self.message("Preview ended.");
                self.step_synth_notice();
            }
        }
        self.step_synth
            .listening
            .as_ref()
            .map(|heard| heard.step(heard.start.elapsed()))
    }

    /// Take back the Step synth board's last note edit, or with `redo` put
    /// it back. The board's undo is apart from the song's.
    pub(crate) fn step_synth_undo(&mut self, redo: bool) {
        let source = self.step_synth.state.source.clone();
        let restored = self.step_synth.grid.undo(&mut self.step_synth.state, redo);
        if restored.is_some() && source != self.step_synth.state.source {
            // History restores Start and Loop source with the source itself.
            // Refresh its length without applying the new-source defaults.
            self.step_synth.adopted = None;
        }
        let text = match restored {
            Some(what) if redo => format!("Redid {what}."),
            Some(what) => format!("Undid {what}."),
            None if redo => "No Step synth edit to redo.".into(),
            None => "No Step synth edit to undo.".into(),
        };
        self.step_synth_say(text, false);
    }

    /// Listen to the Step synth pattern, or stop it while it plays. The
    /// board's Listen key and the L key both run it.
    pub(crate) fn step_synth_listen(&mut self) {
        if self.step_synth_playing().is_some() {
            // Pause keeps the song's position, as stopping a preview should.
            self.pause();
            self.step_synth.listening = None;
            self.message("Preview stopped.");
            self.step_synth_notice();
            return;
        }
        match self.step_synth_pcm() {
            Ok((pcm, note)) => {
                let previous = self.session.preview_revision();
                self.play_pcm(
                    pcm,
                    &format!(
                        "Listening to the Step synth pattern.{}",
                        note.unwrap_or_default()
                    ),
                );
                let state = &self.step_synth.state;
                self.step_synth.listening = (self.session.is_previewing()
                    && self.session.preview_revision() != previous)
                    .then(|| StepSynthAudition {
                        start: std::time::Instant::now(),
                        bpm: state.bpm,
                        length: state.length,
                        swing: state.swing,
                        preview_revision: self.session.preview_revision(),
                    });
            }
            Err(error) => self.error(error),
        }
        self.step_synth_notice();
    }

    /// The Mixer's toolbar: Export tracks, which writes each track and FX
    /// return to its own WAV file for mixing elsewhere.
    pub(super) fn mixer_toolbar(&mut self, ui: &mut egui::Ui) {
        let response = ui.add_enabled(
            !self.session.is_exporting(),
            egui::Button::new(egui::RichText::new("Export tracks…").size(theme::type_size::BODY)),
        );
        if name_control(response, "Export tracks")
            .hover_hint(
                "Write each track and each FX return to its own stereo WAV file in a folder, \
                 for mixing in another application. Tracks play alone after their EQ, \
                 automation, fader, pan, and outputs, without their sends; the FX returns \
                 hold every send. The master pedalboard is left out. Together the files sum \
                 to the mix with the board bypassed when that sum does not clip.",
            )
            .disabled_hint("Wait for the current export to finish.")
            .clicked()
        {
            self.ask_path(FileRequest::Song(SongFile::ExportTracks));
        }
    }
}
