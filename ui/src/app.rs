//! The application struct and its frame hooks. `MixJamApp` owns the view state and
//! submits commands to the headless session; this module builds it, polls the
//! session once per frame, and implements the `eframe` application trait.
use super::*;
#[path = "app/capture_setup.rs"]
mod capture_setup;

/// The boards of the lower panel. The tool rail chooses one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum BottomModule {
    #[default]
    Mixer,
    Mastering,
    FxReturns,
    StepSynth,
}

impl BottomModule {
    /// Tab order.
    pub(super) const ALL: [Self; 4] = [
        Self::Mixer,
        Self::Mastering,
        Self::FxReturns,
        Self::StepSynth,
    ];

    /// The score toolbar, its ruler, and a 150-point lane viewport.
    pub(super) const ARRANGEMENT_RESERVE: f32 = 105.0 + 150.0;

    /// The panel minimum for a window whose content area is `available` points
    /// high. Mixer prefers 400 points, and Mastering and Effects the height of
    /// their whole boards. A short window reduces each, down to 370, so the
    /// arrangement keeps its toolbar and ruler and a 150-point lane viewport;
    /// Mixer's gain rail shortens and the boards scroll.
    pub(super) fn minimum_height(self, available: f32) -> f32 {
        let preferred = match self {
            Self::Mixer => 400.0,
            Self::Mastering => master::MODULE_HEIGHT,
            Self::FxReturns => fx::MODULE_HEIGHT,
            Self::StepSynth => step_synth::MODULE_HEIGHT,
        };
        let floor = 370.0_f32.min(preferred);
        (available - Self::ARRANGEMENT_RESERVE).clamp(floor, preferred)
    }

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Mixer => "Mixer",
            Self::Mastering => "Mastering",
            Self::FxReturns => "FX returns",
            Self::StepSynth => "Step synth",
        }
    }
}

/// Native frontend. It owns view state and submits commands to the headless session.
pub struct MixJamApp {
    pub(super) player: player::PlayerView,
    pub(super) session: Session,
    pub(super) status: String,
    pub(super) status_error: bool,
    /// The status line's recent messages, for its popup and its settling.
    pub(super) status_log: StatusLog,
    /// The selected sound, clips, and track.
    pub(super) selection: selection::SelectionState,
    /// The folding panels around the score.
    pub(super) panels: room::Panels,
    /// The score's zoom, follow mode, and layout as last drawn.
    pub(super) score: ScoreState,
    /// What the score toolbar's lane menu and Erase switch show.
    pub(super) score_tools: ScoreTools,
    /// The pointer drags on the score.
    pub(super) gestures: drag::Gestures,
    /// The lane context menu.
    pub(super) clip_menu: ClipMenu,
    /// The waveforms and Step synth patterns that clips paint.
    pub(super) clip_paint: ClipPaintCache,
    /// The song overview above the score.
    pub(super) overview: overview::OverviewState,
    /// The section bookmarks on the bar ruler.
    pub(super) sections: SectionState,
    /// The lower panel's boards.
    pub(super) boards: BoardsState,
    /// The Step synth board's pattern and file.
    pub(super) step_synth: StepSynthBoard,
    /// The Sounds panel's filters, sort, and list.
    pub(super) sounds: sounds::SoundsPanel,
    /// The command list (Ctrl+K) while it is open.
    pub(super) commands: Option<commands::CommandList>,
    /// The Recent files list while it is open.
    pub(super) recent_files: Option<recent_files::RecentList>,
    /// The tool rail's icons, once loaded, or why they could not load.
    pub(super) rail_icons: Option<Result<Arc<RailIcons>, String>>,
    /// The Options window and its draft while it is open.
    pub(super) options: Option<options::OptionsWindow>,
    /// The sample libraries and their scan.
    pub(super) libraries: libraries::LibrariesState,
    /// The Download Manager window and background update/backdrop service.
    pub(super) downloads: downloads::DownloadsState,
    pub(super) help: modals::HelpWindows,
    /// The sample conflict resolver.
    pub(super) conflicts: modals::SampleConflicts,
    /// The Import sound window and the Import details window.
    pub(super) sample_import: SampleImport,
    pub(super) effects: EffectsWindow,
    pub(super) sample_edit: SampleEditWindow,
    pub(super) stretch: StretchWindow,
    /// The track whose channel EQ window is open.
    pub(super) eq_track: Option<usize>,
    /// The FX bus open in the Deep Edit floating window, if any.
    pub(super) fx_deep_edit: Option<usize>,
    /// The mastering pedal open in Mastering Deep Edit, if any.
    pub(super) master_deep_edit: Option<PedalKind>,
    pub(super) album_review: AlbumReviewWindow,
    pub(super) visualizer: visualizer::VisualizerWindow,
    /// The recording destination and the recorded take's discard.
    pub(super) recording: RecordingState,
    /// The unsaved-changes flow and the typed path prompt.
    pub(super) files: FileRequests,
    /// The UI capture that a capture run writes.
    pub(super) capture: CaptureState,
    /// The agent control channel, when the application was started with one.
    pub(super) agent: Option<agent::Driver>,
    /// Error slot populated if writing a UI verification capture fails.
    pub(super) capture_error: Option<Arc<std::sync::Mutex<Option<String>>>>,
}

