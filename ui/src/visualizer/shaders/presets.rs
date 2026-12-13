use super::*;

pub(in crate::visualizer) const PRESETS: [PartyPreset; PRESET_COUNT] = [
    PartyPreset {
        name: "Event Horizon",
        kind: PresetKind::Gate,
        helpers: gate_shaders::GATE_HELPERS,
        body: EVENT_HORIZON_BODY,
        backdrop: None,
        gate: None,
    },
    PartyPreset {
        name: "Mandala Engine",
        kind: PresetKind::Gate,
        helpers: "",
        body: MANDALA_ENGINE_BODY,
        backdrop: None,
        gate: None,
    },
    PartyPreset {
        name: "Ink Flow",
        kind: PresetKind::Gate,
        helpers: "",
        body: INK_FLOW_BODY,
        backdrop: None,
        gate: None,
    },
    PartyPreset {
        name: "Celestial Vortex",
        kind: PresetKind::Gate,
        helpers: gate_shaders::GATE_HELPERS,
        body: gate_shaders::CELESTIAL_VORTEX_BODY,
        backdrop: None,
        gate: None,
    },
    PartyPreset {
        name: "Harmonograph",
        kind: PresetKind::Gate,
        helpers: "",
        body: HARMONOGRAPH_BODY,
        backdrop: None,
        gate: None,
    },
    PartyPreset {
        name: "Faceted Crystal",
        kind: PresetKind::Gate,
        helpers: "",
        body: FACETED_CRYSTAL_BODY,
        backdrop: None,
        gate: None,
    },
    PartyPreset {
        name: "Aurora",
        kind: PresetKind::Landscape,
        helpers: "",
        body: winter_shaders::AURORA_BODY,
        backdrop: Some(BackdropFiles {
            color: "aurora.png",
            mask: "aurora-mask.png",
            depth: Some("aurora-depth.png"),
        }),
        gate: Some(RealmGate {
            uv: [0.3602, 0.2863],
            half: [0.0421, 0.0775],
            round: [1.0, 0.0],
            tilt: 0.0,
            color: [0.16, 0.96, 0.68],
            hue_drift: 0.0,
        }),
    },
    PartyPreset {
        name: "Old Town",
        kind: PresetKind::Landscape,
        helpers: "",
        body: winter_shaders::OLD_TOWN_BODY,
        backdrop: Some(BackdropFiles {
            color: "old-town.png",
            mask: "old-town-mask.png",
            depth: Some("old-town-depth.png"),
        }),
        gate: Some(RealmGate {
            uv: [0.2406, 0.2102],
            half: [0.038, 0.0704],
            round: [1.0, 0.0],
            tilt: 0.0,
            color: [1.0, 0.76, 0.34],
            hue_drift: 0.0,
        }),
    },
    PartyPreset {
        name: "New Town",
        kind: PresetKind::Landscape,
        helpers: "",
        body: winter_shaders::NEW_TOWN_BODY,
        backdrop: Some(BackdropFiles {
            color: "new-town.png",
            mask: "new-town-mask.png",
            depth: Some("new-town-depth.png"),
        }),
        gate: Some(RealmGate {
            uv: [0.5005, 0.4639],
            half: [0.0657, 0.0685],
            round: [1.0, 1.0],
            tilt: 0.0,
            color: [0.18, 0.9, 1.0],
            hue_drift: 0.0,
        }),
    },
    PartyPreset {
        name: "Zen Village",
        kind: PresetKind::Landscape,
        helpers: "",
        body: winter_shaders::ZEN_VILLAGE_BODY,
        backdrop: Some(BackdropFiles {
            color: "zen-village.png",
            mask: "zen-village-mask.png",
            depth: Some("zen-village-depth.png"),
        }),
        gate: Some(RealmGate {
            uv: [0.3568, 0.4875],
            half: [0.0296, 0.0796],
            round: [1.0, 0.0],
            tilt: 0.0,
            color: [1.0, 0.64, 0.72],
            hue_drift: 0.0,
        }),
    },
    PartyPreset {
        name: "Stargate Wormhole",
        kind: PresetKind::Gate,
        helpers: gate_shaders::GATE_HELPERS,
        body: gate_shaders::STARGATE_WORMHOLE_BODY,
        backdrop: None,
        gate: None,
    },
    PartyPreset {
        name: "Astral Conduit",
        kind: PresetKind::Gate,
        helpers: gate_shaders::GATE_HELPERS,
        body: gate_shaders::ASTRAL_CONDUIT_BODY,
        backdrop: None,
        gate: None,
    },
    PartyPreset {
        name: "Chromatic Slipstream",
        kind: PresetKind::Gate,
        helpers: gate_shaders::GATE_HELPERS,
        body: gate_shaders::CHROMATIC_SLIPSTREAM_BODY,
        backdrop: None,
        gate: None,
    },
    PartyPreset {
        name: "Quantum Aperture",
        kind: PresetKind::Gate,
        helpers: gate_shaders::GATE_HELPERS,
        body: gate_shaders::QUANTUM_APERTURE_BODY,
        backdrop: None,
        gate: None,
    },
    PartyPreset {
        name: "Citadel",
        kind: PresetKind::Landscape,
        helpers: realm_shaders::REALM_HELPERS,
        body: realm_shaders::CITADEL_BODY,
        backdrop: Some(BackdropFiles {
            color: "realm-citadel.png",
            mask: "realm-citadel-mask.png",
            depth: Some("realm-citadel-depth.png"),
        }),
        gate: Some(RealmGate {
            uv: [0.6242, 0.3051],
            half: [0.0333, 0.063],
            round: [1.0, 0.0],
            tilt: 0.0,
            color: [1.0, 0.82, 0.36],
            hue_drift: 0.0,
        }),
    },
    PartyPreset {
        name: "Emerald Falls",
        kind: PresetKind::Landscape,
        helpers: realm_shaders::REALM_HELPERS,
        body: realm_shaders::EMERALD_FALLS_BODY,
        backdrop: Some(BackdropFiles {
            color: "realm-emerald-falls.png",
            mask: "realm-emerald-falls-mask.png",
            depth: Some("realm-emerald-falls-depth.png"),
        }),
        gate: Some(RealmGate {
            uv: [0.5378, 0.3667],
            half: [0.0398, 0.0602],
            round: [1.0, 0.0],
            tilt: 0.0,
            color: [0.5, 0.96, 0.4],
            hue_drift: 0.0,
        }),
    },
    PartyPreset {
        name: "Glacier Peak",
        kind: PresetKind::Landscape,
        helpers: realm_shaders::REALM_HELPERS,
        body: realm_shaders::GLACIER_PEAK_BODY,
        backdrop: Some(BackdropFiles {
            color: "realm-glacier-peak.png",
            mask: "realm-glacier-peak-mask.png",
            depth: Some("realm-glacier-peak-depth.png"),
        }),
        gate: Some(RealmGate {
            uv: [0.6815, 0.4625],
            half: [0.0657, 0.0685],
            round: [1.0, 0.0],
            tilt: 0.0,
            color: [0.36, 0.52, 1.0],
            hue_drift: 0.0,
        }),
    },
    PartyPreset {
        name: "Aurora Canyon",
        kind: PresetKind::Landscape,
        helpers: realm_shaders::REALM_HELPERS,
        body: realm_shaders::AURORA_CANYON_BODY,
        backdrop: Some(BackdropFiles {
            color: "realm-aurora-canyon.png",
            mask: "realm-aurora-canyon-mask.png",
            depth: Some("realm-aurora-canyon-depth.png"),
        }),
        gate: Some(RealmGate {
            uv: [0.3469, 0.3704],
            half: [0.0463, 0.087],
            round: [1.0, 0.0],
            tilt: 0.0,
            color: [0.25, 0.78, 1.0],
            hue_drift: 1.2,
        }),
    },
    PartyPreset {
        name: "Starlit Cove",
        kind: PresetKind::Landscape,
        helpers: realm_shaders::REALM_HELPERS,
        body: realm_shaders::STARLIT_COVE_BODY,
        backdrop: Some(BackdropFiles {
            color: "realm-starlit-cove.png",
            mask: "realm-starlit-cove-mask.png",
            depth: Some("realm-starlit-cove-depth.png"),
        }),
        gate: Some(RealmGate {
            uv: [0.4242, 0.3537],
            half: [0.063, 0.0972],
            round: [1.0, 0.0],
            tilt: 0.0,
            color: [0.1, 0.85, 0.72],
            hue_drift: 0.0,
        }),
    },
    PartyPreset {
        name: "Cloud Citadel",
        kind: PresetKind::Landscape,
        helpers: realm_shaders::REALM_HELPERS,
        body: realm_shaders::CLOUD_CITADEL_BODY,
        backdrop: Some(BackdropFiles {
            color: "realm-cloud-citadel.png",
            mask: "realm-cloud-citadel-mask.png",
            depth: Some("realm-cloud-citadel-depth.png"),
        }),
        gate: Some(RealmGate {
            uv: [0.6139, 0.3208],
            half: [0.0262, 0.0708],
            round: [1.0, 0.0],
            tilt: 0.0,
            color: [0.46, 0.94, 0.68],
            hue_drift: 0.0,
        }),
    },
    PartyPreset {
        name: "Red Mesa",
        kind: PresetKind::Landscape,
        helpers: realm_shaders::REALM_HELPERS,
        body: realm_shaders::RED_MESA_BODY,
        backdrop: Some(BackdropFiles {
            color: "realm-red-mesa.png",
            mask: "realm-red-mesa-mask.png",
            depth: Some("realm-red-mesa-depth.png"),
        }),
        gate: Some(RealmGate {
            uv: [0.5203, 0.3245],
            half: [0.0384, 0.0787],
            round: [1.0, 0.0],
            tilt: 0.0,
            color: [1.0, 0.68, 0.28],
            hue_drift: 0.0,
        }),
    },
    PartyPreset {
        name: "Crescent Fjord",
        kind: PresetKind::Landscape,
        helpers: realm_shaders::REALM_HELPERS,
        body: realm_shaders::CRESCENT_FJORD_BODY,
        backdrop: Some(BackdropFiles {
            color: "realm-crescent-fjord.png",
            mask: "realm-crescent-fjord-mask.png",
            depth: Some("realm-crescent-fjord-depth.png"),
        }),
        gate: Some(RealmGate {
            uv: [0.51042, 0.31204],
            half: [0.04722, 0.04722],
            round: [1.00, 1.00],
            tilt: 0.0,
            color: [0.36, 0.84, 1.0],
            hue_drift: 0.0,
        }),
    },
    PartyPreset {
        name: "Arctic Fjord",
        kind: PresetKind::Landscape,
        helpers: realm_shaders::REALM_HELPERS,
        body: realm_shaders::ARCTIC_FJORD_BODY,
        backdrop: Some(BackdropFiles {
            color: "realm-arctic-fjord.png",
            mask: "realm-arctic-fjord-mask.png",
            depth: Some("realm-arctic-fjord-depth.png"),
        }),
        gate: Some(RealmGate {
            uv: [0.7237, 0.3282],
            half: [0.0417, 0.075],
            round: [1.0, 0.0],
            tilt: 0.0,
            color: [0.86, 0.94, 1.0],
            hue_drift: 0.0,
        }),
    },
    PartyPreset {
        name: "Neon Grove",
        kind: PresetKind::Landscape,
        helpers: realm_shaders::REALM_HELPERS,
        body: realm_shaders::NEON_GROVE_BODY,
        backdrop: Some(BackdropFiles {
            color: "realm-neon-grove.png",
            mask: "realm-neon-grove-mask.png",
            depth: Some("realm-neon-grove-depth.png"),
        }),
        gate: Some(RealmGate {
            uv: [0.6986, 0.2988],
            half: [0.0600, 0.0697],
            round: [1.0, 1.0],
            tilt: 0.0,
            color: [0.84, 0.28, 1.0],
            hue_drift: 0.0,
        }),
    },
    PartyPreset {
        name: "Sunset Drive",
        kind: PresetKind::Landscape,
        helpers: realm_shaders::REALM_HELPERS,
        body: realm_shaders::SUNSET_DRIVE_BODY,
        backdrop: Some(BackdropFiles {
            color: "realm-sunset-drive.png",
            mask: "realm-sunset-drive-mask.png",
            depth: Some("realm-sunset-drive-depth.png"),
        }),
        gate: Some(RealmGate {
            uv: [0.55703, 0.33704],
            half: [0.06065, 0.06389],
            round: [1.0, 0.0],
            tilt: 0.0,
            color: [1.0, 0.33, 0.46],
            hue_drift: 0.0,
        }),
    },
    PartyPreset {
        name: "Moonlit Abbey",
        kind: PresetKind::Landscape,
        helpers: realm_shaders::REALM_HELPERS,
        body: realm_shaders::MOONLIT_ABBEY_BODY,
        backdrop: Some(BackdropFiles {
            color: "realm-moonlit-abbey.png",
            mask: "realm-moonlit-abbey-mask.png",
            depth: Some("realm-moonlit-abbey-depth.png"),
        }),
        gate: Some(RealmGate {
            uv: [0.6391, 0.2787],
            half: [0.0426, 0.0833],
            round: [1.0, 0.0],
            tilt: 0.0,
            color: [0.7, 0.95, 0.24],
            hue_drift: 0.0,
        }),
    },
    PartyPreset {
        name: "Harbor Keep",
        kind: PresetKind::Landscape,
        helpers: realm_shaders::REALM_HELPERS,
        body: realm_shaders::HARBOR_KEEP_BODY,
        backdrop: Some(BackdropFiles {
            color: "realm-harbor-keep.png",
            mask: "realm-harbor-keep-mask.png",
            depth: Some("realm-harbor-keep-depth.png"),
        }),
        gate: Some(RealmGate {
            uv: [0.2857, 0.3889],
            half: [0.0491, 0.0824],
            round: [1.0, 0.0],
            tilt: 0.0,
            color: [1.0, 0.7, 0.62],
            hue_drift: 0.0,
        }),
    },
    PartyPreset {
        name: "Prism Bridge",
        kind: PresetKind::Landscape,
        helpers: realm_shaders::REALM_HELPERS,
        body: realm_shaders::PRISM_BRIDGE_BODY,
        backdrop: Some(BackdropFiles {
            color: "realm-prism-bridge.png",
            mask: "realm-prism-bridge-mask.png",
            depth: Some("realm-prism-bridge-depth.png"),
        }),
        gate: Some(RealmGate {
            uv: [0.4921, 0.1791],
            half: [0.0578, 0.0578],
            round: [0.0, 0.0],
            tilt: 0.1972,
            color: [0.14, 0.94, 1.0],
            hue_drift: 0.0,
        }),
    },
    PartyPreset {
        name: "Azure Cliffs",
        kind: PresetKind::Landscape,
        helpers: realm_shaders::REALM_HELPERS,
        body: realm_shaders::AZURE_CLIFFS_BODY,
        backdrop: Some(BackdropFiles {
            color: "realm-azure-cliffs.png",
            mask: "realm-azure-cliffs-mask.png",
            depth: Some("realm-azure-cliffs-depth.png"),
        }),
        gate: Some(RealmGate {
            uv: [0.7396, 0.4347],
            half: [0.0343, 0.05],
            round: [1.0, 0.0],
            tilt: 0.0,
            color: [0.62, 0.42, 1.0],
            hue_drift: 0.0,
        }),
    },
    PartyPreset {
        name: "Storm Crag",
        kind: PresetKind::Landscape,
        helpers: realm_shaders::REALM_HELPERS,
        body: realm_shaders::STORM_CRAG_BODY,
        backdrop: Some(BackdropFiles {
            color: "realm-storm-crag.png",
            mask: "realm-storm-crag-mask.png",
            depth: Some("realm-storm-crag-depth.png"),
        }),
        gate: Some(RealmGate {
            uv: [0.3797, 0.4023],
            half: [0.031, 0.0481],
            round: [1.0, 0.0],
            tilt: 0.0,
            color: [0.95, 0.16, 0.2],
            hue_drift: 0.0,
        }),
    },
    PartyPreset {
        name: "Shadow Ruins",
        kind: PresetKind::Landscape,
        helpers: realm_shaders::REALM_HELPERS,
        body: realm_shaders::SHADOW_RUINS_BODY,
        backdrop: Some(BackdropFiles {
            color: "realm-shadow-ruins.png",
            mask: "realm-shadow-ruins-mask.png",
            depth: Some("realm-shadow-ruins-depth.png"),
        }),
        gate: Some(RealmGate {
            uv: [0.6204, 0.335],
            half: [0.0502, 0.0914],
            round: [1.0, 0.0],
            tilt: 0.0,
            color: [0.08, 0.78, 0.4],
            hue_drift: 0.0,
        }),
    },
    PartyPreset {
        name: "Hyperway",
        kind: PresetKind::Landscape,
        helpers: realm_shaders::REALM_HELPERS,
        body: realm_shaders::HYPERWAY_BODY,
        backdrop: Some(BackdropFiles {
            color: "realm-hyperway.png",
            mask: "realm-hyperway-mask.png",
            depth: Some("realm-hyperway-depth.png"),
        }),
        gate: Some(RealmGate {
            uv: [0.4947, 0.2475],
            half: [0.0618, 0.0623],
            round: [1.0, 1.0],
            tilt: 0.0,
            color: [0.76, 0.42, 1.0],
            hue_drift: 0.0,
        }),
    },
    PartyPreset {
        name: "Cyber Canyon",
        kind: PresetKind::Landscape,
        helpers: realm_shaders::REALM_HELPERS,
        body: realm_shaders::CYBER_CANYON_BODY,
        backdrop: Some(BackdropFiles {
            color: "realm-cyber-canyon.png",
            mask: "realm-cyber-canyon-mask.png",
            depth: Some("realm-cyber-canyon-depth.png"),
        }),
        gate: Some(RealmGate {
            uv: [0.3685, 0.2600],
            half: [0.0222, 0.0609],
            round: [1.0, 0.0],
            tilt: 0.0,
            color: [1.0, 0.28, 0.36],
            hue_drift: 0.0,
        }),
    },
    PartyPreset {
        name: "Spire Horizon",
        kind: PresetKind::Landscape,
        helpers: realm_shaders::REALM_HELPERS,
        body: realm_shaders::SPIRE_HORIZON_BODY,
        backdrop: Some(BackdropFiles {
            color: "realm-spire-horizon.png",
            mask: "realm-spire-horizon-mask.png",
            depth: Some("realm-spire-horizon-depth.png"),
        }),
        gate: Some(RealmGate {
            uv: [0.3488, 0.4519],
            half: [0.0497, 0.0497],
            round: [1.0, 1.0],
            tilt: 0.0,
            color: [0.24, 0.72, 1.0],
            hue_drift: 0.0,
        }),
    },
    PartyPreset {
        name: "Basalt Surf",
        kind: PresetKind::Landscape,
        helpers: expansion_shaders::HELPERS,
        body: expansion_shaders::SURF_ROCKS_BODY,
        backdrop: Some(BackdropFiles {
            color: "realm-surf-rocks.png",
            mask: "realm-surf-rocks-mask.png",
            depth: Some("realm-surf-rocks-depth.png"),
        }),
        gate: Some(RealmGate {
            uv: [0.5065, 0.5167],
            half: [0.0352, 0.0500],
            round: [1.0, 0.0],
            tilt: 0.0,
            color: [0.38, 0.86, 1.0],
            hue_drift: 0.0,
        }),
    },
    PartyPreset {
        name: "Lantern Court",
        kind: PresetKind::Landscape,
        helpers: expansion_shaders::HELPERS,
        body: expansion_shaders::LANTERN_COURT_BODY,
        backdrop: Some(BackdropFiles {
            color: "realm-lantern-court.png",
            mask: "realm-lantern-court-mask.png",
            depth: Some("realm-lantern-court-depth.png"),
        }),
        gate: Some(RealmGate {
            uv: [0.48516, 0.41898],
            half: [0.07130, 0.08519],
            round: [0.00, 0.00],
            tilt: 0.0,
            color: [1.0, 0.62, 0.24],
            hue_drift: 0.0,
        }),
    },
    PartyPreset {
        name: "Frost Viaduct",
        kind: PresetKind::Landscape,
        helpers: expansion_shaders::HELPERS,
        body: expansion_shaders::RAIL_BRIDGE_BODY,
        backdrop: Some(BackdropFiles {
            color: "realm-rail-bridge.png",
            mask: "realm-rail-bridge-mask.png",
            depth: Some("realm-rail-bridge-depth.png"),
        }),
        gate: Some(RealmGate {
            uv: [0.34063, 0.42222],
            half: [0.01157, 0.02963],
            round: [1.00, 0.00],
            tilt: 0.0,
            color: [0.46, 0.78, 1.0],
            hue_drift: 0.0,
        }),
    },
    PartyPreset {
        name: "Metro Viaduct",
        kind: PresetKind::Landscape,
        helpers: expansion_shaders::HELPERS,
        body: expansion_shaders::ELEVATED_TRANSIT_BODY,
        backdrop: Some(BackdropFiles {
            color: "realm-elevated-transit.png",
            mask: "realm-elevated-transit-mask.png",
            depth: Some("realm-elevated-transit-depth.png"),
        }),
        gate: Some(RealmGate {
            uv: [0.31510, 0.49491],
            half: [0.03472, 0.04120],
            round: [1.00, 0.00],
            tilt: 0.0,
            color: [1.0, 0.72, 0.30],
            hue_drift: 0.0,
        }),
    },
    PartyPreset {
        name: "Prairie Wind",
        kind: PresetKind::Landscape,
        helpers: expansion_shaders::HELPERS,
        body: expansion_shaders::GRASSLAND_WIND_BODY,
        backdrop: Some(BackdropFiles {
            color: "realm-grassland-wind.png",
            mask: "realm-grassland-wind-mask.png",
            depth: Some("realm-grassland-wind-depth.png"),
        }),
        gate: Some(RealmGate {
            uv: [0.53385, 0.51620],
            half: [0.05000, 0.05000],
            round: [1.00, 1.00],
            tilt: 0.0,
            color: [1.0, 0.74, 0.34],
            hue_drift: 0.0,
        }),
    },
    PartyPreset {
        name: "Stone Cloister",
        kind: PresetKind::Landscape,
        helpers: expansion_shaders::HELPERS,
        body: expansion_shaders::COURTYARD_BODY,
        backdrop: Some(BackdropFiles {
            color: "realm-courtyard.png",
            mask: "realm-courtyard-mask.png",
            depth: Some("realm-courtyard-depth.png"),
        }),
        gate: Some(RealmGate {
            uv: [0.3672, 0.4481],
            half: [0.0509, 0.0889],
            round: [1.0, 0.0],
            tilt: 0.0,
            color: [1.0, 0.78, 0.38],
            hue_drift: 0.0,
        }),
    },
    PartyPreset {
        name: "Drift Ice",
        kind: PresetKind::Landscape,
        helpers: expansion_shaders::HELPERS,
        body: expansion_shaders::DRIFT_ICE_BODY,
        backdrop: Some(BackdropFiles {
            color: "realm-drift-ice.png",
            mask: "realm-drift-ice-mask.png",
            depth: Some("realm-drift-ice-depth.png"),
        }),
        gate: Some(RealmGate {
            uv: [0.45052, 0.53009],
            half: [0.05370, 0.05370],
            round: [1.00, 1.00],
            tilt: 0.0,
            color: [0.42, 0.88, 1.0],
            hue_drift: 0.0,
        }),
    },
    PartyPreset {
        name: "Night Port",
        kind: PresetKind::Landscape,
        helpers: expansion_shaders::HELPERS,
        body: expansion_shaders::NIGHT_PORT_BODY,
        backdrop: Some(BackdropFiles {
            color: "realm-night-port.png",
            mask: "realm-night-port-mask.png",
            depth: Some("realm-night-port-depth.png"),
        }),
        gate: Some(RealmGate {
            uv: [0.86771, 0.51019],
            half: [0.02685, 0.04028],
            round: [0.12, 0.12],
            tilt: 0.0,
            color: [1.0, 0.36, 0.24],
            hue_drift: 0.0,
        }),
    },
    PartyPreset {
        name: "Mossy Creek",
        kind: PresetKind::Landscape,
        helpers: expansion_shaders::HELPERS,
        body: expansion_shaders::FOREST_CREEK_BODY,
        backdrop: Some(BackdropFiles {
            color: "realm-forest-creek.png",
            mask: "realm-forest-creek-mask.png",
            depth: Some("realm-forest-creek-depth.png"),
        }),
        gate: Some(RealmGate {
            uv: [0.67708, 0.64491],
            half: [0.04074, 0.04074],
            round: [1.00, 1.00],
            tilt: 0.0,
            color: [0.34, 0.96, 0.56],
            hue_drift: 0.0,
        }),
    },
    PartyPreset {
        name: "Stone Aqueduct",
        kind: PresetKind::Landscape,
        helpers: expansion_shaders::HELPERS,
        body: expansion_shaders::AQUEDUCT_BODY,
        backdrop: Some(BackdropFiles {
            color: "realm-aqueduct.png",
            mask: "realm-aqueduct-mask.png",
            depth: Some("realm-aqueduct-depth.png"),
        }),
        gate: Some(RealmGate {
            uv: [0.20339, 0.30880],
            half: [0.05370, 0.08056],
            round: [1.00, 0.00],
            tilt: 0.0,
            color: [1.0, 0.78, 0.36],
            hue_drift: 0.0,
        }),
    },
    PartyPreset {
        name: "Polar Dawn",
        kind: PresetKind::Landscape,
        helpers: expansion_shaders::HELPERS,
        body: expansion_shaders::POLAR_DAWN_BODY,
        backdrop: Some(BackdropFiles {
            color: "realm-polar-dawn.png",
            mask: "realm-polar-dawn-mask.png",
            depth: Some("realm-polar-dawn-depth.png"),
        }),
        gate: Some(RealmGate {
            uv: [0.50521, 0.53241],
            half: [0.04676, 0.04676],
            round: [1.00, 1.00],
            tilt: 0.0,
            color: [1.0, 0.56, 0.64],
            hue_drift: 0.0,
        }),
    },
    PartyPreset {
        name: "Glass Atrium",
        kind: PresetKind::Landscape,
        helpers: expansion_shaders::HELPERS,
        body: expansion_shaders::BRIGHT_ATRIUM_BODY,
        backdrop: Some(BackdropFiles {
            color: "realm-bright-atrium.png",
            mask: "realm-bright-atrium-mask.png",
            depth: Some("realm-bright-atrium-depth.png"),
        }),
        gate: Some(RealmGate {
            uv: [0.47266, 0.16898],
            half: [0.04954, 0.04954],
            round: [0.12, 0.12],
            tilt: std::f32::consts::FRAC_PI_4,
            color: [0.26, 0.92, 1.0],
            hue_drift: 0.0,
        }),
    },
    PartyPreset {
        name: "Salt Mirror",
        kind: PresetKind::Landscape,
        helpers: expansion_shaders::HELPERS,
        body: expansion_shaders::SALT_FLATS_BODY,
        backdrop: Some(BackdropFiles {
            color: "realm-salt-flats.png",
            mask: "realm-salt-flats-mask.png",
            depth: Some("realm-salt-flats-depth.png"),
        }),
        gate: Some(RealmGate {
            uv: [0.65885, 0.42407],
            half: [0.04815, 0.04815],
            round: [1.00, 1.00],
            tilt: 0.0,
            color: [1.0, 0.76, 0.36],
            hue_drift: 0.0,
        }),
    },
    PartyPreset {
        name: "Mist Terraces",
        kind: PresetKind::Landscape,
        helpers: expansion_shaders::HELPERS,
        body: expansion_shaders::HILLSIDE_TERRACES_BODY,
        backdrop: Some(BackdropFiles {
            color: "realm-hillside-terraces.png",
            mask: "realm-hillside-terraces-mask.png",
            depth: Some("realm-hillside-terraces-depth.png"),
        }),
        gate: Some(RealmGate {
            uv: [0.15755, 0.31481],
            half: [0.04167, 0.05185],
            round: [1.00, 0.00],
            tilt: 0.0,
            color: [0.42, 0.94, 0.62],
            hue_drift: 0.0,
        }),
    },
    PartyPreset {
        name: "Snow Pines",
        kind: PresetKind::Landscape,
        helpers: expansion_shaders::HELPERS,
        body: expansion_shaders::SNOW_FOREST_BODY,
        backdrop: Some(BackdropFiles {
            color: "realm-snow-forest.png",
            mask: "realm-snow-forest-mask.png",
            depth: Some("realm-snow-forest-depth.png"),
        }),
        gate: Some(RealmGate {
            uv: [0.55417, 0.31019],
            half: [0.03981, 0.05231],
            round: [1.00, 0.00],
            tilt: 0.0,
            color: [0.52, 0.86, 1.0],
            hue_drift: 0.0,
        }),
    },
    PartyPreset {
        name: "Metro Escalator",
        kind: PresetKind::Landscape,
        helpers: expansion_shaders::HELPERS,
        body: expansion_shaders::ESCALATORS_BODY,
        backdrop: Some(BackdropFiles {
            color: "realm-escalators.png",
            mask: "realm-escalators-mask.png",
            depth: Some("realm-escalators-depth.png"),
        }),
        gate: Some(RealmGate {
            uv: [0.49245, 0.80833],
            half: [0.02176, 0.04028],
            round: [0.22, 0.02],
            tilt: 0.0,
            color: [0.36, 0.78, 1.0],
            hue_drift: 0.0,
        }),
    },
    PartyPreset {
        name: "Canyon Falls",
        kind: PresetKind::Landscape,
        helpers: expansion_shaders::HELPERS,
        body: expansion_shaders::CANYON_WATERFALL_BODY,
        backdrop: Some(BackdropFiles {
            color: "realm-canyon-waterfall.png",
            mask: "realm-canyon-waterfall-mask.png",
            depth: Some("realm-canyon-waterfall-depth.png"),
        }),
        gate: Some(RealmGate {
            uv: [0.7656, 0.4329],
            half: [0.0394, 0.0556],
            round: [1.0, 0.0],
            tilt: 0.0,
            color: [0.42, 0.94, 0.88],
            hue_drift: 0.0,
        }),
    },
    PartyPreset {
        name: "Torchlit Temple",
        kind: PresetKind::Landscape,
        helpers: expansion_shaders::HELPERS,
        body: expansion_shaders::TORCHLIT_TEMPLE_BODY,
        backdrop: Some(BackdropFiles {
            color: "realm-torchlit-temple.png",
            mask: "realm-torchlit-temple-mask.png",
            depth: Some("realm-torchlit-temple-depth.png"),
        }),
        gate: Some(RealmGate {
            uv: [0.31172, 0.42315],
            half: [0.01574, 0.06829],
            round: [0.04, 0.04],
            tilt: -0.07,
            color: [1.0, 0.66, 0.22],
            hue_drift: 0.0,
        }),
    },
    PartyPreset {
        name: "Polar Outpost",
        kind: PresetKind::Landscape,
        helpers: expansion_shaders::HELPERS,
        body: expansion_shaders::RESEARCH_STATION_BODY,
        backdrop: Some(BackdropFiles {
            color: "realm-research-station.png",
            mask: "realm-research-station-mask.png",
            depth: Some("realm-research-station-depth.png"),
        }),
        gate: Some(RealmGate {
            uv: [0.31510, 0.31944],
            half: [0.05185, 0.05185],
            round: [1.00, 1.00],
            tilt: 0.0,
            color: [0.28, 0.98, 0.54],
            hue_drift: 0.0,
        }),
    },
    PartyPreset {
        name: "Dawn Skyline",
        kind: PresetKind::Landscape,
        helpers: expansion_shaders::HELPERS,
        body: expansion_shaders::DAWN_ROOFTOPS_BODY,
        backdrop: Some(BackdropFiles {
            color: "realm-dawn-rooftops.png",
            mask: "realm-dawn-rooftops-mask.png",
            depth: Some("realm-dawn-rooftops-depth.png"),
        }),
        gate: Some(RealmGate {
            uv: [0.44635, 0.47222],
            half: [0.02083, 0.05417],
            round: [0.18, 0.18],
            tilt: 0.0,
            color: [1.0, 0.72, 0.28],
            hue_drift: 0.0,
        }),
    },
];

