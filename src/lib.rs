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
pub mod downloads;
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
mod parameter;
mod peaks;
pub mod playback_quality;
pub mod products;
pub mod project_io;
pub mod recording;
pub mod runtime_data;
mod safe_path;
pub mod sample_edit;
mod source_tempo;
pub mod synth;
#[cfg(any(test, feature = "test-support"))]
#[doc(hidden)]
pub mod test_folder;
mod unique_json;
pub mod video_export;
mod wav;

/// Static application version from the workspace `Cargo.toml`.
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Whether this build carries the test fixtures of the `test-support`
/// feature. A release build must not.
pub const TEST_SUPPORT: bool = cfg!(feature = "test-support");
