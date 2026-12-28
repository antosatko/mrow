//! The parts town buildings are dressed with: the meshes of
//! `props/town-kit.glb` (`tools/blender_towns.py`), read once into plain
//! arrays that chunk tasks copy from, and the materials they are drawn with.

use std::sync::Arc;

use bevy::{
    asset::RecursiveDependencyLoadState,
    gltf::{Gltf, GltfMesh},
    mesh::VertexAttributeValues,
    platform::collections::HashMap,
    prelude::*,
};

use super::canvas::Surface;
use crate::{
    lamps::{LAMP_GLOW, LampLevel},
    textures::Unfinished,
};

/// How bright lit windows are, next to the glass of a lamp.
const WINDOW: f32 = 0.4;
/// The warm light of the streets on walls and roofs.
const STREETS: LinearRgba = LinearRgba::rgb(0.024, 0.0135, 0.006);

const FILE: &str = "props/town-kit.glb";

/// Which of a building's colours a piece takes (`canvas::Dress`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Role {
    /// The colours it was made with.
    Own,
    Trim,
    Frame,
    Accent,
    Wall,
    Roof,
}

pub(super) struct Piece {
    pub surface: Surface,
    pub role: Role,
    pub positions: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    pub tangents: Vec<Vec4>,
    pub uvs: Vec<Vec2>,
    pub colors: Vec<Vec4>,
    pub indices: Vec<u32>,
}

#[derive(Default)]
pub(super) struct Part {
    pub pieces: Vec<Piece>,
}

/// Every part by its name.
pub(in crate::terrain) struct Kit(HashMap<Box<str>, Part>);

impl Kit {
    pub(super) fn part(&self, name: &str) -> Option<&Part> {
        let part = self.0.get(name);
        debug_assert!(part.is_some(), "the town kit has no {name}");
        part
    }
}

/// The kit once it has loaded.
#[derive(Resource, Default)]
pub(in crate::terrain) struct TownKit {
    loading: Option<Handle<Gltf>>,
    pub kit: Option<Arc<Kit>>,
}

impl TownKit {
    pub fn ready(&self) -> bool {
        self.kit.is_some()
    }
}

/// The material of each surface, in `Surface::ALL` order.
#[derive(Resource)]
pub(in crate::terrain) struct TownMaterials {
    pub surfaces: Vec<Handle<StandardMaterial>>,
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<TownKit>()
        .add_systems(Startup, setup)
        .add_systems(Update, light_windows)
        .add_systems(Update, read_kit.run_if(|kit: Res<TownKit>| !kit.ready()));
}

fn setup(
    mut commands: Commands,
    server: Res<AssetServer>,
    mut kit: ResMut<TownKit>,
    mut textures: ResMut<Unfinished>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let surfaces = Surface::ALL.map(|surface| {
        materials.add(match surface.textures() {
            Some(paths) => textures.surface(&server, paths, Color::WHITE),
            None => StandardMaterial {
                base_color: Color::srgb(0.2, 0.25, 0.29),
                perceptual_roughness: 0.12,
                reflectance: 0.7,
                // As bright on screen whatever the hour, like lamp glass.
                emissive_exposure_weight: 0.0,
                ..default()
            },
        })
    });
    commands.insert_resource(TownMaterials {
        surfaces: surfaces.into(),
    });
    kit.loading = Some(server.load(FILE));
}

/// Windows are lit when lamps are, and the houses shine faintly in the light
/// of the streets.
fn light_windows(
    level: Res<LampLevel>,
    towns: Res<TownMaterials>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    if !level.is_changed() {
        return;
    }
    for (surface, handle) in Surface::ALL.into_iter().zip(&towns.surfaces) {
        if surface.textures().is_none() {
            continue;
        }
        if let Some(mut material) = materials.get_mut(handle) {
            material.emissive_texture = material.base_color_texture.clone();
            material.emissive_exposure_weight = 0.0;
            material.emissive = STREETS * level.0;
        }
    }
    let lit = &towns.surfaces[Surface::Lit as usize];
    if let Some(mut material) = materials.get_mut(lit) {
        material.emissive = LAMP_GLOW * WINDOW * level.0;
    }
}

