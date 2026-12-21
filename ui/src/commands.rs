//! One registry of the app's commands: name, group, shortcut and action.
//! The tool rail draws its tools from it, the status bar's panel switches
//! and the keyboard run through it, and the command list (Ctrl+K) shows all
//! of it, so a tool cannot exist in one place and be missing from another.

use super::*;
use mixjam_techno::application::{automation::Lane, fx};

/// Everything the app can do from one place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Command {
    New,
    Open,
    RecentFiles,
    Save,
    SaveAs,
    Import,
    Export,
    Erase,
    Delete,
    Mixer,
    Mastering,
    FxReturns,
    Effects,
    StepSynth,
    Edit,
    Stretch,
    AlbumReview,
    Visualizer,
    ExportVideo,
    Player,
    Options,
    Downloads,
    Help,
    PlayPause,
    StepSynthListen,
    Undo,
    Redo,
    Duplicate,
    SelectAll,
    Maximise,
    ToolNames,
    Boards,
    Sounds,
    Overview,
    Inspector,
    AutoGroupLanes,
    ExpandLaneGroups,
    CollapseLaneGroups,
    /// An automation lane: a track lane, a bus's return lane, or Off.
    Lane(Option<Lane>, Option<usize>),
}

/// The rail's groups and their tools, top to bottom: Mix holds the boards,
/// Sound the windows that make a new sample. Recent files, Options and All
/// commands lead the status bar.
pub(super) const RAIL: [(&str, &[Command]); 6] = [
    (
        "File",
        &[
            Command::New,
            Command::Open,
            Command::Save,
            Command::SaveAs,
            Command::Import,
            Command::Export,
        ],
    ),
    ("Clips", &[Command::Erase, Command::Delete]),
    (
        "Mix",
        &[
            Command::Mixer,
            Command::Mastering,
            Command::FxReturns,
            Command::StepSynth,
        ],
    ),
    (
        "Sound",
        &[Command::Edit, Command::Stretch, Command::Effects],
    ),
    ("Library", &[Command::AlbumReview]),
    ("View", &[Command::Visualizer]),
];

/// The status bar's panel switches, left to right.
pub(super) const PANELS: [Command; 5] = [
    Command::ToolNames,
    Command::Boards,
    Command::Sounds,
    Command::Overview,
    Command::Inspector,
];

const DESCRIPTIONS: &[(Command, &str)] = &[
    (Command::New, "Start an empty song"),
    (Command::Open, "Open a song file"),
    (Command::RecentFiles, "Open one of the last ten songs"),
    (Command::Save, "Save this song"),
    (Command::SaveAs, "Save the song to a new file"),
    (Command::Import, "Bring in a WAV file as a sound"),
    (
        Command::Export,
        "Render the song to a stereo WAV through the master board",
    ),
    (Command::Erase, "Click clips to delete them; Esc ends"),
    (Command::Delete, "Delete the selected clips"),
    (Command::Mixer, "Track strips under the arrangement"),
    (Command::Mastering, "The pedalboard on the master bus"),
    (Command::FxReturns, "Four send and return effect buses"),
    (Command::Effects, "Process a sound into a new one"),
    (
        Command::StepSynth,
        "Write a note pattern and save it as a sound",
    ),
    (Command::Edit, "Trim a sound and change its pitch"),
    (Command::Stretch, "Fit a sound to the tempo"),
    (Command::AlbumReview, "Listening notes on an album"),
    (
        Command::Visualizer,
        "Live spectrum analyzer, beat-synced view, and music visualizer",
    ),
    (Command::ExportVideo, "Export Party Visualizer video as MP4"),
    (Command::Player, "Return to the read-only Player"),
    (Command::Options, "Audio, theme, workspace and folders"),
    (
        Command::Downloads,
        "App updates, Visualizer 4K backdrops, and sample library setup",
    ),
    (Command::Help, "Manual and shortcuts"),
    (Command::PlayPause, "Play or pause the song"),
    (
        Command::StepSynthListen,
        "Play the Step synth pattern, or stop it",
    ),
    (Command::Undo, "Take back the last edit"),
    (Command::Redo, "Put back the edit you undid"),
    (
        Command::Duplicate,
        "Copy the selected clips to the bars after them",
    ),
    (Command::SelectAll, "Select all clips in the song"),
    (
        Command::Maximise,
        "Hide the side and lower panels around the score",
    ),
    (
        Command::ToolNames,
        "Show names under the rail icons, or icons only",
    ),
    (
        Command::Boards,
        "Show or fold Mixer, Mastering, FX returns and Step synth",
    ),
    (Command::Sounds, "The sound list below the score"),
    (
        Command::Overview,
        "The whole song in one strip above the score",
    ),
    (
        Command::Inspector,
        "Settings of the song, a track or the selected clips",
    ),
    (
        Command::Lane(None, None),
        "Hide automation and edit clips again",
    ),
    (
        Command::AutoGroupLanes,
        "Group ungrouped tracks sharing a musical role",
    ),
    (
        Command::ExpandLaneGroups,
        "Show member tracks under every lane group",
    ),
    (
        Command::CollapseLaneGroups,
        "Fold every lane group into its summary row",
    ),
];

