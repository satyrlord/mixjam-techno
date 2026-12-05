//! The painted materials of Aero and Vintage: light in molded plastic, and
//! worn anodized metal. Each effect is a seeded tile or bounded geometry,
//! clipped to its surface and fixed to the screen, so the pattern stays in
//! place while a window moves. The one lamp of the hardware module lights
//! these materials too.
#[path = "material/anodized.rs"]
pub(super) mod anodized;
#[path = "material/gel.rs"]
pub(super) mod gel;
#[path = "material/light.rs"]
pub(super) mod light;
#[path = "material/metal.rs"]
pub(super) mod metal;
#[path = "material/water.rs"]
pub(super) mod water;

#[cfg(test)]
#[path = "material/tests.rs"]
mod tests;
