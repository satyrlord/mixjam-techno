//! Shared 3D helpers and pure-shader fragment bodies adapted under MIT License from:
//! - `octopus7/rustlab` (`sfxlab`, MIT License, Copyright (c) 2026 octopus7)
//! - `kevinraymond/fosfora` (MIT OR Apache-2.0, Copyright (c) 2025-2026 Kevin Raymond)
//! - `gokayfem/glsl-studies` (MIT License, Copyright (c) 2026 Gökay Aydoğan)

pub(super) const HELPERS: &str = include_str!("three_d_shaders/helpers.glsl");

// octopus7/rustlab (MIT)
pub(super) const STARLIGHT_RUSH_BODY: &str = include_str!("three_d_shaders/starlight-rush.glsl");
pub(super) const TESSERACT_BODY: &str = include_str!("three_d_shaders/tesseract.glsl");
pub(super) const KALEIDOSCOPE_BODY: &str = include_str!("three_d_shaders/kaleidoscope.glsl");
pub(super) const SINGULARITY_BODY: &str = include_str!("three_d_shaders/singularity.glsl");
pub(super) const BALL_LIGHTNING_BODY: &str = include_str!("three_d_shaders/ball-lightning.glsl");
pub(super) const NIGHT_RIFT_BODY: &str = include_str!("three_d_shaders/night-rift.glsl");
pub(super) const CYMATIC_SEAL_BODY: &str = include_str!("three_d_shaders/cymatic-seal.glsl");
pub(super) const PULSAR_BODY: &str = include_str!("three_d_shaders/pulsar.glsl");
pub(super) const CHRONOSHATTER_BODY: &str = include_str!("three_d_shaders/chronoshatter.glsl");
pub(super) const FLUX_GYROSCOPE_BODY: &str = include_str!("three_d_shaders/flux-gyroscope.glsl");
pub(super) const MERCURIAL_KNOT_BODY: &str = include_str!("three_d_shaders/mercurial-knot.glsl");
pub(super) const REVERBERATION_BODY: &str = include_str!("three_d_shaders/reverberation.glsl");
pub(super) const SOLAR_ECLIPSE_BODY: &str = include_str!("three_d_shaders/solar-eclipse.glsl");
pub(super) const STARBIRTH_NEBULA_BODY: &str =
    include_str!("three_d_shaders/starbirth-nebula.glsl");
pub(super) const KILONOVA_BODY: &str = include_str!("three_d_shaders/kilonova.glsl");
pub(super) const FIRE_PRISM_BODY: &str = include_str!("three_d_shaders/fire-prism.glsl");
pub(super) const VITAL_HELIX_BODY: &str = include_str!("three_d_shaders/vital-helix.glsl");

// kevinraymond/fosfora (MIT)
pub(super) const VOLUMETRIC_THUNDERCLOUDS_BODY: &str =
    include_str!("three_d_shaders/volumetric-thunderclouds.glsl");

// gokayfem/glsl-studies (MIT)
pub(super) const CHLADNI_PLATE_BODY: &str = include_str!("three_d_shaders/chladni-plate.glsl");
pub(super) const CROSSED_LASERS_BODY: &str = include_str!("three_d_shaders/crossed-lasers.glsl");
pub(super) const MERCURY_SINGULARITY_BODY: &str =
    include_str!("three_d_shaders/mercury-singularity.glsl");
pub(super) const SUPERNOVA_ECHO_BODY: &str = include_str!("three_d_shaders/supernova-echo.glsl");

/// Returns `true` when `body` calls the shared `td_*` 3D helper library.
pub(super) fn needs_helpers(body: &str) -> bool {
    body.contains("td_")
}