/// A vortex that pulls the spectrum's ring out into spiral arms with band-split accents.
const EVENT_HORIZON_BODY: &str = r#"
vec3 scene() {
    vec2 p = scene_pos();
    float r = length(p);
    float a = polar_angle(p);
    float tr = u_travel;
    float spd = u_travel_speed;
    vec4 b = u_band_energy;
    vec4 bp = u_band_phase;

    // Energy-scaled travel zoom and gentle orbital curl.
    float zoom = gate_warp_zoom(0.0025 + 0.003 * r, 0.015, 0.012);
    float turn = (0.004 + 0.008 * b.y) * (0.25 + 0.75 * spd) * sin(bp.y * 0.25) / (r + 0.30);
    vec2 q = warp_from(p, zoom, turn);
    q += 0.0028 * u_frame_scale * (0.2 + 0.8 * b.z) * (0.25 + 0.75 * spd)
        * vec2(sin(q.y * 9.0 + bp.z * 0.8), cos(q.x * 9.0 - bp.z * 0.7));
    vec3 col = prev_at(q, 0.84);

    // High-mid illuminates the main spectral horizon ring in magenta-gold hues.
    float u = abs(fract(a / TAU + 0.25) * 2.0 - 1.0);
    float s = sample_spec(0.03 + 0.90 * u);
    float ring_r = 0.115 + 0.025 * b.x + 0.15 * s * (0.35 + 0.75 * b.z);
    float ring = fade_out(0.0, 0.0032 + 0.004 * b.z, abs(r - ring_r));
    vec3 hue = mix(
        cosine_palette(
            u * 0.45 + bp.z * 0.12,
            vec3(0.55), vec3(0.45), vec3(1.0), vec3(0.02, 0.35, 0.68)
        ),
        vec3(1.00, 0.56, 0.28),
        0.35 * b.z
    );
    col += hue * ring * (0.24 + 0.78 * b.z + 0.40 * s);

    // Low-mid drives the rotating emerald-teal inner accretion chevron ring.
    float inner_ring = gate_chevron_ring(p, 0.085 + 0.016 * b.y, 0.0045, bp.y * 0.55, 8.0, 0.46 + 0.14 * b.y);
    col += vec3(0.10, 0.92, 0.84) * inner_ring * (0.20 + 0.90 * b.y);

    // Treble throws crisp ice-white sparks off the ring plus distant star-streaks.
    float cells = 48.0;
    float ci = floor((a / TAU + 0.5) * cells);
    float h = hash21(vec2(ci, floor(bp.w * 5.5)));
    float ca = (ci + 0.5) / cells * TAU - PI;
    vec2 sp = vec2(cos(ca), sin(ca)) * (ring_r + 0.03 + 0.09 * h);
    float spark = step(1.0 - (0.08 + 0.36 * b.w), h) * fade_out(0.0, 0.0055, length(p - sp));
    col += vec3(0.92, 0.97, 1.00) * spark * (0.18 + 1.05 * b.w);

    float stars = gate_star_streaks(p, tr, 3.0, b.w, 0.84);
    col += vec3(0.86, 0.94, 1.00) * stars * (0.12 + 0.78 * b.w);

    // Deep cobalt-amber gravitational core breathing with compressed bass.
    col += vec3(0.28, 0.54, 1.00) * fade_out(0.0, 0.052 + 0.012 * b.x, r) * (0.20 + 0.48 * b.x);
    return col;
}

