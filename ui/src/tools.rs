//! The tool windows and what they do with sounds. `tool_windows` shows each
//! open window: Options, the channel EQ, Album Review, Import details, Import
//! sound, Effect Studio, Sample Editor, Time Stretcher, and the recorded take.
//! The rest is what they act on: the source that a tool edits, Listen and Save,
//! importing and recording, and the Time Stretcher's background renders.
use super::*;

pub(super) fn rect_in(bounds: Rect, x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(bounds.min + Vec2::new(x, y), Vec2::new(w, h))
}

pub(super) fn name_accesskit_bounds(
    ctx: &egui::Context,
    id: egui::Id,
    role: egui::accesskit::Role,
    label: &str,
    area: Rect,
) {
    ctx.accesskit_node_builder(id, |node| {
        node.set_role(role);
        node.set_label(label);
        node.set_bounds(egui::accesskit::Rect {
            x0: area.left().into(),
            y0: area.top().into(),
            x1: area.right().into(),
            y1: area.bottom().into(),
        });
    });
}

pub(super) fn tool_panel(ui: &mut egui::Ui, size: Vec2) -> (Rect, egui::Ui) {
    let (bounds, _) = ui.allocate_exact_size(size, Sense::hover());
    let panel = ui.new_child(egui::UiBuilder::new().max_rect(bounds));
    (bounds, panel)
}

#[derive(Clone, Copy)]
pub(super) enum StretchPurpose {
    Listen,
    Save,
}

pub(super) struct StretchRequest {
    pub(super) settings: StretchSettings,
    purpose: StretchPurpose,
    pub(super) name: String,
    pub(super) catalog_revision: u64,
    preview_revision: u64,
}

pub(super) struct StretchAudition {
    pub(super) settings: StretchSettings,
    pub(super) name: String,
    preview_revision: u64,
}

#[derive(Default)]
pub(super) struct StretchFeedback {
    pub(super) pending: Option<StretchRequest>,
    pub(super) audition: Option<StretchAudition>,
    pub(super) saved: Option<StretchSettings>,
    pub(super) message: Option<String>,
    pub(super) error: bool,
}

#[derive(Default)]
pub(super) struct EffectsFeedback {
    pub(super) source: Option<u32>,
    pub(super) message: Option<String>,
    pub(super) error: bool,
}

/// The Step synth's last message on the status line, so that a new palette
/// source can take it back to the idle hint.
#[derive(Default)]
pub(super) struct StepSynthFeedback {
    /// The palette source that the message describes. An explicit file has none.
    pub(super) source: Option<u32>,
    pub(super) message: Option<String>,
}

/// The Effect Studio window: whether it is open, its effects, and its result.
#[derive(Default)]
pub(super) struct EffectsWindow {
    pub(super) open: bool,
    pub(super) state: EffectsState,
    pub(super) feedback: EffectsFeedback,
}

/// The Sample Editor window: whether it is open, and its range and pitch.
#[derive(Default)]
pub(super) struct SampleEditWindow {
    pub(super) open: bool,
    pub(super) start: u64,
    pub(super) end: u64,
    /// The sound and catalog revision that the edit range was last set for.
    pub(super) source: Option<(u32, u64)>,
    pub(super) pitch: f64,
}

/// The Time Stretcher window: whether it is open, its tempos, and its renders.
pub(super) struct StretchWindow {
    pub(super) open: bool,
    pub(super) source_bpm: f64,
    pub(super) target_bpm: f64,
    pub(super) feedback: StretchFeedback,
}

impl Default for StretchWindow {
    fn default() -> Self {
        Self {
            open: false,
            source_bpm: SOURCE_BPM,
            target_bpm: SOURCE_BPM,
            feedback: StretchFeedback::default(),
        }
    }
}

/// The Album Review window: whether it is open, and its view, reviews, and
/// loaded covers.
pub(super) struct AlbumReviewWindow {
    pub(super) open: bool,
    pub(super) state: album_review::AlbumReviewState,
}

/// The Import sound window's WAV and tempo, and the Import details window.
pub(super) struct SampleImport {
    pub(super) path: Option<PathBuf>,
    pub(super) bpm: f64,
    pub(super) details_open: bool,
}

