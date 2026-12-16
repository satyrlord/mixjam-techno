//! Preserved audio files: staging and publishing the WAV assets that an import
//! keeps beside the project, and restoring a missing imported sample from them.

use super::waves::{d2_source_wave, wave_info};
use crate::{
    compat::drums,
    engine::{ImportedSample, MissingReference, MissingSample},
    library::Library,
    products::Product,
};
use sha2::{Digest, Sha256};
use std::{
    borrow::Cow,
    fmt::Write as _,
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

/// The audio that one song import keeps pending, in bytes: as much as the
/// song file itself may hold.
pub(super) const MAX_PENDING_ASSET_BYTES: usize = super::super::song_file::MIX_BYTE_LIMIT;

pub(super) static NEXT_ASSET_TEMP_ID: AtomicU64 = AtomicU64::new(0);

pub(super) fn saved_drum(data: &serde_json::Value) -> Result<(drums::Kit, drums::Pattern), String> {
    let kit: drums::Kit = serde_json::from_value(
        data.get("kit")
            .cloned()
            .ok_or("The saved drum kit is missing.")?,
    )
    .map_err(|error| format!("Cannot read the saved drum kit: {error}"))?;
    let pattern: drums::Pattern = serde_json::from_value(
        data.get("pattern")
            .cloned()
            .ok_or("The saved drum pattern is missing.")?,
    )
    .map_err(|error| format!("Cannot read the saved drum pattern: {error}"))?;
    Ok((kit, pattern))
}

pub(crate) fn restore_missing(
    sample: &MissingSample,
    library: &Library,
) -> Result<Option<ImportedSample>, String> {
    let (bytes, product, group) = match &sample.reference {
        MissingReference::External {
            path,
            origin: Some(Product::D2),
        } if path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("pxd")) =>
        {
            let wave = d2_source_wave(&path.to_string_lossy(), &[], &[], library)?;
            (wave.bytes.into_owned(), Product::D2, "Imported")
        }
        MissingReference::Generated {
            product,
            kind,
            data,
        } if kind == "native-drum" => (
            render_saved_drum(data, library, *product, sample.source_bpm)?,
            *product,
            "Groove",
        ),
        _ => return Ok(None),
    };
    store_restored_wave(sample, &bytes, product, group).map(Some)
}

fn render_saved_drum(
    data: &serde_json::Value,
    library: &Library,
    product: Product,
    bpm: f64,
) -> Result<Vec<u8>, String> {
    let (kit, pattern) = saved_drum(data)?;
    let prepared = drums::prepare_kit(&kit, library, product, std::iter::once(&pattern))?;
    encode_float_wave(&drums::render(&prepared, &pattern, bpm)?)
}

fn store_restored_wave(
    sample: &MissingSample,
    bytes: &[u8],
    product: Product,
    group: &str,
) -> Result<ImportedSample, String> {
    let (_, sample_rate) = wave_info(bytes)?;
    let destination = crate::project_io::data_root()
        .join("imported-audio")
        .join(format!("{:x}.wav", Sha256::digest(bytes)));
    preserve_wave(&destination, bytes)?;
    Ok(ImportedSample {
        id: sample.id,
        name: sample.name.clone(),
        group_name: group.into(),
        path: destination,
        source_bpm: sample.source_bpm,
        source_sample_rate: Some(sample_rate),
        origin: Some(product),
    })
}

pub(super) fn encode_float_wave(pcm: &crate::audio::Pcm) -> Result<Vec<u8>, String> {
    pcm.validate()?;
    let mut cursor = Cursor::new(Vec::new());
    {
        let mut writer = hound::WavWriter::new(
            &mut cursor,
            hound::WavSpec {
                channels: pcm.channels,
                sample_rate: pcm.sample_rate,
                bits_per_sample: 32,
                sample_format: hound::SampleFormat::Float,
            },
        )
        .map_err(|error| error.to_string())?;
        for sample in &pcm.samples {
            writer
                .write_sample(*sample)
                .map_err(|error| error.to_string())?;
        }
        writer.finalize().map_err(|error| error.to_string())?;
    }
    Ok(cursor.into_inner())
}

pub(super) fn queue_asset<'a>(
    pending: &mut Vec<(PathBuf, Cow<'a, [u8]>)>,
    total_bytes: &mut usize,
    path: PathBuf,
    bytes: impl Into<Cow<'a, [u8]>>,
) -> Result<(), String> {
    let bytes = bytes.into();
    let total = total_bytes
        .checked_add(bytes.len())
        .filter(|total| *total <= MAX_PENDING_ASSET_BYTES)
        .ok_or("The native song needs more than 500 MB of imported assets.")?;
    pending.push((path, bytes));
    *total_bytes = total;
    Ok(())
}

pub(super) fn sha256_bytes(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}

pub(super) fn hex_digest(digest: &[u8; 32]) -> String {
    let mut text = String::with_capacity(64);
    for byte in digest {
        let _ = write!(text, "{byte:02x}");
    }
    text
}

pub(super) fn preserve_wave(path: &Path, bytes: &[u8]) -> Result<(), String> {
    preserve_wave_with_digest(path, bytes, None)
}