vec3 comp() {
    return gate_radial_comp(v_uv, gate_comp_drive(), 0.0055, 0.42);
}
"#;

/// Polygons that change their sides at each bar, in a kaleidoscope that
/// echoes them outward in turning colors.
const MANDALA_ENGINE_BODY: &str = r#"
vec2 fold(vec2 p, float n) {
    float a = polar_angle(p);
    float seg = TAU / n;
    a = abs(mod(a + seg * 0.5, seg) - seg * 0.5);
    return vec2(cos(a), sin(a)) * length(p);
}

float sd_poly(vec2 p, float radius, float n) {
    float seg = TAU / n;
    float a = polar_angle(p);
    return cos(floor(0.5 + a / seg) * seg - a) * length(p) - radius;
}

vec3 scene() {
    vec2 p = scene_pos();
    float k = kick();
    float bar = floor(u_beat_index / 4.0);
    float sides = 3.0 + mod(bar, 5.0);

    // The echoes grow outward, turn, and shift their hue; the fold keeps
    // them symmetric.
    vec2 q = warp_from(p, 1.012 + 0.020 * k, 0.004 + 0.008 * u_slow.y);
    vec3 col = prev_at(fold(q, 8.0), 0.93);
    col = hue_rotate(col, 0.025 * u_frame_scale);

    vec2 fp = fold(p, 6.0);
    for (int i = 0; i < 3; i++) {
        float fi = float(i);
        float dir = (i == 1) ? -1.0 : 1.0;
        vec2 rp = rot(u_time * (0.20 + 0.08 * fi) * dir) * fp;
        float radius = 0.07 + 0.075 * fi + 0.05 * u_fast.x * (1.0 - 0.3 * fi) + 0.025 * k;
        float d = abs(sd_poly(rp, radius, sides + fi));
        float line = fade_out(0.0, 0.0045, d);
        vec3 c = cosine_palette(
            fi * 0.21 + bar * 0.13 + u_time * 0.03,
            vec3(0.5), vec3(0.5), vec3(1.0), vec3(0.0, 0.33, 0.67)
        );
        col += c * line * (0.35 + 1.4 * sample_spec(0.06 + fi * 0.28));
    }

    // Beads ride out along the fold over each bar, lit by the highs.
    float bead_r = 0.06 + 0.34 * u_bar_phase;
    vec2 bead = vec2(cos(0.26), sin(0.26)) * bead_r;
    float beads = fade_out(0.0, 0.012, length(fp - bead));
    col += vec3(0.95, 0.92, 1.0) * beads * (0.2 + 1.2 * u_fast.w);
    return col;
}

