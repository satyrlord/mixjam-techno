//! Opening a saved document: version checks and the conversion into a project.

use super::{
    FORMAT_VERSION,
    migration::{Booster, PEAK2_KEYS, Saved, current_booster_keys, threshold_without_master_gain},
    model::{
        Document, Lane, Placement, Reference, SavedLaneGroup, point_arrays_have_objects,
        saved_buses,
    },
};
use crate::{
    automation::{Automation, FilterSlope},
    compressor::Compressor,
    engine::{
        Clip, ImportNotice, ImportedSample, LaneGroup, MissingReference, MissingSample,
        PROJECT_SCHEMA_VERSION, Project, SampleConflict, Section, TRACK_COUNT, TRACK_MONO_BELOW,
        TRACK_WIDTH, Track,
    },
    eq::ChannelEq,
    fx::{BUSES, FxBuses},
    master::MasterChain,
    mixjam::text,
};

pub(in crate::mixjam) fn parse(bytes: &[u8]) -> Result<Project, String> {
    serde_json::from_slice::<Document>(bytes)
        .map_err(|e| format!("Cannot read the MixJam song: {e}"))?
        .into_project()
}

fn has_v28_master_keys(master: &serde_json::Value) -> bool {
    let comp_has = master.get("busCompressor").is_some_and(|c| {
        ["scHpfHz", "mix", "makeupDb"]
            .into_iter()
            .any(|k| c.get(k).is_some())
    });
    let lim_has = master
        .get("limiter")
        .is_some_and(|l| l.get("style").is_some());
    comp_has || lim_has
}

fn check_master_record(version: u32, master: Option<&Saved<MasterChain>>) -> Result<(), String> {
    let Some(master) = master.filter(|_| version >= 11) else {
        return Ok(());
    };
    let json = master.json();
    let fields = json
        .as_object()
        .ok_or("The master pedalboard must be a JSON object.")?;
    // Serde accepts positional arrays for structs, which can hide newer
    // fields from the checks of named keys.
    if fields.iter().any(|(name, value)| {
        !matches!(name.as_str(), "bypass" | "trim" | "order") && !value.is_object()
    }) {
        return Err("The master pedals must be JSON objects.".into());
    }
    if version < 28 && has_v28_master_keys(&json) {
        return Err(format!(
            "Version {version} songs cannot contain v28 master parameters."
        ));
    }
    Ok(())
}

fn read_lane_eq(version: u32, saved: Option<Saved<ChannelEq>>) -> Result<ChannelEq, String> {
    let Some(saved) = saved else {
        return Ok(ChannelEq::default());
    };
    let json = saved.json();
    let eq = json
        .as_object()
        .ok_or("The channel EQ must be a JSON object.")?;
    if version < 18 && PEAK2_KEYS.iter().any(|key| eq.contains_key(*key)) {
        return Err(format!(
            "Version {version} lanes cannot contain eq peak2Hz, peak2Db, or peak2Q."
        ));
    }
    if version < 29 && eq.contains_key("cutSlope") {
        return Err(format!(
            "Version {version} lanes cannot contain eq cutSlope."
        ));
    }
    saved
        .settings()
        .map_err(|error| format!("The channel EQ is invalid: {error}"))
}

fn read_lane_compressor(
    version: u32,
    saved: Option<Saved<Compressor>>,
) -> Result<Compressor, String> {
    let Some(saved) = saved else {
        return Ok(Compressor::default());
    };
    let json = saved.json();
    let compressor = json
        .as_object()
        .ok_or("The compressor must be a JSON object.")?;
    if version < 29 && compressor.contains_key("scHpfHz") {
        return Err(format!(
            "Version {version} lanes cannot contain compressor scHpfHz."
        ));
    }
    saved
        .settings()
        .map_err(|error| format!("The compressor is invalid: {error}"))
}

