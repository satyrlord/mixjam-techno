//! The audio values that drive the shaders.

use mixjam_techno::application::analysis::BandFeatures;

/// The audio values that move the shaders' pictures.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Drivers {
    pub(super) fast: [f32; 4],
    pub(super) punch: [f32; 4],
    pub(super) level: f32,
    pub(super) flux: f32,
}

impl Drivers {
    pub(super) fn of(bands: &BandFeatures) -> Self {
        Self {
            fast: bands.fast,
            punch: bands.punch,
            level: bands.level,
            flux: bands.flux,
        }
    }

    /// How fast the shaders' clock runs.
    pub(super) fn energy(&self) -> f32 {
        (self.level * 0.65 + self.fast[0] * 0.35 + self.punch[0] * 0.25).clamp(0.0, 1.3)
    }
}
