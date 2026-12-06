//! What a project must satisfy to be played, saved, or opened.
use super::{
    FILTER_RESONANCE, ImportNotice, MAX_CLIPS, MAX_KEYS, MAX_TICKS, PROJECT_SCHEMA_VERSION,
    Project, SUPPORTED_BPMS, SampleConflict, TRACK_COUNT, TRACK_MONO_BELOW, TRACK_WIDTH,
    check_pitch, sections_error, validate_import_metadata,
};
use std::collections::HashSet;

impl Project {
    pub(crate) fn validate_bpm(&self) -> Result<(), String> {
        if !SUPPORTED_BPMS.contains(&self.bpm) {
            return Err("Tempo must be 120, 125, 130, 135, 140, 160, or 180 BPM.".into());
        }
        Ok(())
    }

    pub(crate) fn validate_master_gain(&self) -> Result<(), String> {
        if !valid_mixer_gain(self.master_gain) {
            return Err("Master amplitude must be from 0 to 4.".into());
        }
        Ok(())
    }

    pub(crate) fn validate_track(&self, index: usize) -> Result<(), String> {
        let track = self
            .tracks
            .get(index)
            .ok_or("The track is outside the project.")?;
        validate_track_fields(index, track)
    }

    pub(crate) fn validate_tracks(&self) -> Result<(), String> {
        if self.tracks.len() != TRACK_COUNT {
            return Err("The project must have 64 track slots.".into());
        }
        for (index, track) in self.tracks.iter().enumerate() {
            validate_track_fields(index, track)?;
        }
        Ok(())
    }

    pub(crate) fn validate_keys(&self) -> Result<(), String> {
        let mut keys: Vec<usize> = self
            .tracks
            .iter()
            .filter(|track| track.ducker.on)
            .map(|track| track.ducker.key_track())
            .chain(self.side_keys())
            .collect();
        keys.sort_unstable();
        keys.dedup();
        if keys.len() > MAX_KEYS {
            return Err(format!(
                "The duckers, master pedals, and FX buses can use at most {MAX_KEYS} tracks \
                 as keys."
            ));
        }
        Ok(())
    }

    pub(crate) fn validate_return_lane(&self, bus: usize) -> Result<(), String> {
        let lane = self
            .return_automation
            .get(bus)
            .ok_or("The FX bus does not exist.")?;
        crate::automation::validate_return_points(lane)
            .map_err(|error| format!("FX {}: {error}", bus + 1))
    }

    pub(crate) fn validate_clip_fields(clip: &super::Clip) -> Result<(), String> {
        if clip.track >= TRACK_COUNT
            || clip.length_ticks == 0
            || clip
                .start_tick
                .checked_add(clip.length_ticks)
                .is_none_or(|end| end > MAX_TICKS)
            || !valid_gain(clip.gain)
        {
            return Err(format!(
                "Clip {} has invalid track, time, or volume data.",
                clip.id
            ));
        }
        if clip.fades.fit(clip.length_ticks) != clip.fades {
            return Err(format!("Clip {} has fades longer than the clip.", clip.id));
        }
        check_pitch(clip.pitch_cents, format_args!("Clip {} pitch", clip.id))
    }

    pub fn validate(&self) -> Result<(), String> {
        self.validate_header()?;
        self.validate_metadata()?;
        self.validate_mix()?;
        if self.clips.len() > MAX_CLIPS {
            return Err("The project has too many clips.".into());
        }
        let imported_ids = self.validate_samples()?;
        self.validate_clips(&imported_ids)?;
        self.validate_timeline()
    }

    fn validate_header(&self) -> Result<(), String> {
        if self.schema_version != PROJECT_SCHEMA_VERSION {
            return Err("This project version is not supported.".into());
        }
        if self.tracks.len() != TRACK_COUNT {
            return Err("The project must have 64 track slots.".into());
        }
        self.validate_bpm()?;
        if self.pitch_ratio != 1.0 {
            return Err("Project pitch must be 1.0.".into());
        }
        Ok(())
    }

