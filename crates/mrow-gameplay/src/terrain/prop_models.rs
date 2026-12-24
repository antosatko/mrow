//! Optional prop models: the `props/<name>.glb` files of one kind of prop
//! and its numbered variants, loaded and turned into meshes and materials.

use bevy::{
    asset::{AssetPath, LoadState, RecursiveDependencyLoadState},
    gltf::{Gltf, GltfMesh},
    prelude::*,
};

/// One mesh of a prop's look, placed from the prop's origin.
pub(crate) type Part = (Handle<Mesh>, Handle<StandardMaterial>, Transform);

/// The optional models named `name`: the first variant, then numbered ones
/// while they exist.
pub(crate) fn model_paths(name: &str) -> Vec<String> {
    std::iter::once(format!("props/{name}.glb"))
        .chain((1..).map(|n| format!("props/{name}-{n}.glb")))
        .take_while(|path| crate::assets::asset_exists(path))
        .collect()
}

/// One kind's model files and, once they have loaded, each variant's
/// meshes and materials.
#[derive(Default)]
pub(crate) struct PropModels {
    /// Each file and its name (`tree-2` for `props/tree-2.glb`).
    files: Vec<(String, Handle<Gltf>)>,
    pub(crate) variants: Vec<Vec<Part>>,
    /// The name of each variant's file, in `variants` order.
    pub(super) names: Vec<String>,
}

impl PropModels {
    pub(crate) fn load(name: Option<&str>, asset_server: &AssetServer) -> Self {
        let files: Vec<(String, Handle<Gltf>)> = name
            .map(model_paths)
            .unwrap_or_default()
            .into_iter()
            .map(|path| {
                let stem = path.trim_start_matches("props/").trim_end_matches(".glb");
                (stem.to_owned(), asset_server.load(path))
            })
            .collect();
        if let (Some(name), false) = (name, files.is_empty()) {
            info!("Using {} model variants for {name} props", files.len());
        }
        Self {
            files,
            variants: Vec::new(),
            names: Vec::new(),
        }
    }

    /// Whether there is any file.
    pub(crate) fn found(&self) -> bool {
        !self.files.is_empty()
    }

    pub(crate) fn ready(&self) -> bool {
        self.variants.len() == self.files.len()
    }

    /// Fills `variants` once every file has loaded with its textures. Every
    /// primitive of every mesh is drawn at the prop's origin, so models are
    /// authored with their transforms applied.
    pub(crate) fn resolve(
        &mut self,
        gltfs: &Assets<Gltf>,
        meshes: &Assets<GltfMesh>,
        server: &AssetServer,
    ) {
        // A file that fails to load is dropped instead of holding the
        // loading screen.
        self.files
            .retain(|(_, file)| !matches!(server.load_state(file), LoadState::Failed(_)));
        // Textures must be in too, since imposters are baked from them; one
        // that fails leaves its parts untextured rather than waiting.
        let settled = |(_, file): &(String, Handle<Gltf>)| {
            matches!(
                server.recursive_dependency_load_state(file),
                RecursiveDependencyLoadState::Loaded | RecursiveDependencyLoadState::Failed(_)
            )
        };
        if self.ready() || !self.files.iter().all(settled) {
            return;
        }
        let Some(files) = self
            .files
            .iter()
            .map(|(_, file)| gltfs.get(file))
            .collect::<Option<Vec<_>>>()
        else {
            return;
        };
        self.names = self.files.iter().map(|(name, _)| name.clone()).collect();
        self.variants = files
            .into_iter()
            .map(|gltf| {
                gltf.meshes
                    .iter()
                    .filter_map(|mesh| meshes.get(mesh))
                    .flat_map(|mesh| &mesh.primitives)
                    .map(|primitive| {
                        let material = primitive
                            .material
                            .as_ref()
                            .and_then(|material| server.get_path(material))
                            .map(standard_material_path)
                            .map(|path| server.load(path))
                            .unwrap_or_default();
                        (primitive.mesh.clone(), material, Transform::IDENTITY)
                    })
                    .collect()
            })
            .collect();
    }
}

/// The glTF loader keeps each material as a `StandardMaterial` under the
/// material's label plus `/std`.
fn standard_material_path(path: AssetPath<'_>) -> AssetPath<'static> {
    let label = format!("{}/std", path.label().unwrap_or_default());
    path.into_owned().with_label(label)
}

/// The box around every part of a look, as its lowest and highest corner.
pub(super) fn bounds(parts: &[Part], meshes: &Assets<Mesh>) -> Option<(Vec3, Vec3)> {
    parts
        .iter()
        .filter_map(|(mesh, ..)| {
            meshes
                .get(mesh)?
                .attribute(Mesh::ATTRIBUTE_POSITION)?
                .as_float3()
        })
        .flatten()
        .map(|&corner| (Vec3::from(corner), Vec3::from(corner)))
        .reduce(|(low, high), (min, max)| (low.min(min), high.max(max)))
}