vec3 comp() {
    vec2 uv = v_uv;
    vec3 c = img(uv);
    // A thin bright edge on every shape, like neon tubes.
    vec3 edge = max(c - soft(uv, 2.0), 0.0);
    c += edge * 0.8 + bloom(uv) * 0.5;
    return tonemap(c * 1.05) * vignette(uv);
}
"#;

/// Veins of light in a slowly folding marble, carried by a flow without
/// sinks; the spectrum lights each vein.
const INK_FLOW_BODY: &str = r#"
float flow_noise(vec2 p) {
    return 0.65 * vnoise(p) + 0.35 * vnoise(p * 2.03 + 17.1);
}

// The curl of a noise field: it swirls, and nothing piles up in it.
vec2 curl(vec2 p) {
    const float e = 0.05;
    float n = flow_noise(p);
    float nx = flow_noise(p + vec2(e, 0.0));
    float ny = flow_noise(p + vec2(0.0, e));
    return vec2(ny - n, n - nx) / e;
}

float fbm(vec2 p) {
    float sum = 0.0;
    float amp = 0.5;
    for (int i = 0; i < 5; i++) {
        sum += amp * vnoise(p);
        p = rot(0.6) * p * 2.02 + 11.7;
        amp *= 0.5;
    }
    return sum;
}