impl Document {
    pub(super) fn into_project(self) -> Result<Project, String> {
        self.validate_document_header()?;
        let version = self.format_version;
        let master = read_master_board(version, self.master)?;
        let (fx, return_automation) = read_fx_buses(version, self.fx_buses)?;
        let (tracks, mut clips) = read_lanes(version, self.song.master_gain, self.lanes)?;
        let lane_groups = read_lane_groups(version, self.song.lane_groups)?;
        // Lanes group the placements. Identity order restores one arrangement
        // order for every lane layout, which is also the order of an import.
        clips.sort_by_key(|clip| clip.id);
        let project = Project {
            schema_version: PROJECT_SCHEMA_VERSION,
            title: self.song.title,
            author: self.song.author,
            bpm: self.song.bpm,
            master_gain: self.song.master_gain,
            pitch_ratio: 1.0,
            tracks,
            clips,
            loop_region: self.song.loop_region,
            sections: self
                .song
                .sections
                .unwrap_or_default()
                .into_iter()
                .map(|section| Section {
                    start_tick: section.start_tick,
                    name: section.name,
                })
                .collect(),
            lane_groups,
            imported_samples: convert_imported_samples(self.samples),
            missing_samples: convert_missing_samples(self.missing_samples),
            sample_conflicts: convert_conflicts(self.sample_conflicts),
            import_notices: convert_notices(self.import_notices),
            source_notices: self.source_notices,
            source_settings: self.source_settings,
            libraries: self.libraries,
            master,
            fx,
            return_automation,
        };
        finish_import(project)
    }

    fn validate_document_header(&self) -> Result<(), String> {
        if !(8..=FORMAT_VERSION).contains(&self.format_version) {
            return Err("This MixJam format version is not supported.".into());
        }
        if !text(&self.app_version) || !text(&self.created_at) || !text(&self.modified_at) {
            return Err("The MixJam document metadata is invalid.".into());
        }
        if self.lanes.len() != TRACK_COUNT {
            return Err("The MixJam song must have 64 lanes.".into());
        }
        self.validate_v8_master_gain()?;
        if self.format_version < 19 && self.song.sections.is_some() {
            return Err(format!(
                "Version {} songs cannot contain sections.",
                self.format_version
            ));
        }
        reject_pre_v17_keys(
            self.format_version,
            self.master.as_ref(),
            self.fx_buses.as_ref(),
        )
    }

    fn validate_v8_master_gain(&self) -> Result<(), String> {
        if self.format_version == 8
            && (!self.song.master_gain.is_finite() || !(0.0..=2.0).contains(&self.song.master_gain))
        {
            return Err("Legacy master amplitude must be from 0 to 2.".into());
        }
        Ok(())
    }
}

fn reject_pre_v17_keys(
    version: u32,
    master: Option<&Saved<MasterChain>>,
    fx_buses: Option<&Saved<super::model::SongBuses>>,
) -> Result<(), String> {
    if version >= 17 {
        return Ok(());
    }
    let master_key = master.is_some_and(master_has_key);
    let fx_key = fx_buses.is_some_and(fx_has_duck_key);
    if master_key || fx_key {
        return Err(format!(
            "Version {version} songs cannot contain key or duckKey."
        ));
    }
    Ok(())
}

fn master_has_key(master: &Saved<MasterChain>) -> bool {
    let json = master.json();
    [
        "ejayCompressor",
        "boosterCompressor",
        "busCompressor",
        "multiband",
        "limiter",
    ]
    .into_iter()
    .any(|name| {
        json.get(name)
            .is_some_and(|pedal| pedal.get("key").is_some())
    })
}

fn fx_has_duck_key(buses: &Saved<super::model::SongBuses>) -> bool {
    buses.json().as_array().is_some_and(|items| {
        items
            .iter()
            .any(|bus| bus.get("module").and_then(|m| m.get("duckKey")).is_some())
    })
}

fn read_master_board(
    version: u32,
    master: Option<Saved<MasterChain>>,
) -> Result<MasterChain, String> {
    check_master_record(version, master.as_ref())?;
    let board = match (version, master) {
        (11.., Some(saved)) => decode_saved_master(version, saved)?,
        (11.., None) => return Err(format!("Version {version} songs require master.")),
        (_, None) => MasterChain::default(),
        (_, Some(_)) => return Err(format!("Version {version} songs cannot contain master.")),
    };
    if version < 15 && board.bypass {
        return Err(format!(
            "Version {version} songs cannot contain master bypass."
        ));
    }
    Ok(board)
}