impl Default for SampleImport {
    fn default() -> Self {
        Self {
            path: None,
            bpm: SOURCE_BPM,
            details_open: false,
        }
    }
}

/// The recording destination and the recorded take's discard confirmation.
#[derive(Default)]
pub(super) struct RecordingState {
    /// The track that a recording goes to.
    pub(super) track: usize,
    /// Discard take was pressed once and waits for its confirmation.
    pub(super) discard_armed: bool,
}

impl MixJamApp {
    pub(super) fn source_id(&self) -> Option<u32> {
        self.selection.sample.or_else(|| {
            self.selection.clip.and_then(|id| {
                self.session
                    .project()
                    .clips
                    .iter()
                    .find(|c| c.id == id)
                    .map(|c| c.sample_id)
            })
        })
    }

    pub(super) fn source_name(&self) -> String {
        if let Some(missing) = self
            .source_id()
            .and_then(|id| self.session.missing_sample(id))
        {
            return format!("Missing: {}", missing.name);
        }
        self.source_id()
            .and_then(|id| self.session.library().sample_by_id(id))
            .map_or_else(|| "Select a sound".into(), |s| s.name.clone())
    }

    pub(super) fn source_bpm(&self) -> f64 {
        self.session.source_bpm(self.source_id())
    }

    pub(super) fn play_pcm(&mut self, pcm: Pcm, label: &str) {
        self.session.play_pcm(pcm, label);
        self.sync_notice();
    }

    pub(super) fn register_file(
        &mut self,
        path: &Path,
        group: &str,
        source_bpm: f64,
    ) -> Result<u32, String> {
        let id = self.session.register_file(path, group, source_bpm)?;
        self.sounds.group = Some(group.into());
        self.sounds.product = None;
        self.selection.sample = Some(id);
        self.sync_notice();
        Ok(id)
    }

    /// Ask where to save `pcm`, then add the saved WAV to `group`.
    pub(super) fn save_pcm(&mut self, pcm: Pcm, name: &str, group: &'static str, source_bpm: f64) {
        self.ask_path(FileRequest::SaveSound {
            pcm,
            name: name.into(),
            group,
            source_bpm,
            stretch: None,
        });
    }

    pub(super) fn start_recording(&mut self) {
        let result = self.session.start_recording(self.recording.track);
        self.apply(result);
    }

    pub(super) fn save_recorded_take(&mut self) {
        if self.session.has_recorded_take() {
            self.ask_path(FileRequest::Song(SongFile::SaveTake));
        }
    }

    pub(super) fn tool_windows(&mut self, ctx: &egui::Context) {
        self.options_window(ctx);
        self.sample_libraries_window(ctx);
        self.eq_window(ctx);
        self.fx_deep_edit_window(ctx);
        self.master_deep_edit_window(ctx);
        album_review::show(
            ctx,
            &mut self.album_review.open,
            &mut self.album_review.state,
        );
        self.import_details_window(ctx);
        self.import_prompt_window(ctx);
        self.effects_window(ctx);
        self.sample_edit_window(ctx);
        self.stretch_window(ctx);
        self.recorded_take_window(ctx);
    }

    fn import_details_window(&mut self, ctx: &egui::Context) {
        if !self.sample_import.details_open {
            return;
        }
        let mut open = true;
        dialog::window("Import details")
            .default_height(240.0)
            .open(&mut open)
            .default_width(540.0)
            .max_height((ctx.viewport_rect().height() - 80.0).max(240.0))
            .constrain_to(ctx.viewport_rect().shrink(12.0))
            .show(ctx, |ui| {
                self.missing_samples_panel(ui);
                self.import_notices_panel(ui);
            });
        self.sample_import.details_open = open;
    }

