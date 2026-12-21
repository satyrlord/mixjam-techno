//! Floating "Export MP4" dialog opened from the Visualizer toolbar.

use super::super::theme::{Material, roles};
use super::super::{HoverHints, controls, dialog, form, name_control};
use super::sequencer::{AutoAdvanceConfig, is_excluded};
use super::shaders::{
    ABSTRACT_3D_CYCLE, GATE_CYCLE, LANDSCAPE_CYCLE, LANDSCAPE_MASK, PRESET_COUNT, PRESETS,
    PresetKind, all_landscapes_excluded, is_scene_unavailable, landscape_groups,
    mixed_destinations, preset_groups, voyage, voyage_excluded_mask, voyage_has_available_scenes,
};
use super::video_export::VideoExportProgress;
use eframe::egui::{self, Align, Layout};
use mixjam_techno::application::VideoExportConfig;
use mixjam_techno::application::options::{PARTY_VOYAGE_CHOICES, PartyVoyage, VisualizerOptions};
use std::path::{Path, PathBuf};

pub(in super::super) const WINDOW_TITLE: &str = "Export MP4";
const DIALOG_WIDTH: f32 = 580.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in super::super) enum VideoResolution {
    P1080,
    #[default]
    P1440,
    Uhd4K,
}

impl VideoResolution {
    pub(in super::super) const ALL: [Self; 3] = [Self::P1080, Self::P1440, Self::Uhd4K];

