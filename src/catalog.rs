//! Native catalog profiles. Native IDs come from saved indexes or recovered loaders.
//! Installation paths do not form part of sample identity.
mod releases;

pub use releases::{CatalogFile, Catalogs, FOLDER, Release, SCHEMA, SourceFile, fingerprint};

use crate::products::Product;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet},
    fs,
    io::{Read, Seek, SeekFrom},
    path::{Component, Path, PathBuf},
};

#[derive(Clone, Debug)]
pub struct NativeSample {
    pub native_id: u32,
    pub code: String,
    pub name: String,
    pub group_name: String,
    pub bars: u32,
    pub source_bpm: f64,
    pub frame_count: u32,
    pub audio: NativeAudio,
}

#[derive(Clone, Debug)]
pub enum NativeAudio {
    Archive {
        path: PathBuf,
        offset: u64,
        length: u64,
    },
    Packed {
        path: PathBuf,
    },
}

/// Factual sample identity recovered from the source catalogs and headers.
/// This contains no original program or audio data, and no original names:
/// the sound's name is kept only as its [`label_key`].
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WaveMetadata {
    pub native_id: u32,
    pub code: String,
    /// The [`label_key`] of the original's name for the sound. It recognizes
    /// a WAV named after the sound without the catalog holding the name.
    pub label_key: String,
    pub group_name: String,
    pub bars: u32,
    pub source_bpm: f64,
    pub frame_count: u32,
    /// Hex [`pcm_identity`] of the original decoded audio. Catalogs generated
    /// before this field exists leave it absent; those identities match by
    /// name and duration only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pcm_digest: Option<String>,
}

impl WaveMetadata {
    pub fn pcm_identity(&self) -> Option<[u8; 16]> {
        let text = self.pcm_digest.as_deref()?;
        if text.len() != 32 {
            return None;
        }
        let mut digest = [0; 16];
        for (byte, pair) in digest.iter_mut().zip(text.as_bytes().chunks(2)) {
            *byte = u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok()?;
        }
        Some(digest)
    }

    /// The name that the application shows for the sound when no file of
    /// the user's names it, as in "D1 loop 731".
    pub fn display_name(&self, product: Product) -> String {
        let group = self.group_name.trim();
        if group.is_empty() {
            format!("{} sample {}", product.label(), self.native_id)
        } else {
            format!("{} {group} {}", product.label(), self.native_id)
        }
    }
}

/// A one-way key of a sound's name: the first 8 bytes of SHA-256 over the
/// name's compact form (lower-case letters and digits, leading zeros of
/// numbers dropped), in hex. Names that differ only in case, spacing,
/// punctuation or zero padding share a key, as file names of one sound do.
pub fn label_key(name: &str) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(crate::library::compact_name(name).as_bytes())[..8]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Identify decoded audio independently of file names: the first 16 bytes of
/// SHA-256 over the first differences of the mono PCM16 frames, omitting the
/// final frame. Decoders that start from a different predictor leave a constant
/// offset, and the original pads a missing final frame with silence where other
/// tools hold the last value; neither changes this digest. Any other change to
/// the samples does.
pub fn pcm_identity(samples: &[i16]) -> [u8; 16] {
    let mut identity = PcmIdentity::default();
    for &sample in samples {
        identity.push(sample);
    }
    identity.finish()
}

/// Streaming identity retains one pending difference so the final frame is omitted.
#[derive(Default)]
pub(crate) struct PcmIdentity {
    hasher: sha2::Sha256,
    previous: Option<i16>,
    pending: Option<[u8; 2]>,
}

impl PcmIdentity {
    pub(crate) fn push(&mut self, sample: i16) {
        use sha2::Digest;
        if let Some(difference) = self.pending.take() {
            self.hasher.update(difference);
        }
        if let Some(previous) = self.previous.replace(sample) {
            self.pending = Some(sample.wrapping_sub(previous).to_le_bytes());
        }
    }

    pub(crate) fn finish(self) -> [u8; 16] {
        use sha2::Digest;
        let digest = self.hasher.finalize();
        std::array::from_fn(|i| digest[i])
    }
}

/// The PCM identity as hex text. The local catalog tools in `examples/` use it.
pub fn pcm_identity_hex(samples: &[i16]) -> String {
    pcm_identity(samples)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

static CATALOGS: std::sync::atomic::AtomicPtr<Catalogs> =
    std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());