    fn missing_samples_panel(&mut self, ui: &mut egui::Ui) {
        if self.session.missing_samples().is_empty() {
            return;
        }
        ui.label(heading("Missing samples", 20.0));
        ui.label("Missing samples play silence. Select details to copy.");
        let mut resolve = None;
        for missing in self.session.missing_samples() {
            let selected = self.source_id() == Some(missing.id);
            let default_open = selected || self.session.missing_samples().len() == 1;
            controls::disclosure(format!("Missing: {}", missing.name))
                .id_salt(("missing_sample", missing.id))
                .default_open(default_open)
                .show(ui, |ui| {
                    self.missing_sample_entry(ui, missing, &mut resolve);
                });
        }
        if let Some(id) = resolve {
            self.resolve_missing_sample(id);
        }
        ui.separator();
    }

    fn missing_sample_entry(
        &self,
        ui: &mut egui::Ui,
        missing: &MissingSample,
        resolve: &mut Option<u32>,
    ) {
        let action = name_control(
            controls::button(ui, "Resolve manually", controls::ButtonRole::Secondary),
            &format!("Resolve manually: {}", missing.name),
        );
        if action
            .hover_hint(
                "Choose the WAV file for this sound. Every clip that \
                 uses it keeps its position, length, and gain.",
            )
            .clicked()
        {
            *resolve = Some(missing.id);
        }
        ui.add(
            egui::Label::new(missing_sample_details(missing))
                .wrap()
                .selectable(true),
        );
        for clip in self
            .session
            .project()
            .clips
            .iter()
            .filter(|clip| clip.sample_id == missing.id)
        {
            ui.add(
                egui::Label::new(missing_clip_details(clip))
                    .wrap()
                    .selectable(true),
            );
        }
    }

    fn import_notices_panel(&self, ui: &mut egui::Ui) {
        for notice in &self.session.project().import_notices {
            ui.label(format!(
                "{} BPM changed to {} BPM.",
                notice.source_bpm, notice.target_bpm
            ));
        }
        for notice in &self.session.project().source_notices {
            if notice.starts_with("MixJam v7 source controls:") {
                controls::disclosure("Saved MixJam source controls").show(ui, |ui| {
                    ui.label(display_paths(notice));
                });
            } else {
                ui.label(display_paths(notice));
            }
        }
        let settings = &self.session.project().source_settings;
        if !settings.is_empty() {
            controls::disclosure(format!("Saved settings ({})", settings.len()))
                .id_salt("source_settings")
                .show(ui, |ui| {
                    ui.label(
                        "The original product saved these values with the song. \
                         Select them to copy.",
                    );
                    let rows: Vec<_> = settings
                        .iter()
                        .map(|(key, value)| format!("{key}: {value}"))
                        .collect();
                    ui.add(egui::Label::new(rows.join("\n")).wrap().selectable(true));
                });
        }
    }

    fn import_prompt_window(&mut self, ctx: &egui::Context) {
        let Some(path) = self.sample_import.path.clone() else {
            return;
        };
        let modal_hidden =
            self.files.pending_action.is_some() && !dialog::is_collapsed(ctx, "Save your changes?");
        if self.files.path_prompt.is_some() || modal_hidden {
            return;
        }
        let response = dialog::modal(ctx, "Import sound", "Import sound", |ui| {
            self.import_prompt_contents(ui, &path);
        });
        if response.should_close() {
            self.sample_import.path = None;
        }
    }

    fn import_prompt_contents(&mut self, ui: &mut egui::Ui, path: &Path) {
        ui.label(path.file_name().unwrap_or_default().to_string_lossy())
            .hover_hint(display_paths(&path.to_string_lossy()));
        ui.horizontal(|ui| {
            ui.label("Source BPM");
            controls::number(ui, &mut self.sample_import.bpm, TEMPO_RANGE, "Source BPM")
                .hover_hint("The sound's original tempo, separate from project BPM.");
        });
        ui.horizontal(|ui| {
            if controls::button(ui, "Import into Wave", controls::ButtonRole::Primary).clicked() {
                match self.register_file(path, "Wave", self.sample_import.bpm) {
                    Ok(_) => {
                        self.sample_import.path = None;
                        self.message(format!("Imported {}.", path.display()));
                    }
                    Err(error) => self.error(failed("import", path, "", error)),
                }
            }
            if controls::button(ui, "Cancel", controls::ButtonRole::Secondary).clicked() {
                self.sample_import.path = None;
            }
        });
    }

