//! Application helpers for lane group role inference, auto-grouping, and
//! placing samples directly into an existing lane group.

use super::{LaneGroup, LaneRole, MAX_LANE_GROUP_NAME, Project, Session, TRACK_COUNT};
use std::collections::{BTreeMap, HashSet};

/// Edits to a draft list. Only SetLaneGroups commits a validated draft.
impl LaneGroup {
    /// Append to the selected group before pruning empty groups, so a change
    /// in indices cannot redirect the move. None detaches the track.
    pub fn move_track(groups: &mut Vec<Self>, track: usize, target: Option<usize>) {
        if let Some(index) = target
            && groups
                .get(index)
                .is_none_or(|group| group.tracks.contains(&track))
        {
            return;
        }
        for group in groups.iter_mut() {
            group.tracks.retain(|&member| member != track);
        }
        if let Some(index) = target {
            groups[index].tracks.push(track);
        }
        groups.retain(|group| !group.tracks.is_empty());
    }

    /// Start a group using the same name rules as automatic grouping.
    pub fn start_group(groups: &mut Vec<Self>, track: usize, role: LaneRole) {
        Self::move_track(groups, track, None);
        let mut names = groups.iter().map(|g| g.name.to_lowercase()).collect();
        let name = unique_role_group_name(role, &mut names);
        groups.push(Self::new(name, role, vec![track]));
    }
}

#[derive(Default)]
struct RoleCounts {
    counts: [usize; LaneRole::ALL.len()],
    order: Vec<LaneRole>,
}

impl RoleCounts {
    fn add(&mut self, role: LaneRole) {
        let count = &mut self.counts[role as usize];
        if *count == 0 {
            self.order.push(role);
        }
        *count += 1;
    }

    fn dominant(&self) -> Option<LaneRole> {
        self.order
            .iter()
            .copied()
            .max_by_key(|role| self.counts[*role as usize])
    }
}

impl Session {
    /// Infer one role on demand, or all roles in one pass for auto-grouping.
    fn track_roles(&self, include: impl Fn(usize) -> bool) -> [RoleCounts; TRACK_COUNT] {
        let mut roles = std::array::from_fn(|_| RoleCounts::default());
        for clip in &self.project().clips {
            if include(clip.track)
                && let Some(sample) = self.library.sample_by_id(clip.sample_id)
                && let Some(role) = sample_role(&sample.group_name)
            {
                roles[clip.track].add(role);
            }
        }
        roles
    }

    /// Infer the dominant musical role of the clips on a track.
    pub fn infer_track_role(&self, track: usize) -> Option<LaneRole> {
        self.track_roles(|index| index == track)
            .get(track)?
            .dominant()
    }

    /// Build an updated `lane_groups` list that keeps existing groups intact
    /// and groups any ungrouped roles that appear on two or more occupied
    /// tracks.
    pub fn auto_grouped_lanes(&self) -> Result<Vec<LaneGroup>, String> {
        let project = self.project();
        let occupied = project.occupied_tracks();
        let mut groups = project.lane_groups.clone();
        let mut by_role: BTreeMap<LaneRole, Vec<usize>> = BTreeMap::new();
        let ungrouped: [bool; TRACK_COUNT] =
            std::array::from_fn(|track| project.track_group(track).is_none());
        let roles = self.track_roles(|track| ungrouped[track]);
        for &track in occupied.as_slice() {
            if let Some(role) = roles[track].dominant() {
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
        let clip = self
            .editor
            .new_clip(sample_id, target_track, tick, length)?;
        let clip_id = clip.id;
        self.editor.transact(|project| {
            project.clips.push(clip);
            project.lane_groups[group_index].tracks.push(target_track);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn move_keeps_the_destination_when_the_empty_source_precedes_it() {
        let mut groups = vec![
            LaneGroup::new("One", LaneRole::Loop, vec![0]),
            LaneGroup::new("Bass", LaneRole::Bass, vec![3, 2]),
        ];
        LaneGroup::move_track(&mut groups, 0, Some(1));
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].tracks, [3, 2, 0]);
        LaneGroup::move_track(&mut groups, 3, Some(0));
        LaneGroup::move_track(&mut groups, 2, Some(99));
        assert_eq!(groups[0].tracks, [3, 2, 0]);
        LaneGroup::move_track(&mut groups, 2, None);
        assert_eq!(groups[0].tracks, [3, 0]);
        LaneGroup::start_group(&mut groups, 0, LaneRole::Bass);
        assert_eq!(groups[0].tracks, [3]);
        assert_eq!(groups[1].name, "Bass 2");
        assert_eq!(groups[1].tracks, [0]);
    }

    #[test]
    fn dominant_role_preserves_the_last_first_seen_role_on_a_tie() {
        let mut roles = RoleCounts::default();
        assert_eq!(roles.dominant(), None);
        for role in [
            LaneRole::Bass,
            LaneRole::Keys,
            LaneRole::Keys,
            LaneRole::Bass,
        ] {
            roles.add(role);
        }
        assert_eq!(roles.dominant(), Some(LaneRole::Keys));
        roles.add(LaneRole::Bass);
        assert_eq!(roles.dominant(), Some(LaneRole::Bass));
    }
}
