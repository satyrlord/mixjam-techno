//! Safe pure-Rust ZIP extraction for the Visualizer 4K backdrop pack.
//! Supports STORED (method 0) and DEFLATE (method 8) entries, ZIP64 sizes and
//! offsets, CRC-32 verification and staged installation with rollback.
use super::manifest::{self, InstalledPackState, PACK_STATE_FILE, user_visualizer_dir};
use std::{
    collections::HashSet,
    fs::{self, File},
    io::{self, Read, Seek, SeekFrom, Write},
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};

const EOCD_SIG: u32 = 0x0605_4b50;
const ZIP64_LOCATOR_SIG: u32 = 0x0706_4b50;
const ZIP64_EOCD_SIG: u32 = 0x0606_4b50;
const CD_HEADER_SIG: u32 = 0x0201_4b50;
const LOCAL_HEADER_SIG: u32 = 0x0403_4b50;
const METHOD_STORED: u16 = 0;
const METHOD_DEFLATE: u16 = 8;
const MAX_EOCD_TAIL: u64 = 65_557;
const MAX_ENTRIES: usize = 512;
const MAX_TOTAL_UNPACKED: u64 = 2 * 1024 * 1024 * 1024;
const COPY_BUF_BYTES: usize = 64 * 1024;

#[derive(Clone, Debug)]
struct ZipEntry {
    file_name: String,
    method: u16,
    crc32: u32,
    comp_size: u64,
    uncomp_size: u64,
    local_header_offset: u64,
}

struct CentralDir {
    offset: u64,
    size: u64,
    entries: u64,
}

struct CdLengths {
    name: usize,
    extra: usize,
    comment: usize,
}

fn read_u16(bytes: &[u8], off: usize) -> Result<u16, String> {
    let slice: [u8; 2] = bytes
        .get(off..off + 2)
        .ok_or_else(|| "Truncated ZIP header.".to_string())?
        .try_into()
        .map_err(|_| "Truncated ZIP header.".to_string())?;
    Ok(u16::from_le_bytes(slice))
}

fn read_u32(bytes: &[u8], off: usize) -> Result<u32, String> {
    let slice: [u8; 4] = bytes
        .get(off..off + 4)
        .ok_or_else(|| "Truncated ZIP header.".to_string())?
        .try_into()
        .map_err(|_| "Truncated ZIP header.".to_string())?;
    Ok(u32::from_le_bytes(slice))
}

fn read_u64(bytes: &[u8], off: usize) -> Result<u64, String> {
    let slice: [u8; 8] = bytes
        .get(off..off + 8)
        .ok_or_else(|| "Truncated ZIP header.".to_string())?
        .try_into()
        .map_err(|_| "Truncated ZIP header.".to_string())?;
    Ok(u64::from_le_bytes(slice))
}

fn read_exact_at(file: &mut File, offset: u64, buf: &mut [u8], label: &str) -> Result<(), String> {
    file.seek(SeekFrom::Start(offset))
        .map_err(|e| format!("Cannot read {label}: {e}"))?;
    file.read_exact(buf)
        .map_err(|e| format!("Cannot read {label}: {e}"))
}

/// Normalize a ZIP entry path and keep only safe Visualizer backdrop assets
/// (`assets/visualizer/<plain>.png`).
pub(crate) fn visualizer_target_filename(entry_name: &str) -> Option<String> {
    if entry_name.contains(['\0', ':']) {
        return None;
    }
    let normalized = entry_name.replace('\\', "/");
    let parts: Vec<&str> = normalized.split('/').collect();
    let [first, second, leaf] = parts.as_slice() else {
        return None;
    };
    let in_folder =
        first.eq_ignore_ascii_case("assets") && second.eq_ignore_ascii_case("visualizer");
    (in_folder && manifest::is_backdrop_name(leaf)).then(|| (*leaf).to_owned())
}

fn read_zip_tail(file: &mut File, file_len: u64) -> Result<(u64, Vec<u8>), String> {
    if file_len < 22 {
        return Err("Archive is too small to be a valid ZIP file.".into());
    }
    let tail_len = file_len.min(MAX_EOCD_TAIL);
    let tail_start = file_len - tail_len;
    let mut tail = vec![0_u8; usize::try_from(tail_len).map_err(|_| "ZIP tail too large.")?];
    read_exact_at(file, tail_start, &mut tail, "ZIP archive")?;
    Ok((tail_start, tail))
}

