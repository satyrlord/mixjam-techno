//! Untrusted-path validation shared by native `.mixjam` songs and `.mix`
//! importers.
//!
//! A song file is not trusted. Network paths (`\\host\share`, `\\?\UNC\...`),
//! device paths (`\\.\...`, `\\?\GLOBALROOT\...`), and reserved Windows device
//! names (`CON`, `PRN`, `AUX`, `NUL`, `COM1`, `LPT1`, ...) are refused before
//! any file access.

use std::path::{Component, Path, PathBuf, Prefix};

/// True when the path starts with a network or device prefix: `\\host\share`,
/// `\\.\device`, or a verbatim path that is not a plain drive.
pub(crate) fn has_unsafe_prefix(path: &Path) -> bool {
    match path.components().next() {
        Some(Component::Prefix(prefix)) => {
            !matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_))
        }
        _ => false,
    }
}

/// True for an ordinary or verbatim network share path (`\\server\share\...`),
/// excluding forward-slash Windows device/verbatim prefixes (`//./...`, `//?/...`).
pub(crate) fn is_network_path(path: &Path) -> bool {
    network_share_parts(path).is_some()
}

fn network_share_parts(path: &Path) -> Option<(&std::ffi::OsStr, &std::ffi::OsStr)> {
    let Component::Prefix(prefix) = path.components().next()? else {
        return None;
    };
    match prefix.kind() {
        Prefix::UNC(server, share) | Prefix::VerbatimUNC(server, share) => {
            valid_unc_names(server, share)
        }
        _ => None,
    }
}

fn valid_unc_names<'a>(
    server: &'a std::ffi::OsStr,
    share: &'a std::ffi::OsStr,
) -> Option<(&'a std::ffi::OsStr, &'a std::ffi::OsStr)> {
    let valid_server = !server.is_empty() && server != "." && server != "?";
    (valid_server && !share.is_empty()).then_some((server, share))
}

fn eq_os_case_insensitive(a: &std::ffi::OsStr, b: &std::ffi::OsStr) -> bool {
    a == b || a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
}

fn plain_normal_tail(path: &Path) -> Option<Vec<&std::ffi::OsStr>> {
    let mut normals = Vec::new();
    for component in path.components() {
        match component {
            Component::Prefix(_) | Component::RootDir => {}
            Component::Normal(part) => normals.push(part),
            Component::CurDir | Component::ParentDir => return None,
        }
    }
    Some(normals)
}

fn same_normal_tail(a: &Path, b: &Path) -> bool {
    let (Some(ta), Some(tb)) = (plain_normal_tail(a), plain_normal_tail(b)) else {
        return false;
    };
    ta.len() == tb.len()
        && ta
            .iter()
            .zip(&tb)
            .all(|(x, y)| eq_os_case_insensitive(x, y))
}

/// True when `a` and `b` name the same network share file without `.` or `..`
/// segments, matching `\\server\share\...` with `\\?\UNC\server\share\...`
/// case-insensitively and without touching the filesystem.
pub(crate) fn same_network_file(a: &Path, b: &Path) -> bool {
    let (Some((sa, sha)), Some((sb, shb))) = (network_share_parts(a), network_share_parts(b))
    else {
        return false;
    };
    eq_os_case_insensitive(sa, sb) && eq_os_case_insensitive(sha, shb) && same_normal_tail(a, b)
}

fn disk_letter(path: &Path) -> Option<u8> {
    match path.components().next()? {
        Component::Prefix(prefix) => match prefix.kind() {
            Prefix::Disk(d) | Prefix::VerbatimDisk(d) if path.has_root() => {
                Some(d.to_ascii_uppercase())
            }
            _ => None,
        },
        _ => None,
    }
}

/// True when `known` (typically canonical) and `candidate` refer to the same
/// path in memory, handling Windows `\\?\` / `\\?\UNC\` prefixes and letter case.
pub(crate) fn same_known_path(known: &Path, candidate: &Path) -> bool {
    if known == candidate {
        return true;
    }
    if !cfg!(windows) {
        return false;
    }
    if same_network_file(known, candidate) {
        return true;
    }
    let (Some(da), Some(db)) = (disk_letter(known), disk_letter(candidate)) else {
        return false;
    };
    da == db && same_normal_tail(known, candidate)
}