    pub(in super::super) fn label(self) -> &'static str {
        match self {
            Self::P1080 => "1080p (1920x1080)",
            Self::P1440 => "1440p (2560x1440)",
            Self::Uhd4K => "4K (3840x2160)",
        }
    }

    pub(in super::super) fn dimensions(self) -> (u32, u32) {
        match self {
            Self::P1080 => (1920, 1080),
            Self::P1440 => (2560, 1440),
            Self::Uhd4K => (3840, 2160),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in super::super) enum VideoAudioSource {
    #[default]
    SongMix,
    ExternalWav,
}

#[derive(Default)]
pub(in super::super) struct VideoExportDialog {
    pub(in super::super) open: bool,
    pub(in super::super) resolution: VideoResolution,
    pub(in super::super) fps: u32,
    pub(in super::super) audio_source: VideoAudioSource,
    pub(in super::super) external_wav_path: String,
    pub(in super::super) output_path: String,
    pub(in super::super) start_preset: usize,
    pub(in super::super) excluded_mask: u128,
    pub(in super::super) unavailable_scenes: u128,
    pub(in super::super) semantic: bool,
    start_preset_edited: bool,
    auto_advance: bool,
    pub(in super::super) feedback: Option<(String, bool)>,
    pub(super) replacement: Option<PathBuf>,
    initialized: bool,
    scenes_edited: bool,
}

impl VideoExportDialog {
    pub(in super::super) fn open_with_defaults(
        &mut self,
        opts: &VisualizerOptions,
        suggested_output: Option<PathBuf>,
    ) {
        self.open = true;
        if !self.initialized {
            self.fps = opts.frame_rate.fps();
            self.initialized = true;
        }
        if self.output_path.trim().is_empty()
            && let Some(path) = suggested_output
        {
            self.output_path = path.display().to_string();
        }
        self.sync_live_options(opts);
    }

    pub(super) fn sync_live_options(&mut self, opts: &VisualizerOptions) {
        self.auto_advance = opts.party_auto_advance;
        if !self.scenes_edited {
            self.start_preset = opts.party_preset % PRESET_COUNT;
            self.start_preset_edited = false;
            self.excluded_mask = if opts.party_auto_advance {
                voyage_excluded_mask(opts.party_voyage)
            } else {
                0
            };
            self.semantic = AutoAdvanceConfig::match_scenes(opts, self.effective_excluded_mask());
        }
        self.ensure_tunnel();
        self.reconcile_start_preset();
    }

    pub(in super::super) fn set_output_path(&mut self, path: &Path) {
        self.output_path = path.display().to_string();
        self.feedback = None;
        self.replacement = None;
    }

    pub(in super::super) fn set_external_wav_path(&mut self, path: &Path) {
        self.external_wav_path = path.display().to_string();
        self.audio_source = VideoAudioSource::ExternalWav;
        self.feedback = None;
    }

    pub(in super::super) fn set_feedback(&mut self, message: String, error: bool) {
        self.feedback = Some((message, error));
    }

    pub(in super::super) fn reset_song_paths(&mut self, suggested_output: Option<PathBuf>) {
        self.output_path =
            suggested_output.map_or_else(String::new, |path| path.display().to_string());
        self.external_wav_path.clear();
        self.audio_source = VideoAudioSource::SongMix;
        self.feedback = None;
        self.replacement = None;
    }

    pub(in super::super) fn effective_excluded_mask(&self) -> u128 {
        self.excluded_mask | self.unavailable_scenes
    }

    pub(in super::super) fn is_unavailable(&self, preset: usize) -> bool {
        is_scene_unavailable(self.unavailable_scenes, preset)
    }

    pub(in super::super) fn is_excluded(&self, preset: usize) -> bool {
        is_excluded(self.effective_excluded_mask(), preset)
    }

    fn select_start_preset(&mut self, preset: usize) {
        if self.is_unavailable(preset) {
            return;
        }
        if self.start_preset == preset && !self.semantic {
            return;
        }
        self.start_preset_edited = true;
        self.start_preset = preset;
        self.set_excluded(preset, false);
    }

    pub(in super::super) fn uses_semantic_start(&self, opts: &VisualizerOptions) -> bool {
        self.semantic_enabled(opts.party_auto_advance) && !self.start_preset_edited
    }

    fn semantic_enabled(&self, auto_advance: bool) -> bool {
        auto_advance && self.semantic
    }

    fn mixed_tour(&self, auto_advance: bool) -> bool {
        self.semantic_enabled(auto_advance) && mixed_destinations(self.effective_excluded_mask())
    }

    pub(in super::super) fn set_excluded(&mut self, preset: usize, excluded: bool) {
        if preset >= PRESET_COUNT || (!excluded && self.is_unavailable(preset)) {
            return;
        }
        let bit = 1_u128 << preset;
        if excluded && !self.can_exclude(preset) {
            return;
        }
        if excluded {
            self.excluded_mask |= bit;
        } else {
            self.excluded_mask &= !bit;
        }
        self.reconcile_filter();
    }

    fn apply_voyage(&mut self, voyage: PartyVoyage) {
        if !voyage_has_available_scenes(voyage, self.unavailable_scenes) {
            return;
        }
        self.excluded_mask = (self.excluded_mask & !LANDSCAPE_MASK) | voyage_excluded_mask(voyage);
        self.reconcile_filter();
    }

    fn ensure_tunnel(&mut self) {
        let effective = self.effective_excluded_mask();
        if !all_landscapes_excluded(effective)
            && self.included_count(voyage::travel_choices(
                self.semantic_enabled(self.auto_advance),
                effective,
            )) == 0
        {
            self.excluded_mask &= !(1_u128 << GATE_CYCLE[0]);
        }
    }

    fn reconcile_filter(&mut self) {
        self.ensure_tunnel();
        self.scenes_edited = true;
        self.reconcile_start_preset();
    }

    fn matches_voyage(&self, voyage: PartyVoyage) -> bool {
        let effective = self.effective_excluded_mask();
        if all_landscapes_excluded(effective) {
            return voyage == PartyVoyage::Abstract3d;
        }
        effective & LANDSCAPE_MASK == (voyage_excluded_mask(voyage) | self.unavailable_scenes)
    }

    pub(in super::super) fn can_exclude(&self, preset: usize) -> bool {
        if self.is_unavailable(preset) {
            return false;
        }
        if self.is_excluded(preset) {
            return true;
        }
        let effective = self.effective_excluded_mask();
        let cycle: &[usize] = match PRESETS[preset % PRESET_COUNT].kind {
            PresetKind::Landscape => &LANDSCAPE_CYCLE,
            PresetKind::Gate if all_landscapes_excluded(effective) => &ABSTRACT_3D_CYCLE,
            PresetKind::Gate => {
                voyage::travel_choices(self.semantic_enabled(self.auto_advance), effective)
            }
        };
        if !cycle.contains(&preset) {
            return true;
        }
        self.included_count(cycle) > 1
    }

    fn included_count(&self, indices: &[usize]) -> usize {
        indices.iter().filter(|&&id| !self.is_excluded(id)).count()
    }

    fn reconcile_start_preset(&mut self) {
        let effective = self.effective_excluded_mask();
        if !self.is_excluded(self.start_preset)
            && voyage::available(
                self.start_preset,
                self.semantic_enabled(self.auto_advance),
                effective,
            )
        {
            return;
        }
        if let Some(first) = first_included_scene(effective) {
            self.start_preset = first;
        }
    }

    pub(in super::super) fn build_config(&self) -> Result<VideoExportConfig, String> {
        let output = self.output_file()?;
        let audio = self.audio_file()?;
        let (width, height) = self.resolution.dimensions();
        let config = VideoExportConfig {
            output,
            audio,
            width,
            height,
            fps: self.fps,
        };
        config.validate()?;
        Ok(config)
    }

    fn output_file(&self) -> Result<PathBuf, String> {
        let Some(mut output) = parse_path_input(&self.output_path) else {
            return Err("Choose an output MP4 path.".into());
        };
        if !output.is_absolute() {
            return Err("Enter a full output MP4 file path.".into());
        }
        if output.is_dir() {
            return Err("That path is a folder. Add a file name.".into());
        }
        if output.extension().is_none() {
            output.set_extension("mp4");
        }
        Ok(output)
    }

    fn audio_file(&self) -> Result<Option<PathBuf>, String> {
        if self.audio_source == VideoAudioSource::SongMix {
            return Ok(None);
        }
        let Some(wav) = parse_path_input(&self.external_wav_path) else {
            return Err("Choose a mastered WAV file or select Current song mix.".into());
        };
        if !wav.is_absolute() {
            return Err("Enter a full mastered WAV file path.".into());
        }
        Ok(Some(wav))
    }
}

pub(super) fn first_included_scene(excluded_mask: u128) -> Option<usize> {
    if all_landscapes_excluded(excluded_mask) {
        return ABSTRACT_3D_CYCLE
            .into_iter()
            .find(|&id| !is_excluded(excluded_mask, id));
    }
    LANDSCAPE_CYCLE
        .into_iter()
        .chain(GATE_CYCLE)
        .find(|&id| !is_excluded(excluded_mask, id))
}

pub(super) enum ExportDialogCommand {
    None,
    Close,
    BrowseOutput,
    BrowseAudio,
    StartExport,
    ReplaceOutput,
    CancelExport,
    OpenDownloads,
}

pub(super) fn draw(
    ctx: &egui::Context,
    dialog_state: &mut VideoExportDialog,
    opts: &VisualizerOptions,
    progress: Option<&VideoExportProgress>,
) -> ExportDialogCommand {
    let mut open = dialog_state.open;
    let mut cmd = ExportDialogCommand::None;
    let viewport = ctx.viewport_rect().shrink(12.0);
    form::ring::begin(ctx, WINDOW_TITLE);
    dialog::window(WINDOW_TITLE)
        .open(&mut open)
        .default_width(DIALOG_WIDTH)
        .default_height(340.0)
        .max_height((viewport.height() - 40.0).max(260.0))
        .constrain_to(viewport)
        .fit(true)
        .scroll_vertically()
        .focus_controls(form::register)
        .show(ctx, |ui| {
            cmd = draw_body(ui, dialog_state, opts, progress);
        });
    form::ring::end(ctx);
    dialog_state.open = open && !matches!(cmd, ExportDialogCommand::Close);
    if !dialog_state.open {
        dialog_state.replacement = None;
    }
    cmd
}

fn draw_body(
    ui: &mut egui::Ui,
    state: &mut VideoExportDialog,
    opts: &VisualizerOptions,
    progress: Option<&VideoExportProgress>,
) -> ExportDialogCommand {
    let mut cmd = ExportDialogCommand::None;
    light_selection(ui);
    if let Some(progress) = progress {
        draw_active_progress(ui, progress, &mut cmd);
        return cmd;
    }
    state.sync_live_options(opts);
    draw_format_section(ui, state);
    ui.add_space(10.0);
    draw_audio_section(ui, state, &mut cmd);
    ui.add_space(10.0);
    draw_scenes_section(ui, state, opts, &mut cmd);
    ui.add_space(10.0);
    draw_output_section(ui, state, &mut cmd);
    ui.add_space(12.0);
    draw_idle_footer(ui, state, &mut cmd);
    cmd
}

/// On Studio, a selected option has the light of an active control. Amber, the
/// accent of the window's palette, means a warning there.
fn light_selection(ui: &mut egui::Ui) {
    if roles().material == Material::Flat {
        ui.visuals_mut().selection.bg_fill = roles().accent;
    }
}

fn draw_format_section(ui: &mut egui::Ui, state: &mut VideoExportDialog) {
    ui.horizontal_wrapped(|ui| {
        ui.colored_label(roles().legend, "Resolution:");
        for res in VideoResolution::ALL {
            let response = ui.selectable_label(state.resolution == res, res.label());
            form::register(&response);
            if response.clicked() {
                state.resolution = res;
            }
        }
    });
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        ui.colored_label(roles().legend, "Frame rate:");
        for fps in [30_u32, 60] {
            let response = ui.selectable_label(state.fps == fps, format!("{fps} FPS"));
            form::register(&response);
            if response.clicked() {
                state.fps = fps;
            }
        }
    });
}

