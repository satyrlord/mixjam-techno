//! What the window reports back to an agent: the state of the song and the
//! windows, the status line, the outcome of a request, and the lookup of the
//! controls and sounds a request names.
use super::*;
use mixjam_techno::application::pattern;

impl MixJamApp {
    pub(super) fn agent_target(
        &self,
        ctx: &egui::Context,
        target: &str,
        window: Option<String>,
        role: Option<String>,
        index: Option<usize>,
    ) -> Result<UiNode, String> {
        let node = find(
            &self.agent_nodes(ctx),
            target,
            window.as_deref(),
            role.as_deref(),
            index,
        )?;
        if node.enabled {
            Ok(node)
        } else {
            Err(match self.blocking_modal(ctx) {
                Some(modal) if node.window.as_deref() != Some(modal) => format!(
                    "\"{}\" is disabled while the {modal} modal is open.",
                    node.label
                ),
                _ => format!("\"{}\" is disabled.", node.label),
            })
        }
    }

    /// The control that has the keyboard focus, as `ui` lists it. `None`
    /// when no control has focus, or the focused widget has no accessible
    /// node.
    pub(super) fn agent_focus(&self, ctx: &egui::Context) -> Option<UiNode> {
        // Keyboard requests go to the main window, even if a deferred
        // Visualizer pass was the last pass that egui finished.
        let focused = ctx.with_plugin(|tap: &mut TreeTap| tap.root_focus)??;
        let id = format!("#{}", focused.0);
        self.viewport_nodes(ctx, egui::ViewportId::ROOT)
            .into_iter()
            .find(|node| node.id == id)
    }

    /// A sound by id, or by a name that only one sound has.
    pub(super) fn agent_sample(&self, sample: &Value) -> Result<u32, String> {
        let library = self.session.library();
        match sample {
            Value::Number(id) if id.fract() == 0.0 && (0.0..=f64::from(u32::MAX)).contains(id) => {
                let id = *id as u32;
                if library.sample_by_id(id).is_some() || self.session.missing_sample(id).is_some() {
                    Ok(id)
                } else {
                    Err(format!("No sound has the id {id}."))
                }
            }
            Value::Text(name) => {
                let named: Vec<&Sample> = library
                    .samples
                    .iter()
                    .filter(|sample| sample.name.eq_ignore_ascii_case(name))
                    .collect();
                match named[..] {
                    [sample] => Ok(sample.id),
                    [] => Err(format!(
                        "No sound is named \"{name}\". Use `samples search=` to find one."
                    )),
                    _ => Err(format!(
                        "{} sounds are named \"{name}\". Use one of these ids: {}.",
                        named.len(),
                        named
                            .iter()
                            .map(|sample| format!("{} ({})", sample.id, sample.group_name))
                            .collect::<Vec<_>>()
                            .join(", ")
                    )),
                }
            }
            _ => Err("Give the sound as an id or a name.".into()),
        }
    }

    fn open_windows(&self) -> Vec<String> {
        if self.session.is_player_mode() {
            let mut windows = vec!["Player".into()];
            if self.options.is_some() {
                windows.push(options::labels::WINDOW.into());
            }
            if self.visualizer.open {
                windows.push("Visualizer".into());
            }
            return windows;
        }
        let eq = self.eq_track.map(|track| format!("Track {} EQ", track + 1));
        [
            (self.help.main, "Help"),
            (self.help.stretch, "Time Stretcher help"),
            (self.help.effects, "Effect Studio help"),
            (self.help.step_synth, "Step synth help"),
            (self.help.sample_edit, "Sample editor help"),
            (self.help.master, "Mastering help"),
            (self.help.fx_returns, "FX returns help"),
            (self.options.is_some(), options::labels::WINDOW),
            (self.sample_import.details_open, "Import details"),
            (self.effects.open, "Effect Studio"),
            (self.fx_deep_edit.is_some(), fx::DEEP_EDIT_TITLE),
            (self.master_deep_edit.is_some(), master::DEEP_EDIT_TITLE),
            (self.board_shown(BottomModule::StepSynth), "Step synth"),
            (self.sample_edit.open, "Sample editor"),
            (self.stretch.open, "Time Stretcher"),
            (self.album_review.open, album_review::TITLE),
            (self.visualizer.open, "Visualizer"),
            (
                self.visualizer.export_dialog.open,
                visualizer::export_dialog::WINDOW_TITLE,
            ),
            (
                self.session.has_recorded_take() && !self.session.is_recording(),
                "Recorded take",
            ),
        ]
        .into_iter()
        .filter(|(open, _)| *open)
        .map(|(_, title)| title.to_owned())
        .chain(eq)
        .collect()
    }

    fn agent_status(&self) -> Status {
        Status {
            text: self.status.clone(),
            error: self.status_error,
        }
    }

    pub(super) fn agent_outcome(
        &self,
        ctx: &egui::Context,
        clips: Vec<u64>,
        control: Option<String>,
    ) -> Outcome {
        Outcome {
            status: self.agent_status(),
            modal: self.blocking_modal(ctx),
            windows: self.open_windows(),
            closing: self.files.allow_close,
            clips,
            control: control
                .and_then(|id| self.agent_nodes(ctx).into_iter().find(|node| node.id == id)),
        }
    }

    fn agent_busy(&self) -> wire::Busy {
        let mut busy = wire::busy(&self.session);
        busy.exporting |= self.is_video_exporting();
        busy
    }

