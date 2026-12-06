//! Role-based lane groups that combine occupied tracks under shared gain,
//! mute, and solo controls without changing fixed 0..63 slot indices.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;

use super::{OccupiedTracks, Project, Silence, TRACK_COUNT, validate::valid_mixer_gain};

/// Maximum UTF-8 character count of a lane group's name.
pub const MAX_LANE_GROUP_NAME: usize = 32;

/// Musical role associated with a lane group, aligned with the sample catalog
/// categories so role badges, colors, and inference stay consistent.
#[repr(usize)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LaneRole {
    Bass,
    Drum,
    Orchestra,
    Voice,
    Effect,
    Keys,
    Sphere,
    Sequence,
    Loop,
}

const ROLE_NAMES: [&str; 9] = [
    "Bass",
    "Drum",
    "Orchestra",
    "Voice",
    "Effect",
    "Keys",
    "Sphere",
    "Sequence",
    "Loop",
];

const ROLE_BADGES: [&str; 9] = ["BA", "DR", "OR", "VO", "FX", "KY", "SP", "SQ", "LP"];

impl LaneRole {
    /// All supported lane roles in display and picker order.
    pub const ALL: [Self; 9] = [
        Self::Bass,
        Self::Drum,
        Self::Orchestra,
        Self::Voice,
        Self::Effect,
        Self::Keys,
        Self::Sphere,
        Self::Sequence,
        Self::Loop,
    ];

    /// Canonical display name and sample category group key for this role.
    pub const fn name(self) -> &'static str {
        ROLE_NAMES[self as usize]
    }

    /// Two-letter badge shown in compact lane headers and group strips.
    pub const fn badge(self) -> &'static str {
        ROLE_BADGES[self as usize]
    }

    /// Look up a role by case-insensitive display or kebab-case name.
    pub fn parse(raw: &str) -> Result<Self, String> {
        let trimmed = raw.trim();
        Self::ALL
            .into_iter()
            .find(|role| role.name().eq_ignore_ascii_case(trimmed))
            .ok_or_else(|| format!("Unknown lane role `{trimmed}`."))
    }

    /// Match a sample category group name into its corresponding lane role.
    pub fn from_category(group: &str) -> Option<Self> {
        let trimmed = group.trim();
        Self::ALL
            .into_iter()
            .find(|role| role.name().eq_ignore_ascii_case(trimmed))
    }
}

impl std::fmt::Display for LaneRole {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name())
    }
}

fn default_group_gain() -> f32 {
    1.0
}

fn is_unity_gain(gain: &f32) -> bool {
    *gain == 1.0
}

/// Named role subgroup combining one or more occupied tracks.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LaneGroup {
    pub name: String,
    pub role: LaneRole,
    pub tracks: Vec<usize>,
    #[serde(default = "default_group_gain", skip_serializing_if = "is_unity_gain")]
    pub gain: f32,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub muted: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub solo: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub collapsed: bool,
}

impl LaneGroup {
    /// Construct a lane group with unity gain, unmuted, unsoloed, and expanded.
    pub fn new(name: impl Into<String>, role: LaneRole, tracks: Vec<usize>) -> Self {
        Self {
            name: name.into(),
            role,
            tracks,
            gain: 1.0,
            muted: false,
            solo: false,
            collapsed: false,
        }
    }
}

/// Position of an occupied track within its owning lane group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GroupStatus {
    pub index: usize,
    pub role: LaneRole,
    pub position_in_group: usize,
    pub group_len: usize,
    pub first_in_group: bool,
    pub last_in_group: bool,
}

/// Validate a complete list of lane groups against the project's occupied
/// track set.
pub fn lane_groups_error(groups: &[LaneGroup], occupied: &OccupiedTracks) -> Result<(), String> {
    if groups.len() > TRACK_COUNT {
        return Err(format!(
            "Projects support at most {TRACK_COUNT} lane groups."
        ));
    }
    let mut seen_names: HashSet<String> = HashSet::with_capacity(groups.len());
    let mut seen_tracks = [false; TRACK_COUNT];
    for (index, group) in groups.iter().enumerate() {
        validate_group_fields(index, group, &mut seen_names)?;
        validate_group_tracks(group, occupied, &mut seen_tracks)?;
    }
    Ok(())
}

fn validate_group_fields(
    index: usize,
    group: &LaneGroup,
    seen_names: &mut HashSet<String>,
) -> Result<(), String> {
    let name = &group.name;
    if !valid_group_name(name) {
        return Err(format!(
            "The name of lane group {} must have 1 to {MAX_LANE_GROUP_NAME} characters on \
             one line, without leading or trailing spaces.",
            index + 1
        ));
    }
    if !seen_names.insert(name.to_lowercase()) {
        return Err(format!("Duplicate lane group name `{name}`."));
    }
    validate_group_gain(group)?;
    if group.tracks.is_empty() {
        return Err(format!(
            "Lane group `{name}` must contain at least one track."
        ));
    }
    Ok(())
}

fn validate_group_gain(group: &LaneGroup) -> Result<(), String> {
    if valid_mixer_gain(group.gain) {
        return Ok(());
    }
    Err(format!(
        "Lane group `{}` amplitude must be from 0 to 4.",
        group.name
    ))
}

fn valid_group_name(name: &str) -> bool {
    !name.is_empty()
        && name == name.trim()
        && name.chars().count() <= MAX_LANE_GROUP_NAME
        && !name
            .chars()
            .any(|c| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}'))
}

