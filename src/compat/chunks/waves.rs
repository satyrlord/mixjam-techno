//! The audio that a song carries or names: embedded wave records, the
//! external and packed sources they resolve to, and the stretched copies that
//! some products store.

use super::{
    Reader,
    assets::{encode_float_wave, hex_digest, queue_asset, sha256_bytes},
    layout::{SENTINEL, WaveReference, first_text},
};
use crate::{
    compat::import_support::saved_drive_file, engine::TICKS_PER_BAR, library::Library,
    products::Product,
};
use std::{
    borrow::Cow,
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    io::{Cursor, Read},
    path::{Path, PathBuf},
};

/// How many embedded wave records a song may hold. The songs are read from
/// at most `MIX_BYTE_LIMIT` bytes and each record takes more than a few bytes,
/// so a real song is far below this; the bound stops a damaged count from
/// reserving memory for records that are not there.
const MAX_EMBEDDED_WAVES: usize = 100_000;

/// An external WAV file's bytes, up to the WAV size limit.
pub(super) fn read_external_wave(path: &Path) -> Result<Vec<u8>, String> {
    read_external_audio(
        path,
        crate::wav::MAX_WAV_FILE_BYTES,
        "The external audio file is larger than 4 GiB.",
    )
}

fn read_external_audio(path: &Path, max_bytes: u64, too_large: &str) -> Result<Vec<u8>, String> {
    let file = fs::File::open(path).map_err(|error| error.to_string())?;
    if file.metadata().map_err(|error| error.to_string())?.len() > max_bytes {
        return Err(too_large.into());
    }
    let mut bytes = Vec::new();
    file.take(max_bytes + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    if bytes.len() as u64 > max_bytes {
        return Err(too_large.into());
    }
    Ok(bytes)
}

pub(super) fn read_wave_extension(
    reader: &mut Reader<'_>,
    lane: usize,
    product: Product,
) -> Result<WaveReference, String> {
    let raw = reader.block()?;
    let path = validate_wave_extension_path(raw, product)?;
    // T3 saves this layout for every imported WAV, as D3 and D4 do. House saves
    // it when the path is framed and two nonempty framed labels follow.
    let labelled = match product {
        Product::D2 | Product::D3 | Product::D4 | Product::T3 => true,
        Product::H1 => framed_labels_follow(reader),
        _ => false,
    };
    if labelled && raw.ends_with(&[0, 1]) {
        return read_labelled_wave_extension(reader, path);
    }
    let mut metadata = BTreeMap::new();
    read_optional_labels(reader, &mut metadata);
    read_extension_tail(reader, lane, product, &mut metadata)?;
    Ok(WaveReference {
        path,
        declared_ticks: None,
        metadata,
    })
}

fn validate_wave_extension_path(raw: &[u8], product: Product) -> Result<String, String> {
    if !(12..=260).contains(&raw.len()) {
        return Err("The native WAV path has an unsupported length.".into());
    }
    if product == Product::D2 && !raw.ends_with(&[0, 1]) {
        return Err("The D2 imported-audio path is not framed correctly.".into());
    }
    let path = first_text(raw);
    let lower = path.to_ascii_lowercase();
    let valid_ext = lower.ends_with(".wav") || (product == Product::D2 && lower.ends_with(".pxd"));
    if path.as_bytes().get(1) != Some(&b':') || !valid_ext {
        return Err("The native audio reference is invalid.".into());
    }
    Ok(path)
}

fn framed_labels_follow(reader: &Reader<'_>) -> bool {
    // House's 12-byte `02 00 00 01` extension starts like an empty label, so
    // empty labels do not select the framed layout.
    let mut peek = Reader::at(reader.bytes(), reader.offset());
    (0..2).all(|_| {
        peek.block()
            .is_ok_and(|label| (3..=262).contains(&label.len()) && label.ends_with(&[0, 1]))
    }) && peek.take(8).is_ok()
}

fn read_labelled_wave_extension(
    reader: &mut Reader<'_>,
    path: String,
) -> Result<WaveReference, String> {
    let mut metadata = BTreeMap::new();
    for index in 0..2 {
        let label = reader.block()?;
        if !(2..=262).contains(&label.len()) || !label.ends_with(&[0, 1]) {
            return Err("The native imported-audio label is invalid.".into());
        }
        metadata.insert(format!("Native label {}", index + 1), first_text(label));
    }
    let declared_ticks = crate::compat::import_support::read_wave_trailer(
        &mut reader.0,
        &mut metadata,
        "The native song record is truncated.",
        "The native imported-audio span exceeds the supported timeline.",
    )?;
    Ok(WaveReference {
        path,
        declared_ticks: Some(declared_ticks),
        metadata,
    })
}

fn next_optional_label(bytes: &[u8], saved: usize) -> Option<(&[u8], usize)> {
    let header = bytes.get(saved..saved + 2)?;
    let length = u16::from_le_bytes(header.try_into().unwrap()) as usize;
    if !(4..=260).contains(&length) {
        return None;
    }
    let end = saved + 2 + length;
    let token = bytes.get(saved + 2..end)?;
    let text = token.split(|byte| *byte == 0).next().unwrap_or_default();
    if text.is_empty() || text.iter().any(|byte| !matches!(*byte, 9 | 32..=126)) {
        return None;
    }
    Some((token, end))
}

fn read_optional_labels(reader: &mut Reader<'_>, metadata: &mut BTreeMap<String, String>) {
    for index in 0..3 {
        let Some((token, next_offset)) = next_optional_label(reader.bytes(), reader.offset())
        else {
            break;
        };
        metadata.insert(format!("Native label {}", index + 1), first_text(token));
        reader.set_offset(next_offset);
    }
}

fn read_extension_tail(
    reader: &mut Reader<'_>,
    lane: usize,
    product: Product,
    metadata: &mut BTreeMap<String, String>,
) -> Result<(), String> {
    let tail = &reader.bytes()[reader.offset()..];
    if tail.starts_with(&[2, 0, 0, 1]) {
        metadata.insert(
            "Native extension bytes".into(),
            format!("{:02x?}", reader.take(12)?),
        );
        return Ok(());
    }
    if tail.len() >= 8 && matches!(u16::from_le_bytes(tail[..2].try_into().unwrap()), 6 | 12) {
        metadata.insert(
            "Native extension bytes".into(),
            format!("{:02x?}", reader.take(8)?),
        );
        return Ok(());
    }
    if tail.len() >= 6 {
        let kind = u16::from_le_bytes(tail[..2].try_into().unwrap());
        let count = u32::from_le_bytes(tail[2..6].try_into().unwrap());
        if (1..=32).contains(&kind) && (1..=10_000).contains(&count) {
            return Err(format!(
                "{} track {} contains an unsupported WAV continuation list.",
                product.label(),
                lane
            ));
        }
    }
    Ok(())
}

pub(super) struct Wave<'a> {
    pub(super) bytes: Cow<'a, [u8]>,
    pub(super) frames: u32,
    pub(super) sample_rate: u32,
}

