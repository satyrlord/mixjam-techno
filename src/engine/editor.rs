//! The editor: validated edits to a project with undo and redo.
use super::{Clip, ImportedSample, ImportedSamples, MAX_TICKS, Project, TRACK_COUNT};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::Arc,
};

pub struct Editor {
    pub(super) project: Project,
    pub(super) undo: VecDeque<Project>,
    pub(super) redo: Vec<Project>,
    generation: u64,
}

/// Only shared source tables go to the library worker. The arrangements in
/// the undo and redo stacks stay on the editing thread.
pub(crate) struct PaletteHistory {
    tables: Vec<ImportedSamples>,
    last_missing: u32,
}

impl PaletteHistory {
    pub(crate) fn last_id(&self) -> u32 {
        self.tables
            .iter()
            .flatten()
            .map(|sample| sample.id)
            .max()
            .unwrap_or(0)
            .max(self.last_missing)
    }

    /// Add just the new folder entries. A sample imported during loading
    /// must still disappear on Undo and come back on Redo.
    pub(crate) fn expand(
        &mut self,
        current: &ImportedSamples,
        loaded: &ImportedSamples,
        last_id: u32,
    ) {
        let mut expanded = HashMap::new();
        for table in &mut self.tables {
            let key = Arc::as_ptr(&table.0);
            let result = expanded.entry(key).or_insert_with(|| {
                if *table == *current
                    && loaded.starts_with(current)
                    && loaded[current.len()..].iter().all(|s| s.id > last_id)
                {
                    return loaded.clone();
                }
                let mut samples = table.clone();
                samples.extend(loaded.iter().filter(|s| s.id > last_id).cloned());
                samples
            });
            *table = result.clone();
        }
    }
}
impl Editor {
    pub fn new(project: Project) -> Self {
        Self {
            project,
            undo: VecDeque::new(),
            redo: Vec::new(),
            generation: 0,
        }
    }
    pub fn project(&self) -> &Project {
        &self.project
    }
    /// A restored history step uses the current WAV bytes for each import.
    pub(crate) fn refresh_restored_rates(
        &mut self,
        rate: impl Fn(&ImportedSample) -> Option<u32>,
    ) -> Result<(), String> {
        // An old song can lack a saved rate. Its frame offsets keep their values.
        if let Some(updated) = self
            .project
            .with_import_rates(|sample| sample.source_sample_rate.and_then(|_| rate(sample)))?
        {
            self.project = updated;
        }
        Ok(())
    }
    pub fn into_project(self) -> Project {
        self.project
    }
    /// A count that advances with every change to the project, including
    /// undo and redo. A rejected or no-op transaction leaves it unchanged.
    pub fn generation(&self) -> u64 {
        self.generation
    }
    pub fn transact(&mut self, change: impl FnOnce(&mut Project)) -> Result<(), String> {
        let previous = self.project.clone();
        change(&mut self.project);
        self.project.prune_sample_conflicts();
        if let Err(e) = self.project.validate() {
            self.project = previous;
            return Err(e);
        }
        if previous != self.project {
            self.undo.push_back(previous);
            if self.undo.len() > 100 {
                self.undo.pop_front();
            }
            self.redo.clear();
            self.generation += 1;
        }
        Ok(())
    }
    /// Start a history step with full validation, or update an active control
    /// in place and validate only its affected state.
    pub(crate) fn transact_control<S>(
        &mut self,
        continuing: bool,
        apply: impl FnOnce(&mut Project) -> (S, bool),
        validate: impl FnOnce(&Project) -> Result<(), String>,
        revert: impl FnOnce(&mut Project, S),
    ) -> Result<(), String> {
        if !continuing {
            return self.transact(|project| {
                apply(project);
            });
        }
        let (saved, changed) = apply(&mut self.project);
        if let Err(error) = validate(&self.project) {
            revert(&mut self.project, saved);
            return Err(error);
        }
        if changed {
            self.redo.clear();
            self.generation += 1;
        }
        Ok(())
    }
    /// Replace one control and keep its old value for rollback.
    pub(crate) fn set_control<T: PartialEq>(
        &mut self,
        continuing: bool,
        value: T,
        target: impl Fn(&mut Project) -> &mut T,
        validate: impl FnOnce(&Project) -> Result<(), String>,
    ) -> Result<(), String> {
        if !continuing {
            return self.transact(|project| *target(project) = value);
        }
        self.transact_control(
            true,
            |p| {
                let field = target(p);
                let old = std::mem::replace(field, value);
                let changed = old != *field;
                (old, changed)
            },
            validate,
            |p, old| *target(p) = old,
        )
    }

