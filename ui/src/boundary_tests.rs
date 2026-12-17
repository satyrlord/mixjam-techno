//! The frontend source reaches the backend only through the application boundary.

fn is_exempt_test_entry(path: &std::path::Path, name: &str) -> bool {
    if path.is_dir() {
        return name == "tests" || name.ends_with("_tests") || name == "bench" || name == "benches";
    }
    name == "tests.rs"
        || name.ends_with("_tests.rs")
        || name == "bench.rs"
        || name.ends_with("_bench.rs")
}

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
            if is_exempt_test_entry(&path, &name) {
                continue;
            }
            if path.is_dir() {
                folders.push(path);
            } else if path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("rs"))
            {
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

/// A token boundary must survive comments, literals, raw identifiers, and
/// nested groups. Keep delimiters so a method call differs from a field.
fn code_tokens(stream: proc_macro2::TokenStream, tokens: &mut Vec<String>) {
    use proc_macro2::{Delimiter, TokenTree};
    for token in stream {
        match token {
            TokenTree::Group(group) => {
                let (open, close) = match group.delimiter() {
                    Delimiter::Brace => ("{", "}"),
                    Delimiter::Parenthesis => ("(", ")"),
                    Delimiter::Bracket => ("[", "]"),
                    Delimiter::None => ("", ""),
                };
                tokens.push(open.into());
                code_tokens(group.stream(), tokens);
                tokens.push(close.into());
            }
            TokenTree::Literal(_) => tokens.push(String::new()),
            TokenTree::Ident(ident) => {
                tokens.push(ident.to_string().trim_start_matches("r#").into())
            }
            TokenTree::Punct(punct) => tokens.push(punct.as_char().to_string()),
        }
    }
}

fn check_backend_paths(name: &str, source: &str) -> Result<(), String> {
    let stream = source.parse().map_err(|error| format!("{name}: {error}"))?;
    let mut tokens = Vec::new();
    code_tokens(stream, &mut tokens);
    let tokens: Vec<_> = tokens.iter().map(String::as_str).collect();
    for index in 0..tokens.len() {
        let tail = &tokens[index..];
        match tail {
            ["extern", "crate", ..] => return Err(format!("{name} uses extern crate")),
            ["mixjam_techno", ":", ":", "application", ..] => {}
            ["mixjam_techno", ..] => {
                return Err(format!(
                    "{name} must reach the backend through mixjam_techno::application"
                ));
            }
            ["application", ":", ":", "workspace", ..] | ["workspace", ":", ":", ..]
                if name != "main.rs" =>
            {
                return Err(format!(
                    "{name} cannot use application::workspace outside main.rs"
                ));
            }
            ["use", ..]
                if name != "main.rs"
                    && tail
                        .iter()
                        .take_while(|&&part| part != ";")
                        .any(|&part| part == "workspace") =>
            {
                return Err(format!(
                    "{name} cannot import application::workspace outside main.rs"
                ));
            }
            _ if name == "capture.rs" => {}
            // The executable prints command results as JSON. It must still
            // use the application API for file access and project operations.
            ["serde_json", ":", ":", "json", "!", ..] if name == "main.rs" => {}
            [".", "editor", ..]
            | [".", "transact", "(", ..]
            | [
                "." | ":",
                "metadata" | "symlink_metadata" | "read_dir" | "read_link" | "canonicalize",
                "(",
                ..,
            ]
            | ["serde_json", ..]
            | ["render_project" | "read_pcm", "(", ..]
            | ["Recorder" | "Player" | "fs", ":", ":", ..]
            | ["std", ":", ":", "fs", ..] => {
                return Err(format!(
                    "{name} bypasses the application boundary at {}",
                    tail[0]
                ));
            }
            ["use", ..]
                if tail
                    .iter()
                    .take_while(|&&part| part != ";")
                    .any(|&part| part == "fs") =>
            {
                return Err(format!("{name} imports file-system operations"));
            }
            _ => {}
        }
    }
    Ok(())
}

#[test]
fn frontend_source_can_only_reach_the_application_boundary() {
    // Every frontend file is checked, including files that later splits add.
    // Test modules are exempt: they drive the backend to set up fixtures.
    let frontend = frontend_sources();
    assert!(frontend.iter().any(|(name, _)| name == "main.rs"));
    assert!(frontend.len() > 60, "{} frontend files", frontend.len());
    for (name, source) in &frontend {
        if let Err(reason) = check_backend_paths(name, source) {
            panic!("{reason}");
        }
    }
}

#[test]
fn backend_path_scanner_catches_multiline_aliases_and_url_strings() {
    assert!(
        check_backend_paths("bad.rs", r#"let quote = '"'; use mixjam_techno::engine;"#).is_err()
    );
    assert!(check_backend_paths("bad.rs", "use r#mixjam_techno::audio;").is_err());
    assert!(check_backend_paths("ok.rs", "use mixjam_techno::application::Session;").is_ok());
    assert!(
        check_backend_paths(
            "ok.rs",
            "// mixjam_techno::engine\nlet s = \"mixjam_techno::fx\";"
        )
        .is_ok()
    );
    assert!(check_backend_paths("bad.rs", "use mixjam_techno\n::engine::Project;").is_err());
    assert!(check_backend_paths("bad.rs", "use mixjam_techno  as  backend;").is_err());
    assert!(check_backend_paths("bad.rs", "extern  crate  mixjam_techno;").is_err());
    assert!(
        check_backend_paths(
            "bad.rs",
            "let url = \"http://127.0.0.1\"; let _ = mixjam_techno::engine::TRACK_COUNT;"
        )
        .is_err()
    );
}

#[test]
fn file_access_and_mutation_checks_use_code_tokens() {
    for source in [
        "use std :: fs;",
        "use std::{path::Path, fs as files};",
        "std /* gap */ ::fs::read(path);",
        "project . transact (update);",
        "sample. read_pcm (id);",
        "path.symlink_metadata();",
        "folder.read_dir();",
        "use serde_json as json;",
    ] {
        assert!(check_backend_paths("view.rs", source).is_err(), "{source}");
    }
    assert!(check_backend_paths("capture.rs", "use std::fs;").is_ok());
    assert!(check_backend_paths("capture.rs", "use mixjam_techno::engine;").is_err());
    assert!(check_backend_paths("ok.rs", r#"let s = "std::fs::read"; // .editor"#).is_ok());
}

#[test]
fn executable_can_format_reports_but_cannot_open_projects_directly() {
    let report = "let output = serde_json::json!({ \"clips\": count });";
    assert!(check_backend_paths("main.rs", report).is_ok());
    assert!(check_backend_paths("view.rs", report).is_err());
    assert!(check_backend_paths("main.rs", "use mixjam_techno::application::workspace;").is_ok());
    assert!(check_backend_paths("view.rs", "fn workspace() { let _ = Page::Workspace; }").is_ok());
    for source in [
        "use mixjam_techno::application::workspace::Workspace;",
        "use mixjam_techno::application::{Session, workspace};",
        "let _ = mixjam_techno::application::workspace::Startup::Headless;",
    ] {
        assert!(check_backend_paths("view.rs", source).is_err(), "{source}");
        assert!(
            check_backend_paths("capture.rs", source).is_err(),
            "{source}"
        );
    }
    for source in [
        "use mixjam_techno::project_io;",
        "use mixjam_techno::engine::Project;",
        "use mixjam_techno::library::Library;",
        "let entries = std::fs::read_dir(folder);",
        "let entries = std::path::Path::read_dir(folder);",
        "let song = serde_json::from_slice(bytes);",
    ] {
        assert!(check_backend_paths("main.rs", source).is_err(), "{source}");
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