fn draw_audio_section(
    ui: &mut egui::Ui,
    state: &mut VideoExportDialog,
    cmd: &mut ExportDialogCommand,
) {
    ui.horizontal_wrapped(|ui| {
        ui.colored_label(roles().legend, "Audio source:");
        for (source, label) in [
            (VideoAudioSource::SongMix, "Current song mix"),
            (VideoAudioSource::ExternalWav, "External WAV file"),
        ] {
            let response = controls::radio(ui, state.audio_source == source, label);
            form::register(&response);
            if response.clicked() {
                state.audio_source = source;
            }
        }
    });
    if state.audio_source == VideoAudioSource::ExternalWav {
        ui.add_space(4.0);
        let (edited, browse) = path_field(
            ui,
            &mut state.external_wav_path,
            "Mastered WAV path",
            "Browse WAV…",
        );
        if edited {
            state.feedback = None;
        }
        if browse {
            *cmd = ExportDialogCommand::BrowseAudio;
        }
    }
}

fn draw_scenes_section(
    ui: &mut egui::Ui,
    state: &mut VideoExportDialog,
    opts: &VisualizerOptions,
    cmd: &mut ExportDialogCommand,
) {
    ui.horizontal_wrapped(|ui| {
        ui.colored_label(roles().legend, "Starting scene:");
        let current = state.start_preset % PRESET_COUNT;
        let selected = if state.uses_semantic_start(opts) {
            "Auto (Semantic)"
        } else {
            PRESETS[current].name
        };
        let choice = egui::ComboBox::from_id_salt("export-mp4-start-scene")
            .selected_text(selected)
            .width(190.0)
            .height(340.0)
            .show_ui(ui, |ui| {
                super::super::theme::without_hardware(|| draw_start_preset_menu(ui, state, opts));
            });
        form::choice_named(&choice.response, "Starting scene", selected);
        ui.colored_label(
            roles().legend,
            party_summary(opts, state.semantic_enabled(opts.party_auto_advance)),
        );
    });
    ui.add_space(6.0);
    let header = scene_filter_label(state, opts.party_auto_advance);
    let header = controls::disclosure(header).id_salt("export-mp4-scene-filter");
    form::disclosure(ui, header, |ui| {
        draw_scene_filter(ui, state, opts.party_auto_advance, cmd)
    });
}