    fn effects_window(&mut self, ctx: &egui::Context) {
        if !self.effects.open {
            return;
        }
        let mut open = true;
        let source_id = self.source_id();
        if self.effects.feedback.source != source_id {
            self.effects.feedback = EffectsFeedback {
                source: source_id,
                ..Default::default()
            };
        }
        let name = self.source_name();
        let missing = source_id.is_some_and(|id| self.session.missing_sample(id).is_some());
        let available =
            source_id.is_some_and(|id| self.session.library().sample_by_id(id).is_some());
        let action = effects::show(
            ctx,
            &mut open,
            effects::Source {
                name: &name,
                available,
                missing,
            },
            effects::Feedback {
                message: self.effects.feedback.message.as_deref(),
                error: self.effects.feedback.error,
            },
            &mut self.effects.state,
        );
        self.handle_effects_action(action, source_id, &name);
        self.effects.open = open;
    }

    fn handle_effects_action(
        &mut self,
        action: effects::Action,
        source_id: Option<u32>,
        name: &str,
    ) {
        match action {
            effects::Action::Listen => {
                match self.session.processed_pcm(source_id, &self.effects.state) {
                    Ok(pcm) => self.play_pcm(pcm, "Listening to the processed sound."),
                    Err(error) => self.error(error),
                }
                self.effects.feedback.message = Some(self.status.clone());
                self.effects.feedback.error = self.status_error;
            }
            effects::Action::Save => self.save_effects_sound(source_id, name),
            effects::Action::Reset => {
                self.effects.state = Default::default();
                self.effects.feedback.message = Some(
                    "Effects reset. Filter, Modulation, Echo, Robotize, and Reverb are off.".into(),
                );
                self.effects.feedback.error = false;
            }
            effects::Action::Details => self.sample_import.details_open = true,
            effects::Action::Help => self.help.open_tool(help::Topic::Effects),
            effects::Action::None => {}
        }
    }

    fn save_effects_sound(&mut self, source_id: Option<u32>, name: &str) {
        match self.session.processed_pcm(source_id, &self.effects.state) {
            Ok(pcm) => {
                self.effects.feedback.message =
                    Some("Choose a WAV path to save the processed sound.".into());
                self.effects.feedback.error = false;
                let out_name = format!("{name} - effect");
                self.save_pcm(pcm, &out_name, "Effect", self.source_bpm());
            }
            Err(error) => {
                self.effects.feedback.message = Some(error.clone());
                self.effects.feedback.error = true;
                self.error(error);
            }
        }
    }

    fn sample_edit_window(&mut self, ctx: &egui::Context) {
        if !self.sample_edit.open {
            return;
        }
        let mut open = true;
        let source_id = self.source_id();
        let name = self.source_name();
        let metadata = source_id
            .and_then(|id| self.session.library().sample_by_id(id))
            .map(|sample| (u64::from(sample.frame_count), sample.sample_rate));
        let (frames, sample_rate) = metadata.unwrap_or((0, 0));
        self.reset_stale_sample_edit(ctx, source_id, frames);
        let action = sample_editor::show(
            ctx,
            &mut open,
            sample_editor::Source {
                name: &name,
                id: source_id,
                samples: self.session.library().samples,
                catalog_revision: self.session.catalog_revision(),
                frames,
                sample_rate,
                available: metadata.is_some(),
                missing: source_id.is_some_and(|id| self.session.missing_sample(id).is_some()),
                peaks: source_id.map_or(mixjam_techno::application::PeakState::Unavailable, |id| {
                    self.session.sample_peaks(id)
                }),
            },
            &mut self.sample_edit.start,
            &mut self.sample_edit.end,
            &mut self.sample_edit.pitch,
        );
        self.handle_sample_edit_action(action);
        self.sample_edit.open = open;
    }