fn parse_eocd_record(tail: &[u8], rel: usize) -> Result<CentralDir, String> {
    Ok(CentralDir {
        entries: u64::from(read_u16(tail, rel + 10)?),
        size: u64::from(read_u32(tail, rel + 12)?),
        offset: u64::from(read_u32(tail, rel + 16)?),
    })
}

fn needs_zip64(cd: &CentralDir) -> bool {
    cd.entries == u64::from(u16::MAX)
        || cd.size == u64::from(u32::MAX)
        || cd.offset == u64::from(u32::MAX)
}

fn find_central_dir(file: &mut File, file_len: u64) -> Result<CentralDir, String> {
    let (tail_start, tail) = read_zip_tail(file, file_len)?;
    let eocd_rel = (0..=tail.len() - 22)
        .rev()
        .find(|&pos| read_u32(&tail, pos).ok() == Some(EOCD_SIG))
        .ok_or_else(|| "Archive is missing a ZIP central directory.".to_string())?;
    let cd = parse_eocd_record(&tail, eocd_rel)?;
    if needs_zip64(&cd) {
        return read_zip64_central_dir(file, tail_start + eocd_rel as u64);
    }
    Ok(cd)
}

fn read_zip64_locator(file: &mut File, eocd_pos: u64) -> Result<u64, String> {
    if eocd_pos < 20 {
        return Err("Invalid ZIP64 end-of-central-directory locator.".into());
    }
    let mut loc = [0_u8; 20];
    read_exact_at(file, eocd_pos - 20, &mut loc, "ZIP64 locator")?;
    if read_u32(&loc, 0)? != ZIP64_LOCATOR_SIG {
        return Err("Missing ZIP64 locator signature.".into());
    }
    read_u64(&loc, 8)
}

fn read_zip64_central_dir(file: &mut File, eocd_pos: u64) -> Result<CentralDir, String> {
    let z64_offset = read_zip64_locator(file, eocd_pos)?;
    let mut rec = [0_u8; 56];
    read_exact_at(file, z64_offset, &mut rec, "ZIP64 directory")?;
    if read_u32(&rec, 0)? != ZIP64_EOCD_SIG {
        return Err("Missing ZIP64 end-of-central-directory signature.".into());
    }
    Ok(CentralDir {
        entries: read_u64(&rec, 32)?,
        size: read_u64(&rec, 40)?,
        offset: read_u64(&rec, 48)?,
    })
}

fn read_zip64_fields(
    body: &[u8],
    uncomp: &mut u64,
    comp: &mut u64,
    offset: &mut u64,
) -> Result<(), String> {
    let mut cursor = 0;
    for slot in [uncomp, comp, offset] {
        if *slot == u64::from(u32::MAX) {
            *slot = read_u64(body, cursor)?;
            cursor += 8;
        }
    }
    Ok(())
}

fn apply_zip64_extra(
    extra: &[u8],
    uncomp: &mut u64,
    comp: &mut u64,
    offset: &mut u64,
) -> Result<(), String> {
    let mut pos = 0;
    while pos + 4 <= extra.len() {
        let id = read_u16(extra, pos)?;
        let len = usize::from(read_u16(extra, pos + 2)?);
        let body = extra
            .get(pos + 4..pos + 4 + len)
            .ok_or_else(|| "Truncated ZIP extra field.".to_string())?;
        if id == 0x0001 {
            return read_zip64_fields(body, uncomp, comp, offset);
        }
        pos += 4 + len;
    }
    Ok(())
}

fn read_central_dir_bytes(file: &mut File, cd: &CentralDir) -> Result<(usize, Vec<u8>), String> {
    let count = usize::try_from(cd.entries).map_err(|_| "Too many ZIP entries.")?;
    if count > MAX_ENTRIES {
        return Err(format!("ZIP archive exceeds {MAX_ENTRIES} entries."));
    }
    let cd_len = usize::try_from(cd.size).map_err(|_| "ZIP central directory too large.")?;
    if cd_len > 16 * 1024 * 1024 {
        return Err("ZIP central directory exceeds size limit.".into());
    }
    let mut buf = vec![0_u8; cd_len];
    read_exact_at(file, cd.offset, &mut buf, "ZIP central directory")?;
    Ok((count, buf))
}

