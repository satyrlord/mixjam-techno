//! Typed edit commands and how a session applies them, with undo and redo.
use super::gesture::Gesture;
use super::groups::{
    command_changes_group_gains_only, group_gains_differ_only, group_only_metadata_differs,
    groups_metadata_differs_for_project,
};
use super::{
    Fades, LaneGroup, MasterChain, Product, Project, Section, Session, TICKS_PER_BAR, TRACK_COUNT,
    Track, TrackMix, check_pitch, duration_ticks,
};
use std::{
    collections::{BTreeSet, HashMap},
    sync::Arc,
};

#[derive(Clone, Debug)]
pub enum EditCommand {
    SetTempo(f64),
    SetLoop(Option<[u32; 2]>),
    /// Replace the song's sections. They do not change the sound.
    SetSections(Vec<Section>),
    /// Replace the song's role-based lane groups.
    SetLaneGroups(Vec<LaneGroup>),
    SetMixer {
        tracks: Vec<Track>,
        master_gain: f32,
    },
    /// Replace one track's settings. A view that edits one track sends this
    /// instead of copying all of them each frame.
    SetTrack {
        index: usize,
        track: Box<Track>,
    },
    /// Replace the settings of one track that a mixer row edits: level,
    /// polarity, pan, the switches, and the sends. Its processing and
    /// automation stay. Undo and live playback treat it as a `SetTrack`.
    SetTrackMix {
        index: usize,
        mix: TrackMix,
    },
    /// Fades that do not fit the new length are shortened, the fade out first.
    /// A trim of the clip's left edge changes its start, trim, and length.
    SetClip {
        id: u64,
        start_tick: u32,
        gain: f32,
        offset_frames: u32,
        length_ticks: u32,
        fades: Fades,
        pitch_cents: i32,
        reverse: bool,
    },
    /// The gain, fades, pitch, and reverse of several clips, as one step.
    /// Their places, trims, and lengths stay. Fades that do not fit a clip
    /// are shortened, the fade out first. Give each clip ID once.
    SetClipSounds(Vec<ClipSound>),
    SetSwitch {
        track: usize,
        switch: TrackSwitch,
        on: bool,
    },
    DeleteClips(Vec<u64>),
    /// Replace the master pedalboard settings. Playback takes them as it plays.
    SetMaster(MasterChain),
    /// Replace the FX buses' settings. Playback takes them as it plays.
    SetEffects(crate::fx::FxBuses),
    /// Replace one automation lane of a track.
    SetAutomation {
        track: usize,
        lane: crate::automation::Lane,
        points: Vec<crate::automation::Point>,
    },
    /// Replace the return lane of one FX bus. A lane with points replaces
    /// the bus's return level.
    SetReturnAutomation {
        bus: usize,
        points: Vec<crate::automation::Point>,
    },
}

/// What `EditCommand::SetClipSounds` sets on one clip.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClipSound {
    pub id: u64,
    pub gain: f32,
    pub fades: Fades,
    pub pitch_cents: i32,
    pub reverse: bool,
}

impl ClipSound {
    fn apply(mut self, clip: &mut crate::engine::Clip) -> Self {
        self.fades = self.fades.fit(clip.length_ticks);
        clip.gain = self.gain;
        clip.fades = self.fades;
        clip.pitch_cents = self.pitch_cents;
        clip.reverse = self.reverse;
        self
    }
}

fn apply_sounds(project: &mut Project, sounds: &[ClipSound], indices: &[usize]) {
    for (sound, &index) in sounds.iter().zip(indices) {
        sound.apply(&mut project.clips[index]);
    }
}

fn exchange_sounds(project: &mut Project, sounds: &mut [ClipSound], indices: &[usize]) -> bool {
    let mut changed = false;
    for (sound, &index) in sounds.iter_mut().zip(indices) {
        let clip = &mut project.clips[index];
        let previous = ClipSound {
            id: clip.id,
            gain: clip.gain,
            fades: clip.fades,
            pitch_cents: clip.pitch_cents,
            reverse: clip.reverse,
        };
        changed |= sound.apply(clip) != previous;
        *sound = previous;
    }
    changed
}

/// The on/off controls that the arrangement lane and the mixer strip share.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TrackSwitch {
    Left,
    Right,
    Mute,
    Solo,
}

impl TrackSwitch {
    pub const ALL: [Self; 4] = [Self::Mute, Self::Solo, Self::Left, Self::Right];

