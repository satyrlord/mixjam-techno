//! Resumable HTTPS downloads, SHA-256 verification, free-space checks, and
//! Windows installer handoff.
use super::manifest::{
    AssetSpec, MAX_DOWNLOAD_BYTES, ReleaseManifest, parse_manifest_with_url_policy,
};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, AtomicU64, Ordering},
    time::Duration,
};

const MANIFEST_TIMEOUT: Duration = Duration::from_secs(20);
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(60);
const MAX_MANIFEST_BYTES: u64 = 256 * 1024;
const CHUNK_BYTES: usize = 64 * 1024;

pub(crate) fn user_agent() -> String {
    format!(
        "MixJamTechno/{} (Download Manager; https://github.com/satyrlord/mixjam-techno)",
        crate::APP_VERSION
    )
}

fn build_agent(allow_loopback_http: bool) -> ureq::Agent {
    ureq::Agent::config_builder()
        .https_only(!allow_loopback_http)
        .timeout_global(Some(MANIFEST_TIMEOUT))
        .http_status_as_error(false)
        .build()
        .into()
}

/// Fetch and validate `update-manifest.json` from `url`.
pub(crate) fn fetch_manifest(
    url: &str,
    allow_loopback_http: bool,
) -> Result<ReleaseManifest, String> {
    let agent = build_agent(allow_loopback_http);
    let response = agent
        .get(url)
        .header("User-Agent", &user_agent())
        .header("Accept", "application/json")
        .call()
        .map_err(|e| format!("Cannot check for updates: {e}"))?;
    let status = response.status().as_u16();
    if status != 200 {
        return Err(format!("Update server returned HTTP {status}."));
    }
    let mut bytes = Vec::new();
    response
        .into_body()
        .into_reader()
        .take(MAX_MANIFEST_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("Cannot read update manifest: {e}"))?;
    if bytes.len() as u64 > MAX_MANIFEST_BYTES {
        return Err("Update manifest exceeds the size limit.".into());
    }
    parse_manifest_with_url_policy(&bytes, allow_loopback_http)
}

/// Check available free disk space on the destination volume (Windows).
#[cfg(windows)]
pub(crate) fn ensure_free_space(dir: &Path, required_bytes: u64) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows::{Win32::Storage::FileSystem::GetDiskFreeSpaceExW, core::PCWSTR};
    fs::create_dir_all(dir).map_err(|e| format!("Cannot prepare folder {}: {e}", dir.display()))?;
    let wide: Vec<u16> = dir
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut free_available = 0_u64;
    // SAFETY: `wide` is NUL-terminated UTF-16 and `free_available` is a valid stack pointer.
    let ok = unsafe {
        GetDiskFreeSpaceExW(PCWSTR(wide.as_ptr()), Some(&mut free_available), None, None)
    };
    if ok.is_ok() && free_available < required_bytes {
        let need_mb = required_bytes.div_ceil(1024 * 1024);
        let have_mb = free_available / (1024 * 1024);
        return Err(format!(
            "Not enough free disk space: need about {need_mb} MB, only {have_mb} MB available."
        ));
    }
    Ok(())
}

#[cfg(not(windows))]
pub(crate) fn ensure_free_space(dir: &Path, _required_bytes: u64) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| format!("Cannot prepare folder {}: {e}", dir.display()))
}

fn part_path(dest: &Path) -> PathBuf {
    let mut name = dest.as_os_str().to_os_string();
    name.push(".part");
    PathBuf::from(name)
}

fn sha256_file(path: &Path, cancel: &AtomicBool) -> Result<String, String> {
    let mut file = File::open(path).map_err(|e| format!("Cannot verify download: {e}"))?;
    sha256_reader(&mut file, cancel)
}

fn sha256_reader(file: &mut File, cancel: &AtomicBool) -> Result<String, String> {
    let mut hasher = Sha256::new();
    let mut buf = vec![0_u8; CHUNK_BYTES];
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err("Cancelled.".into());
        }
        let n = file
            .read(&mut buf)
            .map_err(|e| format!("Cannot verify download: {e}"))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let digest = hasher.finalize();
    Ok(digest.iter().map(|b| format!("{b:02x}")).collect())
}