/// A UI capture: where it goes, its progress, and the views it prepares.
#[derive(Default)]
pub(super) struct CaptureState {
    pub(super) path: Option<PathBuf>,
    view: String,
    requested: bool,
    pass: u32,
    pub(super) last_track: bool,
    pub(super) transport_focus: bool,
    pub(super) focus_ready: bool,
}

impl CaptureState {
    fn ready_to_request(&self, session: &Session) -> bool {
        !self.requested
            && self.pass >= 3
            && session.loading_state().is_none()
            && !session.editor_loading()
            && !session.visible_peaks_pending()
    }
}

/// The first status line: a startup notice, or the idle text.
pub(super) fn startup_status(session: &mut Session) -> (String, bool) {
    if session.is_player_mode() {
        return session
            .take_notice()
            .unwrap_or_else(|| ("Load a song or select Edit.".into(), false));
    }
    session
        .take_notice()
        .unwrap_or_else(|| (DEFAULT_STATUS.into(), false))
}

/// The effect settings with every optional group switched on, for the capture
/// views that show the groups open.
fn every_effect() -> EffectsState {
    let mut state = EffectsState {
        dirty: 0.2,
        ..Default::default()
    };
    state.filter.enabled = true;
    state.modulation.enabled = true;
    state.echo.enabled = true;
    state.robotize.enabled = true;
    state.reverb.enabled = true;
    state
}

/// The Options window that a capture view shows, if it shows one. Two of
/// them add unapplied edits on two pages, and one asks to discard them.
fn options_for_capture(session: &Session, view: &str) -> Option<options::OptionsWindow> {
    use mixjam_techno::application::options::StartingModule;
    let page = match view {
        "options-audio" => options::Page::Audio,
        "options-workspace" | "options-unapplied" | "options-discard" => options::Page::Workspace,
        "options-libraries" | "libraries" | "library-tempos" | "library-expanded"
        | "library-providers" => options::Page::Libraries,
        "options-visualizer" => options::Page::Visualizer,
        "options-updates" => options::Page::Updates,
        _ => return None,
    };
    let mut window = options::OptionsWindow::new(session, page);
    if matches!(view, "options-unapplied" | "options-discard") {
        window.values.preview_muted = !window.values.preview_muted;
        window.values.follow_on_startup = !window.values.follow_on_startup;
        window.values.starting_module = StartingModule::Mixer;
        window.confirm_discard = view == "options-discard";
    }
    Some(window)
}

impl MixJamApp {
    pub fn new(cc: &eframe::CreationContext<'_>, mut session: Session) -> Result<Self, String> {
        theme::adopt(&cc.egui_ctx, session.options().theme);
        let (status, status_error) = startup_status(&mut session);
        let app = Self::with_capture(session, status, status_error, capture_env())?;
        if app.capture.path.is_some() {
            cc.egui_ctx.style_mut(|style| {
                style.animation_time = 0.0;
                style.scroll_animation = egui::style::ScrollAnimation::none();
            });
        } else if app.session.options().check_updates_on_startup
            && !mixjam_techno::application::TEST_SUPPORT
        {
            app.downloads.service.check_updates(true);
        }
        Ok(app)
    }

    pub fn set_capture_error_slot(&mut self, slot: Arc<std::sync::Mutex<Option<String>>>) {
        self.capture_error = Some(slot);
    }