const LANE_DESCRIPTIONS: &[(Lane, &str)] = &[
    (Lane::Volume, "Decibels over the fader, on every track"),
    (Lane::Pan, "Left to right, on every track"),
    (Lane::Filter, "Low-pass below the middle, high-pass above"),
    (Lane::Pitch, "Bend the playback speed, like a tape machine"),
    (
        Lane::Repeat,
        "Rolls and ratchets from the track's own sound",
    ),
    (Lane::RepeatGate, "How much of each repeat sounds"),
    (
        Lane::Compression,
        "How much of the track's compressor is mixed in",
    ),
];

impl Command {
    /// Every command, in the list's order: its groups as the rail shows
    /// them, then the rest.
    pub(super) fn all() -> Vec<Self> {
        let mut all: Vec<Self> = RAIL
            .iter()
            .flat_map(|(_, tools)| tools.iter().copied())
            .collect();
        // Recent files has its button in the status bar and is listed in the
        // File group, after Open.
        let after_open = all
            .iter()
            .position(|command| *command == Self::Open)
            .map_or(all.len(), |at| at + 1);
        all.insert(after_open, Self::RecentFiles);
        // Export MP4… lives on the Visualizer toolbar and in View after Visualizer.
        let after_visualizer = all
            .iter()
            .position(|command| *command == Self::Visualizer)
            .map_or(all.len(), |at| at + 1);
        all.insert(after_visualizer, Self::ExportVideo);
        all.extend([
            Self::Player,
            Self::Options,
            Self::Downloads,
            Self::Help,
            Self::PlayPause,
            Self::StepSynthListen,
            Self::Undo,
            Self::Redo,
            Self::Duplicate,
            Self::SelectAll,
            Self::Maximise,
        ]);
        all.extend(PANELS);
        all.push(Self::Lane(None, None));
        all.extend(view::TRACK_LANES.map(|lane| Self::Lane(Some(lane), None)));
        all.extend((0..fx::BUSES).map(|bus| Self::Lane(Some(Lane::Send(bus)), None)));
        all.extend((0..fx::BUSES).map(|bus| Self::Lane(None, Some(bus))));
        all.extend([
            Self::AutoGroupLanes,
            Self::ExpandLaneGroups,
            Self::CollapseLaneGroups,
        ]);
        all
    }

