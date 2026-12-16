//! The preserved MixJam JSON v7 format: its records, the validation of a
//! file before any audio is resolved, and the conversion into a project.

mod validation;
pub(super) use validation::validate;

use super::ReferenceResolver;
use crate::{
    engine::{Clip, Project, Track, normalize_import},
    library::Library,
    master::{Knob, MasterChain, PedalKind},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

pub(super) const PROCESSORS: [&str; 10] = [
    "clip", "tube", "subeq", "comp", "max", "addeq", "tape", "width", "mbc", "lim",
];

/// The pedal of each MixJam master processor, in `PROCESSORS` order.
const PEDALS: [PedalKind; 10] = [
    PedalKind::SoftClip,
    PedalKind::Tube,
    PedalKind::TrimEq,
    PedalKind::BusCompressor,
    PedalKind::Maximizer,
    PedalKind::LiftEq,
    PedalKind::Tape,
    PedalKind::Imaging,
    PedalKind::Multiband,
    PedalKind::Limiter,
];

/// The knob of each MixJam master parameter. `tape.ips`, the tape speed
/// switch, is read on its own.
const PARAMETERS: [(&str, Knob); 23] = [
    ("gain.trim", Knob::Trim),
    ("clip.amount", Knob::SoftClipAmount),
    ("clip.ceil", Knob::SoftClipCeiling),
    ("tube.drive", Knob::TubeDrive),
    ("tube.mix", Knob::TubeMix),
    ("subeq.hp", Knob::TrimEqHighPass),
    ("subeq.mud", Knob::TrimEqMud),
    ("subeq.harsh", Knob::TrimEqHarsh),
    ("comp.thr", Knob::CompressorThreshold),
    ("comp.ratio", Knob::CompressorRatio),
    ("comp.att", Knob::CompressorAttack),
    ("comp.rel", Knob::CompressorRelease),
    ("max.boost", Knob::MaximizerBoost),
    ("addeq.low", Knob::LiftLow),
    ("addeq.air", Knob::LiftAir),
    ("tape.drive", Knob::TapeDrive),
    ("width.width", Knob::ImagingWidth),
    ("width.mono", Knob::ImagingMonoBelow),
    ("mbc.lo", Knob::MultibandLow),
    ("mbc.mid", Knob::MultibandMid),
    ("mbc.hi", Knob::MultibandHigh),
    ("lim.gain", Knob::LimiterGain),
    ("lim.ceil", Knob::LimiterCeiling),
];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Document {
    format_version: u32,
    app_version: String,
    created_at: String,
    modified_at: String,
    song: Song,
    lanes: Vec<Lane>,
    fx_buses: Vec<FxBus>,
    master_bus: MasterBus,
    #[serde(default)]
    generator: Option<Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Song {
    bpm: f64,
    master_gain: f32,
    clip_edge_micro_fades: Fades,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Fades {
    enabled: bool,
    fade_in_ms: f64,
    fade_out_ms: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Lane {
    id: String,
    name: String,
    gain: f32,
    muted: bool,
    solo: bool,
    pan: f32,
    #[serde(default)]
    stereo_pair_id: Option<String>,
    sends: [f32; 4],
    placements: Vec<Placement>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Placement {
    id: String,
    sample_ref: String,
    sample_name: String,
    #[serde(rename = "nativeBPM")]
    native_bpm: Option<f64>,
    start_tick: u32,
    duration_ticks: u32,
    duration_seconds: Option<f64>,
    slot: Option<u8>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct FxBus {
    id: String,
    index: usize,
    name: String,
    module: Value,
    powered: bool,
    return_level: f64,
    limiter_enabled: bool,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct MasterBus {
    order: Vec<String>,
    power: HashMap<String, bool>,
    params: HashMap<String, f64>,
    preset: Option<String>,
}

/// The master pedalboard for a validated MixJam master bus: the Booster pedals
/// off at the front, then the mastering pedals in the bus's order with its
/// switches and settings, except that the limiter always comes last. A
/// parameter the file leaves out keeps its default.
fn master_from_bus(bus: &MasterBus) -> MasterChain {
    let mut chain = MasterChain::default();
    apply_bus_switches(bus, &mut chain);
    for (id, knob) in PARAMETERS {
        if let Some(value) = bus.params.get(id) {
            knob.set(&mut chain, *value as f32);
        }
    }
    if let Some(ips) = bus.params.get("tape.ips") {
        chain.tape.speed = if *ips == 0.0 { 15 } else { 30 };
    }
    if !bus.power.get("lim").copied().unwrap_or(false) {
        chain.limiter.gain = 0.0;
    }
    chain
}

fn apply_bus_switches(bus: &MasterBus, chain: &mut MasterChain) {
    let pedal = |id: &str| PROCESSORS.iter().position(|p| *p == id).map(|i| PEDALS[i]);
    let movable = bus
        .order
        .iter()
        .filter_map(|id| pedal(id))
        .filter(|kind| kind.movable());
    for (slot, kind) in chain.order[3..12].iter_mut().zip(movable) {
        *slot = kind;
    }
    for (id, on) in &bus.power {
        if let Some(kind) = pedal(id) {
            chain.set_on(kind, *on);
        }
    }
}

/// The FX buses for validated MixJam return buses. A module of a type this
/// application does not have imports as an empty slot.
fn fx_from_buses(buses: &[FxBus]) -> Result<crate::fx::FxBuses, String> {
    let mut fx = crate::fx::FxBuses::default();
    for (slot, bus) in fx.buses.iter_mut().zip(buses) {
        *slot = crate::fx::FxBus {
            module: import_return_module(bus.module.clone())?,
            powered: bus.powered,
            return_level: bus.return_level as f32,
            limiter: bus.limiter_enabled,
        };
    }
    fx.validate()?;
    Ok(fx)
}

fn import_return_module(mut module: Value) -> Result<crate::fx::Module, String> {
    let Some(fields) = module.as_object_mut() else {
        return Ok(crate::fx::Module::Empty);
    };
    if !matches!(
        fields.get("type").and_then(Value::as_str),
        Some("empty" | "echoform-delay" | "aetherform-reverb")
    ) {
        return Ok(crate::fx::Module::Empty);
    }
    fields.remove("id");
    crate::fx::migration::migrate_earlier_module(fields, 7)?;
    serde_json::from_value(module)
        .map_err(|error| format!("A MixJam return module is invalid: {error}"))
}

pub(super) fn convert(
    document: Document,
    path: &Path,
    library: &Library,
) -> Result<Project, String> {
    validate(&document)?;
    let fx = fx_from_buses(&document.fx_buses)?;
    let mut project = Project {
        title: path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        bpm: document.song.bpm,
        master_gain: document.song.master_gain,
        master: master_from_bus(&document.master_bus),
        fx,
        ..Project::default()
    };
    project.source_notices.push(
        "Imported MixJam v7 arrangement. The master bus plays through this application's \
         mastering pedals with its saved order, switches, and settings; they are new designs, so \
         the sound can differ. The return buses and lane sends play through this application's \
         Echoform Delay and Aetherform Reverb, new designs with the same controls; another module \
         type imports as an empty slot. Clip edge fades are not rendered. Saved source controls \
         remain in the next notice. A soloed lane imports unmuted, because MixJam plays a soloed \
         lane even when it is muted; later lane triggers cut earlier clips."
            .into(),
    );
    project.source_notices.push(format!(
        "MixJam v7 source controls: {}",
        serde_json::json!({
            "appVersion":document.app_version, "createdAt":document.created_at,
            "modifiedAt":document.modified_at,
            "masterBus":document.master_bus, "fxBuses":document.fx_buses,
            "clipEdgeMicroFades":document.song.clip_edge_micro_fades,
            "generator":document.generator,
            "lanes":document.lanes.iter().map(|lane| serde_json::json!({
                "id":lane.id,"name":lane.name,
                "muted":lane.muted,"solo":lane.solo,"stereoPairId":lane.stereo_pair_id,
                "sends":lane.sends,"placements":lane.placements})).collect::<Vec<_>>()
        })
    ));
    let mut references = ReferenceResolver::new(library);
    let mut imported_paths: HashMap<(String, u32), u32> = HashMap::new();
    for (track, mut lane) in document.lanes.into_iter().enumerate() {
        project.tracks[track] = Track {
            gain: lane.gain,
            polarity_inverted: false,
            pan: lane.pan,
            muted: lane.muted && !lane.solo,
            solo: lane.solo,
            sends: lane.sends,
            ..Track::default()
        };
        // The format reader sorts equal-time placements by ID. MixJam gives the
        // last trigger at each start tick precedence and cuts the previous voice.
        lane.placements
            .sort_by(|a, b| a.start_tick.cmp(&b.start_tick).then(a.id.cmp(&b.id)));
        for (index, placement) in lane.placements.iter().enumerate() {
            let candidates = references.resolve_candidates(&placement.sample_ref);
            let resolved = candidates
                .as_ref()
                .map(|paths| paths[0].clone())
                .map_err(Clone::clone);
            let source = resolved
                .as_ref()
                .cloned()
                .unwrap_or_else(|_| PathBuf::from(&placement.sample_ref));
            let key = (
                placement.sample_ref.to_lowercase(),
                placement.duration_ticks,
            );
            let sample_id = if let Some(id) = imported_paths.get(&key) {
                *id
            } else {
                // Only the duration is needed here; the renderer decodes the audio.
                let wave =
                    resolved.and_then(|source| crate::audio::visit_wav_samples(&source, |_, _| {}));
                let tempo = match &wave {
                    Ok((spec, frames)) if *frames > 0 => {
                        f64::from(placement.duration_ticks) * 240.0
                            / 32.0
                            / (f64::from(*frames) / f64::from(spec.sample_rate))
                    }
                    _ => placement
                        .duration_seconds
                        .map(|seconds| f64::from(placement.duration_ticks) * 240.0 / 32.0 / seconds)
                        .unwrap_or_else(|| placement.native_bpm.unwrap_or(document.song.bpm)),
                };
                // A second reference may give the same WAV a different span.
                // Imported project identities must keep those rates independent.
                let id = project.next_import_id()?;
                let imported = crate::engine::ImportedSample {
                    id,
                    name: placement.sample_name.trim().to_string(),
                    group_name: "MixJam".into(),
                    path: source.clone(),
                    source_bpm: tempo,
                    source_sample_rate: wave.as_ref().ok().map(|(spec, _)| spec.sample_rate),
                    origin: None,
                };
                crate::engine::validate_import_metadata(&imported)?;
                match wave {
                    Ok((_, frames)) if frames > 0 => project.imported_samples.push(imported),
                    result => {
                        let reason = result
                            .err()
                            .unwrap_or_else(|| "The source WAV has no audio frames.".into());
                        let mut missing = crate::engine::MissingSample::external(
                            &imported,
                            placement.duration_ticks * 8,
                            reason,
                        );
                        missing.length_inferred = false;
                        missing
                            .metadata
                            .insert("Playback timing policy".into(), "mixjam-span".into());
                        missing.metadata.insert(
                            "MixJam source reference".into(),
                            placement.sample_ref.clone(),
                        );
                        missing.metadata.insert(
                            "MixJam source metadata".into(),
                            serde_json::to_string(placement).map_err(|error| error.to_string())?,
                        );
                        project.missing_samples.push(missing);
                    }
                }
                imported_paths.insert(key, id);
                id
            };
            if let Ok(candidates) = candidates
                && candidates.len() > 1
            {
                crate::library::record_wav_conflict(
                    &mut project,
                    &placement.sample_ref,
                    sample_id,
                    candidates,
                );
                if let Some(conflict) = project
                    .sample_conflicts
                    .iter_mut()
                    .find(|conflict| conflict.sample_ids.contains(&sample_id))
                {
                    conflict
                        .source_spans
                        .insert(sample_id, placement.duration_ticks * 8);
                }
            }
            let length = lane
                .placements
                .get(index + 1)
                .map_or(placement.duration_ticks, |next| {
                    placement
                        .duration_ticks
                        .min(next.start_tick - placement.start_tick)
                });
            if length == 0 {
                continue;
            }
            project.clips.push(Clip {
                id: project.clips.len() as u64 + 1,
                sample_id,
                track,
                start_tick: placement.start_tick * 8,
                length_ticks: length * 8,
                offset_frames: 0,
                gain: 1.0,
                fades: Default::default(),
                pitch_cents: 0,
                reverse: false,
            });
        }
    }
    normalize_import(project)
}
