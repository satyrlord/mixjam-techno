//! Which edit and history steps can keep the prepared mix and live playback.
use super::super::groups::{group_gains_differ_only, groups_metadata_differs_for_project};
use super::{EditCommand, LaneGroup, MasterChain, Project, Section, Session, Track};
use crate::fx::FxBuses;
use std::sync::Arc;

/// Whether `new` differs from `old` only in level, pan, and polarity, which
/// playback takes live without a new render.
fn levels_differ_only(old: &Track, new: &Track) -> bool {
    // Name every field, so that a new one is compared too.
    let Track {
        gain: _,
        polarity_inverted: _,
        pan: _,
        left_enabled,
        right_enabled,
        muted,
        solo,
        sends,
        automation,
        eq,
        drive,
        compressor,
        width,
        mono_below_hz,
        filter_resonance,
        filter_slope,
        ducker,
    } = old;
    let same_routing = (*left_enabled, *right_enabled, *muted, *solo, *sends)
        == (
            new.left_enabled,
            new.right_enabled,
            new.muted,
            new.solo,
            new.sends,
        );
    let same_processing = (
        *eq,
        *drive,
        *compressor,
        *ducker,
        *width,
        *mono_below_hz,
        *filter_resonance,
        *filter_slope,
    ) == (
        new.eq,
        new.drive,
        new.compressor,
        new.ducker,
        new.width,
        new.mono_below_hz,
        new.filter_resonance,
        new.filter_slope,
    );
    same_routing && same_processing && automation == &new.automation
}

/// A part of the song that playback takes live, without a new render.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum LivePart {
    /// The master pedalboard and the FX buses.
    MasterAndFx,
    /// Non-audio arrangement metadata such as sections or group labels/collapse.
    Metadata,
    /// The master gain, track level/pan/polarity, or lane group gain.
    Levels,
}

/// Whether `a` and `b` are the same song apart from `part`.
fn same_apart_from(a: &Project, b: &Project, part: LivePart) -> bool {
    // Name every field, so that a new one is compared too.
    let Project {
        schema_version,
        title,
        author,
        bpm,
        master_gain,
        pitch_ratio,
        tracks,
        clips,
        loop_region,
        sections,
        lane_groups,
        imported_samples,
        missing_samples,
        sample_conflicts,
        import_notices,
        source_notices,
        source_settings,
        libraries,
        master,
        fx,
        return_automation,
    } = a;
    scalar_fields_match(
        (*schema_version, *bpm, *pitch_ratio, *loop_region),
        (title, author),
        b,
    ) && live_part_fields_match(
        (*master_gain, master, fx, sections, lane_groups, tracks),
        b,
        part,
    ) && *clips == b.clips
        && *return_automation == b.return_automation
        && collections_match(
            (
                imported_samples,
                missing_samples,
                sample_conflicts,
                import_notices,
            ),
            (source_notices, source_settings, libraries),
            b,
        )
}

fn scalar_fields_match(
    numbers: (u32, f64, f64, Option<[u32; 2]>),
    names: (&str, &str),
    b: &Project,
) -> bool {
    numbers.0 == b.schema_version
        && numbers.1 == b.bpm
        && numbers.2 == b.pitch_ratio
        && numbers.3 == b.loop_region
        && names.0 == b.title
        && names.1 == b.author
}

fn live_part_fields_match(
    fields: (
        f32,
        &MasterChain,
        &FxBuses,
        &Vec<Section>,
        &Vec<LaneGroup>,
        &Vec<Track>,
    ),
    b: &Project,
    part: LivePart,
) -> bool {
    let (master_gain, master, fx, sections, lane_groups, tracks) = fields;
    let level_ok = part == LivePart::Levels || master_gain == b.master_gain;
    let master_ok = part == LivePart::MasterAndFx || (*master == b.master && *fx == b.fx);
    let sections_ok = part == LivePart::Metadata || *sections == b.sections;
    level_ok
        && master_ok
        && sections_ok
        && lane_groups_match_for_part(lane_groups, b, part)
        && tracks_match_for_part(tracks, b, part)
}

fn tracks_match_for_part(tracks: &[Track], b: &Project, part: LivePart) -> bool {
    if part != LivePart::Levels {
        return tracks == b.tracks;
    }
    track_levels_only(tracks, &b.tracks)
}

fn track_levels_only(before: &[Track], after: &[Track]) -> bool {
    before.len() == after.len()
        && before
            .iter()
            .zip(after)
            .all(|(old, new)| levels_differ_only(old, new))
}

fn lane_groups_match_for_part(groups: &[LaneGroup], b: &Project, part: LivePart) -> bool {
    match part {
        LivePart::Metadata => true,
        LivePart::Levels => group_gains_differ_only(groups, &b.lane_groups),
        LivePart::MasterAndFx => groups == b.lane_groups,
    }
}

fn collections_match(
    a_samples: (
        &crate::engine::ImportedSamples,
        &Vec<crate::engine::MissingSample>,
        &Vec<crate::engine::SampleConflict>,
        &Vec<crate::engine::ImportNotice>,
    ),
    a_sources: (
        &Vec<String>,
        &std::collections::BTreeMap<String, String>,
        &Vec<crate::products::LibraryBinding>,
    ),
    b: &Project,
) -> bool {
    *a_samples.0 == b.imported_samples
        && *a_samples.1 == b.missing_samples
        && *a_samples.2 == b.sample_conflicts
        && *a_samples.3 == b.import_notices
        && *a_sources.0 == b.source_notices
        && *a_sources.1 == b.source_settings
        && *a_sources.2 == b.libraries
}