    /// Reset the trim to the whole source when the open editor shows a new
    /// source or catalog revision. A collapsed editor keeps its trim.
    fn reset_stale_sample_edit(&mut self, ctx: &egui::Context, id: Option<u32>, frames: u64) {
        let source = id.map(|id| (id, self.session.catalog_revision()));
        if !dialog::is_collapsed(ctx, "Sample editor")
            && (self.sample_edit.end == 0 || self.sample_edit.source != source)
        {
            self.sample_edit.source = source;
            self.sample_edit.start = 0;
            self.sample_edit.end = frames;
        }
    }

    fn handle_sample_edit_action(&mut self, action: sample_editor::Action) {
        match action {
            sample_editor::Action::Listen => match self.edited_pcm() {
                Ok(pcm) => self.play_pcm(pcm, "Listening to the sample edit."),
                Err(error) => self.error(error),
            },
            sample_editor::Action::Select(id) => self.selection.sample = Some(id),
            sample_editor::Action::Save => self.save_sample_edit_sound(),
            sample_editor::Action::Details => self.sample_import.details_open = true,
            sample_editor::Action::Help => self.help.open_tool(help::Topic::SampleEditor),
            sample_editor::Action::None => {}
        }
    }

    fn save_sample_edit_sound(&mut self) {
        match self.edited_pcm() {
            Ok(pcm) => {
                let name = format!("{} - edit", self.source_name());
                self.save_pcm(pcm, &name, "Wave", self.source_bpm());
            }
            Err(error) => self.error(error),
        }
    }

    fn stretch_window(&mut self, ctx: &egui::Context) {
        if !self.stretch.open {
            return;
        }
        let source = self.source_id();
        let source_name = self.source_name();
        let source_bpm = self.source_bpm();
        let missing = source.is_some_and(|id| self.session.missing_sample(id).is_some());
        let settings = self.stretch_settings();
        let listening = self.stretch_is_listening();
        let audition = self.stretch.feedback.audition.as_ref();
        let playback_message = self.stretch_playback_message(listening, settings);
        let action = stretch::show(
            ctx,
            &mut self.stretch.open,
            stretch::Source {
                name: &source_name,
                id: source,
                samples: self.session.library().samples,
                catalog_revision: self.session.catalog_revision(),
                missing,
                bpm: source_bpm,
            },
            stretch::Feedback {
                processing: self.session.is_stretching(),
                listening,
                saved: settings.is_some() && self.stretch.feedback.saved == settings,
                audition: audition.map(|heard| {
                    (
                        heard.settings.source_id,
                        heard.settings.source_bpm,
                        heard.settings.target_bpm,
                    )
                }),
                message: self
                    .stretch
                    .feedback
                    .message
                    .as_deref()
                    .or(playback_message.as_deref()),
                error: self.stretch.feedback.error,
            },
            &mut self.stretch.source_bpm,
            &mut self.stretch.target_bpm,
        );
        self.handle_stretch_action(action, settings);
        if self.stretch.open && self.session.is_stretching() {
            ctx.request_repaint_after(Duration::from_millis(16));
        }
    }

    /// The status of a playing preview, and a warning if `settings` changed
    /// after it started.
    fn stretch_playback_message(
        &self,
        listening: bool,
        settings: Option<StretchSettings>,
    ) -> Option<String> {
        let heard = self
            .stretch
            .feedback
            .audition
            .as_ref()
            .filter(|_| listening)?;
        let changed = if Some(heard.settings) != settings {
            " Settings changed since this preview."
        } else {
            ""
        };
        Some(format!(
            "Playing {} at {:.0} to {:.0} BPM.{changed}",
            heard.name, heard.settings.source_bpm, heard.settings.target_bpm,
        ))
    }

    fn handle_stretch_action(
        &mut self,
        action: stretch::Action,
        settings: Option<StretchSettings>,
    ) {
        match action {
            stretch::Action::Select(id) => self.select_stretch_source(id),
            stretch::Action::Listen => self.start_stretch(StretchPurpose::Listen),
            stretch::Action::Save => self.start_stretch(StretchPurpose::Save),
            stretch::Action::Stop => {
                self.stop();
                self.stretch.feedback.message = Some("Preview stopped.".into());
                self.stretch.feedback.error = false;
            }
            stretch::Action::Help => self.help.open_tool(help::Topic::Stretch),
            stretch::Action::Details => self.sample_import.details_open = true,
            stretch::Action::None => {}
        }
        self.finish_stretch_frame(settings);
    }