static RELOAD: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// The catalogs of the application's `assets/catalog` folder, read on first
/// use. A folder scan consults them many times, so this does not look at the
/// folder again; [`refresh`] does.
pub fn catalogs() -> &'static Catalogs {
    use std::sync::atomic::Ordering;
    let loaded = CATALOGS.load(Ordering::Acquire);
    if !loaded.is_null() {
        // SAFETY: a published set of catalogs is leaked and never freed.
        return unsafe { &*loaded };
    }
    let _guard = RELOAD
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let loaded = CATALOGS.load(Ordering::Acquire);
    if !loaded.is_null() {
        // SAFETY: as above.
        return unsafe { &*loaded };
    }
    publish(Catalogs::open(crate::runtime_data::find(FOLDER)))
}

/// Read the catalog folder again if a catalog was added, changed or removed
/// since it was read, so that a new catalog serves without a restart.
/// Returns the problems of the new reading, or `None` when nothing changed.
/// Identities already handed out stay valid: each reading is kept for the
/// rest of the process (a few megabytes, and only when the folder changes).
pub fn refresh() -> Option<&'static [(String, String)]> {
    let current = catalogs();
    let folder = crate::runtime_data::find(FOLDER);
    if folder.as_deref() == current.folder() && !current.changed_on_disk() {
        return None;
    }
    let _guard = RELOAD
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let current = catalogs();
    let folder = crate::runtime_data::find(FOLDER);
    if folder.as_deref() == current.folder() && !current.changed_on_disk() {
        return None;
    }
    Some(publish(Catalogs::open(folder)).problems())
}

fn publish(catalogs: Catalogs) -> &'static Catalogs {
    let leaked: &'static mut Catalogs = Box::leak(Box::new(catalogs));
    CATALOGS.store(leaked, std::sync::atomic::Ordering::Release);
    leaked
}

/// The identities of one product from every loaded release, by native ID.
/// Without a catalog for the product the list is empty.
pub fn identities(product: Product) -> &'static [WaveMetadata] {
    catalogs().identities(product)
}

pub fn identity(product: Product, native_id: u32) -> Option<&'static WaveMetadata> {
    catalogs().identity(product, native_id)
}

pub fn has_native_catalog(product: Product, root: &Path) -> bool {
    let markers: &[&str] = match product {
        Product::T1 => &["\x65Jay/\x65Jay/\x50XD", "\x65Jay/\x65Jay/MAX"],
        Product::D1 => &["\x65Jay/\x65Jay/\x50xd\x64ance"],
        Product::D2 => &["d_\x65Jay2.inf", "../d_\x65Jay2.inf"],
        Product::D3 => &["\x65Jay/\x50XD/\x64ance30.inf"],
        Product::D4 => &["\x65Jay/\x50XD/\x64ance40.inf"],
        Product::H1 => &["\x65Jay/\x50XD/\x68ouse10.inf"],
        Product::T2 => &["\x65Jay/\x50XD/\x72ave20.inf"],
        Product::T3 => &["\x65Jay/\x50XD/\x72ave30.inf"],
    };
    markers.iter().any(|path| root.join(path).is_file())
}

pub fn load(product: Product, root: &Path) -> Result<Vec<NativeSample>, String> {
    load_selected(product, root, None)
}

/// Read the index, but only touch packed audio records the song references.
pub(crate) fn load_selected(
    product: Product,
    root: &Path,
    ids: Option<&HashSet<u32>>,
) -> Result<Vec<NativeSample>, String> {
    let mut samples = read_samples(product, root, ids)?;
    let mut ids = HashSet::new();
    for sample in &samples {
        product.global_sample_id(sample.native_id)?;
        if !ids.insert(sample.native_id) {
            return Err(format!(
                "{} has duplicate native sample IDs.",
                product.label()
            ));
        }
    }
    if samples.is_empty() {
        return Err(format!(
            "{} has no registered audio samples.",
            product.label()
        ));
    }
    samples.sort_by_key(|sample| sample.native_id);
    Ok(samples)
}

fn read_samples(
    product: Product,
    root: &Path,
    ids: Option<&HashSet<u32>>,
) -> Result<Vec<NativeSample>, String> {
    match product {
        Product::T1 => load_t1(root, ids),
        Product::D1 => load_d1(root, ids),
        Product::D2 => load_d2(root, ids),
        Product::D3 => load_packed(root, "\x64ance30", 140.0, ids),
        Product::D4 => load_packed(root, "\x64ance40", 140.0, ids),
        Product::H1 => load_packed(root, "\x68ouse10", 125.0, ids),
        Product::T2 => load_packed(root, "\x72ave20", 140.0, ids),
        Product::T3 => load_packed(root, "\x72ave30", 140.0, ids),
    }
}

