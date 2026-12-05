//! Missing and ambiguous sample references of an opened song, and how a user resolves them.
use super::{MissingReference, MissingSample, Project, SampleConflict, Session, TICKS_PER_BAR};
use crate::library::Library;
use std::path::Path;

impl Session {
    pub fn missing_samples(&self) -> &[MissingSample] {
        &self.project().missing_samples
    }
    pub fn missing_sample(&self, id: u32) -> Option<&MissingSample> {
        self.project().missing_sample(id)
    }
    pub fn sample_conflicts(&self) -> &[SampleConflict] {
        &self.project().sample_conflicts
    }
    /// Replace every placement of one ambiguous reference with the chosen WAV.
    pub fn resolve_sample_conflict(
        &mut self,
        conflict_index: usize,
        candidate_index: usize,
    ) -> Result<(), String> {
        self.require_idle_recording()?;
        let conflict = self
            .sample_conflicts()
            .get(conflict_index)
            .ok_or("The sample conflict no longer exists.")?
            .clone();
        let path = conflict
            .candidates
            .get(candidate_index)
            .ok_or("The selected sample choice no longer exists.")?;
        if !self.library.allows_import_path(path) {
            return Err(
                "The selected sample path uses an unsupported network or device form.".into(),
            );
        }
        let path = canonical_choice(path)?;
        let mut project = self.project().clone();
        let mut next_id = last_imported_id(&project, &self.library);
        for id in &conflict.sample_ids {
            resolve_conflict_source(
                &self.library,
                &mut project,
                conflict_index,
                *id,
                &path,
                &mut next_id,
            )?;
        }
        project.sample_conflicts[conflict_index].selected = candidate_index;
        project.sample_conflicts[conflict_index].confirmed = true;
        self.commit_resolved(project)
    }
    /// Accept the current choices as one undoable action.
    pub fn confirm_sample_conflicts(&mut self) -> Result<(), String> {
        self.require_idle_recording()?;
        if self
            .sample_conflicts()
            .iter()
            .all(|conflict| conflict.confirmed)
        {
            return Ok(());
        }
        self.editor.transact(|project| {
            for conflict in &mut project.sample_conflicts {
                conflict.confirmed = true;
            }
        })?;
        self.changed();
        Ok(())
    }
    /// Bind every occurrence of one retained source to an explicitly chosen WAV.
    /// Manual choices receive imported identities, never verified factory identities.
    pub fn resolve_missing_sample(&mut self, id: u32, path: &Path) -> Result<(), String> {
        self.require_idle_recording()?;
        let selected = self
            .missing_sample(id)
            .ok_or("The missing sample no longer exists.")?
            .clone();
        let path = canonical_choice(path)?;
        let path = crate::project_io::retain_manual_wave(&path, &self.settings_root)?;
        let mut project = self.project().clone();
        let matched: Vec<_> = project
            .missing_samples
            .iter()
            .filter(|sample| same_missing_reference(&selected.reference, &sample.reference))
            .cloned()
            .collect();
        let mut next_id = last_imported_id(&project, &self.library);
        for missing in matched {
            let new_id = if missing.id >= crate::products::IMPORTED_ID_START {
                missing.id
            } else {
                next_id = next_id
                    .checked_add(1)
                    .ok_or("Imported sample ID limit reached.")?;
                next_id
            };
            let mut imported = crate::engine::ImportedSample {
                id: new_id,
                name: missing.name.clone(),
                group_name: missing.group_name().unwrap_or("Resolved samples").into(),
                path: path.clone(),
                source_bpm: missing.source_bpm,
                source_sample_rate: None,
                origin: None,
            };
            let ready = Library::check_import(&imported)?;
            imported.source_bpm =
                missing.resolved_source_bpm(ready.frame_count, ready.sample_rate)?;
            imported.source_sample_rate = Some(ready.sample_rate);
            for clip in project
                .clips
                .iter_mut()
                .filter(|clip| clip.sample_id == missing.id)
            {
                clip.offset_frames = crate::engine::rescale_trim(
                    clip.offset_frames,
                    missing.preserves_trim_frames(),
                    (missing.sample_rate, missing.source_bpm),
                    (ready.sample_rate, imported.source_bpm),
                )
                .ok_or("The selected sample trim exceeds the supported frame range.")?;
                clip.sample_id = new_id;
            }
            project.imported_samples.push(imported);
            project
                .missing_samples
                .retain(|sample| sample.id != missing.id);
            for conflict in &mut project.sample_conflicts {
                conflict.sample_ids.retain(|id| *id != missing.id);
                conflict.source_spans.remove(&missing.id);
            }
        }
        project
            .sample_conflicts
            .retain(|conflict| !conflict.sample_ids.is_empty());
        self.commit_resolved(project)
    }
    /// Take `project` with its resolved sources as one undoable edit, and
    /// give the library its imports.
    fn commit_resolved(&mut self, project: Project) -> Result<(), String> {
        // The library takes the imports before the edit validates, so an
        // invalid song must fail with the song's reason first.
        project.validate()?;
        let mut library = (*self.library).clone();
        library.apply_imports(&project.imported_samples)?;
        library.reserve_missing_samples(&project.missing_samples);
        self.editor.transact(|current| *current = project)?;
        self.set_library(library);
        self.changed();
        Ok(())
    }
}