fn scene_filter_label(state: &VideoExportDialog, auto_advance: bool) -> String {
    let effective = state.effective_excluded_mask();
    if all_landscapes_excluded(effective) {
        let abstract_in = state.included_count(&ABSTRACT_3D_CYCLE);
        format!(
            "Filter auto-advance scenes ({abstract_in}/{} abstract & 3D)",
            ABSTRACT_3D_CYCLE.len()
        )
    } else {
        let landscapes_in = state.included_count(&LANDSCAPE_CYCLE);
        let choices = voyage::travel_choices(state.semantic_enabled(auto_advance), effective);
        let tunnels_in = state.included_count(choices);
        let others = if state.mixed_tour(auto_advance) {
            let included = voyage::DESTINATIONS
                .iter()
                .filter(|&&id| !state.is_excluded(id) && !state.is_excluded(voyage::host(id)))
                .count();
            format!(", {included}/{} variants", voyage::DESTINATIONS.len())
        } else {
            String::new()
        };
        format!(
            "Filter auto-advance scenes ({landscapes_in}/{} landscapes, {tunnels_in}/{} tunnels{others})",
            LANDSCAPE_CYCLE.len(),
            choices.len()
        )
    }
}

fn draw_start_preset_menu(
    ui: &mut egui::Ui,
    state: &mut VideoExportDialog,
    opts: &VisualizerOptions,
) {
    ui.spacing_mut().interact_size.y = 24.0;
    if state.semantic_enabled(opts.party_auto_advance) {
        if ui
            .selectable_label(state.uses_semantic_start(opts), "Auto (Semantic)")
            .clicked()
        {
            state.scenes_edited = true;
            state.start_preset_edited = false;
            ui.close();
        }
        ui.separator();
    }
    for (heading, indices) in preset_groups() {
        draw_start_preset_group(ui, state, opts, heading, indices);
    }
}

fn draw_start_preset_group(
    ui: &mut egui::Ui,
    state: &mut VideoExportDialog,
    opts: &VisualizerOptions,
    heading: &str,
    indices: &[usize],
) {
    let current = state.start_preset % PRESET_COUNT;
    let effective = state.effective_excluded_mask();
    let semantic = state.semantic_enabled(opts.party_auto_advance);
    let visible: Vec<usize> = indices
        .iter()
        .copied()
        .filter(|&idx| !state.is_unavailable(idx) && voyage::available(idx, semantic, effective))
        .collect();
    if visible.is_empty() {
        return;
    }
    ui.add_space(4.0);
    ui.colored_label(roles().legend, heading);
    for idx in visible {
        let label = if state.is_excluded(idx) {
            format!("{} (excluded)", PRESETS[idx].name)
        } else {
            PRESETS[idx].name.to_owned()
        };
        let selected = !state.uses_semantic_start(opts) && current == idx;
        if ui.selectable_label(selected, label).clicked() {
            state.select_start_preset(idx);
            ui.close();
        }
    }
}

fn draw_scene_filter(
    ui: &mut egui::Ui,
    state: &mut VideoExportDialog,
    auto_advance: bool,
    cmd: &mut ExportDialogCommand,
) {
    ui.horizontal_wrapped(|ui| {
        ui.colored_label(
            roles().help,
            "Unchecked scenes are skipped during auto-advance.",
        );
        if state.excluded_mask & !state.unavailable_scenes != 0 {
            let include = ui.small_button("Include all");
            form::register(&include);
            if include.clicked() {
                state.excluded_mask = 0;
                state.reconcile_filter();
            }
        }
    });
    ui.add_space(4.0);
    let mut semantic = state.semantic_enabled(auto_advance);
    let semantic_cb = ui
        .add_enabled(
            auto_advance,
            egui::Checkbox::new(&mut semantic, "Semantic matching"),
        )
        .disabled_hint("Enable Auto-advance to match scenes.");
    form::register(&semantic_cb);
    if semantic_cb.changed() {
        state.semantic = semantic;
        state.reconcile_filter();
    }
    ui.add_space(4.0);
    draw_voyage_filter_buttons(ui, state);
    draw_filter_groups(ui, state, auto_advance, cmd);
}

