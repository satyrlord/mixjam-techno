//! Saving a song, with each product provider recorded as the folder that holds its files.
use super::{data_root, has_song_extension, retained::retain_native_provider};
use crate::{
    engine::{ImportedSample, Project},
    library::Library,
    products::Product,
};
use std::{collections::HashSet, path::Path};

#[cfg(test)]
thread_local! {
    static PROBE_COUNT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
pub(crate) fn probe_count() -> usize {
    PROBE_COUNT.get()
}

/// [`save`] with each product provider recorded as the folder that holds the
/// song's files in this library. See [`Library::song_binding`].
pub fn save_with_library(project: &Project, library: &Library, path: &Path) -> Result<(), String> {
    save_with_library_in(project, library, path, &data_root()).map(|_| ())
}

pub(crate) fn save_with_library_rates(
    project: &Project,
    library: &Library,
    path: &Path,
) -> Result<Vec<ImportedSample>, String> {
    save_with_library_in(project, library, path, &data_root())
}

pub(super) fn save_with_library_in(
    project: &Project,
    library: &Library,
    path: &Path,
    storage: &Path,
) -> Result<Vec<ImportedSample>, String> {
    // A provider folder is retained below, so check the song first.
    project.validate()?;
    check_extension(path)?;
    let used: HashSet<_> = project.clips.iter().map(|clip| clip.sample_id).collect();
    let mut saved = project.clone();
    saved.libraries = saved
        .libraries
        .iter()
        .map(|binding| library.song_binding(binding, &used))
        .collect();
    for binding in &mut saved.libraries {
        rebind_supplemental_provider(project, library, &used, binding, storage)?;
    }
    write(saved, Some(library), path)
}

fn product_present_in_used(project: &Project, product: Product, id: u32) -> bool {
    Product::sample_key(id).is_some_and(|(own, _)| own == product)
        && project.missing_sample(id).is_none()
}

fn used_wav_files<'a>(
    project: &Project,
    library: &'a Library,
    used: &HashSet<u32>,
    product: Product,
) -> Vec<(u32, &'a Path)> {
    used.iter()
        .copied()
        .filter(|&id| product_present_in_used(project, product, id))
        .filter_map(|id| Some((id, library.sample_by_id(id)?.wav_path.as_deref()?)))
        .collect()
}

fn uses_packed_samples(
    project: &Project,
    library: &Library,
    used: &HashSet<u32>,
    product: Product,
) -> bool {
    library.has_original_provider(product)
        && used.iter().any(|&id| {
            product_present_in_used(project, product, id)
                && library
                    .sample_by_id(id)
                    .is_some_and(|sample| sample.wav_path.is_none())
        })
}

fn rebind_supplemental_provider(
    project: &Project,
    library: &Library,
    used: &HashSet<u32>,
    binding: &mut crate::products::LibraryBinding,
    storage: &Path,
) -> Result<(), String> {
    let files = used_wav_files(project, library, used, binding.product);
    if files.is_empty() {
        return Ok(());
    }
    if uses_packed_samples(project, library, used, binding.product) {
        return Err(format!(
            "Cannot save {} sounds from both an original installation and supplemental WAVs. \
             This song format can save only one provider folder for each product.",
            binding.product.label()
        ));
    }
    // A packed provider never scans supplemental WAVs, including WAVs
    // inside its own folder. Retain them when no packed sound is used.
    let outside = files
        .iter()
        .any(|(_, file)| !crate::library::is_within(file, &binding.root));
    if library.has_original_provider(binding.product) || outside {
        binding.root = retain_native_provider(binding.product, files, storage)?;
    }
    Ok(())
}

/// A saved song references its used audio, not every sound in the browser palette.
pub fn save(project: &Project, path: &Path) -> Result<(), String> {
    check_extension(path)?;
    write(project.clone(), None, path).map(|_| ())
}

fn check_extension(path: &Path) -> Result<(), String> {
    if has_song_extension(path) {
        Ok(())
    } else {
        Err("Save the song with the .mixjam extension.".into())
    }
}

fn probe_saved_rate(
    imported: &ImportedSample,
    library: Option<&Library>,
) -> Result<crate::library::Sample, String> {
    match library {
        Some(library) => library.check_import_in_library(imported),
        None => Library::check_import(imported),
    }
}

/// Write `saved` with only the sources that its clips use. The song writer
/// validates what is left.
fn write(
    mut saved: Project,
    library: Option<&Library>,
    path: &Path,
) -> Result<Vec<ImportedSample>, String> {
    saved.prune_sample_conflicts();
    let used: HashSet<_> = saved.clips.iter().map(|clip| clip.sample_id).collect();
    saved
        .imported_samples
        .retain(|sample| used.contains(&sample.id));
    let mut resolved_rates = Vec::new();
    // Only the imports that the song keeps are read for their rate.
    for imported in &mut saved.imported_samples {
        if imported.source_sample_rate.is_none() {
            #[cfg(test)]
            PROBE_COUNT.set(PROBE_COUNT.get() + 1);
            if let Ok(ready) = probe_saved_rate(imported, library) {
                imported.source_sample_rate = Some(ready.sample_rate);
                resolved_rates.push(imported.clone());
            }
        }
    }
    saved
        .missing_samples
        .retain(|sample| used.contains(&sample.id));
    saved.libraries.retain(|binding| {
        saved.clips.iter().any(|clip| {
            Product::sample_key(clip.sample_id)
                .is_some_and(|(product, _)| product == binding.product)
        })
    });
    crate::mixjam::save(&saved, path)?;
    Ok(resolved_rates)
}