/// The one part that a history step from `before` to `after` changed, when
/// playback can take it live. The pedals and the buses must keep their keys.
fn live_step(before: &Project, after: &Project) -> Option<LivePart> {
    if (before.master != after.master || before.fx != after.fx)
        && same_apart_from(before, after, LivePart::MasterAndFx)
    {
        live_master_change(before, &after.master, &after.fx)
    } else if is_live_metadata_step(before, after) {
        Some(LivePart::Metadata)
    } else if same_apart_from(before, after, LivePart::Levels) {
        Some(LivePart::Levels)
    } else {
        None
    }
}

fn live_master_change(before: &Project, master: &MasterChain, fx: &FxBuses) -> Option<LivePart> {
    (before.side_keys() == Project::side_keys_for(master, fx)).then_some(LivePart::MasterAndFx)
}

fn is_live_metadata_step(before: &Project, after: &Project) -> bool {
    let metadata_changed = if before.lane_groups == after.lane_groups {
        before.sections != after.sections
    } else {
        groups_metadata_differs_for_project(before, &after.lane_groups)
    };
    metadata_changed && same_apart_from(before, after, LivePart::Metadata)
}

impl Session {
    pub(super) fn edit_live_part(&self, command: &EditCommand) -> Option<LivePart> {
        let project = self.project();
        match command {
            EditCommand::SetMaster(master) => live_master_change(project, master, &project.fx),
            EditCommand::SetEffects(fx) => live_master_change(project, &project.master, fx),
            EditCommand::SetSections(_) => Some(LivePart::Metadata),
            EditCommand::SetLaneGroups(groups)
                if groups_metadata_differs_for_project(project, groups) =>
            {
                Some(LivePart::Metadata)
            }
            _ if self.changes_levels_only(command) => Some(LivePart::Levels),
            _ => None,
        }
    }

    fn changes_levels_only(&self, command: &EditCommand) -> bool {
        match command {
            EditCommand::SetMixer { tracks, .. } => {
                track_levels_only(&self.project().tracks, tracks)
            }
            EditCommand::SetTrack { index, track } => {
                levels_differ_only(&self.project().tracks[*index], track)
            }
            EditCommand::SetLaneGroups(groups) => {
                group_gains_differ_only(&self.project().lane_groups, groups)
            }
            _ => false,
        }
    }

    pub(super) fn publish_change(&mut self, part: Option<LivePart>) {
        match part {
            Some(LivePart::MasterAndFx) => self.master_changed(),
            Some(LivePart::Metadata) => self.sections_changed(),
            Some(LivePart::Levels) => self.levels_changed(),
            None => self.changed(),
        }
    }

    /// Whether an undo (`redo == false`) or a redo step is available.
    pub fn has_history_step(&self, redo: bool) -> bool {
        if redo {
            self.editor.can_redo()
        } else {
            self.editor.can_undo()
        }
    }
    pub fn history_step(&mut self, redo: bool) -> Result<bool, String> {
        if self.is_recording() {
            return Err("Stop recording before you undo or redo.".into());
        }
        self.end_automation_gesture();
        let changed = if redo {
            self.editor.redo()
        } else {
            self.editor.undo()
        };
        if !changed {
            return Ok(false);
        }
        if let Some(part) = self
            .editor
            .replaced_by_step(redo)
            .and_then(|before| live_step(before, self.project()))
        {
            self.publish_change(Some(part));
            return Ok(true);
        }
        if let Err(error) = self.restore_history_sources() {
            if redo {
                self.editor.undo();
            } else {
                self.editor.redo();
            }
            return Err(error);
        }
        self.changed();
        Ok(true)
    }

    fn restore_history_sources(&mut self) -> Result<(), String> {
        // Most steps leave the imported sources as they are. Rebuild the
        // catalog only for a step that adds, removes, or relinks one.
        let library = if self.library.has_imports(&self.project().imported_samples) {
            None
        } else {
            let mut library = (*self.library).clone();
            library.apply_imports(&self.project().imported_samples)?;
            Some(library)
        };
        self.check_history_clips(library.as_ref().unwrap_or(&self.library))?;
        if let Some(library) = library {
            self.editor.refresh_restored_rates(|source| {
                library
                    .sample_by_id(source.id)
                    .map(|sample| sample.sample_rate)
            })?;
            self.set_library(library);
        }
        self.editor.set_libraries(self.library.bindings().to_vec());
        // Replacing the library discards the render worker's decoded sources.
        if !self
            .library
            .has_reserved_missing_samples(&self.editor.project().missing_samples)
        {
            Arc::make_mut(&mut self.library)
                .reserve_missing_samples(&self.editor.project().missing_samples);
        }
        Ok(())
    }

    fn check_history_clips(&self, library: &crate::library::Library) -> Result<(), String> {
        if let Some(clip) = self.project().clips.iter().find(|clip| {
            library.sample_by_id(clip.sample_id).is_none()
                && self.project().missing_sample(clip.sample_id).is_none()
        }) {
            return Err(format!(
                "Cannot restore this edit because sample {} is unavailable. Add its sample \
                 library and try again.",
                clip.sample_id
            ));
        }
        Ok(())
    }
}