vec3 scene() {
    vec2 p = scene_pos();
    float k = kick();
    float e = energy();
    vec2 v = curl(p * 1.3 + vec2(0.0, u_time * 0.06));
    float speed = (0.002 + 0.004 * u_slow.y + 0.006 * k) * u_frame_scale;
    vec3 col = prev_at(p - v * speed, 0.90);

    // A marble folded twice: its veins are where the noise is at its middle.
    float t = u_time * 0.05;
    vec2 w = p * 1.8;
    vec2 o1 = vec2(fbm(w + vec2(0.0, t)), fbm(w + vec2(5.2, 1.3) - t));
    vec2 o2 = vec2(
        fbm(w + 3.0 * o1 + vec2(1.7, 9.2) + t * 0.7),
        fbm(w + 3.0 * o1 + vec2(8.3, 2.8))
    );
    float n = fbm(w + (2.5 + 0.8 * e) * o2);
    float vein = pow(1.0 - abs(n * 2.0 - 1.0), 14.0);
    vec3 hue = cosine_palette(
        o2.x * 1.4 + length(o1) * 0.6 + t * 0.4,
        vec3(0.5), vec3(0.5), vec3(1.0), vec3(0.0, 0.33, 0.67)
    );
    float band = sample_spec(0.05 + 0.8 * fract(o1.x * 1.7));
    col += hue * vein * (0.10 + 0.9 * band + 0.6 * k) * 0.12 * u_frame_scale;
    return col;
}

