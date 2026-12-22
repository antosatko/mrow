//! Gives the executable players get its icon and version on Windows, and the
//! raytracing build the DLSS libraries.

use std::path::Path;

fn main() {
    if std::env::var_os("CARGO_FEATURE_RAYTRACING").is_some() {
        copy_dlss();
    }
    println!("cargo:rerun-if-changed=packaging/icon.ico");
    let for_players = std::env::var_os("CARGO_FEATURE_TOOLS").is_none();
    let windows = std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows");
    if !for_players || !windows {
        return;
    }
    // The version comes from Cargo.toml.
    let compiled = winresource::WindowsResource::new()
        .set_icon("packaging/icon.ico")
        .set("ProductName", "Mrow")
        .set("FileDescription", "Mrow")
        .compile();
    if let Err(error) = compiled {
        panic!("could not add the icon and version to the executable: {error}");
    }
}

/// Puts the DLSS libraries beside the executable, where they are looked for.
fn copy_dlss() {
    println!("cargo:rerun-if-env-changed=DLSS_SDK");
    let sdk = std::env::var_os("DLSS_SDK").expect("DLSS_SDK is not set");
    let libraries = Path::new(&sdk).join("lib/Windows_x86_64/rel");
    // Somewhere below `target/<profile>/build`.
    let out = std::env::var_os("OUT_DIR").expect("cargo sets OUT_DIR");
    let beside = Path::new(&out)
        .ancestors()
        .find(|folder| folder.ends_with("build"))
        .and_then(Path::parent)
        .expect("OUT_DIR lies in the profile's build folder");
    for name in ["nvngx_dlss.dll", "nvngx_dlssd.dll"] {
        let library = libraries.join(name);
        if let Err(error) = std::fs::copy(&library, beside.join(name)) {
            panic!("could not copy {}: {error}", library.display());
        }
    }
}
