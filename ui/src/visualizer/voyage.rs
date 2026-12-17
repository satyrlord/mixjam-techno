//! A semantic tour keeps the public preset ID for tags, filters and settings.
//! The renderer caches a separate program for each adaptation. Landscape
//! variants inherit their host's calibrated camera, gate, mask and surface.
use super::*;

const FLIGHTS: [(usize, &str); 13] = [
    (93, include_str!("voyage/flight/93.glsl")),
    (1, include_str!("voyage/flight/1.glsl")),
    (98, include_str!("voyage/flight/98.glsl")),
    (70, include_str!("voyage/flight/70.glsl")),
    (63, include_str!("voyage/flight/63.glsl")),
    (62, include_str!("voyage/flight/62.glsl")),
    (2, include_str!("voyage/flight/2.glsl")),
    (95, include_str!("voyage/flight/95.glsl")),
    (4, include_str!("voyage/flight/4.glsl")),
    (99, include_str!("voyage/flight/99.glsl")),
    (61, include_str!("voyage/cosmic/61.glsl")),
    (68, include_str!("voyage/cosmic/68.glsl")),
    (97, include_str!("voyage/cosmic/97.glsl")),
];

// (effect, host, fragment)
const PLACES: [(usize, usize, &str); 13] = [
    (100, 35, include_str!("voyage/places/100.glsl")),
    (94, 28, include_str!("voyage/places/94.glsl")),
    (103, 20, include_str!("voyage/places/103.glsl")),
    (66, 30, include_str!("voyage/places/66.glsl")),
    (5, 85, include_str!("voyage/details/5.glsl")),
    (60, 19, include_str!("voyage/details/60.glsl")),
    (64, 45, include_str!("voyage/details/64.glsl")),
    (69, 79, include_str!("voyage/details/69.glsl")),
    (72, 91, include_str!("voyage/details/72.glsl")),
    (74, 33, include_str!("voyage/details/74.glsl")),
    (92, 18, include_str!("voyage/details/92.glsl")),
    (96, 89, include_str!("voyage/details/96.glsl")),
    (101, 25, include_str!("voyage/details/101.glsl")),
];

pub(in crate::visualizer) const PASSAGES: [usize; GATE_CYCLE.len() + FLIGHTS.len()] = {
    let mut ids = [0; GATE_CYCLE.len() + FLIGHTS.len()];
    let mut i = 0;
    while i < ids.len() {
        ids[i] = if i < GATE_CYCLE.len() {
            GATE_CYCLE[i]
        } else {
            FLIGHTS[i - GATE_CYCLE.len()].0
        };
        i += 1;
    }
    ids
};

pub(in crate::visualizer) const PASSAGE_MASK: u128 = scene_mask(&PASSAGES);
pub(in crate::visualizer) const DESTINATIONS: [usize; PLACES.len()] = {
    let mut ids = [0; PLACES.len()];
    let mut i = 0;
    while i < ids.len() {
        ids[i] = PLACES[i].0;
        i += 1;
    }
    ids
};

pub(in crate::visualizer) const SLOT_COUNT: usize = PRESET_COUNT + FLIGHTS.len() + PLACES.len();

pub(in crate::visualizer) fn slot(id: usize) -> usize {
    if let Some(i) = FLIGHTS.iter().position(|&(source, _)| source == id) {
        return PRESET_COUNT + i;
    }
    DESTINATIONS
        .iter()
        .position(|&source| source == id)
        .map_or(id, |i| PRESET_COUNT + FLIGHTS.len() + i)
}

pub(in crate::visualizer) fn host(id: usize) -> usize {
    PLACES
        .iter()
        .find(|&&(source, _, _)| source == id)
        .map_or(id, |&(_, host, _)| host)
}

pub(in crate::visualizer) fn preset(slot: usize) -> PartyPreset {
    let Some(offset) = slot.checked_sub(PRESET_COUNT) else {
        return PRESETS[slot];
    };
    if let Some(&(id, body)) = FLIGHTS.get(offset) {
        return PartyPreset {
            helpers: if matches!(id, 61 | 68 | 97) {
                ""
            } else {
                gate_shaders::GATE_HELPERS
            },
            body,
            ..PRESETS[id]
        };
    }
    let (id, host, _) = PLACES[offset - FLIGHTS.len()];
    PartyPreset {
        name: PRESETS[id].name,
        ..PRESETS[host]
    }
}

pub(in crate::visualizer) fn has_detail(slot: usize) -> bool {
    (PRESET_COUNT + FLIGHTS.len()..SLOT_COUNT).contains(&slot)
}

pub(super) fn fragments(slot: usize, pass: Pass) -> [&'static str; 6] {
    let mut parts = [""; 6];
    let Some(offset) = slot.checked_sub(PRESET_COUNT) else {
        return parts;
    };
    if let Some(&(id, _)) = FLIGHTS.get(offset) {
        parts[0] = if matches!(id, 61 | 68 | 97) {
            include_str!("voyage/cosmic/common.glsl")
        } else {
            include_str!("voyage/flight/common.glsl")
        };
    } else if pass != Pass::Scene {
        let (id, _, body) = PLACES[offset - FLIGHTS.len()];
        parts[0] = include_str!("voyage/soft.glsl");
        if matches!(id, 66 | 94 | 100 | 103) {
            parts[1] = include_str!("voyage/places/common.glsl");
        } else {
            parts[1] = include_str!("voyage/details/common.glsl");
            if matches!(id, 60 | 64 | 69 | 72 | 74 | 92 | 101) {
                parts[2] = three_d_shaders::HELPERS;
                parts[3] = include_str!("procedural/finish.glsl");
                parts[4] = PRESETS[id].body;
            }
        }
        parts[5] = body;
    }
    parts
}

pub(in crate::visualizer) fn travel_choices(semantic: bool, excluded: u128) -> &'static [usize] {
    if semantic && mixed_destinations(excluded) {
        &PASSAGES
    } else {
        &GATE_CYCLE
    }
}

/// A landscape treatment needs its scenery. In a single theme, retain
/// the original thematic destinations and tunnels.
pub(in crate::visualizer) fn available(id: usize, semantic: bool, excluded: u128) -> bool {
    !semantic
        || all_landscapes_excluded(excluded)
        || slot(id) == id
        || (mixed_destinations(excluded)
            && (host(id) == id || excluded & (1_u128 << host(id)) == 0))
}
