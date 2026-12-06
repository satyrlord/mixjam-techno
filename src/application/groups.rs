//! Application helpers for lane group role inference, auto-grouping, and
//! placing samples directly into an existing lane group.

use super::{EditCommand, LaneGroup, LaneRole, MAX_LANE_GROUP_NAME, Project, Session, TRACK_COUNT};
use std::collections::{BTreeMap, HashSet};

impl Session {
    /// Infer the dominant musical role of the clips on `track` from the
    /// loaded sample library, falling back to `None` when empty or unknown.
    pub fn infer_track_role(&self, track: usize) -> Option<LaneRole> {
        let mut counts: BTreeMap<LaneRole, usize> = BTreeMap::new();
        let mut first_order: Vec<LaneRole> = Vec::new();
        for clip in &self.project().clips {
            if clip.track != track {
                continue;
            }
            let Some(sample) = self.library.sample_by_id(clip.sample_id) else {
                continue;
            };
            let Some(role) = sample_role(&sample.group_name) else {
                continue;
            };
            if !counts.contains_key(&role) {
                first_order.push(role);
            }
            *counts.entry(role).or_insert(0) += 1;
        }
        first_order
            .into_iter()
            .max_by_key(|role| counts.get(role).copied().unwrap_or(0))
    }

    /// Build an updated `lane_groups` list that keeps existing groups intact
    /// and groups any ungrouped roles that appear on two or more occupied
    /// tracks.
    pub fn auto_grouped_lanes(&self) -> Result<Vec<LaneGroup>, String> {
        let project = self.project();
        let occupied = project.occupied_tracks();
        let mut groups = project.lane_groups.clone();
        let mut by_role: BTreeMap<LaneRole, Vec<usize>> = BTreeMap::new();
        for &track in occupied.as_slice() {
            if project.track_group(track).is_some() {
                continue;
            }
            if let Some(role) = self.infer_track_role(track) {
                by_role.entry(role).or_default().push(track);
            }
        }
        let mut used_names: HashSet<String> =
            groups.iter().map(|g| g.name.to_lowercase()).collect();
        for (role, tracks) in by_role {
            if tracks.len() < 2 {
                continue;
            }
            let name = unique_role_group_name(role, &mut used_names);
            groups.push(LaneGroup::new(name, role, tracks));
        }
        super::lane_groups_error(&groups, &occupied)?;
        Ok(groups)
    }

    /// Place `sample_id` at `tick` on the first unoccupied track and append that
    /// track to `group_index` in one undoable step.
    pub fn place_in_group(
        &mut self,
        sample_id: u32,
        group_index: usize,
        tick: u32,
    ) -> Result<(usize, u64), String> {
        let length = self
            .placement_ticks(sample_id)
            .ok_or("The sample is unavailable.")?;
        let target_track = first_free_track(self.project(), group_index)?;
        let mut clip_id = 0;
        self.editor.transact(|project| {
            clip_id =
                insert_clip_and_group(project, sample_id, target_track, tick, length, group_index);
        })?;
        self.changed();
        Ok((target_track, clip_id))
    }
}

fn sample_role(group: &str) -> Option<LaneRole> {
    LaneRole::from_category(group).or_else(|| {
        let category = crate::categories::categories().category(group)?;
        LaneRole::from_category(&category.name)
    })
}

fn first_free_track(project: &Project, group_index: usize) -> Result<usize, String> {
    if group_index >= project.lane_groups.len() {
        return Err("The lane group does not exist.".into());
    }
    let occupied = project.occupied_tracks();
    (0..TRACK_COUNT)
        .find(|track| !occupied.as_slice().contains(track))
        .ok_or_else(|| "All 64 tracks are in use.".into())
}

fn insert_clip_and_group(
    project: &mut Project,
    sample_id: u32,
    track: usize,
    start_tick: u32,
    length_ticks: u32,
    group_index: usize,
) -> u64 {
    let id = project
        .clips
        .iter()
        .map(|clip| clip.id)
        .max()
        .unwrap_or(0)
        .saturating_add(1);
    project.clips.push(crate::engine::Clip {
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
    });
    project.lane_groups[group_index].tracks.push(track);
    id
}

fn unique_role_group_name(role: LaneRole, used_names: &mut HashSet<String>) -> String {
    let base = role.name();
    if used_names.insert(base.to_lowercase()) {
        return base.to_string();
    }
    for suffix in 2..=TRACK_COUNT {
        let tag = format!(" {suffix}");
        let max_base = MAX_LANE_GROUP_NAME.saturating_sub(tag.len());
        let prefix: String = base.chars().take(max_base).collect();
        let candidate = format!("{prefix}{tag}");
        if used_names.insert(candidate.to_lowercase()) {
            return candidate;
        }
    }
    base.to_string()
}

pub(super) fn group_only_metadata_differs(before: &Project, after: &Project) -> bool {
    before.lane_groups != after.lane_groups
        && before.any_solo() == after.any_solo()
        && group_mix_routing_matches(&before.lane_groups, &after.lane_groups)
}

pub(super) fn groups_metadata_differs_for_project(project: &Project, after: &[LaneGroup]) -> bool {
    let any_solo_after = project.tracks.iter().any(|t| t.solo) || after.iter().any(|g| g.solo);
    project.lane_groups != after
        && project.any_solo() == any_solo_after
        && group_mix_routing_matches(&project.lane_groups, after)
}

fn group_mix_routing_matches(before: &[LaneGroup], after: &[LaneGroup]) -> bool {
    (0..TRACK_COUNT).all(|track| group_mix_tuple(before, track) == group_mix_tuple(after, track))
}

fn group_mix_tuple(groups: &[LaneGroup], track: usize) -> (f32, bool, bool) {
    groups
        .iter()
        .find(|group| group.tracks.contains(&track))
        .map_or((1.0, false, false), |group| {
            (group.gain, group.muted, group.solo)
        })
}

pub(super) fn group_gains_differ_only(old: &[LaneGroup], new: &[LaneGroup]) -> bool {
    old.len() == new.len() && old.iter().zip(new).all(|(a, b)| group_non_gain_equal(a, b))
}

pub(super) fn changed_group_gain_index(old: &[LaneGroup], new: &[LaneGroup]) -> Option<usize> {
    if old.len() != new.len() {
        return None;
    }
    let mut changed = None;
    for (index, (a, b)) in old.iter().zip(new).enumerate() {
        if a == b {
            continue;
        }
        if !group_non_gain_equal(a, b) || changed.is_some() {
            return None;
        }
        changed = Some(index);
    }
    changed
}

fn group_non_gain_equal(a: &LaneGroup, b: &LaneGroup) -> bool {
    a.name == b.name
        && a.role == b.role
        && a.tracks == b.tracks
        && a.muted == b.muted
        && a.solo == b.solo
        && a.collapsed == b.collapsed
}

pub(super) fn command_changes_group_gains_only(project: &Project, command: &EditCommand) -> bool {
    matches!(command, EditCommand::SetLaneGroups(groups) if group_gains_differ_only(&project.lane_groups, groups))
}