pub(super) fn preserve_wave_with_digest(
    path: &Path,
    bytes: &[u8],
    digest: Option<&[u8; 32]>,
) -> Result<(), String> {
    run_unless_already_verified(path, bytes, digest, || {
        let temporary = stage_asset(path, bytes)?;
        publish_staged_asset(&temporary, path, bytes, digest)
    })
}

fn run_unless_already_verified(
    path: &Path,
    bytes: &[u8],
    digest: Option<&[u8; 32]>,
    action: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    if path.try_exists().map_err(|error| error.to_string())? {
        return verify_existing_asset(path, bytes, digest);
    }
    action()
}

pub(super) fn stage_asset(path: &Path, bytes: &[u8]) -> Result<PathBuf, String> {
    fs::create_dir_all(path.parent().ok_or("The imported audio path is invalid.")?)
        .map_err(|error| error.to_string())?;
    let name = path
        .file_name()
        .ok_or("The imported asset filename is invalid.")?
        .to_string_lossy();
    let sequence = NEXT_ASSET_TEMP_ID.fetch_add(1, Ordering::Relaxed);
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let temporary = path.with_file_name(format!(
        ".{name}.{}.{timestamp}.{sequence}.tmp",
        std::process::id()
    ));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)
        .map_err(|error| error.to_string())?;
    if let Err(error) = file.write_all(bytes).and_then(|_| file.sync_all()) {
        drop(file);
        let _ = fs::remove_file(&temporary);
        return Err(error.to_string());
    }
    drop(file);
    Ok(temporary)
}

fn publish_without_hard_link(
    temporary: &Path,
    path: &Path,
    bytes: &[u8],
    digest: Option<&[u8; 32]>,
) -> Result<(), String> {
    run_unless_already_verified(path, bytes, digest, || {
        publish_new_or_verify_race(temporary, path, bytes, digest)
    })
}

fn publish_new_or_verify_race(
    temporary: &Path,
    path: &Path,
    bytes: &[u8],
    digest: Option<&[u8; 32]>,
) -> Result<(), String> {
    match crate::atomic_file::publish_new(temporary, path) {
        Ok(()) => Ok(()),
        Err(_) if path.try_exists().unwrap_or(false) => verify_existing_asset(path, bytes, digest),
        Err(error) => Err(format!("Cannot publish the imported asset: {error}")),
    }
}

// Publish the complete stage without replacing an existing path. On Windows,
// filesystems without hard links can use a same-directory rename.
pub(super) fn publish_staged_asset(
    temporary: &Path,
    path: &Path,
    bytes: &[u8],
    digest: Option<&[u8; 32]>,
) -> Result<(), String> {
    let result = match fs::hard_link(temporary, path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            verify_existing_asset(path, bytes, digest)
        }
        Err(_) => publish_without_hard_link(temporary, path, bytes, digest),
    };
    let _ = fs::remove_file(temporary);
    result
}

#[cfg(test)]
pub(super) fn publish_asset_directly(
    path: &Path,
    bytes: &[u8],
    digest: Option<&[u8; 32]>,
) -> Result<(), String> {
    if path.try_exists().map_err(|error| error.to_string())? {
        return verify_existing_asset(path, bytes, digest);
    }
    crate::atomic_file::write_new(path, bytes).or_else(|error| {
        if path.try_exists().unwrap_or(false) {
            verify_existing_asset(path, bytes, digest)
        } else {
            Err(format!("Cannot publish the imported asset: {error}"))
        }
    })
}

fn verify_existing_asset(
    path: &Path,
    bytes: &[u8],
    digest: Option<&[u8; 32]>,
) -> Result<(), String> {
    let file = fs::File::open(path).map_err(|error| error.to_string())?;
    let expected = bytes.len() as u64;
    if file.metadata().map_err(|error| error.to_string())?.len() != expected {
        return Err("An imported asset hash path already contains different data.".into());
    }
    let expected_hash = digest.copied().unwrap_or_else(|| sha256_bytes(bytes));
    if matches_asset_contents(file, expected, expected_hash).map_err(|error| error.to_string())? {
        Ok(())
    } else {
        Err("An imported asset hash path already contains different data.".into())
    }
}

fn matches_asset_contents(
    source: impl Read,
    expected: u64,
    expected_hash: [u8; 32],
) -> std::io::Result<bool> {
    let mut hasher = Sha256::new();
    // An external writer can grow the file after the metadata length check.
    let length = std::io::copy(&mut source.take(expected + 1), &mut hasher)?;
    let actual_hash: [u8; 32] = hasher.finalize().into();
    Ok(length == expected && actual_hash == expected_hash)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asset_verification_reads_one_byte_past_the_expected_prefix() {
        let bytes = b"known";
        let expected = bytes.len() as u64;
        let digest = sha256_bytes(bytes);
        assert!(matches_asset_contents(bytes.as_slice(), expected, digest).unwrap());

        let mut grown = Cursor::new(b"known extra bytes");
        assert!(!matches_asset_contents(&mut grown, expected, digest).unwrap());
        assert_eq!(grown.position(), expected + 1);
    }
}
