//! Embed the application icon, Windows manifest, and version metadata in the
//! executable. The workspace `Cargo.toml` gives the static version number.
use std::{env, fs, path::PathBuf};

fn render_resource_script() -> PathBuf {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let assets_app = manifest_dir
        .parent()
        .expect("workspace root")
        .join("assets")
        .join("app");
    let template =
        fs::read_to_string(assets_app.join("icon.rc")).expect("Cannot read assets/app/icon.rc.");
    let assets_path = assets_app.to_string_lossy().replace('\\', "/");
    let major = env::var("CARGO_PKG_VERSION_MAJOR").expect("CARGO_PKG_VERSION_MAJOR");
    let minor = env::var("CARGO_PKG_VERSION_MINOR").expect("CARGO_PKG_VERSION_MINOR");
    let patch = env::var("CARGO_PKG_VERSION_PATCH").expect("CARGO_PKG_VERSION_PATCH");
    let version = env::var("CARGO_PKG_VERSION").expect("CARGO_PKG_VERSION");
    let rendered = template
        .replace("@ASSETS_APP@", &assets_path)
        .replace("@VER_MAJOR@", &major)
        .replace("@VER_MINOR@", &minor)
        .replace("@VER_PATCH@", &patch)
        .replace("@VER_STR@", &version);
    let out = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR")).join("mixjam-techno.rc");
    fs::write(&out, rendered).expect("Cannot write generated Windows resource script.");
    out
}

fn main() {
    println!("cargo::rerun-if-changed=../assets/app/icon.rc");
    println!("cargo::rerun-if-changed=../assets/app/mixjam-techno.ico");
    println!("cargo::rerun-if-changed=../assets/app/mixjam-techno.manifest");
    println!("cargo::rerun-if-changed=../Cargo.toml");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let rc = render_resource_script();
        embed_resource::compile_for(rc, ["mixjam-techno"], embed_resource::NONE)
            .manifest_required()
            .expect("Cannot embed Windows application resources.");
    }
    println!("cargo::rerun-if-changed=build.rs");
}