fn finish_import(mut project: Project) -> Result<Project, String> {
    project.migrate_master_limiter()?;
    project.validate()?;
    Ok(project)
}

fn decode_saved_master(version: u32, saved: Saved<MasterChain>) -> Result<MasterChain, String> {
    if version >= 16 {
        saved
            .settings()
            .map_err(|error| format!("The master pedalboard is invalid: {error}"))
    } else {
        decode_legacy_master(version, saved)
    }
}

fn decode_legacy_master(version: u32, saved: Saved<MasterChain>) -> Result<MasterChain, String> {
    let invalid = |error: serde_json::Error| format!("The master pedalboard is invalid: {error}");
    let migrated = current_booster_keys(saved.migration_json()?, version)?;
    if version == 11 {
        serde_json::from_value::<Booster>(migrated)
            .map_err(invalid)
            .map(Booster::into_board)
    } else {
        serde_json::from_value(migrated).map_err(invalid)
    }
}

fn read_fx_buses(
    version: u32,
    buses: Option<Saved<super::model::SongBuses>>,
) -> Result<(FxBuses, [Vec<crate::automation::Point>; BUSES]), String> {
    match (version, buses) {
        (13.., Some(saved)) => saved_buses(&saved, version),
        (13.., None) => Err(format!("Version {version} songs require fxBuses.")),
        (_, None) => Ok(Default::default()),
        (_, Some(_)) => Err(format!("Version {version} songs cannot contain fxBuses.")),
    }
}

fn read_lanes(
    version: u32,
    master_gain: f32,
    lanes: Vec<Lane>,
) -> Result<(Vec<Track>, Vec<Clip>), String> {
    let mut tracks = Vec::with_capacity(TRACK_COUNT);
    let mut clips = Vec::new();
    for (track, lane) in lanes.into_iter().enumerate() {
        let (settings, lane_clips) = read_single_lane(version, master_gain, track, lane)?;
        tracks.push(settings);
        clips.extend(lane_clips);
    }
    Ok((tracks, clips))
}

fn read_single_lane(
    version: u32,
    master_gain: f32,
    track: usize,
    lane: Lane,
) -> Result<(Track, Vec<Clip>), String> {
    let sends = read_lane_sends(version, lane.sends)?;
    check_lane_version_keys(version, &lane)?;
    let has_ducker = lane.ducker.is_some();
    let automation = read_lane_automation(version, lane.automation)?;
    let compressor = read_lane_compressor(version, lane.compressor)?;
    let eq = read_lane_eq(version, lane.eq)?;
    let placements = lane.placements;
    let switches = (lane.gain, lane.polarity_inverted, lane.muted, lane.solo);
    let mut settings = Track {
        gain: lane.gain,
        polarity_inverted: lane.polarity_inverted.unwrap_or(false),
        pan: lane.pan,
        left_enabled: lane.left_enabled,
        right_enabled: lane.right_enabled,
        muted: lane.muted.unwrap_or(false),
        solo: lane.solo.unwrap_or(false),
        sends,
        automation,
        eq,
        drive: lane.drive.unwrap_or_default(),
        compressor,
        width: lane.width.unwrap_or(TRACK_WIDTH.default),
        mono_below_hz: lane.mono_below_hz.unwrap_or(TRACK_MONO_BELOW.default),
        filter_resonance: lane.filter_resonance.unwrap_or(0.0),
        filter_slope: lane.filter_slope.unwrap_or(FilterSlope::Slope12),
        ducker: lane.ducker.unwrap_or_default(),
    };
    adjust_migrated_ducker(version, master_gain, has_ducker, &mut settings);
    validate_lane_switches(version, switches, &mut settings)?;
    let clips = read_lane_placements(version, track, placements)?;
    Ok((settings, clips))
}

fn adjust_migrated_ducker(version: u32, master_gain: f32, has_ducker: bool, settings: &mut Track) {
    if version < 18 && has_ducker {
        settings.ducker.threshold =
            threshold_without_master_gain(settings.ducker.threshold, master_gain);
    }
}

fn read_lane_sends(version: u32, sends: Option<[f32; BUSES]>) -> Result<[f32; BUSES], String> {
    match (version, sends) {
        (13.., Some(sends)) => Ok(sends),
        (13.., None) => Err(format!("Version {version} lanes require sends.")),
        (_, None) => Ok([0.0; BUSES]),
        (_, Some(_)) => Err(format!("Version {version} lanes cannot contain sends.")),
    }
}

