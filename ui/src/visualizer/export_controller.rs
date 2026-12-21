//! Route dialog and agent export requests through the same job and lifecycle.

use super::{export_dialog, sequencer, shaders, video_export};
use crate::{FileRequest, MixJamApp, dialog, paths};
use eframe::egui;
use mixjam_techno::application::VideoExportConfig;
use mixjam_techno::application::options::VisualizerOptions;
use std::path::{Path, PathBuf};

impl MixJamApp {
    pub(crate) fn is_video_exporting(&self) -> bool {
        self.visualizer.video_export.is_active()
    }

    #[cfg(test)]
    pub(crate) fn cancel_video_export(&mut self, ctx: &egui::Context) {
        let _ = self.visualizer.video_export.cancel(ctx);
    }

    pub(crate) fn start_video_export_with_exclusions(
        &mut self,
        ctx: &egui::Context,
        config: VideoExportConfig,
        preset: Option<usize>,
        excluded_mask: u128,
    ) -> Result<(), String> {
        self.start_video_export_job(ctx, config, preset, excluded_mask, None, true)
    }

    fn start_video_export_job(
        &mut self,
        ctx: &egui::Context,
        config: VideoExportConfig,
        preset: Option<usize>,
        excluded_mask: u128,
        semantic_override: Option<bool>,
        replace_existing: bool,
    ) -> Result<(), String> {
        if self.visualizer.video_export.is_active() {
            return Err("Wait for the current video export to finish.".into());
        }
        if self.downloads.changing_backdrops() {
            return Err("Wait for the backdrop download to finish before exporting video.".into());
        }
        let unavailable = shaders::unavailable_landscape_mask();
        shaders::check_requested_scene(preset, unavailable)?;
        let mut options = self.session.options().visualizer.clone();
        options.fps_counter = false;
        let (excluded_mask, semantic) =
            export_filter(&options, excluded_mask, unavailable, semantic_override);
        let start_preset =
            resolve_export_start_preset(preset, options.party_preset, excluded_mask, semantic)?;
        let auto_pick_start = preset.is_none();
        // All directed scenes use the export soundtrack. External WAVs supply
        // their own evidence instead of the open project's clips.
        let sample_map =
            (semantic && config.audio.is_none()).then(|| self.session.sample_track_map());
        let output = config.output.clone();
        let prep =
            self.session
                .prepare_directed_video_export(config, replace_existing, semantic)?;
        let request = video_export::VideoExportRequest {
            options,
            start_preset,
            excluded_mask,
            semantic,
            auto_pick_start,
            sample_map,
        };
        self.visualizer.video_export.start(prep, request, output)?;
        self.message("Preparing video export…");
        ctx.request_repaint();
        Ok(())
    }

    pub(crate) fn poll_video_export(&mut self, ctx: &egui::Context) {
        match self.visualizer.video_export.poll(ctx) {
            video_export::VideoExportEvent::None => {}
            video_export::VideoExportEvent::Status(text) => self.message(text),
            video_export::VideoExportEvent::Finished(Ok(text)) => {
                self.visualizer
                    .export_dialog
                    .set_feedback(text.clone(), false);
                self.message(text);
            }
            video_export::VideoExportEvent::Finished(Err(error)) => {
                self.visualizer
                    .export_dialog
                    .set_feedback(error.clone(), true);
                self.error(error);
            }
        }
    }

    pub(crate) fn open_video_export_dialog(&mut self, ctx: &egui::Context) {
        let suggested = self.suggested_video_output_path();
        let opts = self.session.options().visualizer.clone();
        self.visualizer.export_dialog.unavailable_scenes = shaders::unavailable_landscape_mask();
        self.visualizer
            .export_dialog
            .open_with_defaults(&opts, suggested);
        dialog::expand(ctx, export_dialog::WINDOW_TITLE);
        ctx.move_to_top(egui::LayerId::new(
            egui::Order::Middle,
            egui::Id::new(export_dialog::WINDOW_TITLE),
        ));
        // The Visualizer asked for it, so the main window comes to the front.
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        ctx.request_repaint();
    }