    fn agent_path_prompt(&self) -> Option<PathPromptView> {
        let prompt = self.files.path_prompt.as_ref()?;
        let spec = self.path_spec(&prompt.request);
        Some(PathPromptView {
            title: spec.title,
            kind: match spec.kind {
                PathKind::OpenFile => "open_file",
                PathKind::SaveFile => "save_file",
                PathKind::Folder => "folder",
            },
            extensions: spec
                .filter
                .map(|(_, extensions)| extensions.to_vec())
                .unwrap_or_default(),
            suggested_name: spec.file_name,
            error: prompt.error.clone(),
        })
    }

    pub(super) fn agent_state(&self, ctx: &egui::Context) -> StateView {
        let mut song = wire::song_view(&self.session);
        if let Some(lanes) = self.score.rect {
            for (view, clip) in song.clips.iter_mut().zip(&self.session.project().clips) {
                let rect = self.clip_rect(clip, lanes);
                view.rect = (rect != Rect::NOTHING).then(|| rect_view(rect));
            }
        }
        StateView {
            version: mixjam_techno::application::APP_VERSION,
            song,
            options: self.session.options().clone(),
            options_revision: self.session.options_revision(),
            options_error: self.session.options_error().map(str::to_owned),
            audio_apply_blocked_reason: self
                .session
                .audio_options_blocked_reason()
                .map(str::to_owned),
            playback_buffer: self.session.buffer_status(),
            transport: wire::transport(&self.session),
            status: self.agent_status(),
            modal: self.blocking_modal(ctx),
            path_prompt: self.agent_path_prompt(),
            focus: self.agent_focus(ctx),
            windows: self.open_windows(),
            selection: Selection {
                sample: self.selection.sample,
                clips: self.selection.clips.iter().copied().collect(),
            },
            tools: Tools {
                erase: self.score_tools.erase,
                follow: self.score.follow_playhead,
                zoom: self.score.zoom,
                record_track: self.recording.track + 1,
            },
            busy: self.agent_busy(),
            arrangement: self.agent_arrangement_view(),
            step_synth: self.agent_step_synth(),
        }
    }

    fn agent_arrangement_view(&self) -> Option<ArrangementView> {
        use crate::lanes::ArrangementRow;
        use wire::ArrangementRowView;
        let score = &self.score;
        let (lanes, visible) = score.rect.zip(score.drop_rect)?;
        let rows = score.rows.iter().map(|&row| match row {
            ArrangementRow::GroupHeader(group) => ArrangementRowView::Group { group: group + 1 },
            ArrangementRow::Track(track) if Some(track) == score.add_track => {
                ArrangementRowView::Add { track: track + 1 }
            }
            ArrangementRow::Track(track) => ArrangementRowView::Track { track: track + 1 },
        });
        Some(ArrangementView {
            visible: rect_view(visible),
            left: lanes.left(),
            top: lanes.top(),
            bar_width: score.bar_width,
            row_height: score.row_height,
            tracks: score.tracks.iter().map(|track| track + 1).collect(),
            rows: rows.collect(),
        })
    }

    fn agent_step_synth(&self) -> wire::StepSynthView {
        let board = &self.step_synth;
        let state = &board.state;
        wire::StepSynthView {
            shown: self.board_shown(BottomModule::StepSynth),
            effects_shown: board.effects_expanded,
            tools_open: board.grid.tools_open(),
            source_mode: state.source_mode,
            preset: pattern::matching_step_synth_preset(state),
            view_bar: board.bar + 1,
            octave: board.grid.octave,
            selection: board
                .grid
                .selection
                .map(|(first, last)| [first + 1, last + 1]),
            value_lane: board.grid.lane.label(),
            mixed_lanes: pattern::Lane::ALL
                .into_iter()
                .filter(|lane| {
                    pattern::LaneTarget {
                        lane: *lane,
                        voice: board.grid.drum_voice,
                        selection: board.grid.selection,
                    }
                    .mixed(state)
                })
                .map(pattern::Lane::label)
                .collect(),
            root_name: pattern::ROOTS[usize::from(state.root % 12)],
            notes: step_notes(state),
            drums: drum_view(state, board.grid.drum_voice),
            pattern: state.clone(),
        }
    }
}

fn step_notes(state: &StepSynthState) -> Vec<wire::StepNoteView> {
    if state.source_mode == pattern::SourceMode::Drums {
        return Vec::new();
    }
    pattern::note_steps(&state.steps)
        .into_iter()
        .filter_map(|step| {
            let note = state.steps[step];
            let Trig::Note(pitch) = note.trig else {
                return None;
            };
            Some(wire::StepNoteView {
                step: step + 1,
                pitch,
                note: pattern::ROOTS[usize::from(pitch.rem_euclid(12) as u8)],
                steps: pattern::note_end(&state.steps, step) - step + 1,
                velocity: note.velocity,
                accent: note.accent,
                slide: note.slide,
            })
        })
        .collect()
}

fn drum_view(state: &StepSynthState, selected: usize) -> Option<wire::StepDrumsView> {
    let drums = state.active_drums()?;
    let rows = drums.voices.iter().enumerate().map(|(index, voice)| {
        let triggers = voice
            .steps
            .iter()
            .enumerate()
            .filter_map(|(step, hit)| hit.trigger.then_some(step + 1))
            .collect();
        wire::DrumRowView {
            name: drums.kit.voice_name(index),
            cycle_length: voice.cycle_length.unwrap_or(state.length),
            triggers,
        }
    });
    Some(wire::StepDrumsView {
        kit: drums.kit.name(),
        voice: selected + 1,
        voice_name: drums.kit.voice_name(selected),
        rows: rows.collect(),
    })
}