    pub fn letter(self) -> &'static str {
        match self {
            Self::Left => "L",
            Self::Right => "R",
            Self::Mute => "M",
            Self::Solo => "S",
        }
    }

    /// The control's accessible name after its track name, such as "left output".
    pub fn name(self) -> &'static str {
        match self {
            Self::Left => "left output",
            Self::Right => "right output",
            Self::Mute => "mute",
            Self::Solo => "solo",
        }
    }

    pub fn get(self, track: &Track) -> bool {
        match self {
            Self::Left => track.left_enabled,
            Self::Right => track.right_enabled,
            Self::Mute => track.muted,
            Self::Solo => track.solo,
        }
    }

    pub fn get_mut(self, track: &mut Track) -> &mut bool {
        match self {
            Self::Left => &mut track.left_enabled,
            Self::Right => &mut track.right_enabled,
            Self::Mute => &mut track.muted,
            Self::Solo => &mut track.solo,
        }
    }
}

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
enum LivePart {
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
        &crate::fx::FxBuses,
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
    tracks.len() == b.tracks.len()
        && tracks
            .iter()
            .zip(&b.tracks)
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
        && before.side_keys() == after.side_keys()
        && same_apart_from(before, after, LivePart::MasterAndFx)
    {
        Some(LivePart::MasterAndFx)
    } else if is_live_metadata_step(before, after) {
        Some(LivePart::Metadata)
    } else if same_apart_from(before, after, LivePart::Levels) {
        Some(LivePart::Levels)
    } else {
        None
    }
}

fn is_live_metadata_step(before: &Project, after: &Project) -> bool {
    same_apart_from(before, after, LivePart::Metadata)
        && (before.sections != after.sections || group_only_metadata_differs(before, after))
}

fn removes_group_member_solo(project: &Project, old_tracks: &[Track]) -> bool {
    project
        .lane_groups
        .iter()
        .flat_map(|group| &group.tracks)
        .any(|&track| {
            old_tracks[track].solo && project.tracks.get(track).is_some_and(|track| !track.solo)
        })
}

fn set_track_switch(project: &mut Project, track: usize, switch: TrackSwitch, on: bool) {
    *switch.get_mut(&mut project.tracks[track]) = on;
    if switch == TrackSwitch::Solo && !on && project.track_group(track).is_some() {
        project.sanitize_lane_groups();
    }
}

/// Resolve the clip indices in the order of the requested edits.
fn clip_sound_indices(project: &Project, sounds: &[ClipSound]) -> Result<Vec<usize>, String> {
    let mut requests = HashMap::with_capacity(sounds.len());
    for (index, sound) in sounds.iter().enumerate() {
        if requests.insert(sound.id, index).is_some() {
            return Err("A selected clip appears more than once.".into());
        }
        check_pitch(sound.pitch_cents, "Clip pitch")?;
    }
    let mut indices = vec![None; sounds.len()];
    for (index, clip) in project.clips.iter().enumerate() {
        if let Some(request) = requests.remove(&clip.id) {
            indices[request] = Some(index);
            if requests.is_empty() {
                break;
            }
        }
    }
    indices
        .into_iter()
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| "A selected clip does not exist.".into())
}

impl Session {
    /// Cut the ringing tail of one FX bus during playback. This changes no
    /// setting and is not an undo step.
    pub fn clear_fx_tail(&self, bus: usize) {
        self.master.clear_tail(bus);
    }
    /// Apply a completed action as its own undo step, outside continuous controls.
    pub fn edit_discrete(&mut self, command: EditCommand) -> Result<(), String> {
        self.end_automation_gesture();
        self.gesture = None;
        let result = self.edit(command);
        self.gesture = None;
        result
    }
    pub fn edit(&mut self, command: EditCommand) -> Result<(), String> {
        let command = self.normalize_edit(command)?;
        if matches!(&command, EditCommand::SetClipSounds(sounds) if sounds.is_empty()) {
            return Ok(());
        }
        self.check_track_target(&command)?;
        let (clip_index, sound_indices) = self.clip_targets(&command)?;
        let (gesture, explicit) = self.edit_gesture(&command, &sound_indices);
        let now = std::time::Instant::now();
        let continuing = self.continues_gesture(gesture.as_ref(), explicit, now);
        let generation = self.editor.generation();
        let live = self.edit_live_part(&command);
        let keys = self.project().side_keys();
        self.apply_edit(command, continuing, clip_index, &sound_indices)?;
        if self.editor.generation() != generation {
            self.publish_edit(live, &keys);
            self.gesture = gesture.map(|gesture| (gesture, now));
        }
        Ok(())
    }

