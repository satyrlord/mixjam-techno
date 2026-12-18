//! A directed tour of the pure shaders. Each scene gets a full hold.

use super::super::semantic::Direction;
use super::*;

// The director scores 17 motion families. Additional scenes and passages
// share the score of the closest trained tunnel.
const COMPANIONS: &[(usize, usize)] = &[
    (1, 56),   // Mandala Engine / Kaleidoscope
    (2, 59),   // Ink Flow / Night Rift
    (4, 65),   // Harmonograph / Reverberation
    (5, 55),   // Faceted Crystal / Tesseract
    (60, 13),  // Cymatic Seal / Quantum Aperture
    (61, 54),  // Pulsar / Starlight Rush
    (62, 73),  // Chronoshatter / Crossed Volumetric Lasers
    (63, 10),  // Flux Gyroscope / Stargate Wormhole
    (64, 3),   // Mercurial Knot / Celestial Vortex
    (66, 0),   // Solar Eclipse / Event Horizon
    (68, 58),  // Kilonova / Ball Lightning
    (69, 12),  // Fire Prism / Chromatic Slipstream
    (70, 11),  // Vital Helix / Astral Conduit
    (72, 67),  // Chladni Plate / Starbirth Nebula
    (74, 57),  // Mercury Singularity / Singularity
    (92, 3),   // Tidal Silk / Celestial Vortex
    (93, 10),  // Orbital Dial / Stargate Wormhole
    (94, 59),  // Blue Shoal / Night Rift
    (95, 71),  // Violet Smoke / Volumetric Thunderclouds
    (96, 13),  // Iris Reflex / Quantum Aperture
    (97, 75),  // Solar Arc / Supernova Light Echo
    (98, 65),  // Afterglow / Reverberation
    (99, 57),  // Countercurrent / Singularity
    (100, 12), // Ember Passage / Chromatic Slipstream
    (101, 56), // Rose Window / Kaleidoscope
    (102, 3),  // Water Dragon / Celestial Vortex
    (103, 54), // Sun Flock / Starlight Rush
    (104, 11), // Jade Cyclone / Astral Conduit
];

fn motion_family(id: usize) -> usize {
    COMPANIONS
        .iter()
        .find(|&&(scene, _)| scene == id)
        .map_or(id, |&(_, gate)| gate)
}

pub(super) fn score(direction: &Direction, id: usize) -> Option<(f32, bool)> {
    let family = motion_family(id);
    let index = GATE_CYCLE.iter().position(|&gate| gate == family)?;
    Some((*direction.gate_scores.get(index)?, id == family))
}

pub(super) fn choose(
    direction: Option<Direction>,
    affinities: [f32; ABSTRACT_3D_CYCLE.len()],
    excluded: u128,
    seen: u128,
    current: Option<usize>,
) -> Option<usize> {
    let blocked = excluded | seen | current.map_or(0, |id| 1_u128 << id);
    let best = direction.and_then(|prediction| {
        ABSTRACT_3D_CYCLE
            .into_iter()
            .zip(affinities)
            .filter(|&(id, _)| !is_excluded(blocked, id))
            .filter_map(|(id, affinity)| {
                let (motion, trained) = score(&prediction, id)?;
                Some((id, (motion + affinity, trained)))
            })
            // Prefer a trained scene over its companion on a tie.
            .max_by(|(_, a), (_, b)| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
    });
    let id = best.map_or_else(
        || next_in_cycle(&ABSTRACT_3D_CYCLE, current, blocked),
        |(id, _)| id,
    );
    (!is_excluded(blocked, id)).then_some(id)
}

impl PartySequencer {
    pub(super) fn record_abstract_scene(&mut self, id: usize) {
        self.abstract_seen |= 1_u128 << id;
        if ABSTRACT_3D_CYCLE
            .iter()
            .all(|&scene| is_excluded(self.excluded_mask | self.abstract_seen, scene))
        {
            self.abstract_seen = 0;
        }
    }

    fn abstract_prediction(&self, ctx: SemanticContext<'_>, window: [f32; 2]) -> Option<Direction> {
        // Export can listen ahead. Live playback follows the current mean
        // energy, reconsidered at most once per bar.
        if ctx.audio_bars.is_some() {
            ctx.direction(window[0], window[1])
        } else {
            self.direction.travel
        }
    }

    pub(super) fn plan_abstract(&mut self, frame: &AutoAdvanceFrame<'_>, hold: HoldPlan) {
        let Some(ctx) = frame.semantic else { return };
        let window = hold
            .swap
            .map(|swap| self.arrival_window(frame, ctx, swap, false));
        let mask = self.passage_exclusions();
        let cached = window.is_some_and(|w| self.plan_matches(ctx, w, mask, true));
        let end = hold
            .swap
            .or(frame.beat.song_end_bar)
            .unwrap_or(frame.at.bar + hold.hold_bars);
        let passage =
            direction::scoring_window(frame.beat, frame.outgoing_passage(end, hold.hold_bars));
        let replan = !cached && window.is_some();
        let refreshed = self.direction.plan_travel(
            ctx,
            frame.beat,
            passage,
            self.direction.travel.is_none() || replan,
            true,
        );
        if cached && !refreshed {
            return;
        }
        let Some(mut window) = window else {
            self.semantic_plan = None;
            return;
        };
        if frame.auto.cadence == PartyCadence::Semantic {
            self.direction.plan_arrival(ctx, frame.beat, &mut window);
        }
        let audible = direction::scoring_window(frame.beat, window);
        let prediction = self.abstract_prediction(ctx, audible);
        self.direction.revision = ctx.audio_revision();
        let preset = choose(
            prediction,
            ctx.affinities(&ABSTRACT_3D_CYCLE, audible),
            mask,
            self.abstract_seen,
            Some(self.current),
        )
        .unwrap_or(self.current);
        self.semantic_plan = Some(SemanticPlan {
            preset,
            window,
            mask,
            sample_map: ctx.sample_map.cloned(),
        });
    }
}

#[cfg(test)]
#[test]
fn all_abstract_scenes_have_a_trained_motion_family() {
    for id in ABSTRACT_3D_CYCLE {
        assert!(GATE_CYCLE[..17].contains(&motion_family(id)), "scene {id}");
    }
}
