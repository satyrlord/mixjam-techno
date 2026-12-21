//! Release manifest parsing, semantic version ordering, install-mode
//! detection, and user-downloaded pack state.
use serde::{Deserialize, Serialize};
use std::{
    fmt, fs,
    io::Read,
    path::{Path, PathBuf},
};

pub const MANIFEST_SCHEMA: u32 = 1;
// GitHub Releases limits each asset to 2 GiB.
pub(crate) const MAX_DOWNLOAD_BYTES: u64 = 2 * 1024 * 1024 * 1024;
// Bound user-editable metadata, including the list of installed PNGs.
const MAX_PACK_STATE_BYTES: u64 = 64 * 1024;
pub(super) const PACK_STATE_FILE: &str = "pack-state.json";

/// Parsed semantic version (`major.minor.patch`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SemVer {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
}

impl SemVer {
    /// Parse `1.222.0` or `v1.222.0`.
    pub fn parse(text: &str) -> Option<Self> {
        let trimmed = text.trim();
        let raw = trimmed.strip_prefix('v').unwrap_or(trimmed);
        let mut parts = raw.split('.');
        let major = parts.next()?.parse().ok()?;
        let minor = parts.next()?.parse().ok()?;
        let patch = parts.next()?.parse().ok()?;
        if parts.next().is_some() {
            return None;
        }
        Some(Self {
            major,
            minor,
            patch,
        })
    }
}

impl fmt::Display for SemVer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// Whether `candidate` is strictly newer than `current` by semantic version.
pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    match (SemVer::parse(current), SemVer::parse(candidate)) {
        (Some(cur), Some(cand)) => cand > cur,
        _ => false,
    }
}

/// How this copy of MixJam Techno was installed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstallKind {
    /// Installed via the per-user Inno Setup installer (`unins000.exe` beside the exe).
    Installed,
    /// Running from a portable folder or development build.
    Portable,
}

impl InstallKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Installed => "Installed",
            Self::Portable => "Portable",
        }
    }
}

/// Detect whether the running executable sits beside an Inno Setup uninstaller.
pub fn detect_install_kind() -> InstallKind {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(detect_install_kind_in))
        .unwrap_or(InstallKind::Portable)
}

pub(crate) fn detect_install_kind_in(dir: &Path) -> InstallKind {
    if dir.join("unins000.exe").is_file() {
        InstallKind::Installed
    } else {
        InstallKind::Portable
    }
}

/// One downloadable artifact listed in `update-manifest.json`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct AssetSpec {
    pub file: String,
    pub url: String,
    pub size: u64,
    pub sha256: String,
    #[serde(default)]
    pub content_sha256: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
struct ManifestPacks {
    #[serde(default)]
    visualizer_backdrops: Option<AssetSpec>,
}

#[derive(Deserialize)]
struct RawManifest {
    schema: u32,
    version: String,
    tag: String,
    release_notes_url: String,
    #[serde(default)]
    installer: Option<AssetSpec>,
    #[serde(default)]
    core_portable: Option<AssetSpec>,
    #[serde(default)]
    packs: ManifestPacks,
}

/// Validated release manifest published on GitHub Releases.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseManifest {
    pub schema: u32,
    pub version: String,
    pub tag: String,
    pub release_notes_url: String,
    pub installer: Option<AssetSpec>,
    pub core_portable: Option<AssetSpec>,
    pub visualizer_backdrops: Option<AssetSpec>,
}

impl ReleaseManifest {
    /// Only the installed copy can run an installer. Portable copies need a ZIP.
    pub fn update_asset(&self, kind: InstallKind) -> Option<&AssetSpec> {
        match kind {
            InstallKind::Installed => self.installer.as_ref(),
            InstallKind::Portable => self.core_portable.as_ref(),
        }
    }
}

/// Parse and validate `update-manifest.json`.
pub fn parse_manifest(bytes: &[u8]) -> Result<ReleaseManifest, String> {
    parse_manifest_with_url_policy(bytes, false)
}

pub(crate) fn parse_manifest_with_url_policy(
    bytes: &[u8],
    allow_loopback_http: bool,
) -> Result<ReleaseManifest, String> {
    let raw: RawManifest =
        serde_json::from_slice(bytes).map_err(|e| format!("Invalid update manifest: {e}"))?;
    validate_release(&raw, allow_loopback_http)?;
    validate_release_assets(raw, allow_loopback_http)
}