fn draw_filter_groups(
    ui: &mut egui::Ui,
    state: &mut VideoExportDialog,
    auto_advance: bool,
    cmd: &mut ExportDialogCommand,
) {
    let effective = state.effective_excluded_mask();
    let gate_group = if all_landscapes_excluded(effective) {
        ("Abstract & 3D", ABSTRACT_3D_CYCLE.as_slice())
    } else {
        (
            "Tunnels",
            voyage::travel_choices(state.semantic_enabled(auto_advance), effective),
        )
    };
    if state.unavailable_scenes & LANDSCAPE_MASK == LANDSCAPE_MASK {
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(
                roles().help,
                "Download the Visualizer backdrop pack to unlock landscape scenes.",
            );
            let open_dl = ui.small_button("Download in Options");
            form::register(&open_dl);
            if open_dl.clicked() {
                *cmd = ExportDialogCommand::OpenDownloads;
            }
        });
        ui.add_space(4.0);
        draw_exclusion_group(ui, state, gate_group.0, gate_group.1);
    } else {
        for (heading, indices) in landscape_groups().chain([gate_group]) {
            ui.add_space(4.0);
            draw_exclusion_group(ui, state, heading, indices);
        }
    }
    if state.mixed_tour(auto_advance) {
        ui.add_space(4.0);
        draw_exclusion_group(ui, state, "Landscape variants", &voyage::DESTINATIONS);
    }
}

fn draw_voyage_filter_buttons(ui: &mut egui::Ui, state: &mut VideoExportDialog) {
    if all_landscapes_excluded(state.unavailable_scenes) {
        return;
    }
    ui.horizontal_wrapped(|ui| {
        ui.colored_label(roles().legend, "Voyage:");
        for (voyage, label) in PARTY_VOYAGE_CHOICES
            .into_iter()
            .filter(|(voyage, _)| *voyage != PartyVoyage::Semantic)
        {
            if !voyage_has_available_scenes(voyage, state.unavailable_scenes) {
                continue;
            }
            let button = ui.selectable_label(state.matches_voyage(voyage), label);
            form::register(&button);
            if button.clicked() {
                state.apply_voyage(voyage);
            }
        }
    });
}

fn exclusion_disabled_hint(unavailable: bool, blocked: bool) -> &'static str {
    if unavailable {
        "Download the Visualizer backdrop pack to enable this scene."
    } else if blocked {
        "Include the host landscape to enable this variant."
    } else {
        "Keep at least one scene of this kind enabled."
    }
}

fn draw_exclusion_group(
    ui: &mut egui::Ui,
    state: &mut VideoExportDialog,
    heading: &str,
    indices: &[usize],
) {
    ui.colored_label(roles().legend, heading);
    ui.horizontal_wrapped(|ui| {
        for &idx in indices {
            let unavailable = state.is_unavailable(idx);
            let blocked = unavailable
                || (indices == voyage::DESTINATIONS && state.is_excluded(voyage::host(idx)));
            let mut included = !blocked && !state.is_excluded(idx);
            let response = ui
                .add_enabled(
                    !blocked && state.can_exclude(idx),
                    egui::Checkbox::new(&mut included, PRESETS[idx].name),
                )
                .disabled_hint(exclusion_disabled_hint(unavailable, blocked));
            form::register(&response);
            if response.changed() {
                state.set_excluded(idx, !included);
            }
        }
    });
}

fn draw_output_section(
    ui: &mut egui::Ui,
    state: &mut VideoExportDialog,
    cmd: &mut ExportDialogCommand,
) {
    ui.colored_label(roles().legend, "Output MP4:");
    let (edited, browse) = path_field(ui, &mut state.output_path, "Output MP4 path", "Browse MP4…");
    if edited {
        state.feedback = None;
        state.replacement = None;
    }
    if browse {
        *cmd = ExportDialogCommand::BrowseOutput;
    }
}

fn path_field(ui: &mut egui::Ui, path: &mut String, name: &str, browse: &str) -> (bool, bool) {
    ui.horizontal(|ui| {
        let margin = egui::Margin::symmetric(4, 2);
        let reserved = controls::button_width(ui, browse) + 2.0 * ui.spacing().item_spacing.x;
        let width = ui.available_width() - reserved - margin.sum().x;
        let edit = name_control(
            ui.add(
                egui::TextEdit::singleline(path)
                    .hint_text(name)
                    .margin(margin)
                    .desired_width(width),
            ),
            name,
        );
        form::register(&edit);
        let browse = form::button(ui, browse, controls::ButtonRole::Secondary);
        (edit.changed(), browse.clicked())
    })
    .inner
}

fn draw_active_progress(
    ui: &mut egui::Ui,
    progress: &VideoExportProgress,
    cmd: &mut ExportDialogCommand,
) {
    ui.label(progress.output.display().to_string());
    controls::progress(
        ui,
        &progress.label(),
        progress.fraction(),
        ui.available_width(),
    );
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        if ui
            .add_enabled(progress.can_cancel(), |ui: &mut egui::Ui| {
                form::button(ui, "Cancel export", controls::ButtonRole::Danger)
            })
            .clicked()
        {
            *cmd = ExportDialogCommand::CancelExport;
        }
    });
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(100));
}