fn parse_central_entries(file: &mut File, cd: &CentralDir) -> Result<Vec<ZipEntry>, String> {
    let (count, buf) = read_central_dir_bytes(file, cd)?;
    let mut pos = 0;
    let mut entries = Vec::with_capacity(count);
    for _ in 0..count {
        let (entry, next_pos) = parse_one_cd_entry(&buf, pos)?;
        entries.push(entry);
        pos = next_pos;
    }
    Ok(entries)
}

fn read_cd_lengths(buf: &[u8], pos: usize) -> Result<CdLengths, String> {
    Ok(CdLengths {
        name: usize::from(read_u16(buf, pos + 28)?),
        extra: usize::from(read_u16(buf, pos + 30)?),
        comment: usize::from(read_u16(buf, pos + 32)?),
    })
}

fn read_cd_fixed_fields(buf: &[u8], pos: usize) -> Result<(u16, u32, u64, u64, u64), String> {
    if read_u32(buf, pos)? != CD_HEADER_SIG {
        return Err("Invalid ZIP central directory entry.".into());
    }
    Ok((
        read_u16(buf, pos + 10)?,
        read_u32(buf, pos + 16)?,
        u64::from(read_u32(buf, pos + 20)?),
        u64::from(read_u32(buf, pos + 24)?),
        u64::from(read_u32(buf, pos + 42)?),
    ))
}

fn parse_cd_name_and_extra<'a>(
    buf: &'a [u8],
    pos: usize,
    lens: &CdLengths,
) -> Result<(String, &'a [u8], usize), String> {
    let name_start = pos + 46;
    let name_bytes = buf
        .get(name_start..name_start + lens.name)
        .ok_or_else(|| "Truncated ZIP entry name.".to_string())?;
    let file_name = String::from_utf8(name_bytes.to_vec())
        .map_err(|_| "ZIP entry name is not valid UTF-8.".to_string())?;
    let extra_start = name_start + lens.name;
    let extra = buf
        .get(extra_start..extra_start + lens.extra)
        .ok_or_else(|| "Truncated ZIP extra field.".to_string())?;
    Ok((file_name, extra, extra_start + lens.extra + lens.comment))
}

fn parse_one_cd_entry(buf: &[u8], pos: usize) -> Result<(ZipEntry, usize), String> {
    let (method, crc32, mut comp_size, mut uncomp_size, mut local_header_offset) =
        read_cd_fixed_fields(buf, pos)?;
    let lens = read_cd_lengths(buf, pos)?;
    let (file_name, extra, next_pos) = parse_cd_name_and_extra(buf, pos, &lens)?;
    apply_zip64_extra(
        extra,
        &mut uncomp_size,
        &mut comp_size,
        &mut local_header_offset,
    )?;
    let entry = ZipEntry {
        file_name,
        method,
        crc32,
        comp_size,
        uncomp_size,
        local_header_offset,
    };
    Ok((entry, next_pos))
}

fn local_header_skip(local: &[u8]) -> Result<i64, String> {
    let name_len = u64::from(read_u16(local, 26)?);
    let extra_len = u64::from(read_u16(local, 28)?);
    i64::try_from(name_len + extra_len).map_err(|_| "ZIP header offset overflow.".to_string())
}

fn seek_to_entry_data(file: &mut File, entry: &ZipEntry) -> Result<(), String> {
    let mut local = [0_u8; 30];
    read_exact_at(
        file,
        entry.local_header_offset,
        &mut local,
        &entry.file_name,
    )?;
    if read_u32(&local, 0)? != LOCAL_HEADER_SIG {
        return Err(format!("Corrupt ZIP local header for {}.", entry.file_name));
    }
    let skip = local_header_skip(&local)?;
    file.seek(SeekFrom::Current(skip))
        .map_err(|e| format!("Cannot skip ZIP header for {}: {e}", entry.file_name))?;
    Ok(())
}

