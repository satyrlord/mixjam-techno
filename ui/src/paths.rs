//! File requests and their paths. A request asks a native dialog for a path, or
//! an agent-driven session's Choose path modal, and `finish_path` carries the
//! chosen path out.
use super::*;

/// The file extensions that Open song accepts.
pub(super) const SONG_EXTENSIONS: &[&str] = &["mixjam", "mix", "json"];

impl MixJamApp {
    pub(super) fn is_song_path(&self, path: &Path) -> bool {
        path.extension().is_some_and(|ext| {
            self.song_extensions()
                .iter()
                .any(|song| ext.eq_ignore_ascii_case(song))
        })
    }

    pub(super) fn song_extensions(&self) -> &'static [&'static str] {
        if self.session.is_player_mode() {
            &["mixjam", "mix"]
        } else {
            SONG_EXTENSIONS
        }
    }
}

/// What a chosen path is for. While an agent drives the application, the
/// request waits in the Choose path modal instead of a native file dialog.
pub(super) enum FileRequest {
    Song(SongFile),
    Pattern(PatternFile),
    ImportSound,
    SaveSound {
        pcm: Pcm,
        name: String,
        group: &'static str,
        source_bpm: f64,
        stretch: Option<StretchSettings>,
    },
    LibraryFolder(Option<Product>),
    LibraryOneFolder,
    OptionsFolder,
    ResolveMissing(u32),
    ExportVideo(VideoFile),
}

pub(super) enum VideoFile {
    Output,
    Audio,
}

pub(super) enum SongFile {
    Open,
    AddRecent,
    Save,
    ExportMix,
    ExportTracks,
    SaveTake,
}

pub(super) enum PatternFile {
    Source,
    VoiceSample(usize),
    Save,
    Load,
}

impl PatternFile {
    fn cancel_message(&self) -> &'static str {
        match self {
            Self::Source => "Source selection cancelled.",
            Self::VoiceSample(_) => "Voice sample selection cancelled.",
            Self::Save => "Pattern save cancelled.",
            Self::Load => "Pattern load cancelled.",
        }
    }
}

pub(super) enum PathKind {
    OpenFile,
    SaveFile,
    Folder,
}

/// How to ask for the path of a file request, natively or in the modal.
pub(super) struct PathSpec {
    pub(super) title: String,
    pub(super) kind: PathKind,
    pub(super) filter: Filter,
    pub(super) file_name: Option<String>,
    pub(super) folder: Option<PathBuf>,
}