#[derive(Clone, Copy)]
struct TrimRescale {
    preserve_frames: bool,
    previous: (u32, f64),
    current: (u32, f64),
}

fn resolve_conflict_source(
    library: &Library,
    project: &mut Project,
    conflict_index: usize,
    id: u32,
    path: &Path,
    next_id: &mut u32,
) -> Result<(), String> {
    let (mut imported, previous_rate, preserve_frames) =
        conflict_source_draft(project, library, id, path)?;
    let previous_bpm = imported.source_bpm;
    if id < crate::products::IMPORTED_ID_START {
        *next_id = next_id
            .checked_add(1)
            .ok_or("Imported sample ID limit reached.")?;
        imported.id = *next_id;
    }
    imported.path = path.to_path_buf();
    let ready = library.check_import_in_library(&imported)?;
    if let Some(ticks) = project.sample_conflicts[conflict_index]
        .source_spans
        .get(&id)
    {
        imported.source_bpm = f64::from(*ticks) * 240.0 * f64::from(ready.sample_rate)
            / (f64::from(TICKS_PER_BAR) * f64::from(ready.frame_count));
    }
    imported.source_sample_rate = Some(ready.sample_rate);
    let rescale = TrimRescale {
        preserve_frames,
        previous: (previous_rate, previous_bpm),
        current: (ready.sample_rate, imported.source_bpm),
    };
    rescale_conflict_clips(&mut project.clips, id, imported.id, rescale)?;
    replace_conflict_sample(project, conflict_index, id, imported);
    Ok(())
}

fn conflict_source_draft(
    project: &Project,
    library: &Library,
    id: u32,
    path: &Path,
) -> Result<(crate::engine::ImportedSample, u32, bool), String> {
    if let Some(source) = find_imported_sample(&project.imported_samples, id) {
        return Ok(draft_from_imported(source, library.sample_by_id(id)));
    }
    if let Some(source) = project.missing_sample(id) {
        return Ok(draft_from_missing(source, id, path));
    }
    if let Some(source) = library.sample_by_id(id) {
        return Ok(draft_from_known(source, id, path));
    }
    Err("The sample conflict source is unavailable.".into())
}

fn find_imported_sample(
    samples: &[crate::engine::ImportedSample],
    id: u32,
) -> Option<&crate::engine::ImportedSample> {
    samples.iter().find(|sample| sample.id == id)
}

fn draft_from_imported(
    source: &crate::engine::ImportedSample,
    known: Option<&crate::library::Sample>,
) -> (crate::engine::ImportedSample, u32, bool) {
    let rate = source
        .source_sample_rate
        .or_else(|| matching_known_rate(known, &source.path));
    (
        source.clone(),
        rate.unwrap_or(legacy_format::NATIVE_SAMPLE_RATE),
        rate.is_none(),
    )
}

fn matching_known_rate(known: Option<&crate::library::Sample>, path: &Path) -> Option<u32> {
    let sample = known?;
    (sample.wav_path.as_deref() == Some(path)).then_some(sample.sample_rate)
}

fn draft_from_missing(
    source: &MissingSample,
    id: u32,
    path: &Path,
) -> (crate::engine::ImportedSample, u32, bool) {
    let origin = match &source.reference {
        MissingReference::External { origin, .. } => *origin,
        _ => None,
    };
    (
        crate::engine::ImportedSample {
            id,
            name: source.name.clone(),
            group_name: source.group_name().unwrap_or("Resolved samples").into(),
            path: path.to_path_buf(),
            source_bpm: source.source_bpm,
            source_sample_rate: Some(source.sample_rate),
            origin,
        },
        source.sample_rate,
        source.preserves_trim_frames(),
    )
}

