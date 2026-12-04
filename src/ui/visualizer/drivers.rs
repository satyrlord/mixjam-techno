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

    /// Transient and rhythmic activity across all four bands plus spectral flux (`0..=1`).
    pub(super) fn activity(&self) -> f32 {
        let punch = self.punch[0] * 0.45
            + self.punch[1] * 0.20
            + self.punch[2] * 0.20
            + self.punch[3] * 0.15;
        (self.flux * 0.55 + punch * 0.45).clamp(0.0, 1.0)
    }

    /// How smooth and sustained the sound is (`1.0` for steady pads, `0.0` for sharp hits).
    pub(super) fn smoothness(&self) -> f32 {
        1.0 - self.activity()
    }

    /// Smoothness-aware animation drive: quiet passages and smooth pads glide
    /// slowly, while percussive passages accelerate cleanly.
    pub(super) fn motion_drive(&self) -> f32 {
        let activity = self.activity();
        let sustained = self.level * (0.28 + 0.72 * activity);
        let transient = self.fast[0] * 0.18 * (0.35 + 0.65 * activity) + self.punch[0] * 0.22;
        (sustained + transient).clamp(0.0, 1.3)
    }
}