    /// Show the fallback tempo that the current sample folder was scanned with.
    pub fn set_fallback_bpm(&mut self, bpm: f64) {
        self.libraries.fallback_bpm = bpm;
    }

    pub fn set_startup_messages(&mut self, messages: &[String]) {
        if !messages.is_empty() {
            let messages = messages.join(" ");
            self.status = if self.status == DEFAULT_STATUS {
                messages
            } else {
                format!("{} {messages}", self.status)
            };
            self.status_error = true;
        }
    }

    #[cfg(test)]
    pub(super) fn from_session(session: Session, status: String, status_error: bool) -> Self {
        Self::with_capture(session, status, status_error, (None, String::new())).unwrap()
    }

    pub(super) fn with_capture(
        mut session: Session,
        status: String,
        status_error: bool,
        (capture_path, capture_view): (Option<PathBuf>, String),
    ) -> Result<Self, String> {
        let (status, status_error) = prepare_startup(
            &mut session,
            capture_path.is_some(),
            &capture_view,
            status,
            status_error,
        )?;
        let import_path = capture_import_path(&session, &capture_view);
        let needs_sample_folder =
            session.library().samples.is_empty() && session.project().clips.is_empty();
        let startup_scan = session.wave_scan().is_some();
        let selected_sample = capture_selected_sample(&session, &capture_view);
        let follow_on_startup = session.options().follow_on_startup;
        let starting_module = starting_board_for(session.options().starting_module);
        let mut options_window = options_for_capture(&session, &capture_view);
        if options_window.is_none()
            && !session.is_player_mode()
            && needs_sample_folder
            && !capture_view.starts_with("options")
        {
            options_window = Some(options::OptionsWindow::new(
                &session,
                options::Page::Libraries,
            ));
        }
        let (selection, panels) =
            capture_selection_and_panels(&session, &capture_view, selected_sample);
        let (boards, step_synth) = capture_boards_and_windows(&capture_view, starting_module);
        let (effects, sample_edit, stretch) = capture_tool_windows(&capture_view);
        let mut app = Self {
            player: Default::default(),
            session,
            status,
            status_error,
            status_log: StatusLog::default(),
            selection,
            panels,
            score: ScoreState {
                follow_playhead: follow_on_startup,
                ..Default::default()
            },
            score_tools: ScoreTools {
                automation_lane: matches!(capture_view.as_str(), "automation" | "automation-menu")
                    .then_some(automation::Lane::Volume),
                ..Default::default()
            },
            gestures: Default::default(),
            clip_menu: Default::default(),
            clip_paint: Default::default(),
            overview: Default::default(),
            sections: Default::default(),
            boards,
            step_synth,
            sounds: Default::default(),
            commands: (capture_view == "command-list").then(commands::CommandList::default),
            recent_files: None,
            rail_icons: None,
            options: options_window,
            libraries: libraries::LibrariesState {
                close_after_scan: needs_sample_folder && startup_scan && capture_view.is_empty(),
                ..Default::default()
            },
            downloads: downloads::DownloadsState::default(),
            help: modals::HelpWindows {
                main: capture_view == "help",
                ..Default::default()
            },
            conflicts: modals::SampleConflicts {
                open: capture_view == "sample-conflicts",
                ..Default::default()
            },
            sample_import: SampleImport {
                path: import_path,
                details_open: matches!(capture_view.as_str(), "missing-details" | "import-details"),
                ..Default::default()
            },
            effects,
            sample_edit,
            stretch,
            eq_track: (capture_view == "mixer-eq").then_some(0),
            fx_deep_edit: capture_fx_deep_edit(&capture_view),
            master_deep_edit: capture_setup::mastering_editor(&capture_view),
            album_review: AlbumReviewWindow {
                open: capture_view.starts_with("album-review"),
                state: album_review::capture_state(&capture_view),
            },
            visualizer: visualizer::VisualizerWindow::default(),
            recording: RecordingState {
                track: capture_recording_track(&capture_view),
                ..Default::default()
            },
            files: FileRequests {
                pending_action: (capture_view == "unsaved").then_some(PendingAction::New),
                ..Default::default()
            },
            capture: CaptureState {
                last_track: capture_view == "track64",
                transport_focus: capture_view == "transport-focus",
                path: capture_path,
                view: capture_view,
                ..Default::default()
            },
            agent: None,
            capture_error: None,
        };
        app.resolve_room();
        Ok(app)
    }

