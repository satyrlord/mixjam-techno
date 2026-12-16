//! Transactional project opening and local installation registrations.
mod data_folder;
mod open;
mod retained;
mod save;
#[cfg(test)]
mod tests;

#[cfg(test)]
pub(crate) use data_folder::save_section_bookmarks;
pub(crate) use data_folder::{
    RECENT_FILES_LIMIT, add_recent_file, is_recent_file_path, load_recent_files,
    remove_recent_file, stage_wave_config, update_recent_files, wave_config_matches,
};
pub use data_folder::{
    WaveFolderConfig, data_root, load_library_config, load_scan_cache, load_section_bookmarks,
    load_song_folder, load_wave_config, load_wave_config_in, open_wav_folders_cached,
    reference_samples_root, same_recent_file, save_library_config, save_scan_cache,
    save_song_folder, save_wave_config_in,
};
#[cfg(any(test, feature = "test-support"))]
pub(crate) use data_folder::{inherit_test_data_root, test_data_root_handle};
pub use open::{detect_product, open, open_song, resolve};
pub(crate) use open::{edit_player_song, open_player_song};
pub(crate) use retained::retain_manual_wave;
#[cfg(test)]
pub(crate) use save::probe_count;
pub(crate) use save::save_with_library_rates;
pub use save::{save, save_with_library};

fn has_song_extension(path: &std::path::Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("mixjam"))
}