    pub(crate) fn video_export_dialog(&mut self, ctx: &egui::Context) {
        if !self.visualizer.export_dialog.open {
            return;
        }
        let opts = self.session.options().visualizer.clone();
        let progress = self.visualizer.video_export.progress();
        let cmd = export_dialog::draw(
            ctx,
            &mut self.visualizer.export_dialog,
            &opts,
            progress.as_ref(),
        );
        self.handle_export_dialog_command(ctx, cmd);
    }

    fn handle_export_dialog_command(
        &mut self,
        ctx: &egui::Context,
        cmd: export_dialog::ExportDialogCommand,
    ) {
        use export_dialog::ExportDialogCommand as Cmd;
        match cmd {
            Cmd::None | Cmd::Close => {}
            Cmd::BrowseOutput => self.ask_path(FileRequest::ExportVideo(paths::VideoFile::Output)),
            Cmd::BrowseAudio => self.ask_path(FileRequest::ExportVideo(paths::VideoFile::Audio)),
            Cmd::StartExport => self.run_video_export_from_dialog(ctx, false),
            Cmd::ReplaceOutput => self.run_video_export_from_dialog(ctx, true),
            Cmd::CancelExport => {
                if self.visualizer.video_export.cancel(ctx) {
                    self.message("Cancelling video export…");
                }
            }
            Cmd::OpenDownloads => self.open_download_manager(ctx),
        }
    }

    fn run_video_export_from_dialog(&mut self, ctx: &egui::Context, confirm: bool) {
        if let Err(error) = self.submit_video_export(ctx, confirm) {
            self.visualizer
                .export_dialog
                .set_feedback(error.clone(), true);
            self.error(error);
        }
    }

    fn submit_video_export(&mut self, ctx: &egui::Context, confirm: bool) -> Result<(), String> {
        self.commit_visualizer_edits();
        self.visualizer
            .export_dialog
            .sync_live_options(&self.session.options().visualizer);
        let config = match self.visualizer.export_dialog.build_config() {
            Ok(config) => config,
            Err(error) => {
                self.visualizer.export_dialog.replacement = None;
                return Err(error);
            }
        };
        let draft = &mut self.visualizer.export_dialog;
        let approved = draft.replacement.take();
        let replace_existing = confirm && approved.as_ref() == Some(&config.output);
        if !replace_existing && config.output_exists() {
            draft.replacement = Some(config.output);
            ctx.request_repaint();
            return Ok(());
        }
        let semantic = draft.semantic;
        let auto_start = draft.uses_semantic_start(&self.session.options().visualizer);
        let preset = (!auto_start).then_some(draft.start_preset);
        let excluded_mask = draft.effective_excluded_mask();
        self.start_video_export_job(
            ctx,
            config,
            preset,
            excluded_mask,
            Some(semantic),
            replace_existing,
        )?;
        self.visualizer.export_dialog.feedback = None;
        Ok(())
    }

    fn suggested_video_output_path(&self) -> Option<PathBuf> {
        Some(
            self.video_export_folder()?
                .join(self.video_export_filename()),
        )
    }

    pub(crate) fn reset_video_export_song_paths(&mut self) {
        let suggested = self.suggested_video_output_path();
        self.visualizer.export_dialog.reset_song_paths(suggested);
        if let Ok(mut host) = self.visualizer.party.lock() {
            host.reset_for_song();
        }
    }

    pub(crate) fn video_export_folder(&self) -> Option<PathBuf> {
        self.session
            .file()
            .and_then(Path::parent)
            .filter(|folder| folder.is_absolute() && folder.is_dir())
            .map(Path::to_path_buf)
            .or_else(|| self.session.song_folder())
    }