vec3 comp() {
    vec2 uv = v_uv;
    vec3 c = img(uv);
    // Light the ink as a liquid: its blurred brightness is its height.
    vec2 px = vec2(3.0) / max(u_resolution, vec2(1.0));
    float hl = luma(soft(uv - vec2(px.x, 0.0), 1.0));
    float hr = luma(soft(uv + vec2(px.x, 0.0), 1.0));
    float hd = luma(soft(uv - vec2(0.0, px.y), 1.0));
    float hu = luma(soft(uv + vec2(0.0, px.y), 1.0));
    vec3 n = normalize(vec3(hl - hr, hd - hu, 0.06));
    float shine = pow(max(dot(n, normalize(vec3(-0.45, 0.55, 0.70))), 0.0), 28.0);
    c = c * (0.80 + 0.35 * n.z) + vec3(shine) * 0.30 * smoothstep(0.02, 0.25, luma(c));
    c += bloom(uv) * 0.45;
    return tonemap(c * 1.15) * vignette(uv);
}
"#;

/// A neon curve of turning harmonics, shaped by the spectrum, whose echoes
/// fall into the center in rainbow colors.
const HARMONOGRAPH_BODY: &str = r#"
vec2 curve(float s, float t, float e) {
    float a = s * TAU;
    vec2 pt = vec2(sin(3.0 * a + t), sin(4.0 * a + t * 0.71 + 0.5));
    pt += 0.25 * vec2(sin(5.0 * a - t * 0.53), cos(2.0 * a + t * 0.37));
    float spec = sample_spec(0.04 + 0.85 * abs(fract(s * 2.0) * 2.0 - 1.0));
    return pt * (0.20 + 0.05 * e) * (1.0 + 0.30 * spec);
}