    fn normalize_edit(&self, command: EditCommand) -> Result<EditCommand, String> {
        // A mix edit is a track edit that keeps the rest of the track.
        Ok(match command {
            EditCommand::SetTrackMix { index, mix } => {
                let mut track = self
                    .project()
                    .tracks
                    .get(index)
                    .filter(|_| index < TRACK_COUNT)
                    .ok_or("The track is outside the project.")?
                    .clone();
                track.set_mix(mix);
                EditCommand::SetTrack {
                    index,
                    track: Box::new(track),
                }
            }
            command => command,
        })
    }

    fn check_track_target(&self, command: &EditCommand) -> Result<(), String> {
        let track = match command {
            EditCommand::SetSwitch { track, .. }
            | EditCommand::SetAutomation { track, .. }
            | EditCommand::SetTrack { index: track, .. } => Some(*track),
            _ => None,
        };
        if track.is_some_and(|track| track >= self.project().tracks.len().min(TRACK_COUNT)) {
            return Err("The track is outside the project.".into());
        }
        Self::check_automation_target(command)
    }

    fn check_automation_target(command: &EditCommand) -> Result<(), String> {
        match command {
            EditCommand::SetAutomation { lane, points, .. } => {
                if let crate::automation::Lane::Send(bus) = lane
                    && *bus >= crate::fx::BUSES
                {
                    return Err("The FX bus does not exist.".into());
                }
                crate::automation::validate_points(*lane, points)?;
            }
            EditCommand::SetReturnAutomation { bus, points } => {
                if *bus >= crate::fx::BUSES {
                    return Err("The FX bus does not exist.".into());
                }
                crate::automation::validate_return_points(points)?;
            }
            _ => {}
        }
        Ok(())
    }

    fn clip_targets(&self, command: &EditCommand) -> Result<(Option<usize>, Vec<usize>), String> {
        match command {
            EditCommand::SetClip {
                id,
                start_tick,
                offset_frames,
                length_ticks,
                pitch_cents,
                ..
            } => {
                let index = self.check_clip_target(
                    *id,
                    *start_tick,
                    *offset_frames,
                    *length_ticks,
                    *pitch_cents,
                )?;
                Ok((Some(index), Vec::new()))
            }
            EditCommand::SetClipSounds(sounds) => {
                Ok((None, clip_sound_indices(self.project(), sounds)?))
            }
            EditCommand::DeleteClips(ids) => {
                self.check_deleted_clips(ids)?;
                Ok((None, Vec::new()))
            }
            _ => Ok((None, Vec::new())),
        }
    }

    fn check_deleted_clips(&self, ids: &[u64]) -> Result<(), String> {
        let existing: std::collections::HashSet<_> =
            self.project().clips.iter().map(|clip| clip.id).collect();
        if ids.iter().any(|id| !existing.contains(id)) {
            return Err("A selected clip does not exist.".into());
        }
        Ok(())
    }

    fn check_clip_target(
        &self,
        id: u64,
        start_tick: u32,
        offset_frames: u32,
        length_ticks: u32,
        pitch_cents: i32,
    ) -> Result<usize, String> {
        check_pitch(pitch_cents, "Clip pitch")?;
        let index = self
            .project()
            .clips
            .iter()
            .position(|clip| clip.id == id)
            .ok_or("The clip does not exist.")?;
        let clip = &self.project().clips[index];
        let max_offset = self.clip_source_frames(clip.sample_id)?;
        if offset_frames > max_offset.saturating_sub(1) {
            return Err("The trim start must be within the source audio.".into());
        }
        // A wider clip must not cover its neighbor. Other clip edits
        // stay available for imported arrangements that already overlap.
        let end = u64::from(start_tick) + u64::from(length_ticks);
        if start_tick < clip.start_tick
            || end > u64::from(clip.start_tick) + u64::from(clip.length_ticks)
        {
            crate::engine::ensure_space(
                self.project(),
                Some(id),
                clip.track,
                start_tick,
                length_ticks,
            )?;
        }

        Ok(index)
    }

