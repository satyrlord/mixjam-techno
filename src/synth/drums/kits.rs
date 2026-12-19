//! Drum rosters in lane order. Each profile supplies both the fixed sound
//! character and the initial values of the editable voice controls.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DrumKitKind {
    #[default]
    TinSoldier,
    SoftThunder,
    TwinEngine,
    GrayGhost,
    DustyMosaic,
}

impl DrumKitKind {
    pub const ALL: [Self; 5] = [
        Self::TinSoldier,
        Self::SoftThunder,
        Self::TwinEngine,
        Self::GrayGhost,
        Self::DustyMosaic,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::TinSoldier => "Tin Soldier",
            Self::SoftThunder => "Soft Thunder",
            Self::TwinEngine => "Twin Engine",
            Self::GrayGhost => "Gray Ghost",
            Self::DustyMosaic => "Dusty Mosaic",
        }
    }

    pub(crate) const fn profiles(self) -> &'static [Profile] {
        match self {
            Self::TinSoldier => &TIN_SOLDIER,
            Self::SoftThunder => &SOFT_THUNDER,
            Self::TwinEngine => &TWIN_ENGINE,
            Self::GrayGhost => &GRAY_GHOST,
            Self::DustyMosaic => &DUSTY_MOSAIC,
        }
    }

    pub const fn voice_count(self) -> usize {
        self.profiles().len()
    }

    pub fn voice_name(self, index: usize) -> &'static str {
        self.profiles()
            .get(index)
            .map_or("Unknown voice", |profile| profile.id.name())
    }

    pub fn map_voice(self, index: usize, target: Self) -> Option<usize> {
        let id = self.profiles().get(index)?.id;
        target.profiles().iter().position(|p| id.maps_to(p.id))
    }

    /// Immutable reset values for controls. Build the rosters just once.
    pub fn defaults(self) -> &'static super::DrumState {
        static KITS: std::sync::OnceLock<[super::DrumState; 5]> = std::sync::OnceLock::new();
        &KITS.get_or_init(|| Self::ALL.map(super::DrumState::new))[self as usize]
    }

    /// Longest setting of the voice Decay control, in seconds.
    pub const fn max_decay(self) -> f32 {
        match self {
            Self::TinSoldier => 2.0,
            _ => 3.0,
        }
    }

    pub const fn choke_ms(self) -> u32 {
        match self {
            Self::SoftThunder => 5,
            _ => 4,
        }
    }

    /// Choke pairs are reciprocal. Only Soft Thunder has a Sub kick and
    /// only Dusty Mosaic has Conga and Bongo.
    pub fn chokes(self, a: usize, b: usize) -> bool {
        let voices = self.profiles();
        let (Some(a), Some(b)) = (voices.get(a), voices.get(b)) else {
            return false;
        };
        matches!(
            (a.id, b.id),
            (ClosedHat, OpenHat)
                | (OpenHat, ClosedHat)
                | (Kick, SubKick)
                | (SubKick, Kick)
                | (Conga, Bongo)
                | (Bongo, Conga)
        )
    }
}

/// Stable identity for matching lanes when changing kit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VoiceId {
    Kick,
    SubKick,
    Snare,
    Rim,
    Clap,
    LowTom,
    HighTom,
    Tom,
    ClosedHat,
    OpenHat,
    Ride,
    Crash,
    Hat,
    Conga,
    Bongo,
    Cowbell,
    Shaker,
    Clave,
}

