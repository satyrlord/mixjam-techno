pub mod agent;
pub mod album_review;
pub mod analysis;
pub mod application;
mod atomic_file;
pub mod audio;
pub mod automation;
pub mod catalog;
pub mod categories;
pub mod compat;
pub mod compressor;
pub mod drive;
pub mod ducker;
pub mod effects;
pub mod engine;
pub mod eq;
mod fft;
pub mod fx;
pub mod legacy_mix;
pub mod library;
pub mod master;
pub mod mixjam;
pub mod options;
mod peaks;
pub mod playback_quality;
pub mod products;
pub mod project_io;
pub mod recording;
pub mod runtime_data;
pub mod sample_edit;
mod source_tempo;
pub mod synth;
#[cfg(test)]
mod test_folder;
mod unique_json;
pub mod video_export;
mod wav;

/// Application version: manual major and build-time Git commit count.
pub const APP_VERSION: &str = env!("MIXJAM_APP_VERSION");

#[cfg(all(test, feature = "gui"))]
extern crate self as mixjam_techno;
#[cfg(all(test, feature = "gui"))]
mod ui_icons;
#[cfg(all(test, feature = "gui"))]
mod ui_test_harness {
    include!("ui.rs");
    #[path = "../ui/album_review_tests.rs"]
    mod album_review_tests;
    #[path = "../ui/name_parity_tests.rs"]
    mod name_parity_tests;
    #[path = "../ui/tests/mod.rs"]
    mod tests;
    #[path = "../ui/window_lifecycle_tests.rs"]
    mod window_lifecycle_tests;
}