    const ICONS: &'static [(Self, RailIcon)] = &[
        (Self::New, RailIcon::New),
        (Self::Open, RailIcon::Open),
        (Self::RecentFiles, RailIcon::Recent),
        (Self::Save, RailIcon::Save),
        (Self::SaveAs, RailIcon::SaveAs),
        (Self::Import, RailIcon::Import),
        (Self::Export, RailIcon::Export),
        (Self::Erase, RailIcon::Erase),
        (Self::Delete, RailIcon::Delete),
        (Self::Mixer, RailIcon::Mixer),
        (Self::Mastering, RailIcon::Master),
        (Self::FxReturns, RailIcon::FxReturns),
        (Self::Effects, RailIcon::Effects),
        (Self::StepSynth, RailIcon::StepSynth),
        (Self::Edit, RailIcon::Edit),
        (Self::Stretch, RailIcon::Stretch),
        (Self::AlbumReview, RailIcon::AlbumReview),
        (Self::Visualizer, RailIcon::Visualizer),
        (Self::Options, RailIcon::Options),
        (Self::Help, RailIcon::Help),
        (Self::Undo, RailIcon::Undo),
        (Self::Redo, RailIcon::Redo),
    ];

    const PANEL_NAMES: &'static [(Self, &'static str)] = &[
        (Self::ExportVideo, "Export MP4…"),
        (Self::Player, "Player"),
        (Self::Downloads, "Updates and downloads"),
        (Self::PlayPause, "Play or pause"),
        (Self::StepSynthListen, "Listen to the Step synth pattern"),
        (Self::Duplicate, "Duplicate selection"),
        (Self::SelectAll, "Select every clip"),
        (Self::Maximise, "Maximise the score"),
        (Self::ToolNames, "Tool names in the rail"),
        (Self::Boards, "Lower panel"),
        (Self::Sounds, "Sounds panel"),
        (Self::Overview, "Song overview"),
        (Self::Inspector, "Inspector"),
        (Self::AutoGroupLanes, "Auto-group tracks by role"),
        (Self::ExpandLaneGroups, "Expand all groups"),
        (Self::CollapseLaneGroups, "Collapse all groups"),
    ];

    const SHORTCUTS: &'static [(Self, &'static str)] = &[
        (Self::New, "Ctrl+N"),
        (Self::Open, "Ctrl+O"),
        (Self::RecentFiles, "Ctrl+Shift+O"),
        (Self::Save, "Ctrl+S"),
        (Self::SaveAs, "Ctrl+Shift+S"),
        (Self::Visualizer, "F9"),
        (Self::Delete, "Delete"),
        (Self::Options, "Ctrl+,"),
        (Self::Help, "F1"),
        (Self::PlayPause, "Space"),
        (Self::StepSynthListen, "L"),
        (Self::Undo, "Ctrl+Z"),
        (Self::Redo, "Ctrl+Y"),
        (Self::Duplicate, "Ctrl+D"),
        (Self::SelectAll, "Ctrl+A"),
        (Self::Maximise, "F"),
    ];

    /// The rail icon, for commands the rail or the top bar shows.
    pub(super) fn icon(self) -> Option<RailIcon> {
        Self::ICONS
            .iter()
            .find(|(command, _)| *command == self)
            .map(|(_, icon)| *icon)
    }

    /// The group the list shows the command under.
    pub(super) fn group(self) -> &'static str {
        if let Some((group, _)) = RAIL.iter().find(|(_, tools)| tools.contains(&self)) {
            return group;
        }
        self.non_rail_group()
    }

    fn non_rail_group(self) -> &'static str {
        const GROUPS: &[(Command, &str)] = &[
            (Command::RecentFiles, "File"),
            (Command::ExportVideo, "View"),
            (Command::Player, "Application"),
            (Command::Options, "Application"),
            (Command::Downloads, "Application"),
            (Command::Help, "Application"),
            (Command::PlayPause, "Transport"),
            (Command::StepSynthListen, "Transport"),
            (Command::Undo, "Edit"),
            (Command::Redo, "Edit"),
            (Command::Duplicate, "Edit"),
            (Command::SelectAll, "Edit"),
            (Command::AutoGroupLanes, "Arrangement"),
            (Command::ExpandLaneGroups, "Arrangement"),
            (Command::CollapseLaneGroups, "Arrangement"),
        ];
        if let Some((_, group)) = GROUPS.iter().find(|(command, _)| *command == self) {
            return group;
        }
        if matches!(self, Self::Lane(..)) {
            "Automation"
        } else {
            "Panels"
        }
    }

    /// The command's name in the list. A rail tool keeps its rail name.
    pub(super) fn name(self) -> String {
        if let Some(icon) = self.icon() {
            return icon.label().to_owned();
        }
        if let Some((_, name)) = Self::PANEL_NAMES
            .iter()
            .find(|(command, _)| *command == self)
        {
            return (*name).to_owned();
        }
        match self {
            Self::Lane(None, None) => "Off: edit clips".into(),
            Self::Lane(Some(lane), _) => format!("{} lane", lane.label()),
            Self::Lane(None, Some(bus)) => format!("{} lane", view::return_lane_label(bus)),
            _ => String::new(),
        }
    }

    /// What the command does, in one line after its name in the list.
    pub(super) fn description(self) -> &'static str {
        if let Some((_, text)) = DESCRIPTIONS.iter().find(|(command, _)| *command == self) {
            return text;
        }
        match self {
            Self::Lane(Some(Lane::Send(_)), _) => "How much each track sends to this bus",
            Self::Lane(None, Some(_)) => "The bus's return level, one line across the song",
            Self::Lane(Some(lane), _) => LANE_DESCRIPTIONS
                .iter()
                .find(|(candidate, _)| *candidate == lane)
                .map_or("", |(_, text)| *text),
            _ => "",
        }
    }

    /// The command's shortcut, as the list prints it.
    pub(super) fn shortcut(self) -> Option<&'static str> {
        Self::SHORTCUTS
            .iter()
            .find(|(command, _)| *command == self)
            .map(|(_, shortcut)| *shortcut)
    }
}