#[derive(Clone, Debug)]
pub(super) struct RetainedWave {
    pub(super) path: PathBuf,
    pub(super) frames: u32,
    pub(super) sample_rate: u32,
}

#[cfg(test)]
pub(super) fn retain_wave<'a>(
    wave: Wave<'a>,
    pending: &mut Vec<(PathBuf, Cow<'a, [u8]>)>,
    total_bytes: &mut usize,
) -> Result<RetainedWave, String> {
    retain_wave_with_digest(wave, pending, total_bytes, None).map(|(retained, _)| retained)
}

pub(super) fn retain_wave_with_digest<'a>(
    wave: Wave<'a>,
    pending: &mut Vec<(PathBuf, Cow<'a, [u8]>)>,
    total_bytes: &mut usize,
    known_digest: Option<[u8; 32]>,
) -> Result<(RetainedWave, [u8; 32]), String> {
    let digest = known_digest.unwrap_or_else(|| sha256_bytes(&wave.bytes));
    let hash = hex_digest(&digest);
    let path = crate::project_io::data_root()
        .join("imported-audio")
        .join(format!("{hash}.wav"));
    if !pending.iter().any(|(existing, _)| *existing == path) {
        queue_asset(pending, total_bytes, path.clone(), wave.bytes)?;
    }
    Ok((
        RetainedWave {
            path,
            frames: wave.frames,
            sample_rate: wave.sample_rate,
        },
        digest,
    ))
}