fn load_t1(root: &Path, ids: Option<&HashSet<u32>>) -> Result<Vec<NativeSample>, String> {
    let library = legacy_format::library::Library::load(root).map_err(|error| error.to_string())?;
    library
        .samples()
        .filter(|metadata| ids.is_none_or(|ids| ids.contains(&u32::from(metadata.id))))
        .map(|metadata| {
            let path = relative_file(root, &format!("\x50XD/{}", metadata.path))?;
            let header = file_header(&path)?;
            Ok(NativeSample {
                native_id: u32::from(metadata.id),
                code: metadata.path.clone(),
                name: metadata.labels.join(" ").trim().to_owned(),
                group_name: metadata.category.clone(),
                bars: metadata.nominal_bars,
                source_bpm: 180.0,
                frame_count: frame_count(&header)?,
                audio: NativeAudio::Packed { path },
            })
        })
        .collect()
}

fn file_header(path: &Path) -> Result<legacy_format::packed::PackedHeader, String> {
    let length = fs::metadata(path).map_err(|e| e.to_string())?.len();
    packed_header(path, 0, length)
}

fn load_d1(root: &Path, ids: Option<&HashSet<u32>>) -> Result<Vec<NativeSample>, String> {
    // deinst_d1 SHA256 853d17575d218daf74f099c888265c6fe9f57fe4c08cd1d3711a80109ef763ec:
    // The loader initializes the kit destination ID to 0x2db (731).
    // The shipped dream.mix and space.mix footers declare the three kit regions.
    // MAX positions are separate lookup slots and must not replace these IDs.
    let profiles = [
        ("\x50xd\x64ance", "", 731u32),
        ("kit1.txt", "dmkit1/", 3400),
        ("kit2.txt", "dmkit2/", 3900),
        ("kit3.txt", "dmkit3/", 4500),
    ];
    let mut samples = Vec::new();
    for (catalog, prefix, first_id) in profiles {
        let path = relative_file(root, &format!("\x65Jay/\x65Jay/{catalog}"))?;
        let text = read_text(&path)?;
        read_d1_entries(&mut samples, &text, catalog, root, prefix, first_id, ids)?;
    }
    Ok(samples)
}

fn read_d1_entries(
    samples: &mut Vec<NativeSample>,
    text: &str,
    catalog: &str,
    root: &Path,
    prefix: &str,
    first_id: u32,
    ids: Option<&HashSet<u32>>,
) -> Result<(), String> {
    let lines: Vec<_> = text.lines().collect();
    let (entries, rest) = lines.as_chunks::<6>();
    if entries.is_empty() || !rest.is_empty() {
        return Err(format!("Catalog {catalog} must have six lines per sample."));
    }
    for (index, fields) in entries.iter().enumerate() {
        let native_id = u32::try_from(index)
            .ok()
            .and_then(|offset| first_id.checked_add(offset))
            .ok_or("Native sample ID limit reached.")?;
        if ids.is_some_and(|ids| !ids.contains(&native_id)) {
            continue;
        }
        samples.push(d1_sample(root, prefix, catalog, native_id, fields)?);
    }
    Ok(())
}

fn d1_sample(
    root: &Path,
    prefix: &str,
    catalog: &str,
    native_id: u32,
    fields: &[&str; 6],
) -> Result<NativeSample, String> {
    let sample_path = field(fields[0]);
    let path = relative_file(root, &format!("\x50XD/{prefix}{sample_path}"))?;
    let header = file_header(&path)?;
    let bars = field(fields[3])
        .parse::<u32>()
        .map_err(|_| format!("Catalog {catalog} has an invalid bar count."))?;
    if bars == 0 {
        return Err(format!("Catalog {catalog} has a zero bar count."));
    }
    Ok(NativeSample {
        native_id,
        code: format!("{prefix}{sample_path}"),
        name: format!("{} {}", field(fields[4]), field(fields[5]))
            .trim()
            .to_owned(),
        group_name: field(fields[2]),
        bars,
        source_bpm: 140.0,
        frame_count: frame_count(&header)?,
        audio: NativeAudio::Packed { path },
    })
}

fn load_packed(
    root: &Path,
    archive: &str,
    bpm: f64,
    ids: Option<&HashSet<u32>>,
) -> Result<Vec<NativeSample>, String> {
    let folder = relative_file(root, "\x65Jay/\x50XD")?;
    let index = relative_file(&folder, &format!("{archive}.inf"))?;
    let house = archive.eq_ignore_ascii_case("\x68ouse10");
    let archive = relative_file(&folder, archive)?;
    let mut samples = load_index(&index, bpm, false, ids, |_| Ok(archive.clone()))?;
    if house {
        name_house_groups(&mut samples);
    }
    Ok(samples)
}

