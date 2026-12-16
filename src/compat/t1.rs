//! Import the recovered T1 profile as editable common-project clips.
use super::gen1::{Grid, Import, Kit, Wave};
use crate::{
    engine::{Project, TICKS_PER_BAR, normalize_import},
    library::{Library, decode_1252},
    products::Product,
};
use legacy_format::{
    imports::{self, ByteText, MixFooter},
    mix::Mix,
    playback::FileSample,
    timeline,
};
use std::path::{Path, PathBuf};

const PACKED_BYTE_LIMIT: usize = legacy_format::packed::MAX_PACKED_BYTES as usize;
/// The original loader holds a file's byte length in a signed 32-bit value.
const WAV_BYTE_LIMIT: usize = legacy_format::playback::NATIVE_FILE_BYTES as usize;
const SOURCE_BPM: f64 = 180.0;
const DEFAULT_KIT_REGIONS: [(u16, u16); 3] = [(4400, 4999), (5000, 5624), (5625, 6299)];

pub fn load(path: &Path, library: &Library) -> Result<Project, String> {
    let bytes = super::song_file::read_song_file(path)?;
    let mix = Mix::parse(&bytes).map_err(|error| format!("Cannot read the T1 MIX: {error}"))?;
    load_grid(path, library, &mix)
}

pub(crate) fn load_player(path: &Path, library: &mut Library) -> Result<Project, String> {
    let bytes = super::song_file::read_song_file(path)?;
    let mix = Mix::parse(&bytes).map_err(|error| format!("Cannot read the T1 MIX: {error}"))?;
    let ids = mix
        .events()
        .map(|event| Product::T1.global_sample_id(u32::from(event.sample_id)))
        .collect::<Result<_, _>>()?;
    library.load_song_ids(&ids, &[]);
    load_grid(path, library, &mix)
}

fn load_grid(path: &Path, library: &Library, mix: &Mix) -> Result<Project, String> {
    let (native, native_notice) = native_catalog(library);
    let installed = library.has_original_provider(Product::T1);
    let mut project = convert(mix, path, library, |id| {
        resolve_sample(id, library, installed, native.as_ref())
    })?;
    if let Some(notice) = native_notice {
        project.source_notices.push(notice);
    }
    Ok(project)
}

type NativeCatalog<'a> = (&'a Path, legacy_format::library::Library);

fn native_catalog(library: &Library) -> (Option<NativeCatalog<'_>>, Option<String>) {
    let root = library.source_root(Product::T1);
    let mut native_notice = None;
    let native = root
        .filter(|_| !library.is_wav_product(Product::T1))
        // Without readable catalogs, spans come from the registered samples.
        .and_then(|root| match legacy_format::library::Library::load(root) {
            Ok(native) => Some((root, native)),
            Err(error) => {
                native_notice = Some(format!(
                    "Cannot read the installed {} sample catalog: {error}",
                    Product::T1.label()
                ));
                None
            }
        });
    (native, native_notice)
}

fn resolve_sample(
    native_id: u16,
    library: &Library,
    installed: bool,
    native: Option<&NativeCatalog<'_>>,
) -> Result<(u32, u32), String> {
    let (global_id, sample) = registered_sample(native_id, library, installed, native.is_some())?;
    let bars = match native {
        Some((root, catalog)) => native_sample_bars(native_id, root, catalog)?,
        None => sample.bars,
    };
    Ok((global_id, bars))
}

fn registered_sample(
    native_id: u16,
    library: &Library,
    installed: bool,
    packed: bool,
) -> Result<(u32, &crate::library::Sample), String> {
    let global_id = Product::T1.global_sample_id(u32::from(native_id))?;
    let sample = library.sample_by_id(global_id).ok_or_else(|| {
        library.describe_missing_with(Product::T1, u32::from(native_id), installed)
    })?;
    if sample.source_bpm != SOURCE_BPM
        || (packed && sample.sample_rate != legacy_format::NATIVE_SAMPLE_RATE)
    {
        return Err(format!(
            "T1 sample {native_id} has incompatible source timing in the active library."
        ));
    }
    Ok((global_id, sample))
}