fn copy_stream_checked(
    reader: &mut impl Read,
    out: &mut impl Write,
    expected_size: u64,
    cancel: &AtomicBool,
) -> Result<(u64, u32), String> {
    let mut buf = vec![0_u8; COPY_BUF_BYTES];
    let mut hasher = crc32fast::Hasher::new();
    let mut written = 0_u64;
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err("Cancelled.".into());
        }
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("Cannot extract archive entry: {e}"))?;
        if n == 0 {
            break;
        }
        written = written.saturating_add(n as u64);
        if written > expected_size {
            return Err("Archive entry exceeded its declared unpacked size.".into());
        }
        hasher.update(&buf[..n]);
        out.write_all(&buf[..n])
            .map_err(crate::atomic_file::error_text)?;
    }
    Ok((written, hasher.finalize()))
}

fn copy_checked(
    reader: &mut impl Read,
    out: &mut File,
    entry: &ZipEntry,
    cancel: &AtomicBool,
) -> Result<(), String> {
    let (written, actual_crc) = copy_stream_checked(reader, out, entry.uncomp_size, cancel)?;
    if written != entry.uncomp_size {
        return Err("Archive entry ended before its declared size.".into());
    }
    if actual_crc != entry.crc32 {
        return Err("Archive entry CRC-32 check failed.".into());
    }
    Ok(())
}

fn extract_one_entry(
    file: &mut File,
    entry: &ZipEntry,
    out: &mut File,
    cancel: &AtomicBool,
) -> Result<(), String> {
    seek_to_entry_data(file, entry)?;
    let mut limited = file.take(entry.comp_size);
    match entry.method {
        METHOD_STORED => {
            if entry.comp_size != entry.uncomp_size {
                return Err(format!("Corrupt stored ZIP entry {}.", entry.file_name));
            }
            copy_checked(&mut limited, out, entry, cancel)
        }
        METHOD_DEFLATE => {
            let mut decoder = flate2::read::DeflateDecoder::new(limited);
            copy_checked(&mut decoder, out, entry, cancel)
        }
        other => Err(format!(
            "Unsupported ZIP compression method {other} for {}.",
            entry.file_name
        )),
    }
}

fn collect_visualizer_entries(entries: &[ZipEntry]) -> Result<Vec<(&ZipEntry, String)>, String> {
    let wanted: Vec<(&ZipEntry, String)> = entries
        .iter()
        .filter_map(|e| visualizer_target_filename(&e.file_name).map(|leaf| (e, leaf)))
        .collect();
    if wanted.is_empty() {
        return Err("Backdrop archive contains no Visualizer PNG assets.".into());
    }
    let mut names = HashSet::new();
    if wanted
        .iter()
        .any(|(_, name)| !names.insert(name.to_lowercase()))
    {
        return Err("The archive contains duplicate backdrop file names.".into());
    }
    check_unpacked_size(&wanted)?;
    Ok(wanted)
}

fn check_unpacked_size(wanted: &[(&ZipEntry, String)]) -> Result<(), String> {
    let total_bytes: u64 = wanted
        .iter()
        .try_fold(0_u64, |acc, (e, _)| acc.checked_add(e.uncomp_size))
        .ok_or_else(|| "Backdrop archive size overflow.".to_string())?;
    if total_bytes > MAX_TOTAL_UNPACKED {
        return Err("Backdrop archive exceeds the 2 GiB safety limit.".into());
    }
    Ok(())
}

fn open_zip_entries(zip_path: &Path) -> Result<(File, Vec<ZipEntry>), String> {
    let mut file =
        File::open(zip_path).map_err(|e| format!("Cannot open backdrop archive: {e}"))?;
    let file_len = file
        .metadata()
        .map_err(|e| format!("Cannot inspect backdrop archive: {e}"))?
        .len();
    let cd = find_central_dir(&mut file, file_len)?;
    let entries = parse_central_entries(&mut file, &cd)?;
    Ok((file, entries))
}