fn name_house_groups(samples: &mut [NativeSample]) {
    for sample in samples {
        if sample.group_name.starts_with("Group ")
            && let Some(group) = house_group_name(&sample.code)
        {
            sample.group_name = group.to_owned();
        }
    }
}

/// House index records carry numeric groups without labels. The shipped
/// program's string table names the sample groups (SP_LOOP,
/// SP_DRUM, SP_BASS, SP_EFFECTS, SP_KEYS, SP_GUITARS, SP_XTRA,
/// SP_GROOVE, SP_VOICE). The kind letters that follow the `HS1` prefix and the
/// bank letter in each code select the group; drum pads keep their header labels.
fn house_group_name(code: &str) -> Option<&'static str> {
    let kind: String = code
        .get(4..)?
        .chars()
        .take_while(char::is_ascii_alphabetic)
        .collect();
    Some(match kind.as_str() {
        "LA" => "Loop",
        "BS" => "Bass",
        "FX" => "Effect",
        "GT" => "Guitar",
        "EX" => "Groove",
        "SX" => "Xtra",
        "ON" | "PN" | "SY" => "Keys",
        kind if kind.starts_with('V') => "Voice",
        kind if kind.starts_with('D') => "Drum",
        _ => return None,
    })
}

fn d2_index(root: &Path) -> Result<(PathBuf, PathBuf), String> {
    // The installer puts the master index beside D2, rather than beside the kit index.
    // Its quoted SAMPLES marker and record order differ from archive .inf files.
    Ok(if let Ok(index) = relative_file(root, "d_\x65Jay2.inf") {
        let folder = relative_file(root, "D2/\x50XD").or_else(|_| relative_file(root, "\x50XD"))?;
        (index, folder)
    } else {
        let parent = root.parent().ok_or("Cannot locate the D2 master index.")?;
        (
            relative_file(parent, "d_\x65Jay2.inf")?,
            relative_file(root, "\x50XD")?,
        )
    })
}

fn load_d2(root: &Path, ids: Option<&HashSet<u32>>) -> Result<Vec<NativeSample>, String> {
    let (index, folder) = d2_index(root)?;
    load_index(&index, 140.0, true, ids, |kind| {
        let name = match kind {
            2 => "\x64ance20",
            3 => "\x44ancesk4",
            4 => "\x44ancesk5",
            5 => "\x44ancesk6",
            _ => {
                return Err(format!("D2 sample archive type {kind} is not supported."));
            }
        };
        relative_file(&folder, name)
    })
}

#[derive(Debug)]
struct IndexRecord {
    id: u32,
    kind: u32,
    code: String,
    offset: u64,
    length: u64,
    name: String,
    bars: u32,
    group: u32,
}

/// The most sample records that one product index may list. Every installed
/// index lists far fewer; the bound stops a file that is not an index, or a
/// damaged one, from becoming a list of any size.
pub(crate) const MAX_INDEX_RECORDS: usize = 100_000;

/// The frame count of a packed sample header, as the 32-bit count a sample keeps.
fn frame_count(header: &legacy_format::packed::PackedHeader) -> Result<u32, String> {
    u32::try_from(header.decoded_samples)
        .map_err(|_| "A native sample has too many audio frames.".to_string())
}

fn index_records(text: &str) -> Result<Vec<IndexRecord>, String> {
    let lines: Vec<_> = text.lines().collect();
    let start = lines
        .iter()
        .position(|line| field(line) == "[SAMPLES]")
        .ok_or("The sample index has no SAMPLES section.")?
        + 1;
    let rows = &lines[start..];
    if rows.is_empty() || !rows.len().is_multiple_of(12) || rows.len() / 12 > MAX_INDEX_RECORDS {
        return Err("The sample index has an incomplete or excessive record list.".into());
    }
    rows.as_chunks::<12>()
        .0
        .iter()
        .map(|row| {
            let number = |index: usize| {
                field(row[index])
                    .parse::<u64>()
                    .map_err(|_| "The sample index has an invalid number.".to_owned())
            };
            let small = |index| {
                u32::try_from(number(index)?)
                    .map_err(|_| "A sample field exceeds its limit.".to_owned())
            };
            Ok(IndexRecord {
                id: small(0)?,
                kind: small(1)?,
                code: field(row[2]),
                offset: number(3)?,
                length: number(4)?,
                name: format!("{} {}", field(row[5]), field(row[6]))
                    .trim()
                    .to_owned(),
                bars: small(7)?,
                group: small(8)?,
            })
        })
        .collect()
}

fn read_index(index: &Path, ids: Option<&HashSet<u32>>) -> Result<Vec<IndexRecord>, String> {
    let mut records = index_records(&read_text(index)?)?;
    if let Some(ids) = ids {
        records.retain(|record| ids.contains(&record.id));
    }
    Ok(records)
}