/// Keep the verified file open through handoff. On Windows, exclude writers
/// and replacement while the installer process opens the executable.
pub(super) fn verified_package(path: &Path, asset: &AssetSpec) -> Result<File, String> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.share_mode(windows::Win32::Storage::FileSystem::FILE_SHARE_READ.0);
    }
    let retry = "The update is missing or changed. Download it again.";
    let mut file = options.open(path).map_err(|_| retry)?;
    if file.metadata().map_err(|_| retry)?.len() != asset.size
        || sha256_reader(&mut file, &AtomicBool::new(false))? != asset.sha256
    {
        return Err(retry.into());
    }
    Ok(file)
}

pub(crate) struct DownloadJob<'a> {
    pub url: &'a str,
    pub dest: &'a Path,
    pub expected_size: u64,
    pub expected_sha256: &'a str,
    pub required_space: u64,
    pub cancel: &'a AtomicBool,
    pub progress_bytes: &'a AtomicU64,
}

fn cached_download_matches(job: &DownloadJob<'_>) -> bool {
    job.dest
        .metadata()
        .is_ok_and(|meta| meta.is_file() && meta.len() == job.expected_size)
        && sha256_file(job.dest, job.cancel).ok().as_deref() == Some(job.expected_sha256)
}

/// Download `job.url` into `job.dest` with `.part` HTTP Range resume and
/// strict SHA-256 verification before renaming into place.
pub(crate) fn download_verified(job: &DownloadJob<'_>) -> Result<(), String> {
    let parent = job
        .dest
        .parent()
        .ok_or_else(|| "Download destination has no parent folder.".to_string())?;
    if cached_download_matches(job) {
        ensure_free_space(parent, job.required_space.saturating_sub(job.expected_size))?;
        job.progress_bytes
            .store(job.expected_size, Ordering::Relaxed);
        return Ok(());
    }
    let part = part_path(job.dest);
    let resume_from = existing_resume_offset(&part, job.expected_size);
    ensure_free_space(parent, job.required_space.saturating_sub(resume_from))?;
    stream_to_part(job, &part, resume_from)?;
    let actual = sha256_file(&part, job.cancel)?;
    if !actual.eq_ignore_ascii_case(job.expected_sha256) {
        let _ = fs::remove_file(&part);
        return Err("Downloaded file checksum did not match the release manifest.".into());
    }
    publish_part(&part, job.dest)
}

fn existing_resume_offset(part: &Path, expected_size: u64) -> u64 {
    let Ok(meta) = fs::metadata(part) else {
        return 0;
    };
    let len = meta.len();
    if expected_size > 0 && len > 0 && len <= expected_size {
        len
    } else {
        let _ = fs::remove_file(part);
        0
    }
}

fn stream_to_part(job: &DownloadJob<'_>, part: &Path, resume_from: u64) -> Result<(), String> {
    if resume_from == job.expected_size {
        job.progress_bytes.store(resume_from, Ordering::Relaxed);
        return Ok(());
    }
    if job.cancel.load(Ordering::Relaxed) {
        return Err("Cancelled.".into());
    }
    let response = request_download_response(job.url, resume_from)?;
    let status = response.status().as_u16();
    if status == 206 {
        let expected = format!(
            "bytes {resume_from}-{}/{}",
            job.expected_size - 1,
            job.expected_size
        );
        if response
            .headers()
            .get("Content-Range")
            .and_then(|v| v.to_str().ok())
            != Some(&expected)
        {
            return Err("The download server returned an unexpected byte range.".into());
        }
    }
    let (mut file, start_offset) = open_part_for_status(part, status, resume_from)?;
    job.progress_bytes.store(start_offset, Ordering::Relaxed);
    let written = copy_response_body(
        &mut response.into_body().into_reader(),
        &mut file,
        part,
        start_offset,
        job,
    )?;
    verify_download_length(written, job.expected_size)
}

fn download_agent(url: &str) -> ureq::Agent {
    ureq::Agent::config_builder()
        .https_only(!(cfg!(test) && url.starts_with("http://127.0.0.1:")))
        .timeout_per_read(Some(DOWNLOAD_TIMEOUT))
        .timeout_recv_response(Some(MANIFEST_TIMEOUT))
        .timeout_resolve(Some(MANIFEST_TIMEOUT))
        .timeout_connect(Some(MANIFEST_TIMEOUT))
        .http_status_as_error(false)
        .build()
        .into()
}