/// Extract verified Visualizer backdrop files from `zip_path` into
/// `<data_root>/assets/visualizer/`. Returns the number of installed files.
pub(crate) fn extract_visualizer_pack(
    zip_path: &Path,
    data_root: &Path,
    cancel: &AtomicBool,
    pack: &InstalledPackState,
) -> Result<usize, String> {
    let (mut file, entries) = open_zip_entries(zip_path)?;
    let mut wanted = collect_visualizer_entries(&entries)?;
    preserve_manual_files(data_root, &mut wanted, cancel)?;
    if wanted.is_empty() {
        return Ok(0);
    }
    let paths = pack_destinations(data_root, &wanted)?;
    let metadata = inventory_bytes(data_root, pack, &wanted)?;
    crate::atomic_file::write_many_checked(
        &paths,
        |stages| stage_pack(&mut file, &wanted, stages, &metadata, cancel),
        |_| check_publication(cancel, wanted.len()),
    )
}

fn stage_pack(
    file: &mut File,
    wanted: &[(&ZipEntry, String)],
    stages: &mut [File],
    metadata: &[u8],
    cancel: &AtomicBool,
) -> Result<(), String> {
    for ((entry, _), out) in wanted.iter().zip(stages.iter_mut()) {
        extract_one_entry(file, entry, out, cancel)?;
    }
    stages[wanted.len()]
        .write_all(metadata)
        .map_err(crate::atomic_file::error_text)
}

fn check_publication(cancel: &AtomicBool, count: usize) -> Result<usize, String> {
    if cancel.load(Ordering::Relaxed) {
        return Err("Cancelled.".into());
    }
    Ok(count)
}

// A manual installation can share the user data directory. Leave matching
// files under manual control and report conflicts before staging any writes.
fn preserve_manual_files(
    data_root: &Path,
    wanted: &mut Vec<(&ZipEntry, String)>,
    cancel: &AtomicBool,
) -> Result<(), String> {
    let dir = user_visualizer_dir(data_root);
    let owned: HashSet<_> = manifest::load_pack_inventory(data_root)
        .into_iter()
        .flat_map(|pack| pack.files)
        .map(|name| name.to_lowercase())
        .collect();
    let mut manual = HashSet::new();
    for (entry, name) in wanted.iter() {
        let path = dir.join(name);
        if !owned.contains(&name.to_lowercase())
            && path.try_exists().map_err(crate::atomic_file::error_text)?
        {
            check_manual_file(&path, entry, cancel)?;
            manual.insert(name.clone());
        }
    }
    wanted.retain(|(_, name)| !manual.contains(name));
    Ok(())
}

fn check_manual_file(path: &Path, entry: &ZipEntry, cancel: &AtomicBool) -> Result<(), String> {
    let mut file = File::open(path).map_err(crate::atomic_file::error_text)?;
    let actual = copy_stream_checked(&mut file, &mut io::sink(), MAX_TOTAL_UNPACKED, cancel)?;
    if actual != (entry.uncomp_size, entry.crc32) {
        return Err(format!(
            "Move the existing file before you install the pack. {}",
            path.display()
        ));
    }
    Ok(())
}

fn pack_destinations(
    data_root: &Path,
    wanted: &[(&ZipEntry, String)],
) -> Result<Vec<std::path::PathBuf>, String> {
    let dir = user_visualizer_dir(data_root);
    fs::create_dir_all(&dir).map_err(crate::atomic_file::error_text)?;
    let mut paths: Vec<_> = wanted.iter().map(|(_, name)| dir.join(name)).collect();
    paths.push(dir.join(PACK_STATE_FILE));
    Ok(paths)
}

fn inventory_bytes(
    data_root: &Path,
    pack: &InstalledPackState,
    wanted: &[(&ZipEntry, String)],
) -> Result<Vec<u8>, String> {
    let dir = user_visualizer_dir(data_root);
    let mut names: Vec<_> = wanted.iter().map(|(_, name)| name.clone()).collect();
    // Keep ownership of any previously installed PNGs omitted by this release.
    if let Some(previous) = manifest::load_pack_inventory(data_root) {
        let current: HashSet<_> = names.iter().map(|name| name.to_lowercase()).collect();
        names.extend(
            previous
                .files
                .into_iter()
                .filter(|name| !current.contains(&name.to_lowercase()) && dir.join(name).is_file()),
        );
    }
    manifest::pack_state_bytes(pack, names)
}

