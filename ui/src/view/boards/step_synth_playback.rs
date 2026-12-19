//! Listen and staged Pattern tools previews share the normal render path.
//! The audio revision keeps closing the popup from stopping a newer sound.
use super::*;

impl MixJamApp {
    pub(super) fn handle_pattern_playback(&mut self, action: step_synth::Action) -> bool {
        use step_synth::Action;
        match action {
            Action::Listen => self.step_synth_listen(),
            Action::Stop => self.stop_step_synth(),
            Action::PreviewTool(op) if self.step_synth.grid.tools_open() => {
                self.play_pattern(Some(op))
            }
            Action::CancelToolPreview => self.cancel_tool_preview(),
            _ => return false,
        }
        true
    }

    /// The Listen key and L toggle a preview of the current pattern.
    pub(crate) fn step_synth_listen(&mut self) {
        if self.step_synth_playing().is_some() {
            self.stop_step_synth();
        } else {
            self.play_pattern(None);
        }
    }

    fn stop_step_synth(&mut self) {
        let Some(heard) = self.step_synth.listening.take() else {
            return;
        };
        if heard.is_current(
            self.session.is_previewing(),
            self.session.preview_revision(),
        ) {
            // Cancel and Apply must keep the notice from the latest edit.
            self.session.pause();
            self.session.take_notice();
            if !heard.tool || self.status.starts_with("Listening to the Step synth") {
                self.step_synth_say("Preview stopped.", false);
            }
        }
    }

    fn play_pattern(&mut self, tool: Option<pattern::Transform>) {
        let board = &self.step_synth;
        let staged = tool.map(|op| board.grid.preview_tool(&board.state, op));
        let state = staged.as_ref().unwrap_or(&board.state);
        let (pcm, note) = match self.step_synth_pcm(state) {
            Ok(render) => render,
            Err(error) => return self.step_synth_say(error, true),
        };
        let (bpm, length, swing) = (state.bpm, state.playback_steps(), state.swing);
        let previous = self.session.preview_revision();
        let kind = tool.map_or_else(
            || "pattern".to_owned(),
            |op| format!("{} preview", op.name()),
        );
        self.play_pcm(
            pcm,
            &format!(
                "Listening to the Step synth {kind}.{}",
                note.unwrap_or_default()
            ),
        );
        let revision = self.session.preview_revision();
        if self.session.is_previewing() && revision != previous {
            self.step_synth.listening = Some(StepSynthAudition {
                start: std::time::Instant::now(),
                bpm,
                length,
                swing,
                preview_revision: revision,
                tool: tool.is_some(),
            });
        }
        self.step_synth_notice();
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

    pub(crate) fn cancel_tool_preview(&mut self) {
        if self
            .step_synth
            .listening
            .as_ref()
            .is_some_and(|heard| heard.tool)
        {
            self.stop_step_synth();
        }
    }

    pub(crate) fn dismiss_pattern_tools(&mut self, ctx: &egui::Context) {
        self.step_synth.grid.close_tools(ctx);
        self.cancel_tool_preview();
    }

    pub(super) fn reconcile_pattern_tools(&mut self, ctx: &egui::Context) {
        if !self.step_synth.grid.tools_open() {
            self.cancel_tool_preview();
        }
        if self.step_synth.grid.popup_open(ctx)
            && (self.step_synth.effects_expanded || self.blocking_modal(ctx).is_some())
        {
            self.dismiss_pattern_tools(ctx);
        }
    }
}
