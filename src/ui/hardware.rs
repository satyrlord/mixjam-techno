//! The Studio hardware look: coated graphite panels, spun knobs, backlit keys,
//! and recessed displays, all painted in code. A tool opts in with
//! `theme::with_hardware`; the shared painters then draw these parts.
//!
//! One lamp at the upper left lights every part (`lamp`). Each part is a
//! seeded image, made once for each size and variant, and kept (`texture`).
#[path = "hardware/display.rs"]
pub(super) mod display;
#[path = "hardware/fader.rs"]
pub(super) mod fader;
#[path = "hardware/key.rs"]
pub(super) mod key;
#[path = "hardware/knob.rs"]
pub(super) mod knob;
#[path = "hardware/lamp.rs"]
pub(super) mod lamp;
#[path = "hardware/panel.rs"]
pub(super) mod panel;
#[path = "hardware/texture.rs"]
pub(super) mod texture;

#[cfg(test)]
#[path = "hardware/display_tests.rs"]
mod display_tests;
#[cfg(test)]
#[path = "hardware/fader_tests.rs"]
mod fader_tests;
#[cfg(test)]
#[path = "hardware/key_tests.rs"]
mod key_tests;
#[cfg(test)]
#[path = "hardware/knob_tests.rs"]
mod knob_tests;
#[cfg(test)]
#[path = "hardware/panel_tests.rs"]
mod panel_tests;
#[cfg(test)]
#[path = "hardware/raster.rs"]
pub(super) mod raster;
#[cfg(test)]
#[path = "hardware/tests.rs"]
mod tests;