/// Remove only PNGs recorded by the downloader. Keep the inventory until all
/// removals succeed so the user can retry after a file lock is released.
pub fn remove_user_backdrops(data_root: &Path) -> Result<usize, String> {
    let Some(inventory) = manifest::load_pack_inventory(data_root) else {
        return Ok(0);
    };
    let dir = user_visualizer_dir(data_root);
    let mut removed = 0;
    for name in inventory.files {
        match fs::remove_file(dir.join(&name)) {
            Ok(()) => removed += 1,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(format!(
                    "Cannot remove {name}. {}",
                    crate::atomic_file::error_text(error)
                ));
            }
        }
    }
    fs::remove_file(dir.join(PACK_STATE_FILE)).map_err(crate::atomic_file::error_text)?;
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::{Compression, write::DeflateEncoder};

    fn pack() -> InstalledPackState {
        InstalledPackState {
            version: "1.223.0".into(),
            sha256: "a".repeat(64),
            content_sha256: None,
        }
    }

    fn build_zip(items: &[(&str, &[u8], u16)]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut cd = Vec::new();
        for &(name, data, method) in items {
            let offset = out.len() as u32;
            let crc = crc32fast::hash(data);
            let comp = if method == METHOD_DEFLATE {
                let mut enc = DeflateEncoder::new(Vec::new(), Compression::default());
                enc.write_all(data).unwrap();
                enc.finish().unwrap()
            } else {
                data.to_vec()
            };
            let name_bytes = name.as_bytes();
            out.extend_from_slice(&LOCAL_HEADER_SIG.to_le_bytes());
            out.extend_from_slice(&20_u16.to_le_bytes());
            out.extend_from_slice(&0_u16.to_le_bytes());
            out.extend_from_slice(&method.to_le_bytes());
            out.extend_from_slice(&0_u32.to_le_bytes());
            out.extend_from_slice(&crc.to_le_bytes());
            out.extend_from_slice(&(comp.len() as u32).to_le_bytes());
            out.extend_from_slice(&(data.len() as u32).to_le_bytes());
            out.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
            out.extend_from_slice(&0_u16.to_le_bytes());
            out.extend_from_slice(name_bytes);
            out.extend_from_slice(&comp);

            cd.extend_from_slice(&CD_HEADER_SIG.to_le_bytes());
            cd.extend_from_slice(&20_u16.to_le_bytes());
            cd.extend_from_slice(&20_u16.to_le_bytes());
            cd.extend_from_slice(&0_u16.to_le_bytes());
            cd.extend_from_slice(&method.to_le_bytes());
            cd.extend_from_slice(&0_u32.to_le_bytes());
            cd.extend_from_slice(&crc.to_le_bytes());
            cd.extend_from_slice(&(comp.len() as u32).to_le_bytes());
            cd.extend_from_slice(&(data.len() as u32).to_le_bytes());
            cd.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
            cd.extend_from_slice(&0_u16.to_le_bytes());
            cd.extend_from_slice(&0_u16.to_le_bytes());
            cd.extend_from_slice(&0_u16.to_le_bytes());
            cd.extend_from_slice(&0_u16.to_le_bytes());
            cd.extend_from_slice(&0_u32.to_le_bytes());
            cd.extend_from_slice(&offset.to_le_bytes());
            cd.extend_from_slice(name_bytes);
        }
        let cd_offset = out.len() as u32;
        let cd_size = cd.len() as u32;
        out.extend_from_slice(&cd);
        out.extend_from_slice(&EOCD_SIG.to_le_bytes());
        out.extend_from_slice(&0_u16.to_le_bytes());
        out.extend_from_slice(&0_u16.to_le_bytes());
        out.extend_from_slice(&(items.len() as u16).to_le_bytes());
        out.extend_from_slice(&(items.len() as u16).to_le_bytes());
        out.extend_from_slice(&cd_size.to_le_bytes());
        out.extend_from_slice(&cd_offset.to_le_bytes());
        out.extend_from_slice(&0_u16.to_le_bytes());
        out
    }

    #[test]
    fn path_filter_rejects_zip_slip_and_unexpected_files() {
        assert_eq!(
            visualizer_target_filename("assets/visualizer/aurora.png").as_deref(),
            Some("aurora.png")
        );
        assert_eq!(
            visualizer_target_filename(r"assets\visualizer\aurora-mask.png").as_deref(),
            Some("aurora-mask.png")
        );
        for bad in [
            "../evil.png",
            "assets/visualizer/../evil.png",
            "C:/assets/visualizer/aurora.png",
            "/assets/visualizer/aurora.png",
            "assets/visualizer/sub/aurora.png",
            "assets/visualizer/evil.exe",
            "assets/visualizer/con.png",
            "assets/visualizer/README.md",
            "mixjam-techno.exe",
        ] {
            assert_eq!(visualizer_target_filename(bad), None, "{bad}");
        }
    }

    #[test]
    fn extracts_stored_and_deflated_entries_and_removes_user_backdrops() {
        let dir = crate::test_folder::TestFolder::new("mixjam-zip-extract");
        let archive = dir.join("backdrops.zip");
        let bytes = build_zip(&[
            (
                "assets/visualizer/aurora.png",
                b"\x89PNGstored",
                METHOD_STORED,
            ),
            (
                "assets/visualizer/aurora-mask.png",
                b"\x89PNGdeflated-data-repeated-repeated",
                METHOD_DEFLATE,
            ),
            ("assets/visualizer/../../escape.png", b"bad", METHOD_STORED),
            ("CREDITS.md", b"ignored", METHOD_STORED),
        ]);
        fs::write(&archive, bytes).unwrap();
        let cancel = AtomicBool::new(false);
        let count = extract_visualizer_pack(&archive, &dir, &cancel, &pack()).unwrap();
        assert_eq!(count, 2);
        let vis = user_visualizer_dir(&dir);
        assert_eq!(fs::read(vis.join("aurora.png")).unwrap(), b"\x89PNGstored");
        assert_eq!(
            fs::read(vis.join("aurora-mask.png")).unwrap(),
            b"\x89PNGdeflated-data-repeated-repeated"
        );
        assert!(!dir.join("escape.png").exists());
        assert_eq!(manifest::load_pack_state(&dir), Some(pack()));
        assert!(manifest::has_user_backdrop_pngs(&dir));
        fs::write(vis.join("custom.png"), b"keep").unwrap();

        let removed = remove_user_backdrops(&dir).unwrap();
        assert_eq!(removed, 2);
        assert!(!vis.join("aurora.png").exists());
        assert!(!vis.join(PACK_STATE_FILE).exists());
        assert!(!manifest::has_user_backdrop_pngs(&dir));
        assert_eq!(fs::read(vis.join("custom.png")).unwrap(), b"keep");
    }

    #[test]
    fn manual_backdrops_survive_install_and_removal() {
        let root = crate::test_folder::TestFolder::new("mixjam-pack-manual");
        let vis = user_visualizer_dir(&root);
        fs::create_dir_all(&vis).unwrap();
        let archive = root.join("pack.zip");
        let manual = vis.join("aurora.png");
        let cancel = AtomicBool::new(false);
        fs::write(
            &archive,
            build_zip(&[
                ("assets/visualizer/aurora.png", b"existing", METHOD_STORED),
                ("assets/visualizer/other.png", b"new", METHOD_STORED),
            ]),
        )
        .unwrap();
        fs::write(&manual, b"custom").unwrap();
        assert!(extract_visualizer_pack(&archive, &root, &cancel, &pack()).is_err());
        assert_eq!(fs::read(&manual).unwrap(), b"custom");
        assert!(!vis.join("other.png").exists());
        fs::write(&manual, b"existing").unwrap();
        assert_eq!(
            extract_visualizer_pack(&archive, &root, &cancel, &pack()).unwrap(),
            1
        );
        assert_eq!(remove_user_backdrops(&root).unwrap(), 1);
        assert_eq!(fs::read(&manual).unwrap(), b"existing");
    }

    #[test]
    fn cancellation_after_flushing_keeps_the_old_file() {
        let root = crate::test_folder::TestFolder::new("mixjam-pack-cancel");
        let path = root.join("old.png");
        fs::write(&path, b"old").unwrap();
        let cancel = AtomicBool::new(false);
        let result = crate::atomic_file::write_many_checked(
            std::slice::from_ref(&path),
            |stages| {
                stages[0].write_all(b"new").unwrap();
                cancel.store(true, Ordering::Relaxed);
                Ok(())
            },
            |_| check_publication(&cancel, 1),
        );
        assert!(result.is_err());
        assert_eq!(fs::read(path).unwrap(), b"old");
    }

    #[test]
    fn install_failure_keeps_previous_backdrops_and_metadata() {
        let dir = crate::test_folder::TestFolder::new("mixjam-pack-rollback");
        let archive = dir.join("backdrops.zip");
        let vis = user_visualizer_dir(&dir);
        fs::create_dir_all(vis.join("blocked.png")).unwrap();
        let old = vis.join("aurora.png");
        let metadata = vis.join(PACK_STATE_FILE);
        fs::write(&old, b"old").unwrap();
        let previous = manifest::pack_state_bytes(&pack(), vec!["aurora.png".into()]).unwrap();
        fs::write(&metadata, &previous).unwrap();
        let cancel = AtomicBool::new(false);
        let first = (
            "assets/visualizer/aurora.png",
            b"new".as_slice(),
            METHOD_STORED,
        );
        for bytes in [
            build_zip(&[
                first,
                ("assets/visualizer/Aurora.png", b"alias", METHOD_STORED),
            ]),
            build_zip(&[
                first,
                ("assets/visualizer/blocked.png", b"new", METHOD_STORED),
            ]),
            build_zip(&[("assets/visualizer/README.md", b"no images", METHOD_STORED)]),
        ] {
            fs::write(&archive, bytes).unwrap();
            assert!(extract_visualizer_pack(&archive, &dir, &cancel, &pack()).is_err());
            assert_eq!(fs::read(&old).unwrap(), b"old");
            assert_eq!(fs::read(&metadata).unwrap(), previous);
        }
        fs::remove_file(&metadata).unwrap();
        fs::create_dir(&metadata).unwrap();
        fs::write(&archive, build_zip(&[first])).unwrap();
        assert!(extract_visualizer_pack(&archive, &dir, &cancel, &pack()).is_err());
        assert_eq!(fs::read(old).unwrap(), b"old");
    }

    #[test]
    fn removal_refuses_untrusted_inventory_paths() {
        let dir = crate::test_folder::TestFolder::new("mixjam-pack-invalid-inventory");
        let vis = user_visualizer_dir(&dir);
        fs::create_dir_all(&vis).unwrap();
        let outside = vis.parent().unwrap().join("outside.png");
        fs::write(&outside, b"keep").unwrap();
        fs::write(vis.join("custom.png"), b"keep").unwrap();
        let bytes =
            manifest::pack_state_bytes(&pack(), vec!["custom.png".into(), "../outside.png".into()])
                .unwrap();
        fs::write(vis.join(PACK_STATE_FILE), bytes).unwrap();
        assert_eq!(remove_user_backdrops(&dir).unwrap(), 0);
        assert_eq!(fs::read(outside).unwrap(), b"keep");
        assert_eq!(fs::read(vis.join("custom.png")).unwrap(), b"keep");
    }

    #[test]
    fn corrupt_crc_is_rejected_without_touching_destination() {
        let dir = crate::test_folder::TestFolder::new("mixjam-zip-bad-crc");
        let archive = dir.join("corrupt.zip");
        let mut bytes =
            build_zip(&[("assets/visualizer/aurora.png", b"good-bytes", METHOD_STORED)]);
        let pos = bytes.windows(10).position(|w| w == b"good-bytes").unwrap();
        bytes[pos] ^= 0xFF;
        fs::write(&archive, bytes).unwrap();
        let err =
            extract_visualizer_pack(&archive, &dir, &AtomicBool::new(false), &pack()).unwrap_err();
        assert!(err.contains("CRC-32"), "{err}");
        assert!(!user_visualizer_dir(&dir).join("aurora.png").exists());
    }
}