vec3 scene() {
    vec2 p = scene_pos();
    float k = kick();
    float e = energy();
    vec2 q = warp_from(p, 0.993 - 0.010 * k, 0.004);
    vec3 col = hue_rotate(prev_at(q, 0.95), 0.035 * u_frame_scale);

    float t = u_time * 0.25;
    const int N = 56;
    float best = 1e3;
    float best_s = 0.0;
    vec2 last = curve(0.0, t, e);
    for (int i = 1; i <= N; i++) {
        float s = float(i) / float(N);
        vec2 pt = curve(s, t, e);
        float d = sd_segment(p, last, pt);
        if (d < best) {
            best = d;
            best_s = s;
        }
        last = pt;
    }
    vec3 hue = cosine_palette(
        best_s + u_time * 0.05,
        vec3(0.55), vec3(0.45), vec3(1.0), vec3(0.0, 0.33, 0.67)
    );
    float line = fade_out(0.0, 0.0045, best);
    col += mix(hue, vec3(1.0), 0.35) * line * (0.35 + 0.9 * e + 0.6 * k);
    return col;
}

vec3 comp() {
    vec2 uv = v_uv;
    vec3 c = img(uv) + bloom(uv) * 0.65;
    return tonemap(c * 1.05) * vignette(uv);
}
"#;

const FACETED_CRYSTAL_BODY: &str = r#"
vec3 crystal_vert(vec2 g, float t, float motion) {
    vec2 j = (hash22(g) - 0.5) * 0.42;
    vec2 s = g + j;
    vec2 w = vec2(s.x + 0.5 * s.y, 0.8660254 * s.y);
    float ph = hash21(g + 7.3) * 6.28318;
    float z = (0.34 + 0.14 * motion) * sin(t * 0.48 + ph);
    z += 0.10 * motion * cos(w.x * 1.4 - t * 0.7 + ph * 0.5);
    return vec3(w, z);
}

void tri_hit(
    vec2 wp, vec3 a, vec3 b, vec3 c,
    inout vec3 best_n, inout float best_edge, inout bool found
) {
    vec2 v0 = b.xy - a.xy;
    vec2 v1 = c.xy - a.xy;
    vec2 v2 = wp - a.xy;
    float denom = v0.x * v1.y - v1.x * v0.y;
    if (abs(denom) < 1e-5) {
        return;
    }
    float inv = 1.0 / denom;
    float u = (v2.x * v1.y - v1.x * v2.y) * inv;
    float v = (v0.x * v2.y - v2.x * v0.y) * inv;
    float w = 1.0 - u - v;
    if (u >= -0.002 && v >= -0.002 && w >= -0.002) {
        vec3 n = normalize(cross(b - a, c - a));
        if (n.z < 0.0) {
            n = -n;
        }
        float d0 = abs(v) * length(v0);
        float d1 = abs(u) * length(v1);
        float d2 = abs(w) * length(c.xy - b.xy);
        best_n = n;
        best_edge = min(d0, min(d1, d2));
        found = true;
    }
}