fn request_download_response(
    url: &str,
    resume_from: u64,
) -> Result<ureq::http::Response<ureq::Body>, String> {
    let agent = download_agent(url);
    let mut request = agent.get(url).header("User-Agent", &user_agent());
    if resume_from > 0 {
        request = request.header("Range", &format!("bytes={resume_from}-"));
    }
    request.call().map_err(|e| format!("Download failed: {e}"))
}

fn download_byte_limit(expected_size: u64) -> u64 {
    if expected_size > 0 {
        expected_size.min(MAX_DOWNLOAD_BYTES)
    } else {
        MAX_DOWNLOAD_BYTES
    }
}

fn write_download_chunk(
    file: &mut File,
    part: &Path,
    chunk: &[u8],
    written: &mut u64,
    limit: u64,
) -> Result<(), String> {
    *written = written.saturating_add(chunk.len() as u64);
    if *written > limit {
        let _ = fs::remove_file(part);
        return Err("Download exceeded expected file size.".into());
    }
    file.write_all(chunk)
        .map_err(|e| format!("Cannot write download: {e}"))
}

fn copy_response_body(
    reader: &mut impl Read,
    file: &mut File,
    part: &Path,
    start_offset: u64,
    job: &DownloadJob<'_>,
) -> Result<u64, String> {
    let limit = download_byte_limit(job.expected_size);
    let mut written = start_offset;
    let mut buf = vec![0_u8; CHUNK_BYTES];
    loop {
        if job.cancel.load(Ordering::Relaxed) {
            return Err("Cancelled.".into());
        }
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("Download interrupted: {e}"))?;
        if n == 0 {
            break;
        }
        write_download_chunk(file, part, &buf[..n], &mut written, limit)?;
        job.progress_bytes.store(written, Ordering::Relaxed);
    }
    file.sync_all()
        .map_err(|e| format!("Cannot flush download: {e}"))?;
    Ok(written)
}

fn verify_download_length(written: u64, expected_size: u64) -> Result<(), String> {
    if expected_size > 0 && written != expected_size {
        return Err(format!(
            "Download ended early ({written} of {expected_size} bytes). Select Download again to resume."
        ));
    }
    Ok(())
}

fn open_resumed_part(part: &Path, resume_from: u64) -> Result<(File, u64), String> {
    let mut file = OpenOptions::new()
        .write(true)
        .open(part)
        .map_err(|e| format!("Cannot resume partial download: {e}"))?;
    file.seek(SeekFrom::Start(resume_from))
        .map_err(|e| format!("Cannot seek partial download: {e}"))?;
    Ok((file, resume_from))
}

fn open_part_for_status(part: &Path, status: u16, resume_from: u64) -> Result<(File, u64), String> {
    match status {
        206 if resume_from > 0 => open_resumed_part(part, resume_from),
        200 => {
            let file = File::create(part).map_err(|e| format!("Cannot start download: {e}"))?;
            Ok((file, 0))
        }
        other => Err(format!("Download server returned HTTP {other}.")),
    }
}

fn publish_part(part: &Path, dest: &Path) -> Result<(), String> {
    fs::rename(part, dest).map_err(|e| format!("Cannot finalize {}: {e}", dest.display()))
}

/// Launch a verified per-user Inno Setup installer for silent in-place update.
pub(crate) fn launch_silent_installer(installer_path: &Path) -> Result<(), String> {
    if !installer_path.is_file() {
        return Err("The downloaded installer is missing. Download the update again.".into());
    }
    std::process::Command::new(installer_path)
        .args([
            "/SILENT",
            "/CLOSEAPPLICATIONS",
            "/NORESTARTAPPLICATIONS",
            "/NORESTART",
            "/MIXJAMRESTART=1",
        ])
        .spawn()
        .map_err(|e| format!("Cannot launch installer: {e}"))?;
    Ok(())
}

