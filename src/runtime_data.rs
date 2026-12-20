//! Runtime data folders that ship beside the executable or download into the
//! user data folder and are read at run time, not compiled in. A folder lives
//! under `assets/` at the application root (the repository root for a build,
//! or the installation folder) or under `<data_root>/assets/`.
use std::path::{Path, PathBuf};

/// How many folders above the executable's own folder are searched. A build
/// runs from `target/release` or `target/debug/deps`, and a test binary of
/// Cargo's build-dir layout from `target/debug/build/<package>/<hash>/out`,
/// six folders below the repository root; an installation keeps the
/// executable in its root.
const SEARCH_DEPTH: usize = 6;

/// The runtime data folder `assets/<name>` of this application, if one exists.
pub fn find(name: &str) -> Option<PathBuf> {
    let data = crate::project_io::data_root();
    let executable = std::env::current_exe().ok();
    let start = executable.as_deref().and_then(Path::parent);
    find_in(start, &data, name)
}

/// The runtime file `assets/<folder>/<file>` beside the application or in the
/// user data folder, if one exists. Searching both allows core metadata files
/// to live beside the executable while downloaded packs live in user data.
pub fn find_file(folder: &str, file: &str) -> Option<PathBuf> {
    let data = crate::project_io::data_root();
    let executable = std::env::current_exe().ok();
    let start = executable.as_deref().and_then(Path::parent);
    find_file_in(start, &data, folder, file)
}

fn find_in(start: Option<&Path>, data_root: &Path, name: &str) -> Option<PathBuf> {
    start
        .and_then(|dir| find_from(dir, name))
        .or_else(|| Some(data_root.join("assets").join(name)).filter(|dir| dir.is_dir()))
}

fn find_file_in(
    start: Option<&Path>,
    data_root: &Path,
    folder: &str,
    file: &str,
) -> Option<PathBuf> {
    start
        .and_then(|dir| find_file_from(dir, folder, file))
        .or_else(|| {
            Some(data_root.join("assets").join(folder).join(file)).filter(|path| path.is_file())
        })
}

/// The nearest `assets/<name>` folder in `start` or the folders above it.
pub fn find_from(start: &Path, name: &str) -> Option<PathBuf> {
    start
        .ancestors()
        .take(SEARCH_DEPTH + 1)
        .map(|folder| folder.join("assets").join(name))
        .find(|folder| folder.is_dir())
}

/// The nearest `assets/<folder>/<file>` file in `start` or the folders above it.
fn find_file_from(start: &Path, folder: &str, file: &str) -> Option<PathBuf> {
    start
        .ancestors()
        .take(SEARCH_DEPTH + 1)
        .map(|dir| dir.join("assets").join(folder).join(file))
        .find(|path| path.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> crate::test_folder::TestFolder {
        crate::test_folder::TestFolder::new(&format!("mixjam-runtime-data-{name}"))
    }

    #[test]
    fn a_build_finds_the_repository_folder_and_an_installation_its_own() {
        let root = fixture("layouts");
        let deps = root.join("target").join("debug").join("deps");
        std::fs::create_dir_all(&deps).unwrap();
        assert_eq!(find_from(&deps, "album-review"), None);
        std::fs::create_dir_all(root.join("assets").join("album-review")).unwrap();
        assert_eq!(
            find_from(&deps, "album-review"),
            Some(root.join("assets").join("album-review"))
        );
        assert_eq!(
            find_from(&root, "album-review"),
            Some(root.join("assets").join("album-review"))
        );
        let build_dir = [
            "target",
            "debug",
            "build",
            "mixjam-techno",
            "0123abcd",
            "out",
        ]
        .iter()
        .fold(root.clone(), |path, part| path.join(part));
        std::fs::create_dir_all(&build_dir).unwrap();
        assert_eq!(
            find_from(&build_dir, "album-review"),
            Some(root.join("assets").join("album-review"))
        );
        // A file of that name is not a folder.
        std::fs::write(root.join("assets").join("catalogs"), b"").unwrap();
        assert_eq!(find_from(&deps, "catalogs"), None);
    }

    #[test]
    fn the_search_stops_a_few_folders_above_the_executable() {
        let root = fixture("depth");
        std::fs::create_dir_all(root.join("assets").join("album-review")).unwrap();
        let deep = ["a", "b", "c", "d", "e", "f", "g"]
            .iter()
            .fold(root.clone(), |path, part| path.join(part));
        std::fs::create_dir_all(&deep).unwrap();
        assert_eq!(find_from(&deep, "album-review"), None);
        assert!(find_from(deep.parent().unwrap(), "album-review").is_some());
    }

    #[test]
    fn find_file_falls_back_to_user_data_when_install_folder_only_has_metadata() {
        let install = fixture("install-split");
        let data = fixture("data-split");
        std::fs::create_dir_all(install.join("assets").join("visualizer")).unwrap();
        std::fs::write(
            install
                .join("assets")
                .join("visualizer")
                .join("scene-tags.json"),
            b"{}",
        )
        .unwrap();
        std::fs::create_dir_all(data.join("assets").join("visualizer")).unwrap();
        std::fs::write(
            data.join("assets").join("visualizer").join("aurora.png"),
            b"png",
        )
        .unwrap();

        assert_eq!(
            find_file_in(Some(&install), &data, "visualizer", "scene-tags.json"),
            Some(
                install
                    .join("assets")
                    .join("visualizer")
                    .join("scene-tags.json")
            )
        );
        assert_eq!(
            find_file_in(Some(&install), &data, "visualizer", "aurora.png"),
            Some(data.join("assets").join("visualizer").join("aurora.png"))
        );
        assert_eq!(
            find_file_in(Some(&install), &data, "visualizer", "missing.png"),
            None
        );
    }

    #[test]
    fn this_build_finds_the_album_reviews_of_its_repository() {
        let found = find("album-review").expect("The repository ships its reviews.");
        assert!(found.join("vangelis-voices.json").is_file());
    }
}