pub(super) fn wave_info(bytes: &[u8]) -> Result<(u32, u32), String> {
    let mut reader = hound::WavReader::new(Cursor::new(bytes))
        .map_err(|error| format!("The imported WAV is invalid: {error}"))?;
    let spec = reader.spec();
    if !matches!(spec.channels, 1 | 2)
        || spec.sample_rate == 0
        || spec.sample_rate > 384000
        || !reader.len().is_multiple_of(u32::from(spec.channels))
        || !matches!(
            (spec.sample_format, spec.bits_per_sample),
            (hound::SampleFormat::Int, 1..=32) | (hound::SampleFormat::Float, 32)
        )
    {
        return Err("The imported WAV format is not supported.".into());
    }
    let frames = reader.duration();
    if frames == 0 {
        return Err("The imported WAV has no audio frames.".into());
    }
    match spec.sample_format {
        hound::SampleFormat::Int => {
            for sample in reader.samples::<i32>() {
                sample.map_err(|error| error.to_string())?;
            }
        }
        hound::SampleFormat::Float => {
            for sample in reader.samples::<f32>() {
                if !sample.map_err(|error| error.to_string())?.is_finite() {
                    return Err("The imported WAV has nonfinite samples.".into());
                }
            }
        }
    }
    Ok((frames, spec.sample_rate))
}

pub(crate) fn embedded_wave_records(bytes: &[u8]) -> Result<Vec<EmbeddedRecord>, String> {
    let mut sources = Vec::new();
    // A record's audio payload cannot hold further records. Without this
    // bound, nested headers would each be decoded as a complete WAV.
    let mut payload_end = 0;
    for riff in 0..bytes.len().saturating_sub(12) {
        if riff < payload_end
            || &bytes[riff..riff + 4] != b"RIFF"
            || &bytes[riff + 8..riff + 12] != b"WAVE"
        {
            continue;
        }
        let size = u32::from_le_bytes(bytes[riff + 4..riff + 8].try_into().unwrap()) as usize + 8;
        if size < 44 || riff.checked_add(size).is_none_or(|end| end > bytes.len()) {
            continue;
        }
        // Every record ends with its marker and the WAV size, just before the
        // WAV. Check those fixed bytes once before searching for the path.
        if riff < 6
            || bytes[riff - 6..riff - 4] != [0, 1]
            || u32::from_le_bytes(bytes[riff - 4..riff].try_into().unwrap()) as usize != size
        {
            continue;
        }
        let mut source_path = None;
        for start in riff.saturating_sub(270)..riff.saturating_sub(6) {
            let length = u16::from_le_bytes(bytes[start..start + 2].try_into().unwrap()) as usize;
            if !(4..=262).contains(&length) {
                continue;
            }
            for includes_marker in [true, false] {
                let marker = start + 2 + length - if includes_marker { 2 } else { 0 };
                if marker + 6 != riff || bytes.get(marker..marker + 2) != Some(&[0, 1]) {
                    continue;
                }
                if u32::from_le_bytes(bytes[marker + 2..marker + 6].try_into().unwrap()) as usize
                    != size
                {
                    continue;
                }
                let path = first_text(&bytes[start + 2..marker]);
                if path.as_bytes().get(1) == Some(&b':')
                    && path.to_ascii_lowercase().ends_with(".wav")
                {
                    source_path = Some(path);
                    break;
                }
            }
            if source_path.is_some() {
                break;
            }
        }
        if let Some(source_path) = source_path {
            if sources.len() >= MAX_EMBEDDED_WAVES {
                return Err("The native song has too many embedded WAV records.".into());
            }
            sources.push(EmbeddedRecord {
                path: source_path,
                range: riff..riff + size,
            });
            payload_end = riff + size;
        }
    }
    Ok(sources)
}

#[cfg(test)]
pub(super) fn embedded_waves(bytes: &[u8]) -> Result<Vec<Wave<'_>>, String> {
    embedded_wave_records(bytes)?
        .into_iter()
        .map(|source| {
            let raw = &bytes[source.range];
            let (frames, sample_rate) = wave_info(raw)?;
            Ok(Wave {
                bytes: Cow::Borrowed(raw),
                frames,
                sample_rate,
            })
        })
        .collect()
}

pub(super) fn basename(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

pub(super) fn source_wave<'a>(
    path: &str,
    song_bytes: &'a [u8],
    embedded: &[EmbeddedRecord],
    library: &Library,
) -> Result<Wave<'a>, String> {
    if let Some(raw) = embedded_audio(path, song_bytes, embedded)? {
        return decoded_wave(Cow::Borrowed(raw));
    }
    let file = match saved_drive_file(path) {
        Some(file) => file,
        None => library.resolve_wav_reference(path)?,
    };
    if !file.is_file() {
        return Err(format!(
            "The native song needs WAV audio that is missing: {}.",
            basename(path)
        ));
    }
    decoded_wave(Cow::Owned(read_external_wave(&file)?))
}