    fn finish_stretch_frame(&mut self, settings: Option<StretchSettings>) {
        if self.stretch_settings() != settings {
            self.stretch.feedback.saved = None;
            self.stretch.feedback.message = None;
            self.stretch.feedback.error = false;
        }
        if !self.stretch.open {
            self.close_stretch_request();
        }
    }

    fn select_stretch_source(&mut self, id: u32) {
        self.selection.sample = Some(id);
        self.stretch.source_bpm = stretch::clamp_bpm(self.source_bpm());
        self.stretch.feedback.saved = None;
        self.stretch.feedback.message = None;
        self.stretch.feedback.error = false;
    }

    fn recorded_take_window(&mut self, ctx: &egui::Context) {
        let show_take = (self.session.has_recorded_take() && !self.session.is_recording())
            || self.capture_view_is("recorded-take");
        if !show_take {
            self.recording.discard_armed = false;
            return;
        }
        dialog::window("Recorded take")
            .hardware()
            .default_width(400.0)
            .default_height(92.0)
            .fit(true)
            .show(ctx, |ui| {
                ui.label("Unsaved take: stored in memory.");
                if self.recording.discard_armed {
                    let coral = if theme::hardware() {
                        theme::HARDWARE_CORAL
                    } else {
                        roles().coral
                    };
                    ui.colored_label(
                        coral,
                        "Discarding erases this recording. It cannot be undone.",
                    );
                }
                self.recorded_take_buttons(ui);
            });
    }