fn draw_idle_footer(
    ui: &mut egui::Ui,
    state: &mut VideoExportDialog,
    cmd: &mut ExportDialogCommand,
) {
    if state.replacement.is_some() {
        draw_replacement_footer(ui, state, cmd);
        return;
    }
    if let Some((text, is_error)) = &state.feedback {
        let color = if *is_error {
            roles().coral
        } else {
            roles().legend
        };
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
        ui.colored_label(color, text);
        ui.add_space(6.0);
    }
    footer_row(ui, |ui| {
        if form::button(ui, "Export MP4", controls::ButtonRole::Primary).clicked() {
            *cmd = ExportDialogCommand::StartExport;
        }
        if form::button(ui, "Close", controls::ButtonRole::Secondary).clicked() {
            *cmd = ExportDialogCommand::Close;
        }
    });
}

fn draw_replacement_footer(
    ui: &mut egui::Ui,
    state: &mut VideoExportDialog,
    cmd: &mut ExportDialogCommand,
) {
    let Some(path) = &state.replacement else {
        return;
    };
    form::warning(ui, format!("An MP4 already exists at {}.", path.display()));
    footer_row(ui, |ui| {
        if form::button(ui, "Keep existing file", controls::ButtonRole::Secondary).clicked() {
            state.replacement = None;
        }
        if form::button(ui, "Replace existing MP4", controls::ButtonRole::Danger).clicked() {
            *cmd = ExportDialogCommand::ReplaceOutput;
        }
    });
}

fn footer_row(ui: &mut egui::Ui, draw: impl FnOnce(&mut egui::Ui)) {
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), 30.0),
        Layout::right_to_left(Align::Center),
        draw,
    );
}

fn party_summary(opts: &VisualizerOptions, semantic: bool) -> String {
    let advance = if !opts.party_auto_advance {
        "Auto-advance: Off".to_string()
    } else {
        format!(
            "Auto-advance: {}",
            opts.party_auto_advance_cadence().label()
        )
    };
    let mode = if opts.party_auto_advance && semantic {
        " · Semantic matching"
    } else {
        ""
    };
    let grain = if opts.film_grain {
        format!(
            " · Film grain {}%",
            (opts.grain_opacity * 100.0).round() as i32
        )
    } else {
        String::new()
    };
    format!("{advance}{mode}{grain}")
}