fn embedded_audio<'a>(
    path: &str,
    song_bytes: &'a [u8],
    embedded: &[EmbeddedRecord],
) -> Result<Option<&'a [u8]>, String> {
    let normalized = normalize_saved_path(path);
    let mut matches = embedded
        .iter()
        .filter(|wave| normalize_saved_path(&wave.path) == normalized);
    let Some(first) = matches.next() else {
        return Ok(None);
    };
    let raw = &song_bytes[first.range.clone()];
    if matches.any(|other| &song_bytes[other.range.clone()] != raw) {
        return Err("The native audio reference matches different embedded audio files.".into());
    }
    Ok(Some(raw))
}

fn decoded_wave(bytes: Cow<'_, [u8]>) -> Result<Wave<'_>, String> {
    let (frames, sample_rate) = wave_info(&bytes)?;
    Ok(Wave {
        bytes,
        frames,
        sample_rate,
    })
}

pub(super) struct StretchedCopy {
    pub(super) wave: Wave<'static>,
    pub(super) digest: [u8; 32],
    pub(super) name: String,
    pub(super) original: serde_json::Value,
    pub(super) target_bpm: f64,
}

fn code_stem(code: &str) -> String {
    let name = basename(code);
    name.rsplit_once('.')
        .map_or(name, |(stem, _)| stem)
        .to_ascii_lowercase()
}

pub(super) struct StemIndex(HashMap<String, Option<usize>>);

impl StemIndex {
    pub(super) fn build(library: &Library) -> Self {
        let mut by_stem: HashMap<String, Option<usize>> = HashMap::new();
        for (index, sample) in library.samples.iter().enumerate() {
            let stem = code_stem(&sample.code);
            by_stem
                .entry(stem)
                .and_modify(|slot| *slot = None)
                .or_insert(Some(index));
        }
        Self(by_stem)
    }
}

/// The file stem when the labels name a Time Stretcher copy:
/// a WAV file name, and a folder that ends in `[time]`.
fn time_copy_stem(metadata: &BTreeMap<String, String>) -> Option<&str> {
    let file = metadata.get("Native label 1")?;
    let folder = metadata.get("Native label 2")?;
    let (stem, extension) = file.rsplit_once('.')?;
    (extension.eq_ignore_ascii_case("wav")
        && !stem.is_empty()
        && folder.to_ascii_lowercase().ends_with("[time]"))
    .then_some(stem)
}

/// Try only catalog codes requested by absent Time Stretcher copies.
/// StemIndex still rejects multiple matches among the available sources.
pub(super) fn add_stretched_sources<'a>(
    ids: &mut HashSet<u32>,
    timeline: &super::Timeline,
    library: &Library,
    identities: impl Fn(Product) -> &'a [crate::catalog::WaveMetadata],
) {
    let mut stems = HashSet::new();
    for event in &timeline.events {
        if let super::Reference::Wave(wave) = &event.reference
            && let Some(stem) = time_copy_stem(&wave.metadata)
            && !copy_available(wave, &timeline.embedded_waves, library)
        {
            stems.insert(stem.to_ascii_lowercase());
        }
    }
    if !stems.is_empty() {
        for product in Product::ALL {
            add_matching_codes(ids, &stems, product, identities(product));
        }
    }
}

fn copy_available(wave: &WaveReference, embedded: &[EmbeddedRecord], library: &Library) -> bool {
    let path = normalize_saved_path(&wave.path);
    embedded
        .iter()
        .any(|entry| normalize_saved_path(&entry.path) == path)
        || saved_drive_file(&wave.path).is_some()
        || library.resolve_wav_reference(&wave.path).is_ok()
}

fn add_matching_codes(
    ids: &mut HashSet<u32>,
    stems: &HashSet<String>,
    product: Product,
    entries: &[crate::catalog::WaveMetadata],
) {
    for entry in entries {
        if stems.contains(&code_stem(&entry.code))
            && let Ok(id) = product.global_sample_id(entry.native_id)
        {
            ids.insert(id);
        }
    }
}

/// The tempo that stretches a sound of `sample_bars` bars to fill its saved
/// bars at `song_bpm`, or `None` when either length is zero.
fn stretch_target_bpm(sample_bars: u32, declared_ticks: Option<u32>, song_bpm: f64) -> Option<f64> {
    let bars = declared_ticks.map_or(sample_bars, |ticks| ticks / TICKS_PER_BAR);
    (sample_bars != 0 && bars != 0).then(|| song_bpm * f64::from(sample_bars) / f64::from(bars))
}