/// True when `name` is a reserved Windows device name, such as `NUL`, `CON`,
/// or `COM1`. An extension, a stream name, or trailing spaces do not change
/// that. Some Windows versions open the device for such a name in any folder.
pub(crate) fn is_device_name(name: &str) -> bool {
    let stem = name.split(['.', ':']).next().unwrap_or(name);
    let stem = stem.trim_end_matches(' ').to_ascii_uppercase();
    let port = |prefix: &str| {
        let mut rest = stem.strip_prefix(prefix).unwrap_or_default().chars();
        matches!(
            (rest.next(), rest.next()),
            (Some(digit), None) if digit.is_ascii_digit() || "\u{b9}\u{b2}\u{b3}".contains(digit)
        )
    };
    matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || port("COM")
        || port("LPT")
}

/// True when any component of the path is a reserved device name. Trailing
/// `..` segments or subfolder names must not hide a device component before
/// Windows normalizes the path.
pub(crate) fn names_device(path: &Path) -> bool {
    path.components().any(|part| match part {
        Component::Normal(name) => name.to_str().is_some_and(is_device_name),
        _ => false,
    })
}

/// True when `path` has no network/device prefix and no reserved device name
/// component, so touching the filesystem with it cannot contact a network host
/// or open a Windows device.
pub(crate) fn is_safe_local_path(path: &Path) -> bool {
    !has_unsafe_prefix(path) && !names_device(path)
}

/// Turn the saved text of an import path into a path. An absolute path must
/// be a plain drive path. A relative path is joined to the project folder
/// that `base` returns. The joined path must also stay on a drive. Other
/// forms and device names fail with `drive_error` before any file is opened.
pub(crate) fn saved_path(
    text: &str,
    base: impl FnOnce() -> Result<PathBuf, String>,
    drive_error: &str,
) -> Result<PathBuf, String> {
    let path = PathBuf::from(text.replace('\\', "/"));
    if names_device(&path) {
        return Err(drive_error.into());
    }
    if path.is_absolute() {
        if has_unsafe_prefix(&path) {
            return Err(drive_error.into());
        }
        return Ok(path);
    }
    if path.has_root()
        || path
            .components()
            .any(|part| matches!(part, Component::Prefix(_)))
    {
        return Err(drive_error.into());
    }
    let path = base()?.join(path);
    if has_unsafe_prefix(&path) {
        return Err(drive_error.into());
    }
    Ok(path)
}

/// Resolve a saved absolute drive path without probing the file system.
pub(crate) fn saved_drive_path(text: &str) -> Option<PathBuf> {
    saved_path(text, || Err(String::new()), "").ok()
}