fn check_lane_version_keys(version: u32, lane: &Lane) -> Result<(), String> {
    let checks = [
        (14, lane.automation.is_some(), "automation"),
        (15, lane.eq.is_some(), "eq"),
        (17, lane.ducker.is_some(), "ducker"),
        (
            18,
            lane.compressor.is_some() || lane.width.is_some(),
            "compressor or width",
        ),
        (22, lane.drive.is_some(), "drive"),
        (
            29,
            lane.mono_below_hz.is_some()
                || lane.filter_resonance.is_some()
                || lane.filter_slope.is_some(),
            "v29 channel strip keys",
        ),
    ];
    for (min_ver, present, label) in checks {
        if version < min_ver && present {
            return Err(format!("Version {version} lanes cannot contain {label}."));
        }
    }
    Ok(())
}

fn read_lane_automation(
    version: u32,
    saved: Option<Saved<Automation>>,
) -> Result<Automation, String> {
    let Some(automation) = saved else {
        return Ok(Automation::default());
    };
    let json = automation.json();
    let record = json
        .as_object()
        .ok_or("The automation must be a JSON object.")?;
    check_automation_version_keys(version, record)?;
    let lanes_are_objects = [
        "volume",
        "filter",
        "pan",
        "repeat",
        "repeatGate",
        "pitch",
        "compression",
    ]
    .iter()
    .filter_map(|key| record.get(*key))
    .all(point_arrays_have_objects);
    let sends_are_objects = record
        .get("sends")
        .and_then(serde_json::Value::as_array)
        .is_none_or(|sends| sends.iter().all(point_arrays_have_objects));
    if !lanes_are_objects || !sends_are_objects {
        return Err("The automation points must be JSON objects.".into());
    }
    automation
        .settings()
        .map_err(|error| format!("The automation is invalid: {error}"))
}

fn check_automation_version_keys(
    version: u32,
    record: &serde_json::Map<String, serde_json::Value>,
) -> Result<(), String> {
    let gates = [
        (20, "pan", "pan"),
        (21, "repeat", "repeat"),
        (23, "repeatGate", "repeat gate"),
        (24, "pitch", "pitch"),
        (26, "compression", "compression"),
    ];
    for (min_ver, key, label) in gates {
        if version < min_ver && record.contains_key(key) {
            return Err(format!(
                "Version {version} lanes cannot contain {label} automation."
            ));
        }
    }
    Ok(())
}

fn validate_lane_switches(
    version: u32,
    switches: (f32, Option<bool>, Option<bool>, Option<bool>),
    settings: &mut Track,
) -> Result<(), String> {
    let (gain, polarity_inverted, muted, solo) = switches;
    validate_lane_polarity(version, gain, polarity_inverted, settings)?;
    validate_lane_mute_solo(version, muted, solo)
}

fn validate_lane_polarity(
    version: u32,
    gain: f32,
    polarity_inverted: Option<bool>,
    settings: &mut Track,
) -> Result<(), String> {
    if version == 8 {
        if polarity_inverted.is_some() {
            return Err("Version 8 lanes cannot contain polarityInverted.".into());
        }
        if !gain.is_finite() || !(-2.0..=4.0).contains(&gain) {
            return Err("Legacy track gain must be from -2 to 4.".into());
        }
        settings.set_legacy_gain(gain);
    } else if polarity_inverted.is_none() {
        return Err(format!("Version {version} lanes require polarityInverted."));
    }
    Ok(())
}

fn validate_lane_mute_solo(
    version: u32,
    muted: Option<bool>,
    solo: Option<bool>,
) -> Result<(), String> {
    if version < 10 {
        if muted.is_some() || solo.is_some() {
            return Err(format!(
                "Version {version} lanes cannot contain muted or solo."
            ));
        }
    } else if muted.is_none() || solo.is_none() {
        return Err(format!("Version {version} lanes require muted and solo."));
    }
    Ok(())
}