    fn recorded_take_buttons(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if self.recording.discard_armed {
                if controls::button(ui, "Keep take", controls::ButtonRole::Secondary).clicked() {
                    self.recording.discard_armed = false;
                }
                if controls::button(ui, "Confirm discard", controls::ButtonRole::Danger).clicked() {
                    self.session.discard_recorded_take();
                    self.recording.discard_armed = false;
                    self.message("Recorded take discarded.");
                }
                return;
            }
            if controls::button(ui, "Save take", controls::ButtonRole::Primary).clicked() {
                self.save_recorded_take();
            }
            if controls::button(ui, "Listen", controls::ButtonRole::Secondary).clicked() {
                self.session.preview_recorded_take();
                self.sync_notice();
            }
            ui.add_space(16.0);
            if controls::button(ui, "Discard take", controls::ButtonRole::Danger).clicked() {
                self.recording.discard_armed = true;
            }
        });
    }

    /// The rendered pattern, and a note when it was turned down to stay
    /// within full scale.
    pub(super) fn step_synth_pcm(
        &self,
        state: &StepSynthState,
    ) -> Result<(Pcm, Option<String>), String> {
        let (pcm, turned_down) = self.session.step_synth_pcm(self.source_id(), state)?;
        let note = (turned_down >= 0.05).then(|| {
            format!(
                " It peaked {turned_down:.1} dB over full scale, so all of it plays \
                 {turned_down:.1} dB lower to keep from clipping."
            )
        });
        Ok((pcm, note))
    }

    /// Set the Step synth start to the source's first hit.
    pub(super) fn step_synth_find_start(&mut self) {
        let feedback = match self
            .session
            .step_synth_source(self.source_id(), &self.step_synth.state)
        {
            Ok(source) => {
                let start = mixjam_techno::application::pattern::first_hit(&source);
                self.step_synth.grid.edit("the start change");
                self.step_synth.state.start_ms = start;
                self.step_synth.grid.finish_edit(&self.step_synth.state);
                (format!("Start set to the first hit, {start:.0} ms."), false)
            }
            Err(error) => (format!("Cannot find the first hit: {error}"), true),
        };
        self.step_synth_say(feedback.0, feedback.1);
    }

    /// Show a Step synth message on the status line.
    pub(super) fn step_synth_say(&mut self, text: impl Into<String>, error: bool) {
        let text = text.into();
        if error {
            self.error(text);
        } else {
            self.message(text);
        }
        self.step_synth_notice();
    }

    /// Mark the status line's message as the Step synth's, for the current
    /// source. A later palette source takes it back to the idle hint.
    pub(super) fn step_synth_notice(&mut self) {
        self.step_synth.feedback.source = self
            .step_synth
            .state
            .source
            .is_none()
            .then(|| self.source_id())
            .flatten();
        self.step_synth.feedback.message = Some(self.status.clone());
    }

    pub(super) fn edited_pcm(&self) -> Result<Pcm, String> {
        self.session.edited_pcm(
            self.source_id(),
            self.sample_edit.start,
            self.sample_edit.end,
            self.sample_edit.pitch,
        )
    }

    fn stretch_settings(&self) -> Option<StretchSettings> {
        Some(StretchSettings {
            source_id: self.source_id()?,
            source_bpm: self.stretch.source_bpm,
            target_bpm: self.stretch.target_bpm,
        })
    }

    fn stretch_is_listening(&self) -> bool {
        self.stretch
            .feedback
            .audition
            .as_ref()
            .is_some_and(|heard| {
                self.session.is_previewing()
                    && heard.preview_revision == self.session.preview_revision()
            })
    }

    pub(super) fn start_stretch(&mut self, purpose: StretchPurpose) {
        let Some(settings) = self.stretch_settings() else {
            return;
        };
        match self.session.start_stretch(settings) {
            Ok(()) => {
                self.stretch.feedback.pending = Some(StretchRequest {
                    settings,
                    purpose,
                    name: self.source_name(),
                    catalog_revision: self.session.catalog_revision(),
                    preview_revision: self.session.preview_revision(),
                });
                self.stretch.feedback.message = Some("Processing sound...".into());
                self.stretch.feedback.error = false;
                self.stretch.feedback.saved = None;
            }
            Err(error) => {
                self.stretch.feedback.message = Some(format!("Cannot process the sound: {error}"));
                self.stretch.feedback.error = true;
                self.error(error);
            }
        }
    }

    pub(super) fn poll_stretch(&mut self) {
        let Some((settings, result)) = self.session.take_stretch_result() else {
            return;
        };
        let Some(request) = self.stretch.feedback.pending.take() else {
            return;
        };
        if !self.stretch.open
            || settings != request.settings
            || Some(settings) != self.stretch_settings()
            || request.catalog_revision != self.session.catalog_revision()
        {
            self.stretch.feedback.message =
                Some("Settings changed. Process the sound again.".into());
            self.stretch.feedback.error = false;
            return;
        }
        if matches!(request.purpose, StretchPurpose::Listen)
            && request.preview_revision != self.session.preview_revision()
        {
            self.stretch.feedback.message =
                Some("Preview cancelled by another playback action.".into());
            self.stretch.feedback.error = false;
            return;
        }
        match result {
            Ok(pcm) => match request.purpose {
                StretchPurpose::Listen => {
                    self.play_pcm(pcm, "Listening to the stretched sound.");
                    self.stretch.feedback.error = self.status_error;
                    self.stretch.feedback.message =
                        Some(format!("Cannot play the preview: {}", self.status));
                    if !self.status_error {
                        self.stretch.feedback.message = None;
                        self.stretch.feedback.audition = Some(StretchAudition {
                            settings,
                            name: request.name,
                            preview_revision: self.session.preview_revision(),
                        });
                    }
                }
                StretchPurpose::Save => {
                    self.stretch.feedback.message =
                        Some("Choose where to save the stretched sound.".into());
                    self.ask_path(FileRequest::SaveSound {
                        pcm,
                        name: format!("{} - stretch", request.name),
                        group: "Wave",
                        source_bpm: settings.target_bpm,
                        stretch: Some(settings),
                    });
                }
            },
            Err(error) => {
                self.stretch.feedback.message = Some(format!("Cannot process the sound: {error}"));
                self.stretch.feedback.error = true;
                self.error(error);
            }
        }
    }

    pub(super) fn close_stretch_request(&mut self) {
        if self.stretch.feedback.pending.take().is_some() {
            self.session.abandon_stretch();
            self.stretch.feedback.message = Some("Processing request cancelled.".into());
            self.stretch.feedback.error = false;
        }
    }
}
