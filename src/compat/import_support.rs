//! Shared helpers for native imports: the saved import paths and the inferred
//! bar length of an unresolved source.
//!
//! A song file is not trusted. Both importers refuse network and device path
//! forms before looking up the saved sample.
pub(super) use crate::safe_path::{saved_drive_file, saved_drive_path, saved_path};
use crate::{engine::MissingReference, library::Library, products::Product};
use std::path::{Path, PathBuf};

/// A native import whose saved path requires an explicit WAV choice.
pub const UNRESOLVED_IMPORT_PATH: &str = "unresolved-import-path";

/// Keep the rejected path as data. An external reference would be tried
/// again by the common song opener, and an empty path identifies no file.
pub(super) fn rejected_reference(product: Product, path: &str, source_id: u16) -> MissingReference {
    let data = if path.is_empty() {
        serde_json::json!({"saved_path": path, "source_id": source_id})
    } else {
        serde_json::json!({"saved_path": path})
    };
    MissingReference::Generated {
        product,
        kind: UNRESOLVED_IMPORT_PATH.into(),
        data,
    }
}

/// Return the saved path text and the ID of an unnamed source, for manual resolution.
pub fn rejected_import_path(reference: &MissingReference) -> Option<(&str, Option<u16>)> {
    let MissingReference::Generated { kind, data, .. } = reference else {
        return None;
    };
    if kind != UNRESOLVED_IMPORT_PATH {
        return None;
    }
    let path = data.get("saved_path")?.as_str()?;
    let source_id = data
        .get("source_id")
        .and_then(serde_json::Value::as_u64)
        .and_then(|id| u16::try_from(id).ok());
    Some((path, source_id))
}

pub(super) fn resolve_project_path(
    text: &str,
    base: &Path,
    product_label: &str,
    drive_error: &str,
) -> Result<PathBuf, String> {
    saved_path(
        text,
        || {
            if base.is_absolute() {
                Ok(base.to_path_buf())
            } else {
                std::env::current_dir()
                    .map(|dir| dir.join(base))
                    .map_err(|error| {
                        format!("Cannot resolve the {product_label} project folder: {error}")
                    })
            }
        },
        drive_error,
    )
}

pub(crate) fn read_wave_trailer(
    reader: &mut legacy_format::ByteReader<'_>,
    metadata: &mut std::collections::BTreeMap<String, String>,
    truncated_error: &str,
    span_error: &str,
) -> Result<u32, String> {
    let word1 = reader.u16().map_err(|_| truncated_error.to_owned())?;
    metadata.insert("Native metadata word 1".into(), word1.to_string());
    let bars = reader.u32().map_err(|_| truncated_error.to_owned())?;
    metadata.insert("Declared bars".into(), bars.to_string());
    let declared_ticks = declared_ticks_from_bars(bars, span_error)?;
    let word2 = reader.u16().map_err(|_| truncated_error.to_owned())?;
    metadata.insert("Native metadata word 2".into(), word2.to_string());
    Ok(declared_ticks)
}

pub(crate) fn declared_ticks_from_bars(bars: u32, error: &str) -> Result<u32, String> {
    bars.checked_mul(crate::engine::TICKS_PER_BAR)
        .filter(|ticks| (1..=crate::engine::MAX_TICKS).contains(ticks))
        .ok_or_else(|| error.to_owned())
}

/// Find the file of a saved import path. It is the saved path itself when
/// that file exists, else the best match among the library's WAV files.
pub(super) fn find_file(
    path: &Path,
    reference: &str,
    library: &Library,
) -> Result<(PathBuf, Vec<PathBuf>), String> {
    if path.is_file() {
        return Ok((path.to_path_buf(), Vec::new()));
    }
    let candidates = library.find_wav_candidates(reference)?;
    let path = candidates
        .first()
        .cloned()
        .ok_or_else(|| format!("WAV sample {reference} is missing from the selected folder."))?;
    Ok((path, candidates))
}

/// Both grids enumerate placements in row order within each track.
/// For each sample retain its longest gap to the next start on that track.
/// A final placement with no successor contributes one bar.
pub(super) fn inferred_lengths(
    events: impl Iterator<Item = (usize, usize, u16)>,
) -> std::collections::HashMap<u16, u32> {
    let mut previous = [None; legacy_format::mix::TRACKS];
    let mut lengths = std::collections::HashMap::new();
    for (row, track, sample) in events {
        if let Some((before, id)) = previous[track].replace((row, sample)) {
            let gap = (row - before) as u32;
            let longest = lengths.entry(id).or_insert(1);
            *longest = gap.max(*longest);
        }
    }
    lengths
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inferred_bars_uses_the_longest_gap_to_the_next_row_of_the_track() {
        let events = [(0, 0, 5), (1, 1, 5), (3, 0, 6), (10, 0, 5), (11, 0, 7)];
        let lengths = inferred_lengths(events.into_iter());
        assert_eq!(lengths[&5], 3);
        assert_eq!(lengths[&6], 7);
        assert!(!lengths.contains_key(&7));
    }
}