/// The command list's state while it is open.
#[derive(Default)]
pub(super) struct CommandList {
    query: String,
    current: usize,
}

/// Every command with the lowercase text that a typed word is looked up in: its
/// name and its group. A command's name and group never change, so the list is
/// made once.
fn searchable() -> &'static [(Command, String)] {
    static SEARCHABLE: std::sync::OnceLock<Vec<(Command, String)>> = std::sync::OnceLock::new();
    SEARCHABLE.get_or_init(|| {
        Command::all()
            .into_iter()
            .map(|command| {
                let text = format!("{} {}", command.name(), command.group()).to_lowercase();
                (command, text)
            })
            .collect()
    })
}

/// The commands whose name or group holds every typed word, in list order.
pub(super) fn matching(query: &str) -> Vec<Command> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    searchable()
        .iter()
        .filter(|(_, text)| words.iter().all(|word| text.contains(word)))
        .map(|(command, _)| *command)
        .collect()
}

impl MixJamApp {
    /// Run `command` as its rail tool, switch or shortcut does.
    pub(super) fn run_command(&mut self, command: Command, ctx: &egui::Context) {
        if self.run_file_command(command, ctx)
            || self.run_edit_command(command)
            || self.run_group_command(command)
            || self.run_board_command(command)
            || self.run_tool_command(command, ctx)
            || self.run_playback_command(command)
        {
            return;
        }
        self.run_panel_command(command);
    }

    fn run_file_command(&mut self, command: Command, ctx: &egui::Context) -> bool {
        match command {
            Command::New => self.request_action(PendingAction::New, ctx),
            Command::Open => self.request_action(PendingAction::Open, ctx),
            Command::RecentFiles => self.show_recent_files(ctx),
            Command::Save => self.save(false),
            Command::SaveAs => self.save(true),
            Command::Import => self.ask_path(FileRequest::ImportSound),
            Command::Export => self.ask_path(FileRequest::Song(SongFile::ExportMix)),
            _ => return false,
        }
        true
    }

    fn run_edit_command(&mut self, command: Command) -> bool {
        match command {
            Command::Erase => self.score_tools.erase = !self.score_tools.erase,
            Command::Delete => self.delete_selection(),
            Command::Undo => self.history_step(false),
            Command::Redo => self.history_step(true),
            Command::Duplicate => self.duplicate_selection(),
            Command::SelectAll => self.select_all_clips(),
            _ => return false,
        }
        true
    }

    fn run_group_command(&mut self, command: Command) -> bool {
        match command {
            Command::AutoGroupLanes => self.auto_group_command(),
            Command::ExpandLaneGroups => self.set_all_groups_collapsed(false),
            Command::CollapseLaneGroups => self.set_all_groups_collapsed(true),
            _ => return false,
        }
        true
    }