fn read_kit(
    mut kit: ResMut<TownKit>,
    server: Res<AssetServer>,
    gltfs: Res<Assets<Gltf>>,
    gltf_meshes: Res<Assets<GltfMesh>>,
    meshes: Res<Assets<Mesh>>,
) {
    let Some(file) = kit.loading.clone() else {
        return;
    };
    match server.recursive_dependency_load_state(&file) {
        RecursiveDependencyLoadState::Loaded => {}
        RecursiveDependencyLoadState::Failed(error) => {
            panic!("could not load {FILE}, which towns are built from: {error}");
        }
        _ => return,
    }
    let Some(gltf) = gltfs.get(&file) else {
        return;
    };
    let mut parts = HashMap::default();
    for (name, mesh) in &gltf.named_meshes {
        let mut part = Part::default();
        for primitive in gltf_meshes
            .get(mesh)
            .iter()
            .flat_map(|mesh| &mesh.primitives)
        {
            let slot = (gltf.named_materials.iter())
                .find(|(_, material)| Some(*material) == primitive.material.as_ref())
                .and_then(|(name, _)| slot(name));
            let piece = (slot.zip(meshes.get(&primitive.mesh)))
                .and_then(|((surface, role), mesh)| piece(mesh, surface, role));
            match piece {
                Some(piece) => part.pieces.push(piece),
                None => warn!("Town kit: cannot use a piece of {name}"),
            }
        }
        parts.insert(name.clone(), part);
    }
    kit.kit = Some(Arc::new(Kit(parts)));
    kit.loading = None;
}

/// What a material's name, `<surface>:<role>`, stands for.
fn slot(name: &str) -> Option<(Surface, Role)> {
    let (surface, role) = name.split_once(':')?;
    let role = match role {
        "own" => Role::Own,
        "trim" => Role::Trim,
        "frame" => Role::Frame,
        "accent" => Role::Accent,
        "wall" => Role::Wall,
        "roof" => Role::Roof,
        _ => return None,
    };
    let surface = match surface {
        "ashlar" => Surface::Ashlar,
        "iron" => Surface::Iron,
        "glass" => Surface::Glass,
        // Walls and roofs take the building's own.
        _ => Surface::Paint,
    };
    Some((surface, role))
}

fn piece(mesh: &Mesh, surface: Surface, role: Role) -> Option<Piece> {
    let mesh = mesh.clone().with_generated_tangents().ok()?;
    let positions: Vec<Vec3> = (mesh
        .attribute(Mesh::ATTRIBUTE_POSITION)?
        .as_float3()?
        .iter())
    .map(|at| Vec3::from(*at))
    .collect();
    let normals = (mesh.attribute(Mesh::ATTRIBUTE_NORMAL)?.as_float3()?.iter())
        .map(|at| Vec3::from(*at))
        .collect();
    let Some(VertexAttributeValues::Float32x2(uvs)) = mesh.attribute(Mesh::ATTRIBUTE_UV_0) else {
        return None;
    };
    let Some(VertexAttributeValues::Float32x4(tangents)) = mesh.attribute(Mesh::ATTRIBUTE_TANGENT)
    else {
        return None;
    };
    let colors = match mesh.attribute(Mesh::ATTRIBUTE_COLOR) {
        Some(VertexAttributeValues::Float32x4(colors)) => {
            colors.iter().map(|color| Vec4::from(*color)).collect()
        }
        Some(VertexAttributeValues::Unorm16x4(colors)) => (colors.iter())
            .map(|color| Vec4::from(color.map(|channel| channel as f32 / 65535.0)))
            .collect(),
        Some(VertexAttributeValues::Unorm8x4(colors)) => (colors.iter())
            .map(|color| Vec4::from(color.map(|channel| channel as f32 / 255.0)))
            .collect(),
        _ => vec![Vec4::ONE; positions.len()],
    };
    Some(Piece {
        surface,
        role,
        normals,
        tangents: tangents.iter().map(|at| Vec4::from(*at)).collect(),
        uvs: uvs.iter().map(|at| Vec2::from(*at)).collect(),
        colors,
        indices: mesh.indices()?.iter().map(|index| index as u32).collect(),
        positions,
    })
}