/// The file at a saved absolute drive path, if one is there.
pub(crate) fn saved_drive_file(text: &str) -> Option<PathBuf> {
    saved_drive_path(text).filter(|path| path.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    const DRIVE_ERROR: &str = "drive path needed";

    #[expect(
        clippy::unnecessary_wraps,
        reason = "matches saved_path base callback signature"
    )]
    fn base() -> Result<PathBuf, String> {
        Ok(PathBuf::from("C:/songs"))
    }

    fn unreachable_base() -> Result<PathBuf, String> {
        panic!("An absolute path must not read the project folder.");
    }

    #[test]
    fn accepts_plain_drive_and_relative_paths() {
        for text in [r"C:\music\a.wav", "D:/music/a.wav"] {
            assert_eq!(
                saved_path(text, unreachable_base, DRIVE_ERROR).unwrap(),
                PathBuf::from(text.replace('\\', "/"))
            );
        }
        assert_eq!(
            saved_path(r"drums\a.wav", base, DRIVE_ERROR).unwrap(),
            PathBuf::from("C:/songs/drums/a.wav")
        );
    }

    #[cfg(windows)]
    #[test]
    fn rejects_network_device_and_verbatim_prefixes() {
        for text in [
            r"\\attacker\share\a.wav",
            "//attacker/share/a.wav",
            r"\\.\pipe\a.wav",
            r"\\.\C:\a.wav",
            r"\\?\UNC\attacker\share\a.wav",
            r"\\?\GLOBALROOT\Device\a.wav",
            r"\\?\C:\a.wav",
            r"\\?\Volume{01234567-89ab-cdef-0123-456789abcdef}\a.wav",
        ] {
            assert_eq!(
                saved_path(text, base, DRIVE_ERROR),
                Err(DRIVE_ERROR.to_owned()),
                "{text}"
            );
        }
    }

    #[test]
    fn rejects_a_device_name_in_any_folder() {
        for text in [
            r"C:\music\COM1",
            "C:/music/con.wav",
            "nul",
            r"drums\Lpt9.wav",
            "aux .wav",
            "prn:stream",
            "CONOUT$",
            "com\u{b2}.wav",
            r"C:\music\CON\x\..",
            r"C:\music\COM1\a\..",
            r"nul\x\..",
            r"C:\music\CON\a.wav",
        ] {
            assert_eq!(
                saved_path(text, base, DRIVE_ERROR),
                Err(DRIVE_ERROR.to_owned()),
                "{text}"
            );
            assert!(!is_safe_local_path(Path::new(text)), "{text}");
        }
        // A name that only starts like a device name is a file.
        for text in ["console.wav", "com10.wav", "nulls/a.wav", "com.wav"] {
            assert!(saved_path(text, base, DRIVE_ERROR).is_ok(), "{text}");
            assert!(is_safe_local_path(Path::new(text)), "{text}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn rejects_rooted_and_drive_relative_paths() {
        for text in [r"\a.wav", "/a.wav", r"C:a.wav"] {
            assert_eq!(
                saved_path(text, base, DRIVE_ERROR),
                Err(DRIVE_ERROR.to_owned()),
                "{text}"
            );
        }
    }

    #[cfg(windows)]
    #[test]
    fn relative_paths_cannot_inherit_a_network_or_device_prefix() {
        for base in [r"\\server\share\songs", r"\\.\C:\songs"] {
            assert_eq!(
                saved_path("drums/a.wav", || Ok(PathBuf::from(base)), DRIVE_ERROR),
                Err(DRIVE_ERROR.to_owned()),
                "{base}"
            );
        }
        assert_eq!(
            saved_path(
                "D:/music/a.wav",
                || Ok(PathBuf::from(r"\\server\share\songs")),
                DRIVE_ERROR,
            )
            .unwrap(),
            PathBuf::from("D:/music/a.wav")
        );
    }

    #[cfg(windows)]
    #[test]
    fn prefix_rule_accepts_only_disk_and_verbatim_disk() {
        for (text, accepted) in [
            (r"C:\a.wav", true),
            (r"\\?\C:\a.wav", true),
            (r"\\host\share\a.wav", false),
            (r"\\.\C:\a.wav", false),
            (r"\\?\UNC\host\share\a.wav", false),
            (r"\\?\pipe\a.wav", false),
            (r"relative\a.wav", true),
        ] {
            assert_eq!(!has_unsafe_prefix(Path::new(text)), accepted, "{text}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn network_matching_bridges_unc_forms_and_rejects_forward_slash_devices_and_dotdot() {
        assert!(!is_network_path(Path::new("//./pipe/foo.wav")));
        assert!(!is_network_path(Path::new(
            "//?/GLOBALROOT/Device/HarddiskVolume1/a.wav"
        )));
        let canonical = Path::new(r"\\?\UNC\192.0.2.1\Share\Drums\Kick.wav");
        assert!(same_network_file(
            canonical,
            Path::new(r"\\192.0.2.1\share\drums\kick.wav")
        ));
        assert!(same_network_file(
            canonical,
            Path::new("//192.0.2.1/SHARE/drums/KICK.WAV")
        ));
        assert!(!same_network_file(
            canonical,
            Path::new(r"\\192.0.2.1\share\drums\..\drums\kick.wav")
        ));
        assert!(same_known_path(
            Path::new(r"\\?\C:\Samples\Kick.wav"),
            Path::new("c:/samples/kick.wav")
        ));
        assert!(same_known_path(
            canonical,
            Path::new(r"\\192.0.2.1\share\drums\kick.wav")
        ));
    }
}