fn load_index(
    index: &Path,
    bpm: f64,
    d2: bool,
    ids: Option<&HashSet<u32>>,
    mut archive_for: impl FnMut(u32) -> Result<PathBuf, String>,
) -> Result<Vec<NativeSample>, String> {
    let mut samples = Vec::new();
    let mut archives = Archives::default();
    for record in read_index(index, ids)? {
        if record.is_audio(d2)? {
            let path = archive_for(record.kind)?;
            samples.push(archives.read(path, record, bpm)?);
        }
    }
    archives.validate(d2, ids.is_some())?;
    Ok(samples)
}

impl IndexRecord {
    fn is_audio(&self, d2: bool) -> Result<bool, String> {
        // Type 10 records are Drum Machine state, not compressed PCM. They remain
        // available in the original master index for the song adapter.
        if d2 && self.kind == 10 {
            if self.offset != 0 || self.length != 0 {
                return Err(
                    "A Drum Machine catalog record contains an invalid audio range.".into(),
                );
            }
            return Ok(false);
        }
        if !d2 && !matches!(self.kind, 3 | 6) {
            return Err(format!(
                "Native sample {} has an unsupported archive type.",
                self.id
            ));
        }
        if self.id == 0 || !(12..=legacy_format::packed::MAX_PACKED_BYTES).contains(&self.length) {
            return Err(format!(
                "Native sample {} has an invalid ID or length.",
                self.id
            ));
        }
        Ok(true)
    }
}

/// Each archive is opened and measured once, not once per record.
#[derive(Default)]
struct Archives {
    files: BTreeMap<PathBuf, (fs::File, u64)>,
    ranges: BTreeMap<PathBuf, Vec<(u64, u64)>>,
}

impl Archives {
    fn open(&mut self, path: &Path) -> Result<(&mut fs::File, u64), String> {
        if !self.files.contains_key(path) {
            let file = fs::File::open(path).map_err(|e| e.to_string())?;
            let size = file.metadata().map_err(|e| e.to_string())?.len();
            self.files.insert(path.to_path_buf(), (file, size));
        }
        let (file, archive_size) = self
            .files
            .get_mut(path)
            .expect("The archive was just opened.");
        let archive_size = *archive_size;
        Ok((file, archive_size))
    }

    fn read(
        &mut self,
        path: PathBuf,
        record: IndexRecord,
        bpm: f64,
    ) -> Result<NativeSample, String> {
        let (file, archive_size) = self.open(&path)?;
        let end = record
            .offset
            .checked_add(record.length)
            .filter(|end| *end <= archive_size)
            .ok_or_else(|| format!("Native sample {} exceeds its archive.", record.id))?;
        let header = packed_header_from(file, &path, record.offset, record.length)?;
        self.ranges
            .entry(path.clone())
            .or_default()
            .push((record.offset, end));
        archive_sample(path, record, bpm, &header)
    }

    fn validate(self, d2: bool, partial: bool) -> Result<(), String> {
        for (path, mut ranges) in self.ranges {
            let size = self.files[&path].1;
            validate_ranges(&path, &mut ranges, size, d2, partial)?;
        }
        Ok(())
    }
}

fn archive_sample(
    path: PathBuf,
    record: IndexRecord,
    bpm: f64,
    header: &legacy_format::packed::PackedHeader,
) -> Result<NativeSample, String> {
    let group_name = match header.metadata_fields().into_iter().nth(4) {
        Some(name) if !name.is_empty() => name,
        _ => format!("Group {}", record.group),
    };
    // One shipped D2 record (7051) has zero bars/group in its index.
    // Use measured audio length for its display length, without changing ID.
    let bars = if record.bars == 0 {
        ((frame_count(header)? as f64 * bpm / f64::from(legacy_format::NATIVE_SAMPLE_RATE) / 240.0)
            .ceil() as u32)
            .max(1)
    } else {
        record.bars
    };
    Ok(NativeSample {
        native_id: record.id,
        code: record.code,
        name: record.name,
        group_name,
        bars,
        source_bpm: bpm,
        frame_count: frame_count(header)?,
        audio: NativeAudio::Archive {
            path,
            offset: record.offset,
            length: record.length,
        },
    })
}

fn validate_ranges(
    path: &Path,
    ranges: &mut [(u64, u64)],
    size: u64,
    d2: bool,
    partial: bool,
) -> Result<(), String> {
    ranges.sort_unstable();
    let mut end = 0;
    for &(start, next) in ranges.iter() {
        if start < end || (start > end && !partial && !known_gap(path, d2, end, start)) {
            return Err(format!(
                "Archive {} has overlapping or incomplete sample ranges.",
                path.display()
            ));
        }
        end = next;
    }
    if !partial && end != size {
        return Err(format!(
            "Archive {} has unindexed trailing data.",
            path.display()
        ));
    }
    Ok(())
}