fn read_lane_placements(
    version: u32,
    track: usize,
    placements: Vec<Placement>,
) -> Result<Vec<Clip>, String> {
    let mut clips = Vec::with_capacity(placements.len());
    for placement in placements {
        if version < 14 && (placement.fades.is_some() || placement.pitch_cents.is_some()) {
            return Err(format!(
                "Version {version} placements cannot contain fades or pitchCents."
            ));
        }
        if version < 23 && placement.reverse.is_some() {
            return Err(format!(
                "Version {version} placements cannot contain reverse."
            ));
        }
        clips.push(Clip {
            id: placement.id,
            sample_id: placement.sample_id,
            track,
            start_tick: placement.start_tick,
            length_ticks: placement.duration_ticks,
            offset_frames: placement.offset_frames,
            gain: placement.gain,
            fades: placement.fades.unwrap_or_default(),
            pitch_cents: placement.pitch_cents.unwrap_or(0),
            reverse: placement.reverse.unwrap_or(false),
        });
    }
    Ok(clips)
}

fn read_lane_groups(
    version: u32,
    saved: Option<Vec<SavedLaneGroup>>,
) -> Result<Vec<LaneGroup>, String> {
    if version < 30 && saved.is_some() {
        return Err(format!(
            "Version {version} songs cannot contain laneGroups."
        ));
    }
    let Some(groups) = saved else {
        return Ok(Vec::new());
    };
    groups.into_iter().map(convert_saved_lane_group).collect()
}

fn convert_saved_lane_group(saved: SavedLaneGroup) -> Result<LaneGroup, String> {
    let mut tracks = Vec::with_capacity(saved.tracks.len());
    for number in saved.tracks {
        if !(1..=TRACK_COUNT).contains(&number) {
            return Err(format!(
                "Lane group `{}` track {number} must be from 1 to {TRACK_COUNT}.",
                saved.name.trim()
            ));
        }
        tracks.push(number - 1);
    }
    Ok(LaneGroup {
        name: saved.name,
        role: saved.role,
        tracks,
        gain: saved.gain.unwrap_or(1.0),
        muted: saved.muted.unwrap_or(false),
        solo: saved.solo.unwrap_or(false),
        collapsed: saved.collapsed.unwrap_or(false),
    })
}

fn convert_imported_samples(samples: Vec<super::model::Sample>) -> crate::engine::ImportedSamples {
    samples
        .into_iter()
        .map(|sample| ImportedSample {
            id: sample.id,
            name: sample.name,
            group_name: sample.group_name,
            path: sample.path,
            source_bpm: sample.source_bpm,
            source_sample_rate: sample.source_sample_rate,
            origin: sample.origin,
        })
        .collect::<Vec<_>>()
        .into()
}

fn convert_missing_samples(samples: Vec<super::model::Missing>) -> Vec<MissingSample> {
    samples
        .into_iter()
        .map(|sample| MissingSample {
            id: sample.id,
            name: sample.name,
            source_bpm: sample.source_bpm,
            sample_rate: sample.sample_rate,
            nominal_ticks: sample.nominal_ticks,
            length_inferred: sample.length_inferred,
            reference: match sample.reference {
                Reference::Native { product, native_id } => {
                    MissingReference::Native { product, native_id }
                }
                Reference::External { path, origin } => MissingReference::External { path, origin },
                Reference::Generated {
                    product,
                    kind,
                    data,
                } => MissingReference::Generated {
                    product,
                    kind,
                    data,
                },
            },
            reason: sample.reason,
            metadata: sample.metadata,
        })
        .collect()
}

fn convert_conflicts(conflicts: Vec<super::model::Conflict>) -> Vec<SampleConflict> {
    conflicts
        .into_iter()
        .map(|conflict| SampleConflict {
            reference: conflict.reference,
            sample_ids: conflict.sample_ids,
            candidates: conflict.candidates,
            selected: conflict.selected,
            confirmed: conflict.confirmed,
            source_spans: conflict.source_spans,
        })
        .collect()
}

fn convert_notices(notices: Vec<super::model::Notice>) -> Vec<ImportNotice> {
    notices
        .into_iter()
        .map(|notice| ImportNotice {
            source_bpm: notice.source_bpm,
            target_bpm: notice.target_bpm,
        })
        .collect()
}
