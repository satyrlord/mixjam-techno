//! Input outside the widgets: the window's keyboard shortcuts, the capture
//! keys, and song files dropped on the window.
use super::*;

impl MixJamApp {
    /// Open the first song file dropped on the window, and mark the window
    /// while a file hovers over it.
    pub(super) fn file_drop(&mut self, ctx: &egui::Context) {
        let is_song = |path: &Path| self.is_song_path(path);
        let (hovered, dropped) = ctx.input(|input| {
            let hovered = &input.raw.hovered_files;
            let valid = hovered
                .iter()
                .filter_map(|file| file.path.as_deref())
                .any(is_song);
            (
                (!hovered.is_empty()).then_some(valid),
                input.raw.dropped_files.clone(),
            )
        });
        if let Some(song) = hovered {
            paint_drop(ctx, song);
        }
        if dropped.is_empty() {
            return;
        }
        let Some(path) = dropped
            .into_iter()
            .filter_map(|file| file.path)
            .find(|path| is_song(path))
        else {
            self.error(format!(
                "Cannot open the dropped file: songs are .{} files.",
                self.song_extensions().join(", .")
            ));
            return;
        };
        if let Some(identity) = self.blocking_modal(ctx) {
            self.error(format!(
                "Finish or cancel {identity} before starting another file action."
            ));
            return;
        }
        self.request_action(PendingAction::OpenPath(path), ctx);
    }

    pub(super) fn capture_keyboard(&mut self, ctx: &egui::Context) {
        // F12 saves what playback just played, wherever the focus is: the
        // user presses it while hearing a fault. Once per press.
        let capture = ctx.input_mut(|input| {
            let pressed = input.events.iter().any(|event| {
                matches!(
                    event,
                    egui::Event::Key {
                        key: egui::Key::F12, pressed: true, repeat: false, modifiers, ..
                    } if modifiers.is_none()
                )
            });
            input.consume_key(egui::Modifiers::NONE, egui::Key::F12);
            pressed
        });
        if capture {
            // The session puts the result in the status line, error or not.
            let _ = self.session.save_playback_capture("Saved with F12");
        }
    }

    pub(super) fn keyboard(&mut self, ctx: &egui::Context) {
        // The Step synth board, if it showed last frame.
        let synth_board = self
            .step_synth
            .grid
            .take_board()
            .zip(self.step_synth.toolbar.take())
            .map(|(body, (toolbar, layer))| (body.union(toolbar), layer));
        if self.command_window_shortcut(ctx) {
            return;
        }
        if self.utility_keyboard(ctx) {
            return;
        }
        let focused = ctx.memory(|memory| memory.focused());
        // A value that is being typed keeps every key.
        if focused.is_some_and(|id| egui::TextEdit::load_state(ctx, id).is_some()) {
            return;
        }
        if self.pattern_tools_keyboard(ctx) {
            return;
        }
        // A focused button or switch takes Space itself. A dial or fader uses
        // only arrows, Home, and End, so the transport keeps Space there.
        let free = focused.is_none();
        let transport = free || focused == controls::arrow_key_focus(ctx);
        self.transport_shortcuts(ctx, free, transport);
        self.synth_shortcuts(ctx, synth_board, focused);
        self.file_and_edit_shortcuts(ctx);
        self.workspace_shortcuts(ctx, transport);
    }

    /// The popup has its own layer. Keep shortcuts on the board even
    /// where the popup extends above the board into the arrangement.
    fn pattern_tools_keyboard(&mut self, ctx: &egui::Context) -> bool {
        if !self.step_synth.grid.popup_open(ctx) {
            return false;
        }
        if let Some(redo) = history_key(ctx) {
            self.dismiss_pattern_tools(ctx);
            self.step_synth_undo(redo);
        }
        true
    }