type Filter = Option<(&'static str, &'static [&'static str])>;
const WAV: Filter = Some(("WAV audio", &["wav"]));
const MP4: Filter = Some(("MP4 video", &["mp4"]));

type SpecFields = (String, PathKind, Filter, Option<String>, Option<PathBuf>);

impl From<SpecFields> for PathSpec {
    fn from((title, kind, filter, file_name, folder): SpecFields) -> Self {
        Self {
            title,
            kind,
            filter,
            file_name,
            folder,
        }
    }
}

impl PathSpec {
    fn instruction(&self, request: &FileRequest) -> &'static str {
        match self.kind {
            PathKind::OpenFile if matches!(request, FileRequest::Song(SongFile::AddRecent)) => {
                "Enter the full path of a song to add to Recent files."
            }
            PathKind::OpenFile => "Enter the full path of the file to open.",
            PathKind::SaveFile if matches!(request, FileRequest::ExportVideo(_)) => {
                "Enter the full path of the output MP4."
            }
            PathKind::SaveFile => {
                "Enter the full path of the file to save. An existing file is replaced."
            }
            PathKind::Folder => "Enter the full path of the folder.",
        }
    }

    fn show_instructions(&self, ui: &mut egui::Ui, request: &FileRequest) {
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
        ui.label(self.instruction(request));
        if let Some((name, extensions)) = self.filter {
            let extensions: Vec<_> = extensions
                .iter()
                .map(|extension| format!(".{extension}"))
                .collect();
            ui.label(
                egui::RichText::new(format!("{name}: {}", extensions.join(", ")))
                    .color(roles().legend),
            );
        }
        if let Some(name) = &self.file_name {
            ui.label(egui::RichText::new(format!("Suggested name: {name}")).color(roles().legend));
        }
    }

    /// The path that a typed entry names, or why it cannot be used.
    pub(super) fn checked(&self, text: &str) -> Result<PathBuf, String> {
        let mut path = PathBuf::from(text.trim().trim_matches('"'));
        if !path.is_absolute() {
            return Err("Enter a full path, such as C:\\Music\\song.mixjam.".into());
        }
        match self.kind {
            PathKind::OpenFile if !path.is_file() => Err("That file does not exist.".into()),
            PathKind::Folder if !path.is_dir() => Err("That folder does not exist.".into()),
            PathKind::SaveFile if path.is_dir() => {
                Err("That path is a folder. Add a file name.".into())
            }
            PathKind::SaveFile => {
                // A native save dialog adds the extension of its filter.
                if path.extension().is_none()
                    && let Some((_, [extension, ..])) = self.filter
                {
                    path.set_extension(extension);
                }
                Ok(path)
            }
            PathKind::OpenFile | PathKind::Folder => Ok(path),
        }
    }
}

/// A file request that waits for a typed path.
pub(super) struct PathPrompt {
    pub(super) request: FileRequest,
    /// The song state whose replacement was approved before Open chose a path.
    pub(super) open_token: Option<(u64, u64)>,
    pub(super) text: String,
    pub(super) error: Option<String>,
    pub(super) focused: bool,
}

impl PathPrompt {
    fn show_entry(&mut self, ui: &mut egui::Ui) -> (bool, bool) {
        let path = name_control(
            ui.add(
                egui::TextEdit::singleline(&mut self.text)
                    .hint_text("Path")
                    .desired_width(f32::INFINITY),
            ),
            "Path",
        );
        if !self.focused {
            path.request_focus();
            self.focused = true;
        }
        let mut confirm = path.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if let Some(error) = &self.error {
            ui.colored_label(roles().coral, error);
        }
        let cancel = ui
            .horizontal(|ui| {
                confirm |=
                    controls::button(ui, "Confirm path", controls::ButtonRole::Primary).clicked();
                controls::button(ui, "Cancel", controls::ButtonRole::Secondary).clicked()
            })
            .inner;
        (confirm, cancel)
    }
}

/// The status for a file action that failed: "Cannot <action> <file>
/// <rest>. <reason>". A reason that already says what failed is kept as is.
pub(super) fn failed(action: &str, path: &Path, rest: &str, reason: String) -> String {
    if reason.starts_with("Cannot ") {
        return reason;
    }
    let name = path
        .file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy();
    let rest = if rest.is_empty() {
        String::new()
    } else {
        format!(" {rest}")
    };
    format!("Cannot {action} {name}{rest}. {reason}")
}

fn library_folder_title(product: Option<Product>) -> String {
    match product {
        Some(product) => format!("Choose {} folder", product.label()),
        None => "Choose library folder".into(),
    }
}

impl MixJamApp {
    pub(super) fn path_spec(&self, request: &FileRequest) -> PathSpec {
        use PathKind::{OpenFile, SaveFile};
        let fields: SpecFields = match request {
            FileRequest::Song(file) => return self.song_path_spec(file),
            FileRequest::Pattern(file) => return self.pattern_path_spec(file),
            FileRequest::ExportVideo(file) => return self.video_path_spec(file),
            FileRequest::ImportSound => ("Import sound".into(), OpenFile, WAV, None, None),
            FileRequest::SaveSound { name, .. } => (
                "Save sound".into(),
                SaveFile,
                WAV,
                Some(format!("{name}.wav")),
                None,
            ),
            FileRequest::ResolveMissing(id) => {
                (self.missing_path_title(*id), OpenFile, WAV, None, None)
            }
            _ => return self.folder_path_spec(request),
        };
        fields.into()
    }

    fn folder_path_spec(&self, request: &FileRequest) -> PathSpec {
        let fields: SpecFields = match request {
            FileRequest::LibraryFolder(product) => (
                library_folder_title(*product),
                PathKind::Folder,
                None,
                None,
                None,
            ),
            FileRequest::LibraryOneFolder => (
                "Choose Library 1 folder".into(),
                PathKind::Folder,
                None,
                None,
                self.session.saved_library_folders().first().cloned(),
            ),
            _ => (
                "Choose fixed song folder".into(),
                PathKind::Folder,
                None,
                None,
                self.draft_song_folder(),
            ),
        };
        fields.into()
    }

    fn draft_song_folder(&self) -> Option<PathBuf> {
        self.options
            .as_ref()
            .and_then(|draft| draft.values.fixed_song_folder.clone())
    }

    fn video_path_spec(&self, file: &VideoFile) -> PathSpec {
        let folder = self.video_export_folder();
        let fields: SpecFields = match file {
            VideoFile::Output => (
                "Choose output MP4".into(),
                PathKind::SaveFile,
                MP4,
                Some(self.video_export_filename()),
                folder,
            ),
            VideoFile::Audio => (
                "Choose mastered WAV".into(),
                PathKind::OpenFile,
                WAV,
                None,
                folder,
            ),
        };
        fields.into()
    }

    fn missing_path_title(&self, id: u32) -> String {
        let name = self
            .session
            .missing_sample(id)
            .map_or("", |missing| missing.name.as_str());
        format!("Resolve missing sample: {name}")
    }

    fn song_path_spec(&self, song_file: &SongFile) -> PathSpec {
        use PathKind::{Folder, OpenFile, SaveFile};
        let song = &self.session.project().title;
        let fields: SpecFields = match song_file {
            SongFile::Open | SongFile::AddRecent => (
                if matches!(song_file, SongFile::AddRecent) {
                    "Add to Recent files".into()
                } else {
                    "Open song".into()
                },
                OpenFile,
                Some(("Songs", self.song_extensions())),
                None,
                Some(
                    self.session
                        .song_folder()
                        .unwrap_or_else(|| self.default_song_folder()),
                ),
            ),
            SongFile::Save => (
                "Save song".into(),
                SaveFile,
                Some(("MixJam song", &["mixjam"])),
                Some(format!("{song}.mixjam")),
                self.session.song_folder(),
            ),
            SongFile::ExportMix => (
                "Export mix".into(),
                SaveFile,
                Some(("Stereo WAV", &["wav"])),
                Some(format!("{song}.wav")),
                None,
            ),
            SongFile::ExportTracks => ("Export tracks".into(), Folder, None, None, None),
            SongFile::SaveTake => (
                "Save recorded take".into(),
                SaveFile,
                WAV,
                Some("Recording.wav".into()),
                None,
            ),
        };
        fields.into()
    }

    fn pattern_path_spec(&self, pattern_file: &PatternFile) -> PathSpec {
        use PathKind::{OpenFile, SaveFile};
        const PATTERN: Filter = Some(("Step synth pattern", &["json"]));
        let fields: SpecFields = match pattern_file {
            PatternFile::Source | PatternFile::VoiceSample(_) => (
                if matches!(pattern_file, PatternFile::Source) {
                    "Choose source file".into()
                } else {
                    "Choose voice sample".into()
                },
                OpenFile,
                Some(("Generator sound / WAV", &["\x70xd", "wav"])),
                None,
                Some(
                    self.session
                        .library()
                        .wav_roots()
                        .first()
                        .map(PathBuf::as_path)
                        .or_else(|| self.session.library().source_root(Product::T2))
                        .unwrap_or_else(|| Path::new("."))
                        .to_path_buf(),
                ),
            ),
            PatternFile::Save => (
                "Save pattern".into(),
                SaveFile,
                PATTERN,
                Some("Step synth pattern.json".into()),
                None,
            ),
            PatternFile::Load => ("Load pattern".into(), OpenFile, PATTERN, None, None),
        };
        fields.into()
    }

    fn cancel_path(&mut self, request: FileRequest) {
        match request {
            FileRequest::Song(SongFile::SaveTake) => {
                self.message("Unsaved take: stored in memory. Save it before closing.");
            }
            FileRequest::SaveSound {
                stretch: Some(_), ..
            } => {
                self.stretch.feedback.message = Some("Save cancelled.".into());
                self.stretch.feedback.saved = None;
                self.stretch.feedback.error = false;
            }
            FileRequest::SaveSound {
                group: "Effect", ..
            } => {
                self.effects.feedback.message = Some("Save cancelled.".into());
                self.effects.feedback.error = false;
            }
            FileRequest::SaveSound {
                group: "Step synth",
                ..
            } => {
                self.step_synth_say("Sound save cancelled.", false);
            }
            FileRequest::Pattern(file) => {
                self.step_synth_say(file.cancel_message(), false);
            }
            FileRequest::ExportVideo(_) => {
                self.message("Video path selection cancelled.");
            }
            _ => {}
        }
    }

    fn finish_song_file(&mut self, file: SongFile, path: PathBuf) {
        match file {
            SongFile::AddRecent => self.add_playlist_songs(&[path]),
            SongFile::Open => {
                self.session.remember_song_folder(&path);
                self.open_path(&path);
            }
            SongFile::Save => {
                self.session.remember_song_folder(&path);
                self.save_to(&path);
            }
            SongFile::ExportMix => {
                let result = self.session.start_export(&path);
                self.apply(result);
            }
            SongFile::ExportTracks => {
                let result = self.session.start_track_export(&path);
                self.apply(result);
            }
            SongFile::SaveTake => self.finish_take_path(&path),
        }
    }

    fn finish_take_path(&mut self, path: &Path) {
        match self.session.save_recorded_take(path) {
            Ok(clip) => {
                self.sounds.group = Some("Wave".into());
                self.sounds.product = None;
                if let Some(id) = clip {
                    self.select_clip(id, false);
                    self.message(format!("Saved {}.", path.display()));
                } else {
                    self.sync_notice();
                }
            }
            Err(error) => self.error(failed("save the take as", path, "", error)),
        }
    }

    fn add_playlist_songs(&mut self, paths: &[PathBuf]) {
        match self.session.add_recent_files(paths) {
            Ok(()) => {
                if let Some(first) = paths.first() {
                    self.session.remember_song_folder(first);
                }
                self.message("Added to Recent files.");
            }
            Err(error) => self.error(format!("Cannot add to Recent files. {error}")),
        }
    }

    fn load_pattern_file(&mut self, path: &Path) {
        match self.session.load_pattern_snapped(path) {
            Ok((mut state, stored_bpm)) => {
                let lost = if state.source_mode
                    == mixjam_techno::application::pattern::SourceMode::Sample
                {
                    state.source.take_if(|source| !source.exists())
                } else {
                    None
                };
                // Keep the loaded Start and Loop source settings.
                self.step_synth.adopted = None;
                let bpm = state.bpm;
                let board = &mut self.step_synth;
                board.grid.load(&mut board.state, state);
                let mut text = String::from("Loaded Step synth pattern.");
                if (stored_bpm - bpm).abs() > 1e-9 {
                    text += &format!(
                        " Its {stored_bpm:.0} BPM is not a supported tempo, so it \
                         plays at {bpm:.0} BPM."
                    );
                }
                if let Some(lost) = lost {
                    text += &format!(
                        " Its source file, {}, is missing. The pattern plays the palette sound.",
                        lost.display()
                    );
                }
                self.message(text);
            }
            Err(error) => self.error(failed("load the pattern", path, "", error)),
        }
        self.step_synth_notice();
    }

    fn finish_pattern_file(&mut self, file: PatternFile, path: PathBuf) {
        match file {
            PatternFile::VoiceSample(row) => self.set_voice_sample(row, path),
            PatternFile::Source => {
                self.step_synth.grid.edit("the source change");
                self.step_synth.state.source = Some(path);
                self.step_synth_say("Selected a source file. Listen before saving.", false);
                self.finish_step_synth_source_edit();
            }
            PatternFile::Save => {
                match self.session.save_pattern(&path, &self.step_synth.state) {
                    Ok(()) => self.message("Saved Step synth pattern."),
                    Err(error) => self.error(failed("save the pattern", &path, "", error)),
                }
                self.step_synth_notice();
            }
            PatternFile::Load => self.load_pattern_file(&path),
        }
    }

    fn save_tool_sound(
        &mut self,
        pcm: &Pcm,
        path: &Path,
        group: &str,
        source_bpm: f64,
        stretch: Option<StretchSettings>,
    ) {
        match if group == "Step synth" && stretch.is_none() {
            self.session
                .save_sequence(pcm, path, &self.step_synth.state)
        } else {
            self.session.save_pcm(pcm, path, group, source_bpm)
        } {
            Ok(id) => self.tool_sound_saved(path, group, stretch, id),
            Err(error) => self.tool_sound_failed(path, group, stretch.is_some(), error),
        }
    }

    fn tool_sound_saved(
        &mut self,
        path: &Path,
        group: &str,
        stretch: Option<StretchSettings>,
        id: u32,
    ) {
        self.sounds.group = Some(group.into());
        self.sounds.product = None;
        self.message(format!("Saved {} and added it to {group}.", path.display()));
        if let Some(settings) = stretch {
            // The tool keeps its source and both tempos, so the
            // next version starts from the same sound.
            let file = path.file_name().map_or_else(
                || path.display().to_string(),
                |name| name.to_string_lossy().into_owned(),
            );
            self.stretch.feedback.saved = Some(settings);
            self.stretch.feedback.message = Some(format!("Saved {file} to {group}."));
            self.stretch.feedback.error = false;
        } else {
            // The Step synth keeps its palette source: the saved
            // sound joins the palette without replacing it.
            if group != "Step synth" {
                self.selection.sample = Some(id);
            }
            if group == "Effect" {
                self.effects.feedback.source = Some(id);
                self.effects.feedback.message = Some(format!(
                    "Saved {} to Effect.",
                    path.file_name().unwrap_or_default().to_string_lossy()
                ));
                self.effects.feedback.error = false;
            }
            if group == "Step synth" {
                let note = self.step_synth.save_note.take().unwrap_or_default();
                let pattern = mixjam_techno::application::pattern_beside(path);
                self.step_synth_say(
                    format!(
                        "Saved {} and {}.{note}",
                        path.file_name().unwrap_or_default().to_string_lossy(),
                        pattern.file_name().unwrap_or_default().to_string_lossy()
                    ),
                    false,
                );
                self.clip_paint.clear_step_patterns();
            }
        }
    }

    fn tool_sound_failed(&mut self, path: &Path, group: &str, stretched: bool, error: String) {
        if stretched {
            self.stretch.feedback.message = Some(format!("Cannot save the sound: {error}"));
            self.stretch.feedback.error = true;
            self.stretch.feedback.saved = None;
        }
        if group == "Effect" && !stretched {
            self.effects.feedback.message = Some(format!("Cannot save the sound: {error}"));
            self.effects.feedback.error = true;
        }
        if group == "Step synth" && !stretched {
            self.step_synth.save_note = None;
            self.step_synth_say(failed("save the sound", path, "", error), true);
        } else {
            self.error(failed("save the sound", path, "", error));
        }
    }

    fn native_dialog(request: &FileRequest, spec: &PathSpec) -> rfd::FileDialog {
        let mut dialog = rfd::FileDialog::new();
        if matches!(
            request,
            FileRequest::ResolveMissing(_) | FileRequest::Song(SongFile::AddRecent)
        ) {
            dialog = dialog.set_title(title_text(&spec.title));
        }
        if let Some((name, extensions)) = spec.filter {
            dialog = dialog.add_filter(name, extensions);
        }
        if let Some(name) = &spec.file_name {
            dialog = dialog.set_file_name(name);
        }
        if let Some(folder) = &spec.folder {
            dialog = dialog.set_directory(folder);
        }
        dialog
    }

    fn ask_native_path(&mut self, request: FileRequest) {
        let spec = self.path_spec(&request);
        let dialog = Self::native_dialog(&request, &spec);
        if matches!(request, FileRequest::Song(SongFile::AddRecent)) {
            if let Some(paths) = dialog.pick_files() {
                self.add_playlist_songs(&paths);
            }
            return;
        }
        let path = match spec.kind {
            PathKind::OpenFile => dialog.pick_file(),
            PathKind::SaveFile => dialog.save_file(),
            PathKind::Folder => dialog.pick_folder(),
        };
        self.finish_path(request, path);
    }

    /// Ask for the path of `request`, then carry the request out. An agent
    /// cannot operate a native dialog, so its session types the path instead.
    pub(super) fn ask_path(&mut self, request: FileRequest) {
        if matches!(
            request,
            FileRequest::Song(SongFile::Open | SongFile::Save | SongFile::AddRecent)
        ) && let Some(warning) = self.session.song_folder_warning()
        {
            self.error(warning);
        }
        if self.files.path_prompt.is_some() {
            self.error("Finish or cancel Choose path before starting another file action.");
            return;
        }
        if matches!(request, FileRequest::ImportSound) && self.sample_import.path.is_some() {
            self.error("Finish or cancel Import sound before importing another sound.");
            return;
        }
        if self.agent.is_some() {
            let open_token = matches!(request, FileRequest::Song(SongFile::Open))
                .then(|| self.session.project_change_token());
            self.files.path_prompt = Some(PathPrompt {
                request,
                open_token,
                text: String::new(),
                error: None,
                focused: false,
            });
        } else {
            self.ask_native_path(request);
        }
    }

    fn select_options_folder(&mut self, path: PathBuf) {
        options::draft::forget_folder_check();
        if let Some(draft) = &mut self.options {
            draft.values.fixed_song_folder = Some(path);
            draft.error = None;
        }
    }

    fn select_import_path(&mut self, path: PathBuf) {
        if self.sample_import.path.is_some() {
            self.error("Finish or cancel Import sound before importing another sound.");
            return;
        }
        self.sample_import.path = Some(path);
        self.sample_import.bpm = SOURCE_BPM;
    }

    /// Carry out a file request with its chosen path. `None` is a cancelled choice.
    pub(super) fn finish_path(&mut self, request: FileRequest, path: Option<PathBuf>) {
        let Some(path) = path else {
            self.cancel_path(request);
            return;
        };
        match request {
            FileRequest::Song(file) => self.finish_song_file(file, path),
            FileRequest::Pattern(file) => self.finish_pattern_file(file, path),
            FileRequest::ImportSound => self.select_import_path(path),
            FileRequest::SaveSound {
                pcm,
                group,
                source_bpm,
                stretch,
                ..
            } => self.save_tool_sound(&pcm, &path, group, source_bpm, stretch),
            FileRequest::ResolveMissing(id) => self.resolve_missing_sample_with(id, &path),
            FileRequest::ExportVideo(file) => self.finish_video_path(file, &path),
            other => self.finish_folder_path(other, path),
        }
    }

    fn finish_folder_path(&mut self, request: FileRequest, path: PathBuf) {
        match request {
            FileRequest::OptionsFolder => self.select_options_folder(path),
            FileRequest::LibraryFolder(product) => self.finish_library_path(product, &path),
            FileRequest::LibraryOneFolder => self.set_library_one_folder(&path),
            _ => {}
        }
    }

    fn finish_library_path(&mut self, product: Option<Product>, path: &Path) {
        match product {
            Some(product) => self.add_library(product, path),
            None => self.add_library_folder(path),
        }
    }

    fn finish_video_path(&mut self, file: VideoFile, path: &Path) {
        let dialog = &mut self.visualizer.export_dialog;
        match file {
            VideoFile::Output => dialog.set_output_path(path),
            VideoFile::Audio => dialog.set_external_wav_path(path),
        }
    }

    fn confirm_path(&mut self, mut prompt: PathPrompt, spec: &PathSpec) {
        if prompt.open_token.is_some_and(|token| {
            token != self.session.project_change_token()
                || self.session.is_recording()
                || self.session.has_recorded_take()
        }) {
            prompt.error = Some(
                "The mix changed or recording started after Open. Cancel this choice and \
                 open the song again."
                    .into(),
            );
            self.files.path_prompt = Some(prompt);
            return;
        }
        match spec.checked(&prompt.text) {
            Ok(path) => {
                let saves = matches!(
                    prompt.request,
                    FileRequest::Song(SongFile::Save | SongFile::SaveTake)
                );
                self.finish_path(prompt.request, Some(path));
                self.files.resume_save_changes = saves && self.files.pending_action.is_some();
            }
            Err(error) => {
                prompt.error = Some(error);
                self.files.path_prompt = Some(prompt);
            }
        }
    }

    /// The file choice of an agent-driven session, in place of a native dialog.
    pub(super) fn path_prompt_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut prompt) = self.files.path_prompt.take() else {
            return;
        };
        let spec = self.path_spec(&prompt.request);
        let mut confirm = false;
        let mut cancel = false;
        let modal = dialog::modal(ctx, "Choose path", &spec.title, |ui| {
            ui.set_width((ctx.viewport_rect().width() - 96.0).clamp(280.0, 620.0));
            spec.show_instructions(ui, &prompt.request);
            (confirm, cancel) = prompt.show_entry(ui);
        });
        if confirm {
            self.confirm_path(prompt, &spec);
        } else if cancel || modal.should_close() {
            self.finish_path(prompt.request, None);
        } else {
            self.files.path_prompt = Some(prompt);
        }
    }
}

#[cfg(test)]
mod failed_tests {
    use super::failed;
    use std::path::Path;

    #[test]
    fn a_failed_file_action_names_the_file_once() {
        let path = Path::new(r"C:\Songs\kick.wav");
        assert_eq!(
            failed(
                "use",
                path,
                "for the missing sample",
                "Access to the file is denied.".into()
            ),
            "Cannot use kick.wav for the missing sample. Access to the file is denied."
        );
        assert_eq!(
            failed(
                "import",
                path,
                "",
                "Cannot open the imported sample. Gone.".into()
            ),
            "Cannot open the imported sample. Gone."
        );
    }
}
