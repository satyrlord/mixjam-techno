//! The frontend source reaches the backend only through the application boundary.

/// Every frontend source file of this crate except tests and benchmarks, as
/// (path below `src/`, text).
fn frontend_sources() -> Vec<(String, String)> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut frontend = Vec::new();
    let mut folders = vec![root.clone()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            if name.contains("tests") || name.contains("bench") {
                continue;
            }
            if path.is_dir() {
                folders.push(path);
            } else if name.ends_with(".rs") {
                frontend.push(path);
            }
        }
    }
    frontend
        .into_iter()
        .map(|path| {
            let name = path
                .strip_prefix(&root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            (name, std::fs::read_to_string(&path).unwrap())
        })
        .collect()
}

#[test]
fn frontend_source_can_only_reach_the_application_boundary() {
    // Every frontend file is checked, including files that later splits add.
    // Test modules are exempt: they drive the backend to set up fixtures.
    // `main.rs` is the composition root: it wires the backend services, the
    // agent server, and the window, so it may name backend modules.
    let frontend: Vec<_> = frontend_sources()
        .into_iter()
        .filter(|(name, _)| name != "main.rs")
        .collect();
    assert!(frontend.len() > 60, "{} frontend files", frontend.len());
    // Screen capture writes its image file itself, so it is exempt from
    // the I/O patterns but not from the backend path check below.
    for (name, source) in frontend.iter().filter(|(name, _)| name != "capture.rs") {
        for forbidden in [
            ".editor",
            ".transact(",
            "std::fs::",
            "serde_json::",
            "render_project(",
            "read_pcm(",
            "Recorder::",
            "Player::",
        ] {
            assert!(
                !source.contains(forbidden),
                "{name} bypasses the application boundary through {forbidden}"
            );
        }
    }
    // Every backend path, in an import or inline, must go through the
    // application API. An alias of the backend crate would hide the path.
    for (name, source) in &frontend {
        assert!(
            !source.contains("mixjam_techno as") && !source.contains("extern crate"),
            "{name} renames the backend crate"
        );
        for line in source.lines() {
            assert_eq!(
                line.matches("mixjam_techno::").count(),
                line.matches("mixjam_techno::application::").count(),
                "{name} reaches a backend implementation directly: {line}"
            );
        }
    }
}

#[test]
fn the_backend_package_has_no_gui_dependency() {
    // The backend builds and tests without the frontend, so a frontend
    // change cannot break a backend build.
    let backend = include_str!("../../Cargo.toml");
    let dependencies = backend
        .split("\n[")
        .filter(|table| table.contains("dependencies]"))
        .collect::<Vec<_>>()
        .join("\n");
    for gui in ["eframe", "egui", "rfd", "mixjam-ui"] {
        assert!(
            !dependencies.contains(gui),
            "The backend package depends on {gui}"
        );
    }
}