    fn command_window_shortcut(&mut self, ctx: &egui::Context) -> bool {
        // The command list owns the keys while it is open.
        if self.commands.is_some() {
            return true;
        }
        if ctx.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, egui::Key::Comma)) {
            self.run_command(commands::Command::Options, ctx);
            return true;
        }
        if ctx.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, egui::Key::K)) {
            self.commands = Some(commands::CommandList::default());
            return true;
        }
        false
    }

    fn utility_keyboard(&self, ctx: &egui::Context) -> bool {
        // A window with a form ring keeps Tab inside it while it is on top.
        let ringed = [
            (self.options.is_some(), options::labels::WINDOW),
            (self.sample_libraries_open(), libraries::TITLE),
            (
                self.visualizer.export_dialog.open,
                visualizer::export_dialog::WINDOW_TITLE,
            ),
        ]
        .into_iter()
        .find(|(open, identity)| {
            *open && !dialog::is_collapsed(ctx, identity) && dialog::top_window(ctx, identity)
        });
        let Some((_, identity)) = ringed else {
            return false;
        };
        if !egui::Popup::is_any_open(ctx)
            && let Some(reverse) = tab_direction(ctx)
        {
            form::ring::cycle(ctx, identity, reverse);
        }
        true
    }

    fn transport_shortcuts(&mut self, ctx: &egui::Context, free: bool, transport: bool) {
        if transport && pressed_once(ctx, egui::Key::Space) {
            self.run_command(commands::Command::PlayPause, ctx);
        }
        if !free {
            return;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Delete)) {
            self.run_command(commands::Command::Delete, ctx);
        }
        if ctx.input(|i| i.modifiers.shift) && pressed_once(ctx, egui::Key::F10) {
            self.clip_menu.by_key = true;
        }
    }

    fn synth_shortcuts(
        &mut self,
        ctx: &egui::Context,
        synth_board: Option<(Rect, egui::LayerId)>,
        focused: Option<egui::Id>,
    ) {
        let focus_in_synth = board_has_focus(ctx, synth_board, focused);
        if synth_board.is_some()
            && (focused.is_none() || focus_in_synth)
            && plain_key(ctx, egui::Key::L)
        {
            self.run_command(commands::Command::StepSynthListen, ctx);
        }
        let Some(redo) = history_key(ctx) else {
            return;
        };
        if focus_in_synth
            || synth_board.is_some_and(|(board, layer)| pointer_over_board(ctx, board, layer))
        {
            self.step_synth_undo(redo);
        } else {
            self.history_step(redo);
        }
    }

    fn file_and_edit_shortcuts(&mut self, ctx: &egui::Context) {
        if !ctx.input(|i| i.modifiers.command) {
            return;
        }
        use commands::Command;
        let (save, open) = if ctx.input(|i| i.modifiers.shift) {
            (Command::SaveAs, Command::RecentFiles)
        } else {
            (Command::Save, Command::Open)
        };
        for (key, command) in [
            (egui::Key::S, save),
            (egui::Key::N, Command::New),
            (egui::Key::O, open),
            (egui::Key::A, Command::SelectAll),
            (egui::Key::D, Command::Duplicate),
        ] {
            if pressed_once(ctx, key) {
                self.run_command(command, ctx);
            }
        }
    }

    fn workspace_shortcuts(&mut self, ctx: &egui::Context, transport: bool) {
        // F1 opens and closes Help, as the header's Help button does.
        if pressed_once(ctx, egui::Key::F1) {
            if self.help.main {
                self.help.main = false;
            } else {
                self.run_command(commands::Command::Help, ctx);
            }
        }
        if plain_key(ctx, egui::Key::F9) {
            self.run_command(commands::Command::Visualizer, ctx);
        }
        // F maximises the score or restores it; typing already returned.
        if plain_key(ctx, egui::Key::F) {
            self.run_command(commands::Command::Maximise, ctx);
        }
        self.cancel_score_gesture_on_escape(ctx, transport);
    }

    fn cancel_score_gesture_on_escape(&mut self, ctx: &egui::Context, transport: bool) {
        // Escape in an open popup closes only the popup.
        if transport
            && !egui::Popup::is_any_open(ctx)
            && ctx.input(|i| i.key_pressed(egui::Key::Escape))
        {
            self.gestures.drag = None;
            self.gestures.handle_drag = None;
            self.gestures.automation_drag = None;
            self.gestures.marquee_origin = None;
            self.score.loop_start = None;
            self.session.end_automation_gesture();
            self.score_tools.erase = false;
            self.selection.place_on_click = false;
        }
    }
}

fn board_has_focus(
    ctx: &egui::Context,
    board: Option<(Rect, egui::LayerId)>,
    focus: Option<egui::Id>,
) -> bool {
    board.is_some_and(|(board, layer)| {
        focus
            .and_then(|id| ctx.read_response(id))
            .is_some_and(|response| {
                response.layer_id == layer && board.intersects(response.interact_rect)
            })
    })
}

fn pointer_over_board(ctx: &egui::Context, board: Rect, layer: egui::LayerId) -> bool {
    ctx.pointer_hover_pos()
        .is_some_and(|at| board.contains(at) && ctx.layer_id_at(at) == Some(layer))
}

fn tab_direction(ctx: &egui::Context) -> Option<bool> {
    ctx.input_mut(|input| {
        if input.consume_key(egui::Modifiers::SHIFT, egui::Key::Tab) {
            Some(true)
        } else if input.consume_key(egui::Modifiers::NONE, egui::Key::Tab) {
            Some(false)
        } else {
            None
        }
    })
}

fn history_key(ctx: &egui::Context) -> Option<bool> {
    ctx.input(|i| {
        if !i.modifiers.command {
            None
        } else if i.key_pressed(egui::Key::Z) {
            Some(i.modifiers.shift)
        } else if i.key_pressed(egui::Key::Y) {
            Some(true)
        } else {
            None
        }
    })
}

pub(super) fn plain_key(ctx: &egui::Context, key: egui::Key) -> bool {
    ctx.input(|i| i.modifiers.is_none()) && !egui::Popup::is_any_open(ctx) && pressed_once(ctx, key)
}

/// Held keys repeat. A toggle or a file action must run once per press.
pub(super) fn pressed_once(ctx: &egui::Context, key: egui::Key) -> bool {
    ctx.input(|i| {
        i.events.iter().any(|event| {
            matches!(
                event,
                egui::Event::Key { key: pressed, pressed: true, repeat: false, .. }
                    if *pressed == key
            )
        })
    })
}

fn paint_drop(ctx: &egui::Context, song: bool) {
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::new("file-drop"),
    ));
    let screen = ctx.viewport_rect();
    painter.rect_filled(screen, 0.0, Color32::from_black_alpha(150));
    painter.rect_stroke(
        screen.shrink(12.0),
        8.0,
        Stroke::new(3.0_f32, roles().accent),
        egui::StrokeKind::Inside,
    );
    painter.text(
        screen.center(),
        Align2::CENTER_CENTER,
        if song {
            "Drop to open the song"
        } else {
            "Only song files open here"
        },
        FontId::proportional(24.0),
        Color32::WHITE,
    );
}