fn validate_release(raw: &RawManifest, allow_loopback_http: bool) -> Result<(), String> {
    if raw.schema != MANIFEST_SCHEMA {
        return Err(format!(
            "Unsupported update manifest schema {}.",
            raw.schema
        ));
    }
    if SemVer::parse(&raw.version).is_none() {
        return Err(format!("Invalid manifest version: {}", raw.version));
    }
    validate_url(&raw.release_notes_url, allow_loopback_http)
}

fn validate_release_assets(
    raw: RawManifest,
    allow_loopback_http: bool,
) -> Result<ReleaseManifest, String> {
    let installer = validate_optional_asset(raw.installer, "exe", allow_loopback_http)?;
    let core_portable = validate_optional_asset(raw.core_portable, "zip", allow_loopback_http)?;
    let visualizer_backdrops =
        validate_optional_asset(raw.packs.visualizer_backdrops, "zip", allow_loopback_http)?;
    if let (Some(portable), Some(pack)) = (&core_portable, &visualizer_backdrops)
        && portable.file.eq_ignore_ascii_case(&pack.file)
    {
        return Err("The portable archive and backdrop pack need different file names.".into());
    }
    Ok(ReleaseManifest {
        schema: raw.schema,
        version: raw.version,
        tag: raw.tag,
        release_notes_url: raw.release_notes_url,
        installer,
        core_portable,
        visualizer_backdrops,
    })
}

fn validate_optional_asset(
    asset: Option<AssetSpec>,
    extension: &str,
    allow_loopback_http: bool,
) -> Result<Option<AssetSpec>, String> {
    let Some(mut spec) = asset else {
        return Ok(None);
    };
    validate_plain_filename(&spec.file)?;
    if !has_extension(&spec.file, extension) {
        return Err(format!(
            "The update file must have a .{extension} extension."
        ));
    }
    if !(1..=MAX_DOWNLOAD_BYTES).contains(&spec.size) {
        return Err("The update file size is outside the permitted range.".into());
    }
    validate_url(&spec.url, allow_loopback_http)?;
    spec.sha256 = normalize_sha256(&spec.sha256)?;
    if let Some(content) = spec.content_sha256.take() {
        spec.content_sha256 = Some(normalize_sha256(&content)?);
    }
    Ok(Some(spec))
}

fn has_extension(name: &str, extension: &str) -> bool {
    Path::new(name)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case(extension))
}

pub(crate) fn validate_plain_filename(name: &str) -> Result<(), String> {
    if name.is_empty()
        || Path::new(name).file_name() != Some(std::ffi::OsStr::new(name))
        || name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|'])
        || name.chars().any(char::is_control)
        || name.ends_with(['.', ' '])
        || crate::safe_path::is_device_name(name)
    {
        return Err(format!("Invalid artifact file name: {name}"));
    }
    Ok(())
}

pub(crate) fn validate_url(url: &str, allow_loopback_http: bool) -> Result<(), String> {
    if url.starts_with("https://github.com/satyrlord/mixjam-techno/releases/") {
        return Ok(());
    }
    if allow_loopback_http
        && let Some(local) = url.strip_prefix("http://127.0.0.1:")
        && let Some((port, _)) = local.split_once('/')
        && port.parse::<u16>().is_ok()
    {
        return Ok(());
    }
    Err("Use a MixJam Techno GitHub Releases URL.".into())
}

fn normalize_sha256(raw: &str) -> Result<String, String> {
    let hex = raw.trim().to_ascii_lowercase();
    if hex.len() != 64 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Invalid SHA-256 checksum in release manifest.".into());
    }
    Ok(hex)
}

/// Recorded state of the Visualizer backdrop pack installed in user data.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledPackState {
    pub version: String,
    pub sha256: String,
    #[serde(default)]
    pub content_sha256: Option<String>,
}

impl InstalledPackState {
    /// Whether `remote` has newer backdrop content than this installed pack.
    pub fn needs_update(&self, remote: &AssetSpec) -> bool {
        match (&self.content_sha256, &remote.content_sha256) {
            (Some(local), Some(expected)) => !local.eq_ignore_ascii_case(expected),
            _ => !self.sha256.eq_ignore_ascii_case(&remote.sha256),
        }
    }
}

