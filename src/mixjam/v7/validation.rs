//! Check the document and mixer before the lanes, then resolve audio only
//! after every placement has passed validation.
use super::{Document, FxBus, Lane, MasterBus, PARAMETERS, PROCESSORS, Placement, Song};
use crate::mixjam::{range, relative_wave, text};
use std::collections::{HashMap, HashSet};

/// The v7 timeline has 999 bars of 32 ticks. Check it before scaling ticks.
const MAX_SOURCE_TICKS: u32 = 999 * 32;
const INVALID_MASTER: &str = "The MixJam master bus settings are invalid.";

pub(in crate::mixjam) fn validate(document: &Document) -> Result<(), String> {
    validate_header(document)?;
    validate_song(&document.song, document.lanes.len())?;
    validate_master(&document.master_bus)?;
    validate_returns(&document.fx_buses)?;
    validate_lanes(&document.lanes)
}

fn validate_header(document: &Document) -> Result<(), String> {
    if document.format_version != 7 {
        return Err("Only MixJam format version 7 is supported.".into());
    }
    if !text(&document.app_version) || !text(&document.created_at) || !text(&document.modified_at) {
        return Err("The MixJam document metadata is invalid.".into());
    }
    Ok(())
}

fn validate_song(song: &Song, lane_count: usize) -> Result<(), String> {
    if !(1..=64).contains(&lane_count)
        || !range(song.bpm, 50.0, 200.0)
        || !range(f64::from(song.master_gain), 0.0, 1.0)
    {
        return Err("The MixJam track count, tempo, or master gain is invalid.".into());
    }
    let fades = &song.clip_edge_micro_fades;
    if !range(fades.fade_in_ms, 0.0, 20.0) || !range(fades.fade_out_ms, 0.0, 20.0) {
        return Err("The MixJam clip edge fade settings are invalid.".into());
    }
    Ok(())
}

fn valid_master_layout(master: &MasterBus) -> bool {
    master.order.len() == PROCESSORS.len()
        && master.power.len() == PROCESSORS.len()
        && matches!(
            master.preset.as_deref(),
            None | Some("Cheat Sheet" | "Gentle" | "Loud" | "Bypass All")
        )
        && PROCESSORS
            .iter()
            .all(|&id| master.power.contains_key(id) && master.order.iter().any(|name| name == id))
}

fn validate_master(master: &MasterBus) -> Result<(), String> {
    if !valid_master_layout(master) || master.params.values().any(|v| !v.is_finite()) {
        return Err(INVALID_MASTER.into());
    }
    if master
        .params
        .get("gain.trim")
        .is_none_or(|v| !range(*v, -24.0, 24.0))
    {
        return Err("The MixJam master gain trim is invalid.".into());
    }
    if !master
        .params
        .iter()
        .all(|(id, &value)| valid_parameter(id, value))
    {
        return Err(INVALID_MASTER.into());
    }
    Ok(())
}

fn valid_parameter(id: &str, value: f64) -> bool {
    match id {
        "tape.ips" => value == 0.0 || value == 1.0,
        // The decimal endpoint 0.1 is not exact in f32. Check the original f64.
        "comp.att" => range(value, 0.1, 30.0),
        _ => PARAMETERS
            .iter()
            .find(|(name, _)| *name == id)
            .is_some_and(|(_, knob)| {
                let limits = knob.range();
                range(value, f64::from(limits.low), f64::from(limits.high))
            }),
    }
}

fn validate_returns(buses: &[FxBus]) -> Result<(), String> {
    if buses.len() != 4 {
        return Err("The MixJam project must contain four return buses.".into());
    }
    for (index, bus) in buses.iter().enumerate() {
        if bus.index != index
            || bus.id != format!("fx-{}", index + 1)
            || bus.name != format!("FX{}", index + 1)
            || !range(bus.return_level, 0.0, 1.0)
            || bus
                .module
                .get("type")
                .and_then(serde_json::Value::as_str)
                .is_none()
        {
            return Err("The MixJam return bus settings are invalid.".into());
        }
    }
    Ok(())
}

fn validate_lanes(lanes: &[Lane]) -> Result<(), String> {
    let mut ids = HashSet::new();
    let mut placements = Placements::default();
    for lane in lanes {
        if !text(&lane.id) || !ids.insert(lane.id.as_str()) || !valid_lane(lane) {
            return Err("The MixJam lane identity or mixer settings are invalid.".into());
        }
        for placement in &lane.placements {
            placements.check(placement)?;
        }
    }
    Ok(())
}

fn valid_lane(lane: &Lane) -> bool {
    text(&lane.name)
        && range(f64::from(lane.gain), 0.0, 1.0)
        && range(f64::from(lane.pan), -1.0, 1.0)
        && lane.sends.iter().all(|v| range(f64::from(*v), 0.0, 1.0))
        && lane.stereo_pair_id.as_deref().is_none_or(text)
}

/// Both uniqueness and the reference-to-duration mapping span all lanes.
#[derive(Default)]
struct Placements<'a> {
    ids: HashSet<&'a str>,
    durations: HashMap<String, u32>,
}

impl<'a> Placements<'a> {
    fn check(&mut self, p: &'a Placement) -> Result<(), String> {
        if self.ids.len() >= crate::engine::MAX_CLIPS {
            return Err("The MixJam project exceeds the 1,000,000-clip limit.".into());
        }
        if !text(&p.id)
            || !self.ids.insert(&p.id)
            || !text(&p.sample_name)
            || !relative_wave(&p.sample_ref)
            || !valid_timing(p)
        {
            return Err(
                "A MixJam placement has invalid identity, WAV path, timing, or metadata.".into(),
            );
        }
        if self
            .durations
            .insert(p.sample_ref.to_lowercase(), p.duration_ticks)
            .is_some_and(|old| old != p.duration_ticks)
        {
            return Err("MixJam placements for one WAV must use the same source span.".into());
        }
        Ok(())
    }
}

fn valid_timing(p: &Placement) -> bool {
    let positive = |value: f64| value.is_finite() && value > 0.0;
    p.duration_ticks > 0
        && p.start_tick
            .checked_add(p.duration_ticks)
            .is_some_and(|end| end <= MAX_SOURCE_TICKS)
        && p.native_bpm.is_none_or(positive)
        && p.duration_seconds.is_none_or(positive)
        && p.slot.is_none_or(|slot| slot <= 8)
}