    fn validate_metadata(&self) -> Result<(), String> {
        if self.import_notices.iter().any(invalid_import_notice) {
            return Err("The project has invalid import tempo data.".into());
        }
        if self
            .source_settings
            .iter()
            .any(|(key, value)| invalid_source_setting(key, value))
        {
            return Err("The project has invalid saved source settings.".into());
        }
        let mut library_products = HashSet::new();
        if self.libraries.iter().any(|binding| {
            binding.root.as_os_str().is_empty() || !library_products.insert(binding.product)
        }) {
            return Err("Each product needs one library binding with a nonempty root.".into());
        }
        Ok(())
    }

    fn validate_mix(&self) -> Result<(), String> {
        self.validate_master_gain()?;
        self.master.validate()?;
        self.fx.validate()?;
        for bus in 0..self.return_automation.len() {
            self.validate_return_lane(bus)?;
        }
        self.validate_tracks()?;
        self.validate_lane_groups()?;
        self.validate_keys()
    }

    fn validate_samples(&self) -> Result<HashSet<u32>, String> {
        let imported_ids = self.validate_sample_ids()?;
        self.validate_sample_conflicts(&imported_ids)?;
        Ok(imported_ids)
    }

    fn validate_sample_ids(&self) -> Result<HashSet<u32>, String> {
        let mut imported_ids = HashSet::new();
        // The open project holds the whole Sounds panel as imports, so its
        // count follows the library. The song and project readers' byte
        // limits bound what a file can declare.
        for sample in &self.imported_samples {
            validate_import_metadata(sample)?;
            if !imported_ids.insert(sample.id) {
                return Err("Imported sample IDs must be unique.".into());
            }
        }
        if self.missing_samples.len() > 100_000 {
            return Err("The project has too many missing samples.".into());
        }
        for sample in &self.missing_samples {
            sample.validate()?;
            if !imported_ids.insert(sample.id) {
                return Err("Resolved and missing sample IDs must be unique.".into());
            }
        }
        Ok(imported_ids)
    }

    fn validate_sample_conflicts(&self, imported_ids: &HashSet<u32>) -> Result<(), String> {
        if self.sample_conflicts.len() > 100_000 {
            return Err("The project has too many sample conflicts.".into());
        }
        let mut conflict_ids = HashSet::new();
        for conflict in &self.sample_conflicts {
            validate_sample_conflict(conflict, imported_ids, &mut conflict_ids)?;
        }
        Ok(())
    }

    fn validate_clips(&self, imported_ids: &HashSet<u32>) -> Result<(), String> {
        let mut ids = HashSet::new();
        for c in &self.clips {
            if c.sample_id >= crate::products::IMPORTED_ID_START
                && !imported_ids.contains(&c.sample_id)
            {
                return Err(format!("Clip {} has no imported sample reference.", c.id));
            }
            if !ids.insert(c.id) {
                return Err("Clip IDs must be unique.".into());
            }
            Self::validate_clip_fields(c)?;
        }
        Ok(())
    }

    fn validate_timeline(&self) -> Result<(), String> {
        if let Some([a, b]) = self.loop_region
            && (a >= b || b > MAX_TICKS)
        {
            return Err("The loop must be within the timeline and have a positive length.".into());
        }
        if let Some(error) = sections_error(&self.sections) {
            return Err(error);
        }
        Ok(())
    }
}

fn invalid_import_notice(notice: &ImportNotice) -> bool {
    !notice.source_bpm.is_finite()
        || notice.source_bpm <= 0.0
        || !SUPPORTED_BPMS.contains(&notice.target_bpm)
}

fn invalid_source_setting(key: &str, value: &str) -> bool {
    key.is_empty() || key.contains('\0') || value.contains('\0')
}