pub(crate) fn user_visualizer_dir(data_root: &Path) -> PathBuf {
    data_root.join("assets").join("visualizer")
}

#[derive(Serialize, Deserialize)]
pub(super) struct PackInventory {
    #[serde(flatten)]
    state: InstalledPackState,
    pub files: Vec<String>,
}

pub(super) fn is_backdrop_name(name: &str) -> bool {
    has_extension(name, "png") && validate_plain_filename(name).is_ok()
}

pub(crate) fn load_pack_state(data_root: &Path) -> Option<InstalledPackState> {
    load_pack_inventory(data_root).map(|inventory| inventory.state)
}

pub(super) fn load_pack_inventory(data_root: &Path) -> Option<PackInventory> {
    let path = user_visualizer_dir(data_root).join(PACK_STATE_FILE);
    let file = fs::File::open(path).ok()?;
    let mut bytes = Vec::new();
    file.take(MAX_PACK_STATE_BYTES + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 > MAX_PACK_STATE_BYTES {
        return None;
    }
    let inventory: PackInventory = serde_json::from_slice(&bytes).ok()?;
    // Validate the editable inventory before using any leaf as a removal target.
    if inventory.files.is_empty() || !inventory.files.iter().all(|name| is_backdrop_name(name)) {
        return None;
    }
    Some(inventory)
}

#[cfg(any(feature = "covers", test))]
pub(super) fn pack_state_bytes(
    state: &InstalledPackState,
    files: Vec<String>,
) -> Result<Vec<u8>, String> {
    let inventory = PackInventory {
        state: state.clone(),
        files,
    };
    let bytes = serde_json::to_vec_pretty(&inventory).map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_PACK_STATE_BYTES {
        return Err("The backdrop file list exceeds the size limit.".into());
    }
    Ok(bytes)
}

pub(crate) fn has_user_backdrop_pngs(data_root: &Path) -> bool {
    let dir = user_visualizer_dir(data_root);
    load_pack_inventory(data_root)
        .is_some_and(|inventory| inventory.files.iter().any(|name| dir.join(name).is_file()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_SHA: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    #[test]
    fn semver_compares_numerically_not_lexicographically() {
        assert!(is_newer_version("1.9.0", "1.10.0"));
        assert!(is_newer_version("v1.222.0", "1.222.1"));
        assert!(is_newer_version("1.222.0", "2.0.0"));
        assert!(!is_newer_version("1.222.0", "1.222.0"));
        assert!(!is_newer_version("1.223.0", "1.222.9"));
        assert!(!is_newer_version("1.222.0", "bad"));
    }

    #[test]
    fn update_packages_are_specific_to_the_installation_type() {
        let package = |name: &str| {
            serde_json::json!({
                "file": name,
                "url": format!("https://github.com/satyrlord/mixjam-techno/releases/download/v1.223.0/{name}"),
                "size": 1,
                "sha256": SAMPLE_SHA
            })
        };
        let mut json = serde_json::json!({
            "schema": 1,
            "version": "1.223.0",
            "tag": "v1.223.0",
            "release_notes_url": "https://github.com/satyrlord/mixjam-techno/releases/tag/v1.223.0",
            "installer": package("setup.exe"),
        });
        let read = |value: &serde_json::Value| parse_manifest(&serde_json::to_vec(value).unwrap());
        assert!(
            read(&json)
                .unwrap()
                .update_asset(InstallKind::Portable)
                .is_none()
        );
        json["installer"] = serde_json::Value::Null;
        json["core_portable"] = package("portable.zip");
        assert!(
            read(&json)
                .unwrap()
                .update_asset(InstallKind::Installed)
                .is_none()
        );
        json["packs"] = serde_json::json!({"visualizer_backdrops": package("Portable.zip")});
        assert!(read(&json).is_err());
        json["packs"] = serde_json::json!({});
        for bad in [
            "setup.exe",
            "CON.zip",
            "p.zip.",
            "p.zip ",
            "NUL .zip",
            "bad?.zip",
        ] {
            json["core_portable"] = package(bad);
            assert!(read(&json).is_err(), "{bad}");
        }
        json["core_portable"] = package("portable.zip");
        for size in [0, MAX_DOWNLOAD_BYTES + 1] {
            json["core_portable"]["size"] = size.into();
            assert!(read(&json).is_err(), "{size}");
        }
        json["core_portable"] = package("portable.zip");
        json["core_portable"]["url"] = "https://example.com/portable.zip".into();
        assert!(read(&json).is_err());
    }

    #[test]
    fn parse_manifest_validates_schema_urls_filenames_and_hashes() {
        let json = serde_json::json!({
            "schema": 1,
            "version": "1.223.0",
            "tag": "v1.223.0",
            "release_notes_url": "https://github.com/satyrlord/mixjam-techno/releases/tag/v1.223.0",
            "installer": {
                "file": "mixjam-techno-v1.223.0-windows-x64-setup.exe",
                "url": "https://github.com/satyrlord/mixjam-techno/releases/download/v1.223.0/setup.exe",
                "size": 12345,
                "sha256": SAMPLE_SHA
            },
            "core_portable": {
                "file": "mixjam-techno-v1.223.0-windows-x64-portable.zip",
                "url": "https://github.com/satyrlord/mixjam-techno/releases/download/v1.223.0/portable.zip",
                "size": 12345,
                "sha256": SAMPLE_SHA
            },
            "packs": {
                "visualizer_backdrops": {
                    "file": "mixjam-techno-visualizer-backdrops-v1.223.0.zip",
                    "url": "https://github.com/satyrlord/mixjam-techno/releases/download/v1.223.0/vis.zip",
                    "size": 850_000_000_u64,
                    "sha256": SAMPLE_SHA,
                    "content_sha256": SAMPLE_SHA
                }
            }
        });
        let manifest = parse_manifest(&serde_json::to_vec(&json).unwrap()).unwrap();
        assert_eq!(manifest.version, "1.223.0");
        assert!(manifest.update_asset(InstallKind::Installed).is_some());
        assert_eq!(
            manifest.update_asset(InstallKind::Portable).unwrap().file,
            "mixjam-techno-v1.223.0-windows-x64-portable.zip"
        );

        // Reject HTTP URLs, path traversal filenames, and short hashes.
        let mut bad_url = json.clone();
        bad_url["installer"]["url"] = serde_json::json!("http://example.com/setup.exe");
        assert!(parse_manifest(&serde_json::to_vec(&bad_url).unwrap()).is_err());

        let mut bad_file = json.clone();
        bad_file["installer"]["file"] = serde_json::json!("..\\evil.exe");
        assert!(parse_manifest(&serde_json::to_vec(&bad_file).unwrap()).is_err());

        let mut bad_hash = json;
        bad_hash["installer"]["sha256"] = serde_json::json!("1234");
        assert!(parse_manifest(&serde_json::to_vec(&bad_hash).unwrap()).is_err());
    }

    #[test]
    fn install_kind_detects_inno_uninstaller() {
        let dir = crate::test_folder::TestFolder::new("mixjam-install-kind");
        assert_eq!(detect_install_kind_in(&dir), InstallKind::Portable);
        fs::write(dir.join("unins000.exe"), b"").unwrap();
        assert_eq!(detect_install_kind_in(&dir), InstallKind::Installed);
    }

    #[test]
    fn pack_state_round_trips_and_detects_content_updates() {
        let dir = crate::test_folder::TestFolder::new("mixjam-pack-state");
        assert_eq!(load_pack_state(&dir), None);
        let state = InstalledPackState {
            version: "1.222.0".into(),
            sha256: SAMPLE_SHA.into(),
            content_sha256: Some(SAMPLE_SHA.into()),
        };
        let vis = user_visualizer_dir(&dir);
        fs::create_dir_all(&vis).unwrap();
        let bytes = pack_state_bytes(&state, vec!["aurora.png".into()]).unwrap();
        fs::write(vis.join(PACK_STATE_FILE), bytes).unwrap();
        assert_eq!(load_pack_state(&dir).as_ref(), Some(&state));

        let same = AssetSpec {
            file: "vis.zip".into(),
            url: "https://example.com/vis.zip".into(),
            size: 10,
            sha256: "f".repeat(64),
            content_sha256: Some(SAMPLE_SHA.into()),
        };
        assert!(!state.needs_update(&same));

        let changed = AssetSpec {
            content_sha256: Some("a".repeat(64)),
            ..same
        };
        assert!(state.needs_update(&changed));
    }
}