fn known_gap(path: &Path, d2: bool, end: u64, start: u64) -> bool {
    // D2 kit 6 contains an unregistered record (ID/type 0 in its side
    // index). The master omits it. Do not invent an ID to fill that gap.
    d2 && path
        .file_name()
        .is_some_and(|name| name.eq_ignore_ascii_case("\x44ancesk6"))
        && end == 43_318_902
        && start == 43_525_770
}

fn packed_header(
    path: &Path,
    offset: u64,
    length: u64,
) -> Result<legacy_format::packed::PackedHeader, String> {
    let mut file =
        fs::File::open(path).map_err(|e| format!("Cannot open {}: {e}", path.display()))?;
    packed_header_from(&mut file, path, offset, length)
}

/// The header of the packed sample that starts at `offset` in an open archive.
fn packed_header_from(
    file: &mut fs::File,
    path: &Path,
    offset: u64,
    length: u64,
) -> Result<legacy_format::packed::PackedHeader, String> {
    file.seek(SeekFrom::Start(offset))
        .map_err(|e| e.to_string())?;
    let mut prefix = vec![0; length.min(legacy_format::packed::MAX_HEADER_BYTES as u64) as usize];
    file.read_exact(&mut prefix).map_err(|e| e.to_string())?;
    let header = legacy_format::packed::parse_header(&prefix).map_err(|e| {
        format!(
            "Cannot read sample header in {} at {offset}: {e}",
            path.display()
        )
    })?;
    if header.decoded_samples == 0 {
        return Err("The native sample contains no audio frames.".into());
    }
    Ok(header)
}

/// The largest sample index or catalog text file that is read, in bytes.
/// Installed ones are far smaller; the bound stops a file that is not a
/// catalog from being read whole.
pub(crate) const MAX_CATALOG_TEXT_BYTES: u64 = 32 * 1024 * 1024;

fn read_text(path: &Path) -> Result<String, String> {
    let length = fs::metadata(path).map_err(|e| e.to_string())?.len();
    if length > MAX_CATALOG_TEXT_BYTES {
        return Err("The sample catalog exceeds its size limit.".into());
    }
    fs::read(path)
        .map(|bytes| decode_1252(&bytes))
        .map_err(|e| e.to_string())
}

fn field(text: &str) -> String {
    let text = text.trim();
    text.strip_prefix('"')
        .and_then(|text| text.strip_suffix('"'))
        .unwrap_or(text)
        .replace("\"\"", "\"")
}

fn relative_file(root: &Path, relative: &str) -> Result<PathBuf, String> {
    let normalized = relative.replace('\\', "/");
    let mut path = root.to_path_buf();
    for component in Path::new(&normalized).components() {
        let Component::Normal(name) = component else {
            return Err("A native catalog path is not relative.".into());
        };
        let direct = path.join(name);
        if direct.exists() {
            path = direct;
            continue;
        }
        let expected = name.to_string_lossy();
        let matches = fs::read_dir(&path)
            .map_err(|e| format!("Cannot read {}: {e}", path.display()))?
            .filter_map(Result::ok)
            .filter(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .eq_ignore_ascii_case(&expected)
            })
            .map(|entry| entry.path())
            .collect::<Vec<_>>();
        let Ok([matched]) = <[PathBuf; 1]>::try_from(matches) else {
            return Err(format!(
                "Native library item {} is missing or ambiguous.",
                direct.display()
            ));
        };
        path = matched;
    }
    Ok(path)
}