    /// Record import sample rates probed during Save without creating an undo
    /// step or changing generation.
    pub(crate) fn record_import_rates(&mut self, probed: &[ImportedSample]) {
        if probed.is_empty() {
            return;
        }
        let rates: HashMap<_, _> = probed.iter().map(|sample| (sample.id, sample)).collect();
        let mut updated = HashMap::new();
        for project in std::iter::once(&mut self.project)
            .chain(&mut self.undo)
            .chain(&mut self.redo)
        {
            let key = Arc::as_ptr(&project.imported_samples.0);
            let samples = updated.entry(key).or_insert_with(|| {
                let mut samples = project.imported_samples.clone();
                for (index, sample) in project.imported_samples.iter().enumerate() {
                    if sample.source_sample_rate.is_none()
                        && let Some(source) = rates.get(&sample.id)
                        && source.path == sample.path
                        && source.origin == sample.origin
                    {
                        samples[index].source_sample_rate = source.source_sample_rate;
                    }
                }
                samples
            });
            project.imported_samples.clone_from(samples);
        }
    }
    /// Record current library bindings. They follow the selected providers
    /// and are not an edit, so history does not change.
    pub fn set_libraries(&mut self, libraries: Vec<crate::products::LibraryBinding>) {
        self.project.libraries = libraries;
    }

    pub(crate) fn palette_history(&self) -> PaletteHistory {
        let steps = self.undo.iter().chain(&self.redo);
        PaletteHistory {
            tables: steps.clone().map(|s| s.imported_samples.clone()).collect(),
            last_missing: steps
                .flat_map(|s| &s.missing_samples)
                .map(|s| s.id)
                .max()
                .unwrap_or(0),
        }
    }

