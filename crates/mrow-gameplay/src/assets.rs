//! Whether an optional asset file exists, so Blender-authored content can be
//! used when present without the game depending on it.

use bevy::{asset::io::file::FileAssetReader, gltf::GltfAssetLabel, prelude::*};

/// Whether `path` (relative to the assets folder) exists on disk.
pub fn asset_exists(path: &str) -> bool {
    FileAssetReader::get_base_path()
        .join("assets")
        .join(path)
        .is_file()
}

/// Mesh `mesh` of the model at `path`, for models of one primitive per mesh.
pub(crate) fn model_mesh(server: &AssetServer, path: &str, mesh: usize) -> Handle<Mesh> {
    server.load(GltfAssetLabel::Primitive { mesh, primitive: 0 }.from_asset(path.to_owned()))
}

/// The one material of the model at `path`.
pub(crate) fn model_material(server: &AssetServer, path: &str) -> Handle<StandardMaterial> {
    model_paint(server, path, 0)
}

/// Material `index` of the model at `path`. The loader keeps each glTF
/// material as a `StandardMaterial` under its label plus `/std`.
pub(crate) fn model_paint(
    server: &AssetServer,
    path: &str,
    index: usize,
) -> Handle<StandardMaterial> {
    let label = GltfAssetLabel::Material {
        index,
        is_scale_inverted: false,
    };
    server.load(format!("{path}#{label}/std"))
}