    pub(super) fn capture_view_is(&self, view: &str) -> bool {
        self.capture.path.is_some() && !view.is_empty() && self.capture.view == view
    }

    pub(super) fn sync_notice(&mut self) -> bool {
        let Some((status, error)) = self.session.take_notice() else {
            return false;
        };
        self.status = status;
        self.status_error = error;
        self.status_log.renew();
        true
    }

    pub(super) fn poll_application(&mut self, ctx: &egui::Context) {
        let recording = self.session.is_recording();
        let was_player = self.session.is_player_mode();
        let editor_catalog = self.session.editor_loading().then(|| {
            (
                self.session.catalog_revision(),
                self.session.project_change_token(),
            )
        });
        if let Some(delay) = self.session.poll() {
            ctx.request_repaint_after(poll_repaint_delay(ctx, self.visualizer.open, delay));
        }
        if !was_player && self.session.is_player_mode() {
            self.show_player(ctx);
        }
        self.poll_stretch();
        self.poll_downloads(ctx);
        self.update_catalog_selection(editor_catalog);
        let noticed = self.sync_notice();
        self.update_playback_status(noticed);
        self.report_opened_song();
        self.update_scan_status(ctx, noticed);
        if recording && !self.session.is_recording() && self.session.has_recorded_take() {
            self.save_recorded_take();
        }
    }

    fn report_opened_song(&mut self) {
        let opened_after_scan = self.session.take_opened_after_scan();
        let opened_song = self.session.take_opened_song();
        if let Some(path) = opened_after_scan.or(opened_song) {
            self.forget_song_views();
            if !self.status_error {
                self.message(with_import_summary(
                    format!("Opened {}.", path.display()),
                    self.session.project(),
                ));
            }
        }
    }

    fn update_catalog_selection(&mut self, editor_catalog: Option<(u64, (u64, u64))>) {
        if self.session.take_wave_folder_adopted() {
            self.clear_selection();
            self.sample_edit.start = 0;
            self.sample_edit.end = 0;
        } else if let Some((revision, token)) = editor_catalog
            && revision != self.session.catalog_revision()
        {
            // The Editor expanded the palette of the same song. Keep the
            // current selection, including the primary clip and active drag.
            self.reconcile_sample_selection();
            if let Some(prompt) = &mut self.files.path_prompt
                && prompt.open_token == Some(token)
                && !self.session.needs_save_confirmation()
            {
                prompt.open_token = Some(self.session.project_change_token());
            }
        }
    }

    fn update_playback_status(&mut self, noticed: bool) {
        // Playback that ends on its own leaves no stale "playing" status.
        if noticed
            || self.status_error
            || self.session.playing_mix()
            || self.session.is_previewing()
        {
            return;
        }
        if self.status == "Playing mix." {
            self.status = "Playback ended.".into();
        } else if self.status.starts_with("Listening") {
            self.status = "Preview ended.".into();
        }
    }

    fn update_scan_status(&mut self, ctx: &egui::Context, noticed: bool) {
        let Some(scan) = self.session.wave_scan() else {
            self.finish_library_scan(ctx);
            return;
        };
        // Progress owns the status line until another message replaces it.
        if self.status_error
            || noticed
            || self
                .libraries
                .scan_status
                .as_ref()
                .is_some_and(|shown| *shown != self.status)
        {
            return;
        }
        self.status = if let Some(load) = self.session.editor_progress() {
            format!("{} · {}", load.title, load.detail)
        } else if scan.files_total == 0 {
            format!("Listing {}…", scan_subject(&scan.roots))
        } else {
            format!(
                "Scanning {}: {} of {} WAVs",
                scan_subject(&scan.roots),
                scan.files_done,
                scan.files_total
            )
        };
        self.libraries.scan_status = Some(self.status.clone());
    }

    fn finish_library_scan(&mut self, ctx: &egui::Context) {
        self.libraries.scan_status = None;
        if self.should_offer_library_folder() {
            self.open_sample_libraries(ctx);
        }
        if std::mem::take(&mut self.libraries.close_after_scan)
            && !self.status_error
            && !self.session.library().samples.is_empty()
            && self.options.as_ref().is_some_and(|window| {
                window.page == options::Page::Libraries
                    && !window.pending(&options::facts(&self.session))
            })
        {
            self.close_options(ctx);
        }
    }