    fn run_board_command(&mut self, command: Command) -> bool {
        match command {
            Command::Mixer => self.toggle_board(BottomModule::Mixer),
            Command::Mastering => self.toggle_board(BottomModule::Mastering),
            Command::FxReturns => self.toggle_board(BottomModule::FxReturns),
            Command::StepSynth => self.toggle_board(BottomModule::StepSynth),
            Command::Lane(lane, bus) => self.choose_lane((lane, bus)),
            _ => return false,
        }
        true
    }

    fn run_tool_command(&mut self, command: Command, ctx: &egui::Context) -> bool {
        match command {
            Command::Effects => self.effects.open = !self.effects.open,
            Command::Edit => self.toggle_sample_edit_command(),
            Command::Stretch => self.toggle_stretch_command(),
            Command::AlbumReview => self.album_review.open = !self.album_review.open,
            _ => return self.run_window_command(command, ctx),
        }
        true
    }

    fn run_window_command(&mut self, command: Command, ctx: &egui::Context) -> bool {
        match command {
            Command::Visualizer => self.toggle_visualizer_window(ctx),
            Command::ExportVideo => self.open_video_export_dialog(ctx),
            Command::Player => self.open_player_command(ctx),
            Command::Options => self.open_options(ctx),
            Command::Downloads => self.open_download_manager(ctx),
            Command::Help => self.help.main = true,
            _ => return false,
        }
        true
    }

    fn open_player_command(&mut self, ctx: &egui::Context) {
        if self.status_busy() {
            self.error("Wait for loading or export to finish before you open Player.");
        } else {
            self.request_action(PendingAction::Player, ctx);
        }
    }

    fn toggle_sample_edit_command(&mut self) {
        self.sample_edit.open = !self.sample_edit.open;
        if self.sample_edit.open {
            self.sample_edit.start = 0;
            self.sample_edit.end = 0;
        }
    }

    fn toggle_stretch_command(&mut self) {
        self.stretch.open = !self.stretch.open;
        if self.stretch.open {
            self.stretch.source_bpm = stretch::clamp_bpm(self.source_bpm());
        } else {
            self.close_stretch_request();
        }
    }

    fn run_playback_command(&mut self, command: Command) -> bool {
        match command {
            Command::PlayPause => self.toggle_play_pause_command(),
            Command::StepSynthListen => self.step_synth_listen(),
            Command::Maximise => self.set_layout(|layout| layout.maximised = !layout.maximised),
            Command::ToolNames => self.toggle_tool_names_command(),
            Command::Overview => self.set_layout(|layout| layout.overview = !layout.overview),
            _ => return false,
        }
        true
    }

    pub(super) fn toggle_play_pause_command(&mut self) {
        if self.session.wants_playback() {
            self.pause();
        } else {
            self.start_playback();
        }
    }

    fn toggle_tool_names_command(&mut self) {
        let shown = !self.session.layout().maximised;
        self.set_layout(|layout| {
            if shown {
                layout.tool_names = !layout.tool_names;
            }
            layout.maximised = false;
        });
    }

    fn run_panel_command(&mut self, command: Command) {
        match command {
            Command::Boards => {
                self.toggle_panel_command(self.panels.room.boards, super::room::Panel::Boards);
            }
            Command::Sounds => {
                self.toggle_panel_command(self.sounds_panel_open(), super::room::Panel::Sounds);
            }
            Command::Inspector => {
                self.toggle_panel_command(
                    self.panels.room.inspector,
                    super::room::Panel::Inspector,
                );
            }
            _ => {}
        }
    }

    fn toggle_panel_command(&mut self, open: bool, panel: super::room::Panel) {
        if self.session.layout().maximised {
            self.set_layout(|layout| layout.maximised = false);
        } else if open {
            self.fold_panel_command(panel);
        } else {
            self.open_panel_command(panel);
        }
    }

    fn fold_panel_command(&mut self, panel: super::room::Panel) {
        self.set_layout(|layout| match panel {
            super::room::Panel::Boards => layout.boards = false,
            super::room::Panel::Sounds => layout.sounds = false,
            super::room::Panel::Inspector => layout.inspector = false,
        });
    }

