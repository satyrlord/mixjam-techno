//! Counted timeline profiles from the installed Gen 2 and Gen 3 products.
//! Unsupported generated records cause an error before a project is returned.
mod assets;
mod layout;
mod project;
#[cfg(test)]
mod tests;
mod waves;
pub(crate) use assets::restore_missing;
pub(super) use layout::native_fader_gain;
pub(crate) use layout::{
    Event, Header, Reference, Timeline, WaveReference, checked_clip_gain, clip_gain,
    native_position, native_tick_count,
};
pub(super) use project::native_source;
pub(crate) use project::{add_saved_sources, build_project};
pub(crate) use waves::{EmbeddedRecord, embedded_wave_records};
#[cfg(test)]
#[path = "chunks/import_tests.rs"]
mod import_tests;

use super::song_file::read_song_file;
use crate::{engine::Project, library::Library, products::Product};
use layout::{read_header, read_timeline};
use std::path::Path;

/// Counted imports save drive-shaped strings. If one fails the importer's
/// path checks, a later open may retry it only through the selected library.
pub(crate) fn requires_library_match(reference: &str, origin: Option<Product>) -> bool {
    matches!(
        origin,
        Some(Product::D2 | Product::D3 | Product::D4 | Product::H1 | Product::T2 | Product::T3)
    ) && reference.as_bytes().get(1) == Some(&b':')
        && super::import_support::saved_drive_path(reference).is_none()
}

pub fn load(path: &Path, product: Product, library: &Library) -> Result<Project, String> {
    let bytes = read_song_file(path)?;
    let header = read_header(&bytes, product)?;
    let raw = read_timeline(&bytes, header.after_mixer, product)?;
    build_project(path, &bytes, product, library, header, raw)
}

pub(crate) fn load_player(
    path: &Path,
    product: Product,
    library: &mut Library,
) -> Result<Project, String> {
    let bytes = read_song_file(path)?;
    let (header, timeline) = if product == Product::T2 {
        crate::legacy_mix::read_arrangement(&bytes)?
    } else {
        let header = read_header(&bytes, product)?;
        let timeline = read_timeline(&bytes, header.after_mixer, product)?;
        (header, timeline)
    };
    let mut ids = project::song_ids(&bytes, product, &header, &timeline)?;
    if product == Product::T2 {
        waves::add_stretched_sources(&mut ids, &timeline, library, crate::catalog::identities);
    }
    library.load_song_ids(&ids, &[]);
    build_project(path, &bytes, product, library, header, timeline)
}

struct SongRecord;

impl crate::compat::reader::Record for SongRecord {
    const TRUNCATED: &'static str = "The native song record is truncated.";
}

type Reader<'a> = crate::compat::reader::Reader<'a, SongRecord>;

impl<'a> Reader<'a> {
    fn block(&mut self) -> Result<&'a [u8], String> {
        let length = self.u16()? as usize;
        self.take(length)
    }
}

#[cfg(test)]
fn expected_wave_path(bytes: &[u8]) -> std::path::PathBuf {
    use sha2::{Digest, Sha256};
    crate::project_io::data_root()
        .join("imported-audio")
        .join(format!("{:x}.wav", Sha256::digest(bytes)))
}