    fn clip_source_frames(&self, id: u32) -> Result<u32, String> {
        if let Some(sample) = self.missing_sample(id) {
            return Ok(
                (f64::from(sample.nominal_ticks) * f64::from(sample.sample_rate) * 240.0
                    / sample.source_bpm
                    / f64::from(TICKS_PER_BAR))
                .ceil() as u32,
            );
        }
        Ok(self
            .library
            .sample_by_id(id)
            .ok_or("The sample is unavailable.")?
            .frame_count)
    }

    fn edit_gesture(
        &mut self,
        command: &EditCommand,
        sound_indices: &[usize],
    ) -> (Option<Gesture>, bool) {
        match command {
            EditCommand::SetAutomation { track, lane, .. }
                if self.automation_gesture == Some((*track, *lane)) =>
            {
                return (Some(Gesture::Automation(*track, *lane)), true);
            }
            EditCommand::SetReturnAutomation { bus, .. } if self.return_gesture == Some(*bus) => {
                return (Some(Gesture::Return(*bus)), true);
            }
            _ => {}
        }
        self.end_automation_gesture();
        let gesture = match command {
            EditCommand::SetClipSounds(sounds) => {
                Gesture::clips(sounds, sound_indices, self.project())
            }
            _ => Gesture::of(command, self.project()),
        };
        (gesture, false)
    }

    fn continues_gesture(
        &self,
        gesture: Option<&Gesture>,
        explicit: bool,
        now: std::time::Instant,
    ) -> bool {
        self.editor.can_undo()
            && self.gesture.as_ref().is_some_and(|(previous, at)| {
                Some(previous) == gesture
                    && (explicit || now.duration_since(*at) < self.gesture_gap)
            })
    }

