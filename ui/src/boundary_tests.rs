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

#[derive(Debug, PartialEq, Eq)]
enum Token {
    Ident(String),
    ColonColon,
    Other,
}

/// Tokenizes Rust source outside comments and string/raw-string literals so
/// multi-line paths, extra whitespace, crate aliases, and `"http://..."`
/// strings cannot hide a direct backend import.
fn code_tokens(source: &str) -> Vec<Token> {
    let bytes = source.as_bytes();
    let mut i = 0;
    let mut tokens = Vec::new();
    while i < bytes.len() {
        if bytes[i..].starts_with(b"//") {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
        } else if bytes[i..].starts_with(b"/*") {
            i += 2;
            let mut depth = 1usize;
            while i < bytes.len() && depth > 0 {
                if bytes[i..].starts_with(b"/*") {
                    depth += 1;
                    i += 2;
                } else if bytes[i..].starts_with(b"*/") {
                    depth -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
        } else if let Some(end) = skip_raw_string(bytes, i) {
            tokens.push(Token::Other);
            i = end;
        } else if bytes[i] == b'"' {
            i += 1;
            while i < bytes.len() {
                if bytes[i] == b'\\' {
                    i = (i + 2).min(bytes.len());
                } else if bytes[i] == b'"' {
                    i += 1;
                    break;
                } else {
                    i += 1;
                }
            }
            tokens.push(Token::Other);
        } else if bytes[i].is_ascii_whitespace() {
            i += 1;
        } else if bytes[i..].starts_with(b"::") {
            tokens.push(Token::ColonColon);
            i += 2;
        } else if is_ident_start(bytes[i]) {
            let start = i;
            i += 1;
            while i < bytes.len() && is_ident_continue(bytes[i]) {
                i += 1;
            }
            let ident = &source[start..i];
            tokens.push(Token::Ident(
                ident.strip_prefix("r#").unwrap_or(ident).to_owned(),
            ));
        } else {
            tokens.push(Token::Other);
            i += 1;
        }
    }
    tokens
}

fn is_ident_start(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'_'
}

fn is_ident_continue(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'#'
}

fn skip_raw_string(bytes: &[u8], start: usize) -> Option<usize> {
    let mut i = start;
    if bytes.get(i) == Some(&b'b') {
        i += 1;
    }
    if bytes.get(i) != Some(&b'r') {
        return None;
    }
    i += 1;
    let mut hashes = 0usize;
    while bytes.get(i) == Some(&b'#') {
        hashes += 1;
        i += 1;
    }
    if bytes.get(i) != Some(&b'"') {
        return None;
    }
    i += 1;
    while i < bytes.len() {
        if bytes[i] == b'"'
            && bytes
                .get(i + 1..i + 1 + hashes)
                .is_some_and(|tail| tail.iter().all(|b| *b == b'#'))
        {
            return Some(i + 1 + hashes);
        }
        i += 1;
    }
    Some(bytes.len())
}

fn check_backend_paths(name: &str, source: &str) -> Result<(), String> {
    let tokens = code_tokens(source);
    for idx in 0..tokens.len() {
        if matches!(
            (&tokens[idx], tokens.get(idx + 1)),
            (Token::Ident(a), Some(Token::Ident(b))) if a == "extern" && b == "crate"
        ) {
            return Err(format!("{name} uses extern crate"));
        }
        let Token::Ident(ident) = &tokens[idx] else {
            continue;
        };
        if ident != "mixjam_techno" {
            continue;
        }
        // Reject `use mixjam_techno as ...` or bare `use mixjam_techno;`.
        if matches!(tokens.get(idx + 1), Some(Token::Ident(next)) if next == "as") {
            return Err(format!("{name} renames the backend crate"));
        }
        match (tokens.get(idx + 1), tokens.get(idx + 2)) {
            (Some(Token::ColonColon), Some(Token::Ident(seg))) if seg == "application" => {}
            _ => {
                return Err(format!(
                    "{name} reaches a backend implementation directly instead of mixjam_techno::application"
                ));
            }
        }
    }
    Ok(())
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
        if let Err(reason) = check_backend_paths(name, source) {
            panic!("{reason}");
        }
    }
}

#[test]
fn backend_path_scanner_catches_multiline_aliases_and_url_strings() {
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
