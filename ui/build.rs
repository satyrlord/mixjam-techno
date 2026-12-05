//! Embed the application icon and manifest in the executable. The backend's
//! build script gives the version number.
use std::env;

fn main() {
    println!("cargo::rerun-if-changed=../assets/app/icon.rc");
    println!("cargo::rerun-if-changed=../assets/app/mixjam-techno.ico");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_resource::compile_for(
            "../assets/app/icon.rc",
            ["mixjam-techno"],
            embed_resource::NONE,
        )
        .manifest_required()
        .expect("Cannot embed the tribal mask application icon.");
    }
    println!("cargo::rerun-if-changed=build.rs");
}