fn native_sample_bars(
    native_id: u16,
    root: &Path,
    native: &legacy_format::library::Library,
) -> Result<u32, String> {
    let metadata = native
        .sample(native_id)
        .ok_or_else(|| format!("T1 sample {native_id} is not in the installed catalog."))?;
    let catalog_path = Path::new("\x50XD").join(&metadata.path);
    let source_bytes = read_bounded(&root.join(&catalog_path), PACKED_BYTE_LIMIT, "T1 sample")?;
    // The original's path range applies to the path inside the product,
    // not to the folder where this copy is kept.
    FileSample::from_bytes(&catalog_path, &source_bytes)
        .map_err(|error| format!("Cannot use T1 sample {native_id}: {error}"))?;
    Ok(metadata.nominal_bars)
}

/// Resolve each native source once, then use the recovered scheduler unchanged.
fn convert(
    mix: &Mix,
    mix_path: &Path,
    library: &Library,
    resolve_native: impl FnMut(u16) -> Result<(u32, u32), String>,
) -> Result<Project, String> {
    convert_with_catalog(mix, mix_path, library, resolve_native, |native_id| {
        crate::catalog::identity(Product::T1, native_id)
    })
}

fn convert_with_catalog<'a>(
    mix: &Mix,
    mix_path: &Path,
    library: &Library,
    mut resolve_native: impl FnMut(u16) -> Result<(u32, u32), String>,
    identity: impl Fn(u32) -> Option<&'a crate::catalog::WaveMetadata>,
) -> Result<Project, String> {
    let (footer, title) = read_footer(mix, mix_path)?;
    let mut grid = Grid::new(
        Product::T1,
        SOURCE_BPM,
        title,
        footer.routes,
        mix.events()
            .map(|event| (event.row, event.track, event.sample_id)),
    );
    let base = mix_path.parent().unwrap_or(Path::new("."));
    for record in &footer.imports {
        if grid.needs_import(record.source_id, library) {
            import_wave(&mut grid, record, base, library)?;
        }
    }
    grid.resolve_remaining(mix.events().map(|event| event.sample_id), |grid, id| {
        resolve_source(
            grid,
            id,
            &footer.kit_regions,
            &mut resolve_native,
            &identity,
        )
    })?;
    schedule(grid, mix)
}

fn read_footer(mix: &Mix, mix_path: &Path) -> Result<(MixFooter, String), String> {
    if let Some(event) = mix
        .events()
        .find(|event| event.row >= legacy_format::editing::EDITABLE_ROWS)
    {
        return Err(format!(
            "The T1 MIX has sample {} in its nonplayable guard row. Remove that placement before import.",
            event.sample_id
        ));
    }
    let footer = MixFooter::parse(mix)
        .map_err(|error| format!("Cannot read the T1 MIX sample references: {error}"))?;
    let title = decode_1252(&footer.title.0);
    let title = if title.is_empty() || title == "\x52ave \x65Jay 1.01" {
        super::gen1::file_title(mix_path)
    } else {
        title
    };
    Ok((footer, title))
}

fn import_wave(
    grid: &mut Grid,
    record: &imports::ImportedSample,
    base: &Path,
    library: &Library,
) -> Result<(), String> {
    let source_id = record.source_id;
    let saved = import_reference_path(&record.path, base);
    let labels = record.labels.each_ref().map(|text| decode_1252(&text.0));
    let raw_path = decode_1252(&record.path.0);
    let path = saved.as_deref().unwrap_or_else(|_| Path::new(&raw_path));
    let category = decode_1252(&record.category.0);
    let wave = Import {
        source_id,
        name: import_name(&labels, path, source_id),
        group: category.clone(),
        labels,
        raw_path,
        category,
    };
    grid.import(wave, saved, |saved, raw| {
        read_wave(saved, raw, library, source_id)
    })
}