    /// The caller checks the edit generation before installing the worker result.
    pub(crate) fn attach_palette(
        &mut self,
        project: Project,
        history: PaletteHistory,
        rate: impl Fn(u32) -> Option<u32>,
    ) {
        let steps = self.undo.iter_mut().chain(&mut self.redo);
        let changed = self.project.missing_samples != project.missing_samples
            || self.project.sample_conflicts != project.sample_conflicts
            || !project
                .imported_samples
                .starts_with(&self.project.imported_samples);
        for (step, table) in steps.zip(history.tables) {
            step.libraries.clone_from(&project.libraries);
            if changed && same_sources(step, &self.project) && retime_step(step, &project, &rate) {
                step.imported_samples = project.imported_samples.clone();
                step.missing_samples.clone_from(&project.missing_samples);
                step.sample_conflicts.clone_from(&project.sample_conflicts);
                step.prune_sample_conflicts();
            } else {
                step.imported_samples = table;
            }
        }
        self.project = project;
        self.generation += 1;
    }
    /// Take new sample sources: library bindings and the Sounds palette. They
    /// are not an edit, so undo and redo keep their steps when every step's
    /// clips name the same sounds and its missing IDs stay free. Otherwise, and when
    /// `project` differs in more than its sources, nothing changes and the
    /// project comes back.
    pub fn rebind_sources(&mut self, project: Project) -> Result<(), Box<Project>> {
        let mut bound = self.project.clone();
        bound.libraries.clone_from(&project.libraries);
        bound.imported_samples = project.imported_samples.clone();
        if bound != project {
            return Err(Box::new(project));
        }
        let palette: HashMap<u32, &ImportedSample> = project
            .imported_samples
            .iter()
            .map(|sample| (sample.id, sample))
            .collect();
        if !self
            .undo
            .iter()
            .chain(&self.redo)
            .all(|step| history_fits_palette(step, &project, &palette))
        {
            return Err(Box::new(project));
        }
        for step in self.undo.iter_mut().chain(&mut self.redo) {
            step.libraries.clone_from(&project.libraries);
            step.imported_samples = project.imported_samples.clone();
        }
        self.project = project;
        self.generation += 1;
        Ok(())
    }
    /// Name the song after the file it is saved to. The name is not an edit,
    /// so undo and redo keep it.
    pub fn set_title(&mut self, title: String) {
        for project in self.undo.iter_mut().chain(&mut self.redo) {
            project.title.clone_from(&title);
        }
        self.project.title = title;
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    pub fn undo(&mut self) -> bool {
        if let Some(p) = self.undo.pop_back() {
            self.redo.push(std::mem::replace(&mut self.project, p));
            self.generation += 1;
            true
        } else {
            false
        }
    }
    pub fn redo(&mut self) -> bool {
        if let Some(p) = self.redo.pop() {
            self.undo.push_back(std::mem::replace(&mut self.project, p));
            self.generation += 1;
            true
        } else {
            false
        }
    }
    /// The project that the last undo (`redo == false`) or redo replaced.
    /// The opposite step brings it back.
    pub(crate) fn replaced_by_step(&self, redo: bool) -> Option<&Project> {
        if redo {
            self.undo.back()
        } else {
            self.redo.last()
        }
    }
    pub fn place(
        &mut self,
        sample_id: u32,
        track: usize,
        start_tick: u32,
        length_ticks: u32,
    ) -> Result<u64, String> {
        let clip = self.new_clip(sample_id, track, start_tick, length_ticks)?;
        let id = clip.id;
        self.transact(|p| p.clips.push(clip))?;
        Ok(id)
    }

    /// Prepare a placement so a caller can include it in a larger transaction.
    pub(crate) fn new_clip(
        &self,
        sample_id: u32,
        track: usize,
        start_tick: u32,
        length_ticks: u32,
    ) -> Result<Clip, String> {
        ensure_space(&self.project, None, track, start_tick, length_ticks)?;
        let id = self
            .project
            .clips
            .iter()
            .map(|c| c.id)
            .max()
            .unwrap_or(0)
            .checked_add(1)
            .ok_or("Clip ID limit reached.")?;
        Ok(Clip {
            id,
            sample_id,
            track,
            start_tick,
            length_ticks,
            offset_frames: 0,
            gain: 1.0,
            fades: Default::default(),
            pitch_cents: 0,
            reverse: false,
        })
    }
    pub fn move_clips(
        &mut self,
        ids: &[u64],
        track_delta: i32,
        tick_delta: i64,
        copy: bool,
    ) -> Result<Vec<u64>, String> {
        let selected: HashSet<_> = ids.iter().copied().collect();
        if selected.len() != ids.len() || ids.is_empty() {
            return Err("Select one or more different clips.".into());
        }
        let additions = self.build_moved_clips(ids, track_delta, tick_delta, copy)?;
        // Keep ordering and history intact when a drag ends at its starting
        // position. Resolve every selected ID above before accepting the move.
        if !copy && track_delta == 0 && tick_delta == 0 {
            return Ok(ids.to_vec());
        }
        self.apply_moved_clips(&selected, &additions, copy)
    }

    fn build_moved_clips(
        &self,
        ids: &[u64],
        track_delta: i32,
        tick_delta: i64,
        copy: bool,
    ) -> Result<Vec<Clip>, String> {
        let mut additions = Vec::with_capacity(ids.len());
        let mut next_id = self.project.clips.iter().map(|c| c.id).max().unwrap_or(0);
        let by_id: HashMap<_, _> = self.project.clips.iter().map(|c| (c.id, c)).collect();
        for id in ids {
            let clip = by_id.get(id).ok_or("A selected clip does not exist.")?;
            let mut moved = shift_clip(clip, track_delta, tick_delta)?;
            if copy {
                next_id = next_id.checked_add(1).ok_or("Clip ID limit reached.")?;
                moved.id = next_id;
            }
            additions.push(moved);
        }
        Ok(additions)
    }

    fn apply_moved_clips(
        &mut self,
        selected: &HashSet<u64>,
        additions: &[Clip],
        copy: bool,
    ) -> Result<Vec<u64>, String> {
        let mut proposed = self.project.clone();
        if !copy {
            proposed.clips.retain(|c| !selected.contains(&c.id));
        }
        for c in additions {
            ensure_space(&proposed, None, c.track, c.start_tick, c.length_ticks)?;
            proposed.clips.push(c.clone());
        }
        proposed.sanitize_lane_groups();
        let result = additions.iter().map(|c| c.id).collect();
        self.transact(|p| *p = proposed)?;
        Ok(result)
    }
}

fn same_sources(step: &Project, original: &Project) -> bool {
    step.missing_samples == original.missing_samples
        && step.imported_samples == original.imported_samples
        && step.sample_conflicts == original.sample_conflicts
}

/// Keep repaired audio on Undo of an unrelated edit. If a historical trim
/// cannot be converted, keep that step's own source references intact.
fn retime_step(step: &mut Project, resolved: &Project, rate: &impl Fn(u32) -> Option<u32>) -> bool {
    let mut trims = Vec::new();
    for (index, clip) in step
        .clips
        .iter()
        .enumerate()
        .filter(|(_, clip)| clip.offset_frames != 0)
    {
        let id = clip.sample_id;
        if resolved.missing_sample(id).is_some() {
            continue;
        }
        let Some(new_rate) = rate(id) else { continue };
        let Some(offset) = resolved_offset(step, resolved, clip, new_rate) else {
            return false;
        };
        trims.push((index, offset));
    }
    for (index, offset) in trims {
        step.clips[index].offset_frames = offset;
    }
    true
}

fn resolved_offset(step: &Project, resolved: &Project, clip: &Clip, rate: u32) -> Option<u32> {
    let id = clip.sample_id;
    if let Some(sample) = step.missing_sample(id) {
        let bpm = resolved
            .imported_samples
            .iter()
            .find(|source| source.id == id)
            .map_or(sample.source_bpm, |source| source.source_bpm);
        return super::rescale_trim(
            clip.offset_frames,
            sample.preserves_trim_frames(),
            (sample.sample_rate, sample.source_bpm),
            (rate, bpm),
        );
    }
    let old = step
        .imported_samples
        .iter()
        .find(|source| source.id == id)
        .and_then(|source| source.source_sample_rate)
        .unwrap_or(rate);
    super::rescale_trim(clip.offset_frames, false, (old, 1.0), (rate, 1.0))
}

fn history_fits_palette(
    step: &Project,
    project: &Project,
    palette: &HashMap<u32, &ImportedSample>,
) -> bool {
    if step
        .missing_samples
        .iter()
        .any(|sample| palette.contains_key(&sample.id))
    {
        return false;
    }
    if step.imported_samples == project.imported_samples {
        return true;
    }
    let before: HashMap<u32, &ImportedSample> = step
        .imported_samples
        .iter()
        .map(|sample| (sample.id, sample))
        .collect();
    step.clips
        .iter()
        .all(|clip| before.get(&clip.sample_id) == palette.get(&clip.sample_id))
}

fn shift_clip(clip: &Clip, track_delta: i32, tick_delta: i64) -> Result<Clip, String> {
    let mut moved = clip.clone();
    moved.track = usize::try_from(moved.track as i64 + track_delta as i64)
        .map_err(|_| "The selection is outside the timeline.")?;
    moved.start_tick = (moved.start_tick as i64)
        .checked_add(tick_delta)
        .and_then(|tick| u32::try_from(tick).ok())
        .ok_or("The selection is outside the timeline.")?;
    Ok(moved)
}
pub(crate) fn ensure_space(
    p: &Project,
    except: Option<u64>,
    track: usize,
    start: u32,
    length: u32,
) -> Result<(), String> {
    let end = start
        .checked_add(length)
        .ok_or("The clip is outside the timeline.")?;
    if track >= TRACK_COUNT || length == 0 || end > MAX_TICKS {
        return Err("The clip is outside the timeline.".into());
    }
    if p.clips.iter().any(|c| {
        Some(c.id) != except
            && c.track == track
            && start < c.start_tick.saturating_add(c.length_ticks)
            && end > c.start_tick
    }) {
        return Err("This track position is occupied.".into());
    }
    Ok(())
}