    fn open_panel_command(&mut self, panel: super::room::Panel) {
        match panel {
            super::room::Panel::Boards => {
                self.set_layout(|layout| layout.boards = true);
                self.claim(panel);
            }
            super::room::Panel::Sounds => self.open_sounds_panel(),
            super::room::Panel::Inspector => self.open_inspector(),
        }
    }

    /// True while the command's tool, panel or lane is on.
    pub(super) fn command_active(&self, command: Command) -> bool {
        self.board_command_active(command)
            .or_else(|| self.tool_window_command_active(command))
            .unwrap_or_else(|| self.panel_command_active(command))
    }

    fn panel_command_active(&self, command: Command) -> bool {
        match command {
            Command::Maximise => self.session.layout().maximised,
            Command::Boards => self.panels.room.boards,
            Command::Sounds => self.sounds_panel_open(),
            Command::Overview => self.session.layout().overview,
            Command::Inspector => self.panels.room.inspector,
            other => self.extra_panel_command_active(other),
        }
    }

    fn extra_panel_command_active(&self, command: Command) -> bool {
        match command {
            Command::ToolNames => {
                let layout = self.session.layout();
                !layout.maximised && layout.tool_names
            }
            Command::Lane(lane, bus) => self.lane_command_active(lane, bus),
            _ => false,
        }
    }

    fn lane_command_active(&self, lane: Option<Lane>, bus: Option<usize>) -> bool {
        (
            self.score_tools.automation_lane,
            self.score_tools.return_lane,
        ) == (lane, bus)
    }

    fn auto_group_command(&mut self) {
        match self.session.auto_grouped_lanes() {
            Ok(groups) => {
                let result = self
                    .session
                    .edit_discrete(EditCommand::SetLaneGroups(groups));
                self.apply(result);
            }
            Err(error) => self.error(error),
        }
    }

    fn set_all_groups_collapsed(&mut self, collapsed: bool) {
        let mut groups = self.session.project().lane_groups.clone();
        if groups.is_empty() {
            return;
        }
        for group in &mut groups {
            group.collapsed = collapsed;
        }
        let result = self
            .session
            .edit_discrete(EditCommand::SetLaneGroups(groups));
        self.apply(result);
    }

    fn board_command_active(&self, command: Command) -> Option<bool> {
        Some(match command {
            Command::Erase => self.score_tools.erase,
            Command::Mixer => self.board_shown(BottomModule::Mixer),
            Command::Mastering => self.board_shown(BottomModule::Mastering),
            Command::FxReturns => self.board_shown(BottomModule::FxReturns),
            Command::StepSynth => self.board_shown(BottomModule::StepSynth),
            _ => return None,
        })
    }

    fn tool_window_command_active(&self, command: Command) -> Option<bool> {
        Some(match command {
            Command::Effects => self.effects.open,
            Command::Edit => self.sample_edit.open,
            Command::Stretch => self.stretch.open,
            Command::AlbumReview => self.album_review.open,
            _ => return self.app_window_command_active(command),
        })
    }

    fn app_window_command_active(&self, command: Command) -> Option<bool> {
        Some(match command {
            Command::Visualizer => self.visualizer.open,
            Command::ExportVideo => self.visualizer.export_dialog.open,
            Command::Options => self.options.is_some(),
            Command::Downloads => self
                .options
                .as_ref()
                .is_some_and(|window| window.page == options::Page::Updates),
            _ => return None,
        })
    }

    /// Show the command list over the window: every command in its groups,
    /// narrowed as words are typed. Arrows move, Enter runs, Esc closes.
    pub(super) fn command_list(&mut self, ctx: &egui::Context) {
        if self
            .blocking_modal(ctx)
            .is_some_and(|title| title != "All commands")
        {
            self.commands = None;
            return;
        }
        let Some(mut list) = self.commands.take().or_else(|| {
            // Startup loading can close the fixture before the screenshot.
            self.capture_view_is("command-list")
                .then(CommandList::default)
        }) else {
            return;
        };
        let modal = self.show_command_list(ctx, &mut list);
        if let Some(command) = modal.inner {
            self.run_command(command, ctx);
        } else if !modal.should_close() {
            self.commands = Some(list);
        }
    }