/// The T2 editor's Time Stretcher (editor strings `TimeStretchOrginal`,
/// `TimeStretchZiel`, `TIMESAV`) saves its result as `MIXWAVES\timeNNN.wav`.
/// The song labels such a copy with its original: label 1 is the file name,
/// label 2 its folder followed by `[time]`, as in `LOOP0037.WAV` and
/// `F:\samples\Pack\LOOP\-1[time]`. When the copy is gone, the original
/// library sound is stretched from its tempo to fill its saved bars at the
/// song tempo, keeping its pitch. The original stretch algorithm is not
/// recovered; MixJam's own stretcher stands in for it. A name that matches no
/// library sound, or several, leaves the copy missing.
pub(super) fn stretched_copy(
    metadata: &BTreeMap<String, String>,
    library: &Library,
    stem_index: &mut Option<StemIndex>,
    song_bpm: f64,
    declared_ticks: Option<u32>,
) -> Result<Option<StretchedCopy>, String> {
    let Some(stem) = time_copy_stem(metadata) else {
        return Ok(None);
    };
    let index = stem_index.get_or_insert_with(|| StemIndex::build(library));
    // Library codes keep the original file name, as in `bn/loop0037.pxd`.
    let Some(sample_index) = index.0.get(&stem.to_ascii_lowercase()).copied().flatten() else {
        return Ok(None);
    };
    let sample = &library.samples[sample_index];
    let Some(target_bpm) = stretch_target_bpm(sample.bars, declared_ticks, song_bpm) else {
        return Ok(None);
    };
    let pcm = library.read_original_pcm(sample.id)?;
    let stretched = crate::sample_edit::time_stretch(&pcm, sample.source_bpm, target_bpm)?;
    let frames =
        u32::try_from(stretched.frames()).map_err(|_| "The stretched sound is too long.")?;
    let bytes = encode_float_wave(&stretched)?;
    let digest = sha256_bytes(&bytes);
    Ok(Some(StretchedCopy {
        wave: Wave {
            bytes: Cow::Owned(bytes),
            frames,
            sample_rate: stretched.sample_rate,
        },
        digest,
        name: format!("{} {target_bpm} BPM", sample.name),
        original: serde_json::json!({
            "id": sample.id, "code": &sample.code, "name": &sample.name,
            "bars": sample.bars, "source_bpm": sample.source_bpm,
        }),
        target_bpm,
    }))
}

pub(super) fn normalize_saved_path(path: &str) -> String {
    path.replace('\\', "/").to_lowercase()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct EmbeddedRecord {
    pub(crate) path: String,
    pub(crate) range: std::ops::Range<usize>,
}

pub(super) fn d2_embedded_sources(
    bytes: &[u8],
    timeline_start: usize,
) -> Result<Vec<EmbeddedRecord>, String> {
    let mut timeline = Reader::at(bytes, timeline_start);
    let length = timeline.u32()? as usize;
    let marker = timeline_start
        .checked_add(length)
        .ok_or("The D2 timeline length is invalid.")?;
    let mut reader = Reader::at(bytes, marker);
    if reader.take(4)? != SENTINEL {
        return Err("The D2 timeline end marker is invalid.".into());
    }
    if reader.offset() == bytes.len() {
        return Ok(Vec::new());
    }
    let count = reader.u32()? as usize;
    if count > MAX_EMBEDDED_WAVES || count > bytes.len().saturating_sub(reader.offset()) / 12 {
        return Err("The D2 embedded-audio count is invalid.".into());
    }
    let mut sources = Vec::new();
    for _ in 0..count {
        let raw = reader.block()?;
        if !(4..=262).contains(&raw.len()) || !raw.ends_with(&[0, 1]) {
            return Err("The D2 embedded-audio path is invalid.".into());
        }
        let path = first_text(raw);
        let suffix = path.to_ascii_lowercase();
        if path.as_bytes().get(1) != Some(&b':')
            || !(suffix.ends_with(".wav") || suffix.ends_with(".pxd"))
        {
            return Err("The D2 embedded-audio path is invalid.".into());
        }
        let length = reader.u32()? as usize;
        if length == 0 {
            return Err("The D2 embedded audio is empty.".into());
        }
        let start = reader.offset();
        reader.take(length)?;
        sources.push(EmbeddedRecord {
            path,
            range: start..reader.offset(),
        });
    }
    if reader.offset() != bytes.len() {
        return Err("The D2 embedded-audio footer has unexpected trailing data.".into());
    }
    Ok(sources)
}

pub(super) fn packed_wave(path: &str, bytes: &[u8]) -> Result<Wave<'static>, String> {
    if bytes.len() as u64 > legacy_format::packed::MAX_PACKED_BYTES || !bytes.starts_with(b"tPxD") {
        return Err("The imported PXD header or file size is invalid.".into());
    }
    let decoded = legacy_format::packed::decode(bytes, legacy_format::packed::DecodeOptions::FILE)
        .map_err(|error| format!("Cannot decode imported PXD {path}: {error}"))?;
    let samples = decoded.samples.as_slice();
    // A packed file holds at most 64 MiB, which decodes to a fraction of what a
    // WAV file can hold, so the decoded audio always fits.
    if samples.is_empty() {
        return Err("The imported PXD has no audio.".into());
    }
    // Retain the source's exact PCM16 values.
    let mut cursor = Cursor::new(Vec::new());
    {
        let mut writer = hound::WavWriter::new(
            &mut cursor,
            hound::WavSpec {
                channels: 1,
                sample_rate: legacy_format::NATIVE_SAMPLE_RATE,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            },
        )
        .map_err(|error| error.to_string())?;
        for &sample in samples {
            writer
                .write_sample(sample)
                .map_err(|error| error.to_string())?;
        }
        writer.finalize().map_err(|error| error.to_string())?;
    }
    Ok(Wave {
        frames: samples.len() as u32,
        sample_rate: legacy_format::NATIVE_SAMPLE_RATE,
        bytes: Cow::Owned(cursor.into_inner()),
    })
}