    fn edit_live_part(&self, command: &EditCommand) -> Option<LivePart> {
        match command {
            EditCommand::SetMaster(_) | EditCommand::SetEffects(_) => Some(LivePart::MasterAndFx),
            EditCommand::SetSections(_) => Some(LivePart::Metadata),
            EditCommand::SetLaneGroups(groups)
                if groups_metadata_differs_for_project(self.project(), groups) =>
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
                tracks.len() == self.project().tracks.len()
                    && self
                        .project()
                        .tracks
                        .iter()
                        .zip(tracks)
                        .all(|(old, new)| levels_differ_only(old, new))
            }
            EditCommand::SetTrack { index, track } => {
                levels_differ_only(&self.project().tracks[*index], track)
            }
            EditCommand::SetLaneGroups(_) => {
                command_changes_group_gains_only(self.project(), command)
            }
            _ => false,
        }
    }

    fn publish_edit(&mut self, part: Option<LivePart>, keys: &[usize]) {
        match part {
            Some(LivePart::MasterAndFx) if self.project().side_keys() == keys => {
                self.master_changed()
            }
            Some(LivePart::Metadata) => self.sections_changed(),
            Some(LivePart::Levels) => self.levels_changed(),
            _ => self.changed(),
        }
    }

    fn apply_edit(
        &mut self,
        command: EditCommand,
        continuing: bool,
        clip_index: Option<usize>,
        sound_indices: &[usize],
    ) -> Result<(), String> {
        match command {
            EditCommand::SetTempo(_)
            | EditCommand::SetMaster(_)
            | EditCommand::SetEffects(_)
            | EditCommand::SetLaneGroups(_) => self.apply_control_command(command, continuing),
            EditCommand::SetLoop(_)
            | EditCommand::SetSections(_)
            | EditCommand::SetSwitch { .. }
            | EditCommand::DeleteClips(_) => self.apply_discrete_command(command),
            EditCommand::SetMixer { .. }
            | EditCommand::SetTrack { .. }
            | EditCommand::SetAutomation { .. }
            | EditCommand::SetReturnAutomation { .. } => self.apply_lane_edit(command, continuing),
            EditCommand::SetClip { .. } | EditCommand::SetClipSounds(_) => {
                self.apply_clip_edit(command, continuing, clip_index, sound_indices)
            }
            EditCommand::SetTrackMix { .. } => unreachable!("track mix normalized before applying"),
        }
    }

    fn apply_control_command(
        &mut self,
        command: EditCommand,
        continuing: bool,
    ) -> Result<(), String> {
        match command {
            EditCommand::SetTempo(bpm) => {
                self.editor
                    .set_control(continuing, bpm, |p| &mut p.bpm, Project::validate_bpm)
            }
            EditCommand::SetMaster(chain) => self.set_master_control(continuing, chain),
            EditCommand::SetEffects(fx) => self.set_effects_control(continuing, fx),
            EditCommand::SetLaneGroups(groups) => self.editor.set_control(
                continuing,
                groups,
                |p| &mut p.lane_groups,
                // Only a gain change can continue the gesture.
                Project::validate_lane_group_gains,
            ),
            _ => unreachable!("non-control edit sent as control command"),
        }
    }

    fn set_master_control(&mut self, continuing: bool, chain: MasterChain) -> Result<(), String> {
        self.editor.set_control(
            continuing,
            chain,
            |p| &mut p.master,
            |p| {
                p.master.validate()?;
                p.validate_keys()
            },
        )
    }

    fn set_effects_control(
        &mut self,
        continuing: bool,
        fx: crate::fx::FxBuses,
    ) -> Result<(), String> {
        self.editor.set_control(
            continuing,
            fx,
            |p| &mut p.fx,
            |p| {
                p.fx.validate()?;
                p.validate_keys()
            },
        )
    }

    fn apply_discrete_command(&mut self, command: EditCommand) -> Result<(), String> {
        self.editor.transact(|p| match command {
            EditCommand::SetLoop(region) => p.loop_region = region,
            EditCommand::SetSections(sections) => p.sections = sections,
            EditCommand::SetSwitch { track, switch, on } => set_track_switch(p, track, switch, on),
            EditCommand::DeleteClips(ids) => {
                let ids: BTreeSet<_> = ids.into_iter().collect();
                p.clips.retain(|clip| !ids.contains(&clip.id));
                p.sanitize_lane_groups();
            }
            _ => unreachable!("continuous edit sent as a discrete command"),
        })
    }

    fn apply_lane_edit(&mut self, command: EditCommand, continuing: bool) -> Result<(), String> {
        match command {
            EditCommand::SetMixer {
                tracks,
                master_gain,
            } => self.set_mixer_control(continuing, tracks, master_gain),
            EditCommand::SetTrack { index, track } => {
                self.set_track_control(continuing, index, *track)
            }
            EditCommand::SetAutomation {
                track,
                lane,
                points,
            } => self.set_track_lane(continuing, track, lane, points),
            EditCommand::SetReturnAutomation { bus, points } => {
                self.set_return_lane(continuing, bus, points)
            }
            _ => unreachable!("non-lane edit sent as a lane edit"),
        }
    }

    fn set_track_control(
        &mut self,
        continuing: bool,
        index: usize,
        track: Track,
    ) -> Result<(), String> {
        self.editor.transact_control(
            continuing,
            |p| {
                let old_track = std::mem::replace(&mut p.tracks[index], track);
                // Removing a solo can empty a slot. Solo is a discrete edit.
                if !continuing
                    && old_track.solo
                    && !p.tracks[index].solo
                    && p.track_group(index).is_some()
                {
                    p.sanitize_lane_groups();
                }
                let changed = old_track != p.tracks[index];
                (old_track, changed)
            },
            |p| {
                p.validate_track(index)?;
                p.validate_keys()
            },
            |p, old_track| p.tracks[index] = old_track,
        )
    }

    fn set_mixer_control(
        &mut self,
        continuing: bool,
        tracks: Vec<Track>,
        master_gain: f32,
    ) -> Result<(), String> {
        self.editor.transact_control(
            continuing,
            |p| {
                let old_tracks = std::mem::replace(&mut p.tracks, tracks);
                let old_master = std::mem::replace(&mut p.master_gain, master_gain);
                if !continuing && removes_group_member_solo(p, &old_tracks) {
                    p.sanitize_lane_groups();
                }
                let changed = old_tracks != p.tracks || old_master != p.master_gain;
                ((old_tracks, old_master), changed)
            },
            |p| {
                p.validate_master_gain()?;
                p.validate_tracks()?;
                p.validate_keys()
            },
            |p, (tracks, master_gain)| {
                p.tracks = tracks;
                p.master_gain = master_gain;
            },
        )
    }

    fn set_track_lane(
        &mut self,
        continuing: bool,
        track: usize,
        lane: crate::automation::Lane,
        points: Vec<crate::automation::Point>,
    ) -> Result<(), String> {
        self.editor.set_control(
            continuing,
            points,
            |p| p.tracks[track].automation.lane_mut(lane),
            |p| p.validate_track(track),
        )
    }

    fn set_return_lane(
        &mut self,
        continuing: bool,
        bus: usize,
        points: Vec<crate::automation::Point>,
    ) -> Result<(), String> {
        self.editor.set_control(
            continuing,
            points,
            |p| &mut p.return_automation[bus],
            |p| p.validate_return_lane(bus),
        )
    }

    fn apply_clip_edit(
        &mut self,
        command: EditCommand,
        continuing: bool,
        clip_index: Option<usize>,
        sound_indices: &[usize],
    ) -> Result<(), String> {
        match command {
            EditCommand::SetClip {
                id: _,
                start_tick,
                gain,
                offset_frames,
                length_ticks,
                fades,
                pitch_cents,
                reverse,
            } => {
                let index = clip_index.expect("validated clip index");
                self.editor.transact_control(
                    continuing,
                    |p| {
                        let clip = &mut p.clips[index];
                        let old = clip.clone();
                        clip.start_tick = start_tick;
                        clip.gain = gain;
                        clip.offset_frames = offset_frames;
                        clip.length_ticks = length_ticks;
                        clip.fades = fades.fit(length_ticks);
                        clip.pitch_cents = pitch_cents;
                        clip.reverse = reverse;
                        let changed = old != *clip;
                        (old, changed)
                    },
                    |p| Project::validate_clip_fields(&p.clips[index]),
                    |p, old| p.clips[index] = old,
                )
            }
            EditCommand::SetClipSounds(sounds) => {
                self.apply_clip_sounds(continuing, sounds, sound_indices)
            }
            _ => unreachable!("non-clip edits handled above"),
        }
    }

    fn apply_clip_sounds(
        &mut self,
        continuing: bool,
        sounds: Vec<ClipSound>,
        sound_indices: &[usize],
    ) -> Result<(), String> {
        if !continuing {
            return self
                .editor
                .transact(|p| apply_sounds(p, &sounds, sound_indices));
        }
        self.editor.transact_control(
            true,
            |p| {
                let mut previous = sounds;
                let changed = exchange_sounds(p, &mut previous, sound_indices);
                (previous, changed)
            },
            |p| {
                for &index in sound_indices {
                    Project::validate_clip_fields(&p.clips[index])?;
                }
                Ok(())
            },
            |p, previous| apply_sounds(p, &previous, sound_indices),
        )
    }
    /// The length that `place` gives a new clip of this sample.
    pub fn placement_ticks(&self, sample_id: u32) -> Option<u32> {
        let sample = self.library.sample_by_id(sample_id)?;
        let bpm = self
            .project()
            .sample_playback_bpm(sample.id, sample.source_bpm);
        Some(if Product::sample_key(sample_id).is_some() {
            // A native loop's bars are at its own tempo; at half time each
            // bar spans two of the song's.
            (f64::from(sample.bars) * bpm / sample.source_bpm * f64::from(TICKS_PER_BAR)).round()
                as u32
        } else {
            duration_ticks(u64::from(sample.frame_count), sample.sample_rate, bpm)
        })
    }
    pub fn place(&mut self, sample_id: u32, track: usize, tick: u32) -> Result<u64, String> {
        let length = self
            .placement_ticks(sample_id)
            .ok_or("The sample is unavailable.")?;
        let id = self.editor.place(sample_id, track, tick, length)?;
        self.changed();
        Ok(id)
    }
    pub fn delete(&mut self, id: u64) -> Result<(), String> {
        self.edit(EditCommand::DeleteClips(vec![id]))
    }
    pub fn move_clips(
        &mut self,
        ids: &[u64],
        track_delta: i32,
        tick_delta: i64,
        copy: bool,
    ) -> Result<Vec<u64>, String> {
        let generation = self.editor.generation();
        let ids = self.editor.move_clips(ids, track_delta, tick_delta, copy)?;
        if self.editor.generation() != generation {
            self.changed();
        }
        Ok(ids)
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
        if self.apply_live_history(redo) {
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

    fn apply_live_history(&mut self, redo: bool) -> bool {
        // A step of the master pedalboard or the FX buses alone leaves the
        // mix and playback running. Level history uses the same live path as
        // the original edit: a render replacement would reset filters, FX
        // tails, and meters.
        match self
            .editor
            .replaced_by_step(redo)
            .and_then(|before| live_step(before, self.project()))
        {
            Some(LivePart::MasterAndFx) => self.master_changed(),
            Some(LivePart::Metadata) => self.sections_changed(),
            Some(LivePart::Levels) => self.levels_changed(),
            None => return false,
        }
        true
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