    fn should_offer_library_folder(&mut self) -> bool {
        std::mem::take(&mut self.libraries.offer_folder_after_load)
            && self.session.song_source().is_none()
            && self.session.library().samples.is_empty()
            && self.session.project().clips.is_empty()
            && !self.session.is_opening_song()
    }

    pub(super) fn message(&mut self, text: impl Into<String>) {
        let _ = self.session.take_notice();
        self.status = text.into();
        self.status_error = false;
        self.status_log.renew();
    }

    pub(super) fn error(&mut self, text: impl Into<String>) {
        let _ = self.session.take_notice();
        self.status = text.into();
        self.status_error = true;
        self.status_log.renew();
    }

    pub(super) fn capture(&mut self, ctx: &egui::Context) {
        let Some(path) = self.capture.path.clone() else {
            return;
        };
        if self.capture.transport_focus && !self.capture.focus_ready {
            ctx.request_repaint_after(Duration::from_millis(20));
            return;
        }
        self.capture.pass += 1;
        if let Some(image) = screenshot_image(ctx) {
            if let Err(error) = write_bmp(&path, &image) {
                let message = format!("Cannot save UI capture to {}: {error}", path.display());
                if let Some(slot) = &self.capture_error {
                    *slot.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(message);
                } else {
                    self.error(message);
                }
            }
            self.files.allow_close = true;
            self.capture.path = None;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        } else if self.capture.ready_to_request(&self.session) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
            self.capture.requested = true;
            ctx.request_repaint();
        } else {
            ctx.request_repaint_after(Duration::from_millis(20));
        }
    }
}

fn poll_repaint_delay(ctx: &egui::Context, visualizer_open: bool, delay_ms: u64) -> Duration {
    if !visualizer_open {
        return Duration::from_millis(delay_ms);
    }
    let predicted = ctx.input(|i| i.predicted_dt).clamp(0.0, 0.1);
    Duration::from_millis(delay_ms.max(45)) + Duration::from_secs_f32(predicted)
}

fn screenshot_image(ctx: &egui::Context) -> Option<Arc<egui::ColorImage>> {
    ctx.input(|i| {
        i.events.iter().find_map(|event| match event {
            egui::Event::Screenshot { image, .. } => Some(image.clone()),
            _ => None,
        })
    })
}

fn prepare_startup(
    session: &mut Session,
    capturing: bool,
    view: &str,
    status: String,
    status_error: bool,
) -> Result<(String, bool), String> {
    let status = with_import_summary(status, session.project());
    if session.is_player_mode() {
        return Ok((status, status_error));
    }
    capture_setup::prepare_session(session, view)?;
    match apply_starting_module(session, view) {
        Ok(()) => Ok((status, status_error)),
        Err(error) if capturing => Err(error),
        Err(error) => Ok((error, true)),
    }
}

fn capture_env() -> (Option<PathBuf>, String) {
    let capture_path = std::env::var_os("MIXJAM_TECHNO_CAPTURE_TO").map(PathBuf::from);
    let capture_view = if capture_path.is_some() {
        std::env::var("MIXJAM_TECHNO_CAPTURE_VIEW").unwrap_or_default()
    } else {
        String::new()
    };
    (capture_path, capture_view)
}

fn capture_import_path(session: &Session, capture_view: &str) -> Option<PathBuf> {
    (capture_view == "import")
        .then(|| {
            session
                .library()
                .samples
                .first()
                .and_then(|sample| sample.wav_path.clone())
        })
        .flatten()
}

fn capture_selected_sample(session: &Session, capture_view: &str) -> Option<u32> {
    if capture_view.starts_with("missing") {
        session.missing_samples().first().map(|sample| sample.id)
    } else if capture_view == "sample-details" {
        session
            .project()
            .imported_samples
            .first()
            .map(|sample| sample.id)
    } else {
        (!capture_view.is_empty())
            .then(|| session.library().samples.first().map(|sample| sample.id))
            .flatten()
    }
}

fn starting_board_for(module: mixjam_techno::application::options::StartingModule) -> BottomModule {
    use mixjam_techno::application::options::StartingModule;
    match module {
        StartingModule::Sounds | StartingModule::Mixer => BottomModule::Mixer,
        StartingModule::Mastering => BottomModule::Mastering,
        StartingModule::Effects => BottomModule::FxReturns,
    }
}

