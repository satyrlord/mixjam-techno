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

    /// Balanced 4-band split `[bass, low_mid, high_mid, treble]` with
    /// soft-knee bass compression so heavy sub/kick energy does not wash out
    /// mid/high tunnel elements. Zero input in any band produces exact `0.0`.
    pub(super) fn split_bands(&self, slow: [f32; 4]) -> [f32; 4] {
        let raw0 = slow[0] * 0.50 + self.fast[0] * 0.28 + self.punch[0] * 0.34;
        let raw1 = (slow[1] * 0.44 + self.fast[1] * 0.40 + self.punch[1] * 0.36) * 1.18;
        let raw2 = (slow[2] * 0.38 + self.fast[2] * 0.44 + self.punch[2] * 0.42) * 1.38;
        let raw3 = (slow[3] * 0.30 + self.fast[3] * 0.48 + self.punch[3] * 0.52) * 1.62;
        [
            compress_band(raw0, 0.72, 0.56),
            compress_band(raw1, 0.74, 0.42),
            compress_band(raw2, 0.68, 0.40),
            compress_band(raw3, 0.62, 0.42),
        ]
    }

    /// Equal-weight transient + spectral flux activity across all 4 bands (`0..=1`).
    pub(super) fn balanced_activity(&self) -> f32 {
        let punch = 0.25 * (self.punch[0] + self.punch[1] + self.punch[2] + self.punch[3]);
        (self.flux * 0.55 + punch * 0.45).clamp(0.0, 1.0)
    }
}

fn compress_band(raw: f32, knee: f32, slope: f32) -> f32 {
    if !raw.is_finite() || raw <= 0.0 {
        return 0.0;
    }
    (raw / (knee + slope * raw)).clamp(0.0, 1.0)
}