fn parse_path_input(raw: &str) -> Option<PathBuf> {
    let trimmed = raw.trim().trim_matches('"');
    (!trimmed.is_empty()).then(|| PathBuf::from(trimmed))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::visualizer::shaders::ARCTIC_CYCLE;

    #[test]
    fn export_defaults_follow_live_voyage_on_reopen_until_edited() {
        let mut dialog = VideoExportDialog::default();
        let mut opts = VisualizerOptions {
            party_auto_advance: true,
            party_voyage: PartyVoyage::All,
            party_preset: 27,
            ..VisualizerOptions::default()
        };
        dialog.open_with_defaults(&opts, None);
        assert_eq!((dialog.excluded_mask, dialog.start_preset), (0, 27));
        dialog.select_start_preset(27);

        opts.party_voyage = PartyVoyage::Arctic;
        dialog.open_with_defaults(&opts, None);
        assert_eq!(
            dialog.excluded_mask,
            voyage_excluded_mask(PartyVoyage::Arctic)
        );
        assert_eq!(dialog.start_preset, ARCTIC_CYCLE[0]);

        dialog.set_excluded(27, false);
        let custom_mask = dialog.excluded_mask;
        opts.party_voyage = PartyVoyage::NeonFuture;
        dialog.open_with_defaults(&opts, None);
        assert_eq!(dialog.excluded_mask, custom_mask);
        assert_eq!(dialog.start_preset, ARCTIC_CYCLE[0]);
    }

    #[test]
    fn an_inactive_voyage_keeps_the_manual_export_scene() {
        let mut dialog = VideoExportDialog::default();
        let opts = VisualizerOptions {
            party_auto_advance: false,
            party_voyage: PartyVoyage::Arctic,
            party_preset: 27,
            ..VisualizerOptions::default()
        };
        dialog.open_with_defaults(&opts, None);
        assert_eq!((dialog.excluded_mask, dialog.start_preset), (0, 27));
    }

    #[test]
    fn a_saved_semantic_filter_does_not_replace_a_manual_effect() {
        let mut opts = VisualizerOptions::default();
        let mut state = VideoExportDialog::default();
        state.open_with_defaults(&opts, None);
        state.set_excluded(28, true);
        for id in GATE_CYCLE {
            state.set_excluded(id, true);
        }
        assert_eq!(state.included_count(&GATE_CYCLE), 0);
        opts.party_auto_advance = false;
        state.open_with_defaults(&opts, None);
        state.select_start_preset(94);
        assert_eq!(state.start_preset, 94);
        assert_eq!(state.included_count(&GATE_CYCLE), 1);
    }

    #[test]
    fn semantic_exports_filter_standalone_scenes_without_losing_the_last_tunnel() {
        use crate::visualizer::shaders::standalone_scenes;
        let opts = VisualizerOptions::default();
        let mut dialog = VideoExportDialog::default();
        dialog.open_with_defaults(&opts, None);
        assert!(dialog.mixed_tour(true));
        assert!(!dialog.mixed_tour(false));
        assert!(dialog.uses_semantic_start(&opts));
        for &id in standalone_scenes() {
            dialog.set_excluded(id, true);
            assert!(dialog.is_excluded(id));
        }
        assert_eq!(dialog.included_count(&ABSTRACT_3D_CYCLE), GATE_CYCLE.len());
        assert!(dialog.mixed_tour(true));
        for id in GATE_CYCLE {
            dialog.set_excluded(id, true);
        }
        assert_eq!(dialog.included_count(&GATE_CYCLE), 1);
        let selected = standalone_scenes()[0];
        dialog.select_start_preset(selected);
        assert!(!dialog.is_excluded(selected));
        assert!(!dialog.uses_semantic_start(&opts));
        dialog.apply_voyage(PartyVoyage::Arctic);
        assert!(!dialog.mixed_tour(true));
        assert!(ARCTIC_CYCLE.contains(&dialog.start_preset));
        dialog.apply_voyage(PartyVoyage::All);
        assert!(dialog.mixed_tour(true));
        assert_eq!(dialog.included_count(standalone_scenes()), 1);
    }

    #[test]
    fn export_voyage_changes_landscapes_and_keeps_gate_exclusions() {
        let mut dialog = VideoExportDialog::default();
        let opts = VisualizerOptions {
            party_auto_advance: true,
            ..VisualizerOptions::default()
        };
        dialog.open_with_defaults(&opts, None);
        dialog.set_excluded(GATE_CYCLE[0], true);
        dialog.apply_voyage(PartyVoyage::Arctic);
        assert_eq!(
            dialog.excluded_mask,
            voyage_excluded_mask(PartyVoyage::Arctic) | (1_u128 << GATE_CYCLE[0])
        );
        assert!(dialog.matches_voyage(PartyVoyage::Arctic));
        assert!(!dialog.matches_voyage(PartyVoyage::All));
        dialog.set_excluded(ARCTIC_CYCLE[0], true);
        assert!(!dialog.matches_voyage(PartyVoyage::Arctic));
        assert_eq!(party_summary(&opts, false), "Auto-advance: Each section");
        assert_eq!(
            party_summary(&opts, true),
            "Auto-advance: Each section · Semantic matching"
        );
    }

    #[test]
    fn export_summary_distinguishes_semantic_timing_from_matching() {
        let opts = VisualizerOptions {
            party_auto_advance: true,
            party_auto_advance_semantic: true,
            ..Default::default()
        };
        assert_eq!(party_summary(&opts, false), "Auto-advance: Semantic");
        assert_eq!(
            party_summary(&opts, true),
            "Auto-advance: Semantic · Semantic matching"
        );
    }

    #[test]
    fn semantic_export_keeps_semantic_flag_across_realm_filters() {
        let mut dialog = VideoExportDialog::default();
        let opts = VisualizerOptions {
            party_auto_advance: true,
            party_voyage: PartyVoyage::Semantic,
            ..VisualizerOptions::default()
        };
        dialog.open_with_defaults(&opts, None);
        assert!(dialog.semantic);
        assert!(dialog.uses_semantic_start(&opts));
        dialog.apply_voyage(PartyVoyage::Arctic);
        assert!(dialog.semantic);
        assert_eq!(
            dialog.excluded_mask,
            voyage_excluded_mask(PartyVoyage::Arctic)
        );
        assert!(dialog.uses_semantic_start(&opts));
        dialog.select_start_preset(ARCTIC_CYCLE[0]);
        assert!(!dialog.uses_semantic_start(&opts));
    }

    #[test]
    fn explicitly_choosing_the_default_scene_survives_reopening() {
        let opts = VisualizerOptions {
            party_auto_advance: true,
            party_voyage: PartyVoyage::Semantic,
            party_preset: ARCTIC_CYCLE[0],
            ..VisualizerOptions::default()
        };
        let mut dialog = VideoExportDialog::default();
        dialog.open_with_defaults(&opts, None);
        assert!(dialog.uses_semantic_start(&opts));
        dialog.select_start_preset(opts.party_preset);
        dialog.open_with_defaults(&opts, None);
        assert!(!dialog.uses_semantic_start(&opts));
        assert_eq!(dialog.start_preset, opts.party_preset);
    }

    #[test]
    fn abstract_filter_keeps_semantic_matching_without_landscapes() {
        let mut dialog = VideoExportDialog::default();
        let opts = VisualizerOptions {
            party_auto_advance: true,
            party_voyage: PartyVoyage::Semantic,
            ..VisualizerOptions::default()
        };
        dialog.open_with_defaults(&opts, None);
        dialog.apply_voyage(PartyVoyage::Abstract3d);
        assert!(dialog.uses_semantic_start(&opts));
        dialog.apply_voyage(PartyVoyage::Arctic);
        assert!(dialog.uses_semantic_start(&opts));
    }

    #[test]
    fn restoring_landscapes_keeps_a_usable_tunnel() {
        for method in 0..3 {
            let mut dialog = VideoExportDialog::default();
            dialog.apply_voyage(PartyVoyage::Abstract3d);
            for id in GATE_CYCLE {
                dialog.set_excluded(id, true);
            }
            assert_eq!(dialog.included_count(&GATE_CYCLE), 0);
            match method {
                0 => dialog.apply_voyage(PartyVoyage::Arctic),
                1 => dialog.set_excluded(27, false),
                _ => dialog.select_start_preset(27),
            }
            assert_eq!(dialog.included_count(&GATE_CYCLE), 1);
            assert!(!dialog.is_excluded(dialog.start_preset));
        }
    }

    #[test]
    fn abstract_3d_voyage_reconciles_start_scene_and_excludes_landscapes() {
        let mut dialog = VideoExportDialog::default();
        let opts = VisualizerOptions {
            party_auto_advance: true,
            party_voyage: PartyVoyage::Abstract3d,
            party_preset: 27,
            ..VisualizerOptions::default()
        };
        dialog.open_with_defaults(&opts, None);
        assert!(dialog.matches_voyage(PartyVoyage::Abstract3d));
        assert!(all_landscapes_excluded(dialog.excluded_mask));
        assert_eq!(dialog.start_preset, ABSTRACT_3D_CYCLE[0]);
        assert!(!dialog.uses_semantic_start(&opts));

        let directed = VisualizerOptions {
            party_auto_advance_semantic: true,
            ..opts
        };
        dialog.open_with_defaults(&directed, None);
        assert!(dialog.uses_semantic_start(&directed));
        dialog.select_start_preset(ABSTRACT_3D_CYCLE[3]);
        assert!(!dialog.uses_semantic_start(&directed));
        assert!(dialog.semantic_enabled(true));
    }

    #[test]
    fn open_export_dialog_reconciles_live_auto_advance_and_voyage_changes() {
        let mut opts = VisualizerOptions {
            party_preset: 27,
            ..VisualizerOptions::default()
        };
        let mut dialog = VideoExportDialog::default();
        dialog.open_with_defaults(&opts, None);

        // Unedited defaults track live Voyage updates while the dialog stays open.
        opts.party_voyage = PartyVoyage::Arctic;
        dialog.sync_live_options(&opts);
        assert_eq!(
            dialog.excluded_mask,
            voyage_excluded_mask(PartyVoyage::Arctic)
        );
        assert_eq!(dialog.start_preset, ARCTIC_CYCLE[0]);

        // Turning Auto-advance off while open restores a regular GATE_CYCLE tunnel
        // if an edited semantic filter kept only FLIGHTS passages.
        let mut semantic_opts = VisualizerOptions::default();
        let mut edited = VideoExportDialog::default();
        edited.open_with_defaults(&semantic_opts, None);
        edited.set_excluded(28, true);
        for id in GATE_CYCLE {
            edited.set_excluded(id, true);
        }
        assert_eq!(edited.included_count(&GATE_CYCLE), 0);
        semantic_opts.party_auto_advance = false;
        edited.sync_live_options(&semantic_opts);
        assert_eq!(edited.included_count(&GATE_CYCLE), 1);
        assert!(!edited.can_exclude(GATE_CYCLE[0]));

        // Choosing a standalone variant whose host landscape is excluded must
        // reconcile when Auto-advance turns back on with semantic matching.
        edited.select_start_preset(94);
        assert_eq!(edited.start_preset, 94);
        semantic_opts.party_auto_advance = true;
        edited.sync_live_options(&semantic_opts);
        assert_ne!(edited.start_preset, 94);
        assert!(voyage::available(
            edited.start_preset,
            edited.semantic_enabled(true),
            edited.effective_excluded_mask()
        ));
    }

    #[test]
    fn unavailable_landscapes_stay_excluded_and_reconcile_to_abstract_3d() {
        let mut dialog = VideoExportDialog {
            unavailable_scenes: LANDSCAPE_MASK,
            ..VideoExportDialog::default()
        };
        let opts = VisualizerOptions {
            party_auto_advance: true,
            party_voyage: PartyVoyage::Arctic,
            party_preset: ARCTIC_CYCLE[0],
            ..VisualizerOptions::default()
        };
        dialog.open_with_defaults(&opts, None);
        assert!(all_landscapes_excluded(dialog.effective_excluded_mask()));
        assert_eq!(dialog.start_preset, ABSTRACT_3D_CYCLE[0]);
        assert!(dialog.matches_voyage(PartyVoyage::Abstract3d));
        assert!(!dialog.matches_voyage(PartyVoyage::All));
        assert!(dialog.is_excluded(ARCTIC_CYCLE[0]));
        assert!(!dialog.can_exclude(ARCTIC_CYCLE[0]));

        // Attempting to re-enable or select an unavailable landscape is ignored.
        dialog.set_excluded(ARCTIC_CYCLE[0], false);
        dialog.select_start_preset(ARCTIC_CYCLE[0]);
        dialog.apply_voyage(PartyVoyage::Arctic);
        assert!(dialog.is_excluded(ARCTIC_CYCLE[0]));
        assert_eq!(dialog.start_preset, ABSTRACT_3D_CYCLE[0]);
    }
}