vec3 faceted_mesh_color(vec2 p, float t, float en, float kk) {
    vec2 wp = p * 2.45 + vec2(t * 0.055, sin(t * 0.09) * 0.08);
    vec2 base = floor(vec2(wp.x - 0.57735027 * wp.y, 1.1547005 * wp.y));
    vec3 best_n = vec3(0.0, 0.0, 1.0);
    float best_edge = 1.0;
    bool found = false;
    for (int dy = -1; dy <= 1; dy++) {
        for (int dx = -1; dx <= 1; dx++) {
            vec2 c = base + vec2(float(dx), float(dy));
            vec3 p00 = crystal_vert(c, t, en);
            vec3 p10 = crystal_vert(c + vec2(1.0, 0.0), t, en);
            vec3 p01 = crystal_vert(c + vec2(0.0, 1.0), t, en);
            vec3 p11 = crystal_vert(c + vec2(1.0, 1.0), t, en);
            tri_hit(wp, p00, p10, p11, best_n, best_edge, found);
            if (!found) {
                tri_hit(wp, p00, p11, p01, best_n, best_edge, found);
            }
            if (found) {
                break;
            }
        }
        if (found) {
            break;
        }
    }
    vec3 l1 = normalize(vec3(-0.84, 0.24, 0.50));
    vec3 l2 = normalize(vec3(0.84, -0.20, 0.50));
    float d1 = pow(max(dot(best_n, l1), 0.0), 1.45);
    float d2 = pow(max(dot(best_n, l2), 0.0), 1.45);
    float side_l = fade_out(-0.85, 0.95, p.x);
    float side_r = smoothstep(-0.95, 0.85, p.x);
    vec3 violet = mix(vec3(0.24, 0.06, 0.56), vec3(0.66, 0.26, 0.96), d1);
    vec3 magenta = mix(vec3(0.32, 0.04, 0.30), vec3(0.96, 0.16, 0.62), d2);
    float light_boost = 0.65 + 0.55 * en + 0.30 * kk;
    vec3 col = (violet * d1 * side_l + magenta * d2 * side_r) * 0.06 * light_boost;
    vec3 spec_h = normalize(vec3(0.15, 0.30, 0.94));
    float spec = pow(max(dot(best_n, spec_h), 0.0), 18.0);
    float crease = fade_out(0.0, 0.016, best_edge);
    col += mix(violet, magenta, side_r) * (spec * 0.10 + crease * 0.55) * light_boost;
    return col;
}

// The mask is premultiplied and mipmapped. It is sampled in uniform control
// flow, because a branch around `texture` leaves its mip level undefined.
vec4 sample_tribal_mask(vec2 p, float scale) {
    vec2 uv = vec2(p.x, -p.y) / max(scale, 0.001) + 0.5;
    vec2 inside = step(vec2(0.0), uv) * step(uv, vec2(1.0));
    return texture(u_mask, uv) * (inside.x * inside.y);
}

float tribal_mask_halo(vec2 p, float scale, float radius) {
    float acc = 0.0;
    for (int i = 0; i < 8; i++) {
        float a = float(i) * 0.78539816;
        vec2 off = vec2(cos(a), sin(a)) * radius;
        acc += sample_tribal_mask(p + off, scale).a;
    }
    return acc * 0.125;
}

vec3 crystal_flares_and_dust(vec2 p, float t, float en) {
    vec3 fcol = vec3(0.0);
    vec2 grid = p * 7.5 + vec2(sin(t * 0.18), t * 0.14);
    vec2 id = floor(grid);
    vec2 f = fract(grid) - 0.5 - (hash22(id) - 0.5) * 0.65;
    float lit = step(0.84, hash21(id + 3.1));
    float d = fade_out(0.0, 0.09, length(f)) * lit;
    fcol += vec3(0.95, 0.90, 1.0) * d * (0.28 + 0.35 * en);
    return fcol * (0.72 + 0.35 * en);
}

vec3 composite_tribal_mask(vec3 bg, vec2 p, float t, float en, float kk) {
    float pulse = clamp(kk, 0.0, 1.0);
    float scale = 0.44 * (1.0 + 0.06 * pulse);
    float halo_near = tribal_mask_halo(p, scale, 0.016 + 0.008 * pulse);
    float halo_wide = tribal_mask_halo(p, scale, 0.044 + 0.022 * clamp(en, 0.0, 1.2));
    float spec = sample_spec(fract(abs(polar_angle(p)) / 3.14159265 * 0.85 + t * 0.025));

    vec3 col = bg * (1.0 - 0.58 * halo_near);
    float contour = clamp(halo_near * 0.72 + halo_wide * 0.48, 0.0, 1.0);
    vec3 glow_tint = mix(vec3(0.10, 0.58, 0.72), vec3(0.72, 0.96, 0.84), spec);
    col += glow_tint * contour * (0.26 + 0.45 * en + 0.20 * pulse);

    vec4 mask = sample_tribal_mask(p, scale);
    float mask_luma = dot(mask.rgb / max(mask.a, 0.0001), vec3(0.299, 0.587, 0.114));
    vec3 lift = mask.rgb * (1.0 + smoothstep(0.35, 0.85, mask_luma) * (0.14 * en + 0.10 * pulse));
    return col * (1.0 - mask.a) + min(lift, vec3(mask.a));
}

vec3 scene() {
    float k = kick();
    float e = energy();
    vec2 p = scene_pos() * (1.0 - 0.03 * k);
    float t = u_time;

    vec3 col = faceted_mesh_color(p, t, e, k);
    col += crystal_flares_and_dust(p, t, e);
    float edge_ca = length(p) * 0.025 * k;
    col.r += edge_ca * 0.45;
    col.b += edge_ca * 0.55;
    vec3 trail = prev_at(warp_from(scene_pos(), 1.012 + 0.03 * k, 0.0), 0.40);
    vec3 bg = mix(col, max(col, trail), keep(0.35));
    return composite_tribal_mask(bg, p, t, e, k);
}

vec3 comp() {
    vec2 uv = v_uv;
    return (img(uv) + bloom(uv) * 0.15) * mix(1.0, vignette(uv), 0.6);
}
"#;
