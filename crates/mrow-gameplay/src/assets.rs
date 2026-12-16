//! Whether an optional asset file exists, so Blender-authored content can be
//! used when present without the game depending on it.

use bevy::asset::io::file::FileAssetReader;

/// Whether `path` (relative to the assets folder) exists on disk.
pub fn asset_exists(path: &str) -> bool {
    FileAssetReader::get_base_path()
        .join("assets")
        .join(path)
        .is_file()
}