fn validate_sample_conflict(
    conflict: &SampleConflict,
    imported_ids: &HashSet<u32>,
    conflict_ids: &mut HashSet<u32>,
) -> Result<(), String> {
    if invalid_conflict_header(conflict)
        || invalid_conflict_paths(conflict)
        || invalid_conflict_ids(conflict, imported_ids, conflict_ids)
        || invalid_conflict_spans(conflict)
    {
        return Err("The sample conflict has invalid references, choices, or timing.".into());
    }
    Ok(())
}

fn invalid_conflict_header(conflict: &SampleConflict) -> bool {
    conflict.reference.trim().is_empty()
        || conflict.reference.len() > 65_536
        || conflict.reference.contains('\0')
        || conflict.sample_ids.is_empty()
        || conflict.sample_ids.len() > 100_000
        || !(2..=100_000).contains(&conflict.candidates.len())
        || conflict.selected >= conflict.candidates.len()
}

fn invalid_conflict_paths(conflict: &SampleConflict) -> bool {
    let mut paths = HashSet::new();
    conflict.candidates.iter().any(|path| {
        path.as_os_str().is_empty() || path.to_string_lossy().contains('\0') || !paths.insert(path)
    })
}

fn invalid_conflict_ids(
    conflict: &SampleConflict,
    imported_ids: &HashSet<u32>,
    conflict_ids: &mut HashSet<u32>,
) -> bool {
    conflict.sample_ids.iter().any(|id| {
        !conflict_ids.insert(*id)
            || (!imported_ids.contains(id) && crate::products::Product::sample_key(*id).is_none())
    })
}

fn invalid_conflict_spans(conflict: &SampleConflict) -> bool {
    let source_ids: HashSet<_> = conflict.sample_ids.iter().copied().collect();
    conflict
        .source_spans
        .iter()
        .any(|(id, ticks)| !source_ids.contains(id) || !(1..=MAX_TICKS).contains(ticks))
}

/// A clip gain, or the master gain of a schema 3 or older song.
pub(super) fn valid_gain(g: f32) -> bool {
    g.is_finite() && (0.0..=super::MAX_CLIP_GAIN).contains(&g)
}

fn validate_track_fields(index: usize, track: &super::Track) -> Result<(), String> {
    validate_track_mix(track)?;
    track
        .automation
        .validate()
        .and_then(|()| track.eq.validate())
        .and_then(|()| track.drive.validate())
        .and_then(|()| track.compressor.validate())
        .and_then(|()| track.ducker.validate(index))
        .map_err(|error| format!("Track {}: {error}", index + 1))
}

fn validate_track_mix(track: &super::Track) -> Result<(), String> {
    if !valid_mixer_gain(track.gain) {
        return Err("Track amplitude must be from 0 to 4.".into());
    }
    if !(-1.0..=1.0).contains(&track.pan) {
        return Err("Track pan must be from -1 to 1.".into());
    }
    if track.sends.iter().any(|send| !(0.0..=1.0).contains(send)) {
        return Err("Track sends must be from 0 to 1.".into());
    }
    if !TRACK_WIDTH.contains(track.width) {
        return Err("Track width must be from 0 to 200%.".into());
    }
    if !TRACK_MONO_BELOW.contains(track.mono_below_hz) {
        return Err("Track mono-below frequency must be from 20 to 300 Hz.".into());
    }
    if !FILTER_RESONANCE.contains(track.filter_resonance) {
        return Err("Track filter resonance must be from 0 to 100%.".into());
    }
    Ok(())
}

pub(crate) fn valid_mixer_gain(g: f32) -> bool {
    // Earlier tracks could reach exactly 4.0 (+12.041 dB). Retain that value
    // when reopening a song; ordinary mixer controls stop at +12 dB.
    g.is_finite() && (0.0..=4.0).contains(&g)
}

impl super::Project {
    pub(crate) fn validate_lane_groups(&self) -> Result<(), String> {
        if self.lane_groups.is_empty() {
            return Ok(());
        }
        let occupied = self.occupied_tracks();
        super::lane_groups_error(&self.lane_groups, &occupied)
    }
}