fn draft_from_known(
    source: &crate::library::Sample,
    id: u32,
    path: &Path,
) -> (crate::engine::ImportedSample, u32, bool) {
    (
        crate::engine::ImportedSample {
            id,
            name: source.name.clone(),
            group_name: source.group_name.clone(),
            path: path.to_path_buf(),
            source_bpm: source.source_bpm,
            source_sample_rate: Some(source.sample_rate),
            origin: None,
        },
        source.sample_rate,
        false,
    )
}

fn rescale_conflict_clips(
    clips: &mut [crate::engine::Clip],
    old_id: u32,
    new_id: u32,
    rescale: TrimRescale,
) -> Result<(), String> {
    for clip in clips {
        if clip.sample_id != old_id {
            continue;
        }
        clip.offset_frames = crate::engine::rescale_trim(
            clip.offset_frames,
            rescale.preserve_frames,
            rescale.previous,
            rescale.current,
        )
        .ok_or("The selected sample trim exceeds the supported frame range.")?;
        clip.sample_id = new_id;
    }
    Ok(())
}

fn replace_conflict_sample(
    project: &mut Project,
    conflict_index: usize,
    old_id: u32,
    imported: crate::engine::ImportedSample,
) {
    let new_id = imported.id;
    let updated = &mut project.sample_conflicts[conflict_index];
    for source_id in &mut updated.sample_ids {
        if *source_id == old_id {
            *source_id = new_id;
        }
    }
    if new_id != old_id
        && let Some(span) = updated.source_spans.remove(&old_id)
    {
        updated.source_spans.insert(new_id, span);
    }
    replace_resolved_records(
        &mut project.imported_samples,
        &mut project.missing_samples,
        old_id,
        imported,
    );
}

fn replace_resolved_records(
    imported_samples: &mut Vec<crate::engine::ImportedSample>,
    missing_samples: &mut Vec<MissingSample>,
    old_id: u32,
    imported: crate::engine::ImportedSample,
) {
    imported_samples.retain(|sample| sample.id != old_id);
    missing_samples.retain(|sample| sample.id != old_id);
    imported_samples.push(imported);
}

/// The full path of a WAV that the user chose to resolve a reference.
fn canonical_choice(path: &Path) -> Result<std::path::PathBuf, String> {
    std::fs::canonicalize(path).map_err(|error| {
        format!(
            "Cannot open the selected sample {}. {}",
            path.file_name()
                .unwrap_or(path.as_os_str())
                .to_string_lossy(),
            crate::atomic_file::error_text(error)
        )
    })
}

/// The highest imported sample ID in use; new imports follow it.
fn last_imported_id(project: &Project, library: &Library) -> u32 {
    project
        .imported_samples
        .iter()
        .map(|sample| sample.id)
        .chain(project.missing_samples.iter().map(|sample| sample.id))
        .chain(library.samples.iter().map(|sample| sample.id))
        .max()
        .unwrap_or(0)
        .max(crate::products::IMPORTED_ID_START - 1)
}

pub(super) fn same_missing_reference(left: &MissingReference, right: &MissingReference) -> bool {
    fn saved_path(reference: &MissingReference) -> Option<&Path> {
        match reference {
            MissingReference::External { path, .. } => Some(path),
            _ => crate::compat::rejected_import_path(reference)
                .map(|(path, _)| path)
                .filter(|path| !path.is_empty())
                .map(Path::new),
        }
    }

    match (saved_path(left), saved_path(right)) {
        (Some(left_path), Some(right_path)) => {
            let normalized = |path: &Path| {
                let path = path.to_string_lossy().replace('\\', "/").to_lowercase();
                let (kind, rest) = if let Some(rest) = path.strip_prefix("//?/unc/") {
                    ("unc", rest)
                } else if let Some(rest) = path.strip_prefix("//?/") {
                    let bytes = rest.as_bytes();
                    if bytes.first().is_some_and(u8::is_ascii_alphabetic)
                        && bytes.get(1..3) == Some(b":/")
                    {
                        ("plain", rest)
                    } else {
                        ("verbatim", rest)
                    }
                } else if let Some(rest) = path.strip_prefix("//./") {
                    ("device", rest)
                } else if let Some(rest) = path.strip_prefix("//") {
                    ("unc", rest)
                } else if let Some(rest) = path.strip_prefix('/') {
                    ("root", rest)
                } else {
                    ("plain", path.as_str())
                };
                let body = rest
                    .split('/')
                    .filter(|part| !part.is_empty() && *part != ".")
                    .collect::<Vec<_>>()
                    .join("/");
                (!body.is_empty()).then_some((kind, body))
            };
            match (normalized(left_path), normalized(right_path)) {
                (Some(a), Some(b)) => a == b,
                _ => left == right,
            }
        }
        // An empty rejected path identifies its source by its saved ID.
        _ => left == right,
    }
}