fn validate_group_tracks(
    group: &LaneGroup,
    occupied: &OccupiedTracks,
    seen_tracks: &mut [bool; TRACK_COUNT],
) -> Result<(), String> {
    let label = &group.name;
    for &track in &group.tracks {
        if track >= TRACK_COUNT {
            return Err(format!(
                "Lane group `{label}` references a track outside 1..={TRACK_COUNT}."
            ));
        }
        if !occupied.as_slice().contains(&track) {
            return Err(format!(
                "Lane group `{label}` references empty track {}.",
                track + 1
            ));
        }
        if seen_tracks[track] {
            return Err(format!(
                "Track {} belongs to more than one lane group.",
                track + 1
            ));
        }
        seen_tracks[track] = true;
    }
    Ok(())
}

impl Project {
    /// Validate the values of a continuous group gain edit.
    pub(crate) fn validate_lane_group_gains(&self) -> Result<(), String> {
        self.lane_groups.iter().try_for_each(validate_group_gain)
    }

    /// Owning group index and definition for `track`, if grouped.
    pub fn track_group(&self, track: usize) -> Option<(usize, &LaneGroup)> {
        self.lane_groups
            .iter()
            .enumerate()
            .find(|(_, group)| group.tracks.contains(&track))
    }

    /// Owning group index for `track`, if grouped.
    pub fn track_group_index(&self, track: usize) -> Option<usize> {
        self.lane_groups
            .iter()
            .position(|group| group.tracks.contains(&track))
    }

    /// Membership status of `track` inside its lane group, if grouped.
    pub fn group_status(&self, track: usize) -> Option<GroupStatus> {
        let (index, group) = self.track_group(track)?;
        let position = group.tracks.iter().position(|&t| t == track)?;
        let len = group.tracks.len();
        Some(GroupStatus {
            index,
            role: group.role,
            position_in_group: position,
            group_len: len,
            first_in_group: position == 0,
            last_in_group: position + 1 == len,
        })
    }

    /// Linear gain multiplier contributed by `track`'s owning group (`1.0` when
    /// ungrouped).
    pub fn track_group_gain(&self, track: usize) -> f32 {
        self.track_group(track).map_or(1.0, |(_, group)| group.gain)
    }

    /// Track gain including polarity and its owning group gain, before master
    /// gain.
    pub fn effective_track_gain(&self, track: usize) -> f32 {
        self.tracks[track].effective_gain() * self.track_group_gain(track)
    }

    /// Why `track` is silenced in the mix, accounting for its own switches and
    /// its owning group's mute/solo state.
    pub fn track_silence(&self, track: usize, any_solo: bool) -> Option<Silence> {
        let group = self.track_group(track).map(|(_, g)| g);
        let group_muted = group.is_some_and(|g| g.muted);
        let group_solo = group.is_some_and(|g| g.solo);
        self.tracks[track]
            .mix()
            .silence_in_group(any_solo, group_muted, group_solo)
    }

    /// Whether `track` sounds in the mix given `any_solo`.
    pub fn track_sounds(&self, track: usize, any_solo: bool) -> bool {
        self.track_silence(track, any_solo).is_none()
    }

    /// Whether any member track of `group_index` sounds in the mix.
    pub fn group_sounds(&self, group_index: usize, any_solo: bool) -> bool {
        self.lane_groups.get(group_index).is_some_and(|group| {
            group
                .tracks
                .iter()
                .any(|&track| track < TRACK_COUNT && self.track_sounds(track, any_solo))
        })
    }

    /// Whether any member track of `group_index` has individual solo active.
    pub fn group_has_solo_member(&self, group_index: usize) -> bool {
        self.lane_groups.get(group_index).is_some_and(|group| {
            group
                .tracks
                .iter()
                .any(|&track| self.tracks.get(track).is_some_and(|t| t.solo))
        })
    }

    /// Occupied track slots ordered with each lane group's members grouped
    /// contiguously at the first slot occupied by that group.
    pub fn ordered_occupied_tracks(&self, occupied: &OccupiedTracks) -> Vec<usize> {
        let slice = occupied.as_slice();
        if self.lane_groups.is_empty() {
            return slice.to_vec();
        }
        let mut out = Vec::with_capacity(slice.len());
        let mut emitted = [false; TRACK_COUNT];
        for &track in slice {
            if emitted[track] {
                continue;
            }
            if let Some((_, group)) = self.track_group(track) {
                emit_group_tracks(group, slice, &mut emitted, &mut out);
            } else {
                emitted[track] = true;
                out.push(track);
            }
        }
        out
    }

    /// Validate and assign `lane_groups`, returning the updated project.
    pub fn with_lane_groups(mut self, groups: Vec<LaneGroup>) -> Result<Self, String> {
        let occupied = self.occupied_tracks();
        lane_groups_error(&groups, &occupied)?;
        self.lane_groups = groups;
        Ok(self)
    }

    /// Drop track references that are no longer occupied and prune empty
    /// groups so clip deletions keep `lane_groups` valid.
    pub fn sanitize_lane_groups(&mut self) {
        if self.lane_groups.is_empty() {
            return;
        }
        let occupied = self.occupied_tracks();
        let slice = occupied.as_slice();
        for group in &mut self.lane_groups {
            group.tracks.retain(|track| slice.contains(track));
        }
        self.lane_groups.retain(|group| !group.tracks.is_empty());
    }
}

fn emit_group_tracks(
    group: &LaneGroup,
    occupied: &[usize],
    emitted: &mut [bool; TRACK_COUNT],
    out: &mut Vec<usize>,
) {
    for &member in &group.tracks {
        if member < TRACK_COUNT && !emitted[member] && occupied.contains(&member) {
            emitted[member] = true;
            out.push(member);
        }
    }
}