pub(super) fn apply_starting_module(
    session: &mut Session,
    capture_view: &str,
) -> Result<(), String> {
    use mixjam_techno::application::options::StartingModule;
    let starting = session.options().starting_module;
    if !capture_view.is_empty() {
        return Ok(());
    }
    let mut layout = session.layout();
    match starting {
        StartingModule::Sounds => {
            layout.boards = false;
            layout.sounds = true;
        }
        StartingModule::Mixer | StartingModule::Mastering | StartingModule::Effects => {
            layout.boards = true;
        }
    }
    if session.editor_loading() {
        session.set_starting_layout(layout);
        Ok(())
    } else {
        session.set_layout(layout)
    }
}

fn capture_selection_and_panels(
    session: &Session,
    capture_view: &str,
    selected_sample: Option<u32>,
) -> (selection::SelectionState, room::Panels) {
    let capture_clips: BTreeSet<u64> = match capture_view {
        "clip-fades" | "inspector-clip" => session
            .project()
            .clips
            .first()
            .map(|clip| clip.id)
            .into_iter()
            .collect(),
        "inspector-clips" => session
            .project()
            .clips
            .iter()
            .take(6)
            .map(|clip| clip.id)
            .collect(),
        _ => BTreeSet::new(),
    };
    let selection = selection::SelectionState {
        sample: selected_sample,
        clip: capture_clips.iter().next().copied(),
        clips: capture_clips,
        track: (capture_view == "inspector-track").then_some(0),
        ..Default::default()
    };
    let latest = if matches!(capture_view, "sounds-panel" | "sample-details") {
        room::Panel::Sounds
    } else {
        room::Panel::Boards
    };
    let panels = room::Panels {
        latest,
        ..Default::default()
    };
    (selection, panels)
}

fn capture_board_module(capture_view: &str, starting_module: BottomModule) -> BottomModule {
    if capture_view.starts_with("mixer") || capture_view == "sounds-panel" {
        BottomModule::Mixer
    } else if capture_view.starts_with("master") {
        BottomModule::Mastering
    } else if capture_view.starts_with("fx") {
        BottomModule::FxReturns
    } else if capture_view.contains("step-synth") {
        BottomModule::StepSynth
    } else if capture_view.is_empty() {
        starting_module
    } else {
        BottomModule::Mixer
    }
}

fn capture_boards_and_windows(
    capture_view: &str,
    starting_module: BottomModule,
) -> (BoardsState, StepSynthBoard) {
    let boards = BoardsState {
        module: capture_board_module(capture_view, starting_module),
        master_reveal: match capture_view {
            "master-end" => Some(PedalKind::Limiter),
            "master-metering" => Some(PedalKind::BusCompressor),
            _ => None,
        },
        ..Default::default()
    };
    (boards, capture_setup::step_synth_board(capture_view))
}

fn capture_tool_windows(capture_view: &str) -> (EffectsWindow, SampleEditWindow, StretchWindow) {
    let effects = EffectsWindow {
        open: matches!(
            capture_view,
            "effects" | "effects-expanded" | "missing-effects"
        ),
        state: if capture_view == "effects-expanded" {
            every_effect()
        } else {
            Default::default()
        },
        ..Default::default()
    };
    let sample_edit = SampleEditWindow {
        open: matches!(capture_view, "edit" | "missing-edit"),
        ..Default::default()
    };
    let stretch = StretchWindow {
        open: matches!(capture_view, "stretch" | "missing-stretch"),
        ..Default::default()
    };
    (effects, sample_edit, stretch)
}

fn capture_fx_deep_edit(capture_view: &str) -> Option<usize> {
    match capture_view {
        "fx-deep-edit" => Some(0),
        "fx-deep-edit-reverb" => Some(1),
        "fx-deep-edit-delay" => Some(2),
        _ => None,
    }
}

fn capture_recording_track(capture_view: &str) -> usize {
    if capture_view == "track64" {
        TRACK_COUNT - 1
    } else {
        0
    }
}

impl eframe::App for MixJamApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.draw(ctx);
    }

    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        self.agent_frame(ctx, raw_input);
    }

    fn on_exit(&mut self, gl: Option<&eframe::glow::Context>) {
        self.commit_visualizer_window();
        if let Some(gl) = gl {
            self.visualizer.destroy_party_gl(gl);
        }
    }
}