    fn show_command_list(
        &self,
        ctx: &egui::Context,
        list: &mut CommandList,
    ) -> egui::ModalResponse<Option<Command>> {
        let (up, down, enter) = command_list_keys(ctx);
        let moved = up || down;
        let width = (ctx.content_rect().width() - 32.0).clamp(280.0, 580.0);
        egui::Modal::new(egui::Id::new("command-list"))
            .frame(
                egui::Frame::new()
                    .fill(roles().panel)
                    .stroke(Stroke::new(1.0_f32, roles().line))
                    .corner_radius(8)
                    .inner_margin(egui::Margin::same(0)),
            )
            .show(ctx, |ui| {
                name_dialog(ui, "All commands");
                ui.set_width(width);
                ui.spacing_mut().item_spacing.y = 0.0;
                if command_search(ui, &mut list.query).changed() {
                    list.current = 0;
                    egui::scroll_area::State::default().store(
                        ctx,
                        ui.make_persistent_id(egui::Id::new("command-list-results")),
                    );
                }
                let shown = matching(&list.query);
                if down {
                    list.current = (list.current + 1).min(shown.len().saturating_sub(1));
                }
                if up {
                    list.current = list.current.saturating_sub(1);
                }
                let height = (ctx.content_rect().height() * 0.66).max(200.0);
                let clicked = egui::ScrollArea::vertical()
                    .id_salt("command-list-results")
                    .max_height(height)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        command_results(ui, self, &shown, list.current, moved)
                    })
                    .inner;
                view::name_scroll_area(ui, "command-list-results", "Command list");
                clicked.or(if enter {
                    shown.get(list.current).copied()
                } else {
                    None
                })
            })
    }
}

fn command_list_keys(ctx: &egui::Context) -> (bool, bool, bool) {
    let (up, down, enter, tab) = ctx.input_mut(|input| {
        (
            input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp),
            input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown),
            input.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
            input.key_pressed(egui::Key::Tab),
        )
    });
    if up || down || tab {
        // egui queues focus movement before widgets consume their keys.
        // Keep the text cursor in the only Tab stop.
        ctx.memory_mut(|memory| memory.move_focus(egui::FocusDirection::None));
    }
    (up, down, enter)
}

fn command_search(ui: &mut egui::Ui, query: &mut String) -> Response {
    let field = egui::Frame::new()
        .fill(roles().raised)
        .inner_margin(egui::Margin::symmetric(14, 10))
        .show(ui, |ui| {
            ui.add(
                egui::TextEdit::singleline(query)
                    .hint_text(
                        egui::RichText::new("Everything is listed below. Type to narrow it.")
                            .color(roles().muted),
                    )
                    .desired_width(f32::INFINITY)
                    .frame(false)
                    .font(egui::FontId::proportional(14.0)),
            )
        })
        .inner;
    let field = name_control(field, "Find a command");
    // Keep the text cursor after a press on the results scroll bar.
    if !field.has_focus() {
        field.request_focus();
    }
    field
}

fn command_results(
    ui: &mut egui::Ui,
    app: &MixJamApp,
    shown: &[Command],
    current: usize,
    scrolled_by_key: bool,
) -> Option<Command> {
    ui.add_space(4.0);
    if shown.is_empty() {
        ui.add_space(12.0);
        ui.vertical_centered(|ui| {
            let hint = "Nothing matches. Clear the field to see the whole list again.";
            ui.add(egui::Label::new(egui::RichText::new(hint).color(roles().muted)).wrap());
        });
        ui.add_space(12.0);
    }
    let mut clicked = None;
    let mut group = "";
    for (index, command) in shown.iter().copied().enumerate() {
        if command.group() != group {
            group = command.group();
            command_group_heading(ui, group);
        }
        let selected = index == current;
        let response = command_row(ui, app, command, selected);
        if selected && scrolled_by_key {
            response.scroll_to_me(None);
        }
        if response.clicked() {
            clicked = Some(command);
        }
    }
    ui.add_space(6.0);
    clicked
}