    pub(crate) fn video_export_filename(&self) -> String {
        let title = self.session.project().title.trim();
        if title.is_empty() {
            return "Visualizer.mp4".into();
        }
        let title = title.replace(|c: char| c.is_control() || r#"<>:"/\|?*"#.contains(c), "_");
        format!("Visualizer - {title}.mp4")
    }
}

fn export_filter(
    opts: &VisualizerOptions,
    excluded: u128,
    unavailable: u128,
    semantic_override: Option<bool>,
) -> (u128, bool) {
    let effective = excluded | unavailable;
    let semantic = semantic_override
        .unwrap_or_else(|| sequencer::AutoAdvanceConfig::match_scenes(opts, effective));
    (effective, semantic && opts.party_auto_advance)
}

fn resolve_export_start_preset(
    requested: Option<usize>,
    default: usize,
    excluded_mask: u128,
    semantic: bool,
) -> Result<usize, String> {
    let (cycle, label) = if shaders::all_landscapes_excluded(excluded_mask) {
        (shaders::ABSTRACT_3D_CYCLE.as_slice(), "Abstract & 3D")
    } else {
        (
            shaders::voyage::travel_choices(semantic, excluded_mask),
            "tunnel",
        )
    };
    if cycle
        .iter()
        .all(|&id| sequencer::is_excluded(excluded_mask, id))
    {
        return Err(format!("Keep at least one {label} scene in the export."));
    }
    let Some(preset) = requested else {
        return Ok(
            if sequencer::is_excluded(excluded_mask, default)
                || !shaders::voyage::available(default, semantic, excluded_mask)
            {
                export_dialog::first_included_scene(excluded_mask)
                    .expect("an export with a valid filter has an included scene")
            } else {
                default
            },
        );
    };
    if preset >= shaders::PRESET_COUNT {
        let last = shaders::PRESET_COUNT - 1;
        return Err(format!("Unknown scene \"{preset}\". Use 0 through {last}."));
    }
    if sequencer::is_excluded(excluded_mask, preset)
        || !shaders::voyage::available(preset, semantic, excluded_mask)
    {
        return Err(format!(
            "Starting preset {preset} is excluded. Select an included preset."
        ));
    }
    Ok(preset)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agent_export_matches_abstract_scenes_after_missing_backdrops_are_excluded() {
        use mixjam_techno::application::options::{PartyCadence, PartyVoyage};
        let mut opts = VisualizerOptions {
            party_auto_advance: true,
            party_voyage: PartyVoyage::All,
            ..VisualizerOptions::default()
        };
        opts.set_party_auto_advance_cadence(PartyCadence::Semantic);
        let missing = shaders::LANDSCAPE_MASK & !(1 << 8);
        assert_eq!(export_filter(&opts, 0, missing, None), (missing, false));
        assert_eq!(
            export_filter(&opts, 1 << 8, missing, None),
            (shaders::LANDSCAPE_MASK, true)
        );
        assert_eq!(
            export_filter(&opts, 1 << 8, missing, Some(false)),
            (shaders::LANDSCAPE_MASK, false)
        );
    }

    #[test]
    fn export_uses_an_included_scene_when_the_saved_start_is_excluded() {
        assert_eq!(resolve_export_start_preset(None, 8, 0, true), Ok(8));
        assert_eq!(
            resolve_export_start_preset(None, 8, 1 << 8, true),
            Ok(shaders::LANDSCAPE_CYCLE[0])
        );
        assert_eq!(
            resolve_export_start_preset(Some(14), 8, 1 << 8, true),
            Ok(14)
        );
    }

    #[test]
    fn directed_start_requires_the_host_and_accepts_a_new_passage_alone() {
        use mixjam_techno::application::options::PartyVoyage;
        let arctic = shaders::voyage_excluded_mask(PartyVoyage::Arctic);
        for excluded in [1 << 28, arctic] {
            assert!(resolve_export_start_preset(Some(94), 8, excluded, true).is_err());
            assert_eq!(
                resolve_export_start_preset(Some(94), 8, excluded, false),
                Ok(94)
            );
        }
        let dial = shaders::voyage::PASSAGE_MASK & !(1 << 93);
        assert_eq!(resolve_export_start_preset(Some(93), 8, dial, true), Ok(93));
        assert!(resolve_export_start_preset(Some(93), 8, dial, false).is_err());
        assert_eq!(
            resolve_export_start_preset(Some(94), 8, shaders::LANDSCAPE_MASK, true),
            Ok(94)
        );
    }
}
