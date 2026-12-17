//! Gives the executable players get its icon and version on Windows.

fn main() {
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