fn command_group_heading(ui: &mut egui::Ui, group: &str) {
    // Align the heading with the command names below it.
    ui.horizontal(|ui| {
        ui.add_space(26.0 - ui.spacing().item_spacing.x);
        ui.vertical(|ui| view::lane_menu_heading(ui, group));
    });
}

/// One row of the command list: the state mark, the name, what it does,
/// and the shortcut at the right.
fn command_row(ui: &mut egui::Ui, app: &MixJamApp, command: Command, current: bool) -> Response {
    let width = ui.available_width();
    // The arrows choose the row, so Tab never lands on one: a focused row
    // that Enter ignores would run a different command.
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 30.0), Sense::CLICK);
    let rect = rect.shrink2(Vec2::new(6.0, 0.0));
    let active = app.command_active(command);
    let name = command.name();
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, active, &name)
    });
    let description = command.description();
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_description(description));
    if current || response.hovered() {
        ui.painter().rect_filled(rect, 4.0, roles().hover);
    }
    if current {
        ui.painter().rect_filled(
            Rect::from_min_size(rect.min, Vec2::new(3.0, rect.height())),
            1.5,
            roles().accent,
        );
    }
    let mut x = rect.left() + 12.0;
    // An on tool, panel or lane shows a filled dot; the others leave room.
    if active {
        ui.painter()
            .circle_filled(Pos2::new(x + 3.0, rect.center().y), 3.0, roles().accent);
    }
    x += 14.0;
    let right = paint_shortcut(ui, rect, command);
    let galley = ui
        .painter()
        .layout_job(elided(&name, 13.0, roles().text, right - x, 1));
    let after = x + galley.size().x + 8.0;
    ui.painter().galley(
        Pos2::new(x, rect.center().y - galley.size().y / 2.0),
        galley,
        roles().text,
    );
    // The description takes what the name leaves and ends in an ellipsis.
    if right - after >= 24.0 {
        let galley =
            ui.painter()
                .layout_job(elided(description, 12.0, roles().muted, right - after, 1));
        ui.painter().galley(
            Pos2::new(after, rect.center().y - galley.size().y / 2.0),
            galley,
            roles().muted,
        );
    }
    response
}

fn paint_shortcut(ui: &egui::Ui, rect: Rect, command: Command) -> f32 {
    let shortcut = command.shortcut().map(|keys| {
        ui.painter().layout_no_wrap(
            keys.to_owned(),
            egui::FontId::monospace(11.0),
            roles().muted,
        )
    });
    shortcut.as_ref().map_or(rect.right() - 10.0, |galley| {
        let origin = Pos2::new(
            rect.right() - 10.0 - galley.size().x,
            rect.center().y - galley.size().y / 2.0,
        );
        ui.painter().galley(origin, galley.clone(), roles().muted);
        origin.x - 12.0
    })
}

/// The All commands button's accessible name and tooltip.
pub(super) const ALL_COMMANDS: &str = "All commands";
pub(super) const ALL_COMMANDS_HINT: &str =
    "All commands: everything the app can do, in one list (Ctrl+K)";

/// The All commands magnifier at a 20-point icon's `centre`, drawn on the
/// rail icons' 24-unit grid: their 2-unit stroke, a lens of radius 6.6 units
/// centred 1.8 units up and left, and a round-capped handle to 8.4 units
/// down and right.
pub(super) fn paint_magnifier(painter: &egui::Painter, centre: Pos2, color: Color32) {
    const UNIT: f32 = 20.0 / 24.0;
    let stroke = Stroke::new(2.0 * UNIT, color);
    let radius = 6.6 * UNIT;
    let lens = centre - Vec2::splat(1.8 * UNIT);
    let tip = centre + Vec2::splat(8.4 * UNIT);
    painter.circle_stroke(lens, radius, stroke);
    painter.line_segment(
        [lens + Vec2::splat(radius / std::f32::consts::SQRT_2), tip],
        stroke,
    );
    painter.circle_filled(tip, UNIT, color);
}