fn read_wave(saved: &Path, raw: &str, library: &Library, source_id: u16) -> Result<Wave, String> {
    let (path, candidates) =
        super::import_support::find_file(saved, &raw.replace('\\', "/"), library)?;
    let bytes = read_bounded(&path, WAV_BYTE_LIMIT, "T1 imported WAV")?;
    legacy_format::playback::check_wave(Path::new("import.wav"), &bytes).map_err(|error| {
        format!(
            "Cannot use T1 imported sample {source_id} at {}: {error}",
            path.display()
        )
    })?;
    let duration = legacy_format::playback::wave_duration_bytes(&bytes)
        .map_err(|error| format!("Cannot read T1 imported WAV timing: {error}"))?;
    let bars = imports::imported_nominal_bars(duration)
        .map_err(|error| format!("Cannot schedule T1 imported WAV: {error}"))?;
    Ok(Wave {
        path,
        bars,
        rate: legacy_format::NATIVE_SAMPLE_RATE,
        candidates,
    })
}

fn import_name(labels: &[String; 2], path: &Path, source_id: u16) -> String {
    let name = labels.join(" ");
    if !name.trim().is_empty() {
        return name.trim().to_owned();
    }
    path.file_stem()
        .map(|stem| stem.to_string_lossy().trim().to_owned())
        .filter(|stem| !stem.is_empty() && !stem.chars().any(char::is_control))
        .unwrap_or_else(|| format!("Sample {source_id}"))
}

fn unresolved_kit(regions: &[imports::KitRegion], native: u16) -> Option<Kit> {
    let (_, region) = regions.iter().enumerate().find(|(index, region)| {
        let (first, last) = DEFAULT_KIT_REGIONS[*index];
        (region.first_id..=region.last_id).contains(&native)
            && (!region.name.0.is_empty() || region.first_id != first || region.last_id != last)
    })?;
    Some(Kit {
        first: region.first_id,
        last: region.last_id,
        name: decode_1252(&region.name.0),
        matched: false,
    })
}

fn resolve_source<'a>(
    grid: &mut Grid,
    native: u16,
    regions: &[imports::KitRegion],
    resolve: &mut impl FnMut(u16) -> Result<(u32, u32), String>,
    identity: &impl Fn(u32) -> Option<&'a crate::catalog::WaveMetadata>,
) -> Result<(u32, u32), String> {
    let source = if let Some(kit) = unresolved_kit(regions, native) {
        let (id, bars, _) = grid.unresolved_kit(native, kit)?;
        (id, bars)
    } else {
        match resolve(native) {
            Ok(source) => source,
            Err(reason) => {
                let (id, bars, _) =
                    grid.placeholder(native, reason, identity(u32::from(native)), None)?;
                (id, bars)
            }
        }
    };
    Ok(source)
}

fn schedule(mut grid: Grid, mix: &Mix) -> Result<Project, String> {
    let scheduled = timeline::schedule(mix, |native_id| grid.bars(native_id))
        .map_err(|error| format!("Cannot schedule the T1 MIX: {error}"))?;
    if scheduled.len() != mix.events().count() {
        return Err(
            "The T1 MIX contains placements that the recovered scheduler cannot play.".into(),
        );
    }
    for event in scheduled {
        let sample_id = grid
            .sample_id(event.sample_id)
            .ok_or("A scheduled T1 sample has no resolved source.")?;
        grid.add_clip(
            sample_id,
            event.track,
            frame_to_tick(event.start_frame)?,
            frame_to_tick(event.limit_frames)?,
        );
    }
    normalize_import(grid.project)
}

fn frame_to_tick(frame: u64) -> Result<u32, String> {
    let scaled = frame
        .checked_mul(u64::from(TICKS_PER_BAR))
        .ok_or("The T1 timeline exceeds the supported range.")?;
    if !scaled.is_multiple_of(u64::from(timeline::FRAMES_PER_BAR)) {
        return Err("The T1 timeline cannot be represented at the project tick resolution.".into());
    }
    u32::try_from(scaled / u64::from(timeline::FRAMES_PER_BAR))
        .map_err(|_| "The T1 timeline exceeds the supported range.".into())
}

fn import_reference_path(raw: &ByteText, base: &Path) -> Result<PathBuf, String> {
    if raw.0.is_empty() || raw.0.iter().any(|byte| *byte < 32 || *byte == 127) {
        return Err("The T1 imported sample path is empty or contains a control byte.".into());
    }
    super::import_support::resolve_project_path(
        &decode_1252(&raw.0),
        base,
        "T1",
        "The T1 imported sample needs an absolute drive or a relative project path.",
    )
}

use super::song_file::read_bounded_file as read_bounded;

#[cfg(test)]
mod tests;