impl VoiceId {
    pub const fn name(self) -> &'static str {
        [
            "Kick",
            "Sub kick",
            "Snare",
            "Rim",
            "Clap",
            "Low tom",
            "High tom",
            "Tom",
            "Closed hat",
            "Open hat",
            "Ride",
            "Crash",
            "Hat",
            "Conga",
            "Bongo",
            "Cowbell",
            "Shaker",
            "Clave",
        ][self as usize]
    }

    pub(super) fn maps_to(self, other: Self) -> bool {
        self == other || matches!((self, other), (Hat, ClosedHat) | (ClosedHat, Hat))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Body {
    Tonal,
    Noise,
    Metallic,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Profile {
    pub id: VoiceId,
    pub hz: f64,
    pub decay: f64,
    pub seed: u64,
    pub body: Body,
    /// Fixed length of the generated one-shot, zero on analog kits.
    pub seconds: f64,
    pub level: f32,
    pub pan: f32,
    pub snap: f32,
    pub punch: f32,
    pub noise: f32,
}

use Body::{Metallic, Noise, Tonal};
use VoiceId::*;

const fn voice(id: VoiceId, hz: f64, decay: f64, pan: f32, seed: u64) -> Profile {
    Profile {
        id,
        hz,
        decay,
        seed,
        body: Tonal,
        seconds: 0.0,
        level: if matches!(id, SubKick) { 0.7 } else { 0.8 },
        pan,
        snap: 0.0,
        punch: 0.0,
        noise: 0.0,
    }
}

impl Profile {
    const fn snap(self, snap: f32) -> Self {
        Self { snap, ..self }
    }

    const fn punch(self, punch: f32) -> Self {
        Self { punch, ..self }
    }

    const fn shot(self, body: Body, seconds: f64) -> Self {
        Self {
            body,
            seconds,
            ..self
        }
    }

    const fn noise(self, noise: f32) -> Self {
        Self { noise, ..self }
    }
}

const TIN_SOLDIER: [Profile; 6] = [
    voice(Kick, 52.0, 0.42, 0.0, 0x9e37_79b9).snap(0.35),
    voice(Snare, 186.0, 0.22, 0.0, 0x85eb_ca6b).snap(0.55),
    voice(Rim, 1720.0, 0.06, 0.22, 0xc2b2_ae35).snap(0.7),
    voice(Clap, 1180.0, 0.24, -0.18, 0x27d4_eb2f).snap(0.5),
    voice(ClosedHat, 6400.0, 0.055, 0.0, 0x1656_67b1).snap(0.6),
    voice(OpenHat, 6100.0, 0.48, 0.0, 0xd3a2_646c).snap(0.45),
];

const SOFT_THUNDER: [Profile; 8] = [
    voice(Kick, 48.0, 0.58, 0.0, 0x9e37_79b9).punch(0.42),
    voice(SubKick, 33.0, 0.86, 0.0, 0x7f4a_7c15).punch(0.2),
    voice(Snare, 174.0, 0.28, 0.0, 0x85eb_ca6b).punch(0.58),
    voice(Rim, 1640.0, 0.05, 0.24, 0xc2b2_ae35).punch(0.72),
    voice(LowTom, 104.0, 0.46, -0.3, 0x27d4_eb2f).punch(0.38),
    voice(HighTom, 168.0, 0.36, 0.3, 0x94d0_49bb).punch(0.4),
    voice(ClosedHat, 6800.0, 0.05, 0.0, 0x1656_67b1).punch(0.62),
    voice(OpenHat, 6300.0, 0.54, 0.0, 0xd3a2_646c).punch(0.44),
];

const TWIN_ENGINE: [Profile; 9] = [
    voice(Kick, 50.0, 0.5, 0.0, 0x9e37_79b9).shot(Tonal, 0.5),
    voice(Snare, 180.0, 0.26, 0.0, 0x85eb_ca6b).shot(Noise, 0.34),
    voice(Clap, 1220.0, 0.3, 0.0, 0x27d4_eb2f).shot(Noise, 0.36),
    voice(Rim, 1700.0, 0.05, -0.2, 0xc2b2_ae35).shot(Metallic, 0.1),
    voice(LowTom, 110.0, 0.42, -0.28, 0x94d0_49bb).shot(Tonal, 0.45),
    voice(HighTom, 176.0, 0.34, 0.28, 0x6a09_e667).shot(Tonal, 0.38),
    voice(ClosedHat, 7000.0, 0.05, 0.0, 0x1656_67b1).shot(Metallic, 0.1),
    voice(OpenHat, 6400.0, 0.5, 0.0, 0xd3a2_646c).shot(Metallic, 0.52),
    voice(Ride, 5200.0, 0.9, 0.34, 0xbb67_ae85).shot(Metallic, 0.95),
];

const GRAY_GHOST: [Profile; 7] = [
    voice(Kick, 54.0, 0.44, 0.0, 0x9e37_79b9).shot(Tonal, 0.44),
    voice(Snare, 192.0, 0.24, 0.0, 0x85eb_ca6b).shot(Noise, 0.3),
    voice(Clap, 1260.0, 0.28, 0.2, 0x27d4_eb2f).shot(Noise, 0.32),
    voice(Tom, 132.0, 0.38, -0.26, 0x94d0_49bb).shot(Tonal, 0.4),
    voice(ClosedHat, 7400.0, 0.045, 0.0, 0x1656_67b1).shot(Metallic, 0.09),
    voice(OpenHat, 6700.0, 0.46, 0.0, 0xd3a2_646c).shot(Metallic, 0.48),
    voice(Crash, 4900.0, 1.1, 0.32, 0xbb67_ae85).shot(Metallic, 1.15),
];

const DUSTY_MOSAIC: [Profile; 8] = [
    voice(Kick, 56.0, 0.4, 0.0, 0x9e37_79b9).shot(Tonal, 0.4),
    voice(Snare, 198.0, 0.22, 0.0, 0x85eb_ca6b)
        .shot(Noise, 0.28)
        .noise(0.2),
    voice(Hat, 7600.0, 0.06, 0.0, 0x1656_67b1).shot(Metallic, 0.11),
    voice(Conga, 220.0, 0.32, -0.34, 0x94d0_49bb).shot(Tonal, 0.34),
    voice(Bongo, 340.0, 0.24, 0.34, 0x6a09_e667).shot(Tonal, 0.26),
    voice(Cowbell, 820.0, 0.3, 0.22, 0xbb67_ae85).shot(Metallic, 0.32),
    voice(Shaker, 5800.0, 0.1, -0.24, 0x3c6e_f372)
        .shot(Noise, 0.16)
        .noise(0.35),
    voice(Clave, 1980.0, 0.07, 0.4, 0xa54f_f53a).shot(Tonal, 0.12),
];

#[cfg(test)]
mod tests {
    use super::DrumKitKind::*;

    #[test]
    fn only_listed_pairs_choke_and_each_pair_is_reciprocal() {
        for (kit, milliseconds, pairs) in [
            (TinSoldier, 4, &[(4, 5)][..]),
            (SoftThunder, 5, &[(0, 1), (6, 7)]),
            (TwinEngine, 4, &[(6, 7)]),
            (GrayGhost, 4, &[(4, 5)]),
            (DustyMosaic, 4, &[(3, 4)]),
        ] {
            assert_eq!(kit.choke_ms(), milliseconds);
            for a in 0..kit.voice_count() {
                for b in 0..kit.voice_count() {
                    let expected = pairs.contains(&(a.min(b), a.max(b)));
                    assert_eq!(kit.chokes(a, b), expected, "{kit:?} {a} {b}");
                }
            }
        }
    }
}