pub(crate) fn decode_1252(bytes: &[u8]) -> String {
    const C1: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž',
        '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}',
        'ž', 'Ÿ',
    ];
    bytes
        .iter()
        .map(|b| {
            if (0x80..0xa0).contains(b) {
                C1[(b - 0x80) as usize]
            } else {
                *b as char
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_folder::TestFolder;

    #[test]
    fn pcm_identity_ignores_constant_offset_and_final_frame_but_not_other_changes() {
        let original: Vec<i16> = (0..64).map(|i| (i * 31 % 97 - 48) as i16).collect();
        let shifted: Vec<i16> = original.iter().map(|s| s - 178).collect();
        let mut held = original.clone();
        held[63] = held[62];
        let mut changed = original.clone();
        changed[20] += 1;
        let expected = pcm_identity(&original);
        assert_eq!(pcm_identity(&shifted), expected);
        assert_eq!(pcm_identity(&held), expected);
        assert_ne!(pcm_identity(&changed), expected);
        assert_ne!(pcm_identity(&original[..63]), expected);
        let metadata = WaveMetadata {
            native_id: 1,
            code: String::new(),
            label_key: label_key(""),
            group_name: String::new(),
            bars: 1,
            source_bpm: 140.0,
            frame_count: 64,
            pcm_digest: Some(pcm_identity_hex(&original)),
        };
        assert_eq!(metadata.pcm_identity(), Some(expected));
        let text = serde_json::to_string(&metadata).unwrap();
        assert!(text.contains("pcm_digest"));
        let legacy: WaveMetadata = serde_json::from_str(&text.replace(
            &format!(
                ",\"pcm_digest\":\"{}\"",
                metadata.pcm_digest.as_deref().unwrap()
            ),
            "",
        ))
        .unwrap();
        assert_eq!(legacy.pcm_identity(), None);
        assert_eq!(pcm_identity(&[]), pcm_identity(&[7]));
    }

    #[test]
    fn label_keys_follow_the_compact_name_and_hold_no_text() {
        let key = label_key("Set. 1 Take1");
        assert_eq!(key.len(), 16);
        assert!(key.bytes().all(|byte| byte.is_ascii_hexdigit()));
        assert_eq!(key, label_key("set-01-take-01"));
        assert_ne!(key, label_key("Set. 1 Take2"));
        let entry = WaveMetadata {
            native_id: 731,
            code: "bm\\smpl.\x70xd".into(),
            label_key: key,
            group_name: "loop".into(),
            bars: 2,
            source_bpm: 140.0,
            frame_count: 151_200,
            pcm_digest: None,
        };
        assert_eq!(entry.display_name(Product::D1), "D1 loop 731");
        let unnamed = WaveMetadata {
            group_name: " ".into(),
            ..entry
        };
        assert_eq!(unnamed.display_name(Product::D1), "D1 sample 731");
    }

    #[test]
    fn house_codes_select_their_sample_group() {
        for (code, group) in [
            ("HS1AEX001(L)", Some("Groove")),
            ("HS1DSX010", Some("Xtra")),
            ("HS1BVA047(L)", Some("Voice")),
            ("HS1EDF051", Some("Drum")),
            ("HS1CON033(R)", Some("Keys")),
            ("HS1FGT001", Some("Guitar")),
            ("HS1CLA001", Some("Loop")),
            ("HS1EBS001", Some("Bass")),
            ("HS1EFX072", Some("Effect")),
            ("HS1", None),
            ("HS1Q9", None),
        ] {
            assert_eq!(house_group_name(code), group, "{code}");
        }
    }
    #[test]
    fn loaded_runtime_catalog_identities_are_valid_and_unique() {
        let catalogs = catalogs();
        // The catalog folder is optional, but every file in it must load:
        // the application warns at startup about any that does not.
        assert!(catalogs.problems().is_empty(), "{:?}", catalogs.problems());
        for product in Product::ALL {
            let metadata = catalogs.identities(product);
            let mut ids = HashSet::new();
            for entry in metadata {
                assert!(ids.insert(product.global_sample_id(entry.native_id).unwrap()));
                assert!(entry.bars > 0 && entry.frame_count > 0);
                assert!(entry.source_bpm.is_finite() && entry.source_bpm > 0.0);
                assert!(entry.label_key.len() == 16 && !entry.code.is_empty());
            }
        }
    }
    fn packed(metadata: &str, frames: u32) -> Vec<u8> {
        let mut bytes = b"t\x50xD".to_vec();
        bytes.push((metadata.len() + 2) as u8);
        bytes.extend(metadata.as_bytes());
        bytes.extend([0, 0, b'T']);
        bytes.extend(frames.to_le_bytes());
        bytes.extend([0, 0, 0]);
        bytes
    }
    fn row(id: u32, kind: u32, offset: u64, length: usize, bars: u32) -> String {
        format!(
            "{id}\n{kind}\n\"CODE{id}\"\n{offset}\n{length}\n\"name\"\n\"{id}\"\n{bars}\n18\n\"\"\n0\n\"\"\n"
        )
    }
    #[test]
    fn quoted_marker_unsorted_multibank_index_and_short_metadata_keep_native_ids() {
        let folder = TestFolder::new("mixjam-techno-catalog");
        let metadata = "sound\r\n1\r\n\x44ance20\r\n\r\nKick\r\n75600";
        let first = packed(metadata, 9450);
        let second = packed(metadata, 18900);
        fs::write(
            folder.join("bank"),
            [first.clone(), second.clone()].concat(),
        )
        .unwrap();
        fs::write(folder.join("kit"), first.clone()).unwrap();
        let index = folder.join("index.inf");
        fs::write(
            &index,
            format!(
                "\"[SAMPLES]\"\n{}{}{}{}",
                row(2, 2, first.len() as u64, second.len(), 1),
                row(1, 2, 0, first.len(), 0),
                row(5100, 3, 0, first.len(), 1),
                row(7200, 10, 0, 0, 1)
            ),
        )
        .unwrap();
        let samples = load_index(&index, 140.0, true, None, |kind| {
            Ok(folder.join(if kind == 2 { "bank" } else { "kit" }))
        })
        .unwrap();
        assert_eq!(
            samples.iter().map(|s| s.native_id).collect::<Vec<_>>(),
            [2, 1, 5100]
        );
        assert_eq!(samples[1].bars, 1);
        assert_eq!(samples[1].group_name, "Kick");
        assert_eq!(samples[0].frame_count, 18900);
        fs::write(
            &index,
            format!(
                "[SAMPLES]\n{}{}",
                row(1, 2, 0, first.len(), 1),
                row(2, 2, 1, first.len(), 1)
            ),
        )
        .unwrap();
        assert!(load_index(&index, 140.0, true, None, |_| Ok(folder.join("bank"))).is_err());
    }
    #[test]
    fn player_skips_unreferenced_banks_and_packed_headers() {
        let folder = TestFolder::new("mixjam-player-packed");
        let index = folder.join("index.inf");
        let record = packed("requested", 900);
        let mut bank = vec![0; 24];
        bank.extend(&record);
        fs::write(folder.join("bank"), bank).unwrap();
        fs::write(
            &index,
            format!(
                "[SAMPLES]\n{}{}{}",
                row(1, 2, 0, 24, 1),
                row(2, 2, 24, record.len(), 1),
                row(3, 3, 0, 24, 1)
            ),
        )
        .unwrap();
        let wanted = HashSet::from([2]);
        let samples = load_index(&index, 140.0, true, Some(&wanted), |kind| {
            assert_eq!(kind, 2);
            Ok(folder.join("bank"))
        })
        .unwrap();
        assert_eq!(samples.len(), 1);
        assert_eq!(samples[0].native_id, 2);
        assert_eq!(samples[0].frame_count, 900);
        assert!(load_index(&index, 140.0, true, None, |_| Ok(folder.join("bank"))).is_err());
    }

    #[test]
    fn path_and_catalog_bounds_reject_traversal_truncation_and_excessive_fields() {
        let folder = TestFolder::new("mixjam-techno-catalog");
        assert!(relative_file(&folder, "../escape.\x70xd").is_err());
        assert!(relative_file(&folder, "C:/escape.\x70xd").is_err());
        assert!(index_records("[SAMPLES]\n1\n2\n").is_err());
        assert!(index_records(&format!("[SAMPLES]\n{}", row(1, 6, u64::MAX, 20, 1))).is_ok());
        let index = folder.join("index.inf");
        let bank = folder.join("bank");
        fs::write(&bank, packed("sample", 5)).unwrap();
        fs::write(&index, format!("[SAMPLES]\n{}", row(1, 6, u64::MAX, 20, 1))).unwrap();
        assert!(load_index(&index, 140.0, false, None, |_| Ok(bank.clone())).is_err());
    }
    #[test]
    fn d1_loader_ids_do_not_use_max_slots_and_numeric_secondary_fields_are_valid() {
        let folder = TestFolder::new("mixjam-techno-catalog");
        fs::create_dir_all(folder.join("\x65Jay/\x65Jay")).unwrap();
        for (name, prefix) in [
            ("\x50xd\x64ance", ""),
            ("kit1.txt", "dmkit1/"),
            ("kit2.txt", "dmkit2/"),
            ("kit3.txt", "dmkit3/"),
        ] {
            let path = folder.join(format!("\x50XD/{prefix}bank/sound.\x70xd"));
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, packed("name\r\n1", 5)).unwrap();
            fs::write(
                folder.join("\x65Jay/\x65Jay").join(name),
                "\"bank\\sound.\x70xd\"\n4428\n\"bass\"\n\"1\"\n\"sound\"\n\"1\"\n",
            )
            .unwrap();
        }
        fs::write(
            folder.join("\x65Jay/\x65Jay/MAX"),
            "unrelated-slot.\x70xd\n",
        )
        .unwrap();
        let samples = load(Product::D1, &folder).unwrap();
        assert_eq!(
            samples
                .iter()
                .map(|sample| sample.native_id)
                .collect::<Vec<_>>(),
            [731, 3400, 3900, 4500]
        );
        assert_eq!(samples[0].code, "bank\\sound.\x70xd");
    }
}