pub(super) fn d2_source_wave<'a>(
    path: &str,
    song_bytes: &'a [u8],
    embedded: &[EmbeddedRecord],
    library: &Library,
) -> Result<Wave<'a>, String> {
    let normalized = normalize_saved_path(path);
    if !normalized.ends_with(".pxd") {
        return source_wave(path, song_bytes, embedded, library);
    }
    if let Some(raw) = embedded_audio(path, song_bytes, embedded)? {
        return packed_wave(path, raw);
    }
    if let Some(file) = saved_drive_file(path) {
        let bytes = read_external_audio(
            &file,
            legacy_format::packed::MAX_PACKED_BYTES,
            "The external PXD file is larger than 64 MiB.",
        )?;
        return packed_wave(path, &bytes);
    }
    catalog_packed_wave(path, &normalized, library)
}

/// A D2 song can refer to an older D1 sample by its full packed code.
/// Only inspect the catalog if that file is absent from both song and disk.
pub(super) fn add_packed_source(ids: &mut HashSet<u32>, path: &str, embedded: &[EmbeddedRecord]) {
    let normalized = normalize_saved_path(path);
    if !normalized.ends_with(".pxd")
        || saved_drive_file(path).is_some()
        || embedded
            .iter()
            .any(|entry| normalize_saved_path(&entry.path) == normalized)
    {
        return;
    }
    for entry in crate::catalog::identities(Product::D1) {
        if matches_packed_code(&entry.code, &normalized)
            && let Ok(id) = Product::D1.global_sample_id(entry.native_id)
        {
            ids.insert(id);
        }
    }
}

fn matches_d1_catalog_code(sample: &crate::library::Sample, normalized: &str) -> bool {
    if !matches!(Product::sample_key(sample.id), Some((Product::D1, _))) {
        return false;
    }
    matches_packed_code(&sample.code, normalized)
}

fn matches_packed_code(code: &str, normalized: &str) -> bool {
    let code = normalize_saved_path(code);
    normalized == code
        || normalized
            .strip_suffix(&code)
            .is_some_and(|prefix| prefix.ends_with('/'))
}

fn catalog_packed_wave(
    path: &str,
    normalized: &str,
    library: &Library,
) -> Result<Wave<'static>, String> {
    // Older standalone PXD references retain the catalog's relative folder/code.
    // Resolve that identity from selected providers; never use an arbitrary basename.
    let matches: Vec<_> = library
        .samples
        .iter()
        .filter(|sample| matches_d1_catalog_code(sample, normalized))
        .collect();
    let [sample] = matches.as_slice() else {
        return Err(format!(
            "Imported PXD {path} is missing or has no unique catalog identity."
        ));
    };
    let pcm = library.read_original_pcm(sample.id)?;
    Ok(Wave {
        frames: u32::try_from(pcm.frames()).map_err(|_| "The imported PXD is too long.")?,
        sample_rate: pcm.sample_rate,
        bytes: Cow::Owned(encode_float_wave(&pcm)?),
    })
}