/// Open Windows Explorer highlighting the downloaded portable `.zip`.
pub(crate) fn reveal_in_explorer(path: &Path) -> Result<(), String> {
    if !path.is_file() {
        return Err("The downloaded archive is missing.".into());
    }
    #[cfg(windows)]
    {
        let mut arg = std::ffi::OsString::from("/select,");
        arg.push(path.as_os_str());
        std::process::Command::new("explorer.exe")
            .arg(arg)
            .spawn()
            .map_err(|e| format!("Cannot open Explorer: {e}"))?;
    }
    #[cfg(not(windows))]
    {
        let _ = path;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    fn serve_once(payload: Vec<u8>, support_range: bool) -> (String, std::thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut req_buf = [0_u8; 2048];
            let n = stream.read(&mut req_buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&req_buf[..n]);
            let range_start = req.lines().find_map(|line| {
                let lower = line.to_ascii_lowercase();
                let rest = lower.strip_prefix("range: bytes=")?;
                rest.split('-').next()?.trim().parse::<usize>().ok()
            });
            if support_range && let Some(start) = range_start.filter(|&s| s < payload.len()) {
                let body = &payload[start..];
                let header = format!(
                    "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\n\
                     Content-Range: bytes {start}-{}/{}\r\nConnection: close\r\n\r\n",
                    body.len(),
                    payload.len() - 1,
                    payload.len()
                );
                let _ = stream.write_all(header.as_bytes());
                let _ = stream.write_all(body);
            } else {
                let header = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    payload.len()
                );
                let _ = stream.write_all(header.as_bytes());
                let _ = stream.write_all(&payload);
            }
        });
        (format!("http://{addr}/file.bin"), handle)
    }

    #[test]
    fn release_downloads_limit_stalls_instead_of_total_duration() {
        let agent = download_agent(super::super::UPDATE_MANIFEST_URL);
        assert!(agent.config().https_only());
        assert!(build_agent(false).config().https_only());
        assert_eq!(agent.config().timeouts().recv_body, None);
        assert_eq!(agent.config().timeout_per_read(), Some(DOWNLOAD_TIMEOUT));
    }

    #[test]
    fn failed_publish_keeps_existing_download() {
        let root = crate::test_folder::TestFolder::new("mixjam-failed-publish");
        let dest = root.join("update.zip");
        fs::write(&dest, b"existing").unwrap();
        assert!(publish_part(&part_path(&dest), &dest).is_err());
        assert_eq!(fs::read(dest).unwrap(), b"existing");
    }

    #[test]
    fn download_verified_resumes_from_part_and_verifies_sha256() {
        let payload = b"0123456789abcdef-mixjam-resume-test-payload".to_vec();
        let expected_sha: String = Sha256::digest(&payload)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let dir = crate::test_folder::TestFolder::new("mixjam-dl-resume");
        let dest = dir.join("update.bin");
        fs::write(part_path(&dest), &payload[..12]).unwrap();
        let (url, server) = serve_once(payload.clone(), true);
        let cancel = AtomicBool::new(false);
        let progress = AtomicU64::new(0);
        let job = DownloadJob {
            url: &url,
            dest: &dest,
            expected_size: payload.len() as u64,
            expected_sha256: &expected_sha,
            required_space: payload.len() as u64,
            cancel: &cancel,
            progress_bytes: &progress,
        };
        download_verified(&job).unwrap();
        server.join().unwrap();
        assert_eq!(fs::read(&dest).unwrap(), payload);
        assert!(!part_path(&dest).exists());
        assert_eq!(progress.load(Ordering::Relaxed), payload.len() as u64);
    }

    #[test]
    fn download_verified_rejects_bad_checksum_and_removes_corrupt_part() {
        let payload = b"corrupted-payload".to_vec();
        let dir = crate::test_folder::TestFolder::new("mixjam-dl-bad-hash");
        let dest = dir.join("update.bin");
        let (url, server) = serve_once(payload.clone(), false);
        let cancel = AtomicBool::new(false);
        let progress = AtomicU64::new(0);
        let job = DownloadJob {
            url: &url,
            dest: &dest,
            expected_size: payload.len() as u64,
            expected_sha256: &"a".repeat(64),
            required_space: payload.len() as u64,
            cancel: &cancel,
            progress_bytes: &progress,
        };
        let err = download_verified(&job).unwrap_err();
        server.join().unwrap();
        assert!(err.contains("checksum"), "{err}");
        assert!(!dest.exists());
        assert!(!part_path(&dest).exists());
    }
}
