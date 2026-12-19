//! Trees and rocks scattered on each chunk, as dense as the biome says.
//! Placement is a pure function of the seed and the chunk, so a chunk that
//! streams back in looks the same.
//! Each prop is a primitive mesh unless `props/<kind>.glb` exists in the
//! assets folder; then that model, and any variants `props/<kind>-1.glb`,
//! `-2`, ... are used instead, one picked per prop. Dead trees
//! (`props/dead_tree.glb`) are looks of the tree kind (`swamp.rs`).

use avian3d::prelude::*;
use bevy::{
    asset::{AssetPath, RecursiveDependencyLoadState},
    gltf::{Gltf, GltfMesh},
    prelude::*,
};

use super::{
    CHUNK_SIZE, ChunkCoord, TownMap,
    breakables::Breakables,
    debris::StandingProp,
    furnishings,
    height::{TerrainHeight, in_tree_band},
    imposters::{Detail, Imposters},
    swamp::{self, DEAD},
    treelines,
};
use crate::layers::GameLayer;

const TREE_ATTEMPTS: u32 = 40;
const ROCK_ATTEMPTS: u32 = 8;
/// No props this close to the world origin, where the car starts.
const CLEAR_START_RADIUS: f32 = 35.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PropKind {
    Tree,
    Rock,
    /// A length of roadside railing (`railings.rs`), never scattered.
    Rail,
    // Put up by people (`furnishings.rs`, `breakables.rs`).
    /// A length of wooden fence along local X; its scale only stretches it.
    Fence,
    /// A round bale of hay.
    Bale,
    Haystack,
    Potatoes,
    /// A picnic table.
    Table,
    /// A clump of reeds and cattails at a marsh pool's edge (`swamp.rs`).
    Reeds,
}

impl PropKind {
    /// The name of the kind's optional model files, if it has any.
    fn model_name(self) -> Option<&'static str> {
        match self {
            Self::Tree => Some("tree"),
            Self::Rock => Some("rock"),
            _ => None,
        }
    }
}

/// The optional models named `name` that replace the primitive meshes: the
/// first variant, then numbered ones while they exist.
fn model_paths(name: &str) -> Vec<String> {
    std::iter::once(format!("props/{name}.glb"))
        .chain((1..).map(|n| format!("props/{name}-{n}.glb")))
        .take_while(|path| crate::assets::asset_exists(path))
        .collect()
}

/// One prop, in coordinates local to the chunk centre.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PropPlacement {
    pub kind: PropKind,
    pub position: Vec3,
    pub yaw: f32,
    /// How far local X points up, in radians.
    pub pitch: f32,
    pub scale: f32,
    /// Picks among the kind's models; any number.
    pub variant: u32,
}

/// Small deterministic generator (SplitMix64), so placement needs no RNG
/// crate and stays identical across platforms.
pub(crate) struct SplitMix(u64);

impl SplitMix {
    /// A generator for one cell (chunk or region) of one world seed.
    pub(crate) fn new(seed: u32, cell: IVec2) -> Self {
        let mixed = (u64::from(seed) << 32)
            ^ (cell.x as u32 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ (cell.y as u32 as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
        Self(mixed)
    }

    /// A generator from an already mixed key.
    pub(crate) fn from_key(key: u64) -> Self {
        Self(key)
    }

    pub(crate) fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in `[0, 1)`.
    pub(crate) fn unit(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }
}

pub fn placements(height: &TerrainHeight, seed: u32, coord: ChunkCoord) -> Vec<PropPlacement> {
    let mut rng = SplitMix::new(seed, coord.0);
    let center = coord.center();
    let mut props = roadside_trees(height, coord, &mut SplitMix::new(!seed, coord.0));
    props.extend(town_trees(
        height,
        coord,
        &mut SplitMix::new(!seed, coord.0),
    ));
    props.extend(meadow_lines(
        height,
        seed,
        coord,
        &mut SplitMix::new(!seed ^ 0x11E5, coord.0),
    ));
    props.extend(furnishings::placed(height, seed, coord));
    props.extend(swamp::placed(height, seed, coord));
    for (kind, attempts) in [
        (PropKind::Tree, TREE_ATTEMPTS),
        (PropKind::Rock, ROCK_ATTEMPTS),
    ] {
        for _ in 0..attempts {
            let local = Vec2::new(rng.unit() - 0.5, rng.unit() - 0.5) * CHUNK_SIZE;
            let yaw = rng.unit() * std::f32::consts::TAU;
            let scale = 0.7 + rng.unit() * 0.7;
            let keep = rng.unit();
            let world = center + local;
            if world.length() < CLEAR_START_RADIUS
                || height.on_site(world, 6.0)
                || height.on_road(world)
                || height.near_water(world, 2.5)
            {
                continue;
            }
            // The cheapest tests first: a height takes many noise samples,
            // and a normal four heights.
            let biome = height.biomes.params(world.x, world.y);
            let density = match kind {
                PropKind::Tree => biome.tree_density,
                PropKind::Rock => biome.rock_density,
                _ => 0.0,
            };
            if keep >= density {
                continue;
            }
            if in_field(height, world) {
                continue;
            }
            let y = height.height(world.x, world.y);
            if kind == PropKind::Tree && !in_tree_band(y) {
                continue;
            }
            let normal = height.normal(world.x, world.y, 1.0);
            let suitable = match kind {
                PropKind::Tree => height.is_grassland(y, normal),
                PropKind::Rock => normal.y > 0.6,
                _ => false,
            };
            if suitable {
                props.push(PropPlacement {
                    kind,
                    position: Vec3::new(local.x, y, local.y),
                    yaw,
                    pitch: 0.0,
                    scale,
                    variant: (yaw * 1000.0) as u32,
                });
            }
        }
    }
    props
}

/// Whether a farm field covers `world`, where nothing else grows.
pub(super) fn in_field(height: &TerrainHeight, world: Vec2) -> bool {
    height
        .field_at(world)
        .is_some_and(|field| field.cover > 0.05)
}

/// The trees standing in lines across a chunk's meadows, wherever a tree
/// can.
fn meadow_lines(
    height: &TerrainHeight,
    seed: u32,
    coord: ChunkCoord,
    rng: &mut SplitMix,
) -> Vec<PropPlacement> {
    let half = Vec2::splat(CHUNK_SIZE / 2.0);
    let (low, high) = (coord.center() - half, coord.center() + half);
    let mut trees = Vec::new();
    for (at, variant) in treelines::trees_in(height, seed, low, high) {
        let (yaw, scale) = (rng.unit() * std::f32::consts::TAU, 1.35 + rng.unit() * 0.4);
        if at.length() < CLEAR_START_RADIUS
            || height.on_site(at, 6.0)
            || height.on_road(at)
            || height.near_water(at, 2.5)
            || in_field(height, at)
        {
            continue;
        }
        let y = height.height(at.x, at.y);
        if !in_tree_band(y) || height.normal(at.x, at.y, 1.0).y < 0.82 {
            continue;
        }
        let local = at - coord.center();
        trees.push(PropPlacement {
            kind: PropKind::Tree,
            position: Vec3::new(local.x, y, local.y),
            yaw,
            pitch: 0.0,
            scale,
            variant,
        });
    }
    trees
}

/// The trees in a hill town's gardens and parks.
fn town_trees(height: &TerrainHeight, coord: ChunkCoord, rng: &mut SplitMix) -> Vec<PropPlacement> {
    let half = Vec2::splat(CHUNK_SIZE / 2.0);
    let (low, high) = (coord.center() - half, coord.center() + half);
    let Some(town) = height.town_in_cell(TownMap::cell_of(coord.center())) else {
        return Vec::new();
    };
    let trees = town.trees_in(low, high).into_iter().map(|at| {
        let local = at - coord.center();
        PropPlacement {
            kind: PropKind::Tree,
            position: Vec3::new(local.x, height.height(at.x, at.y), local.y),
            yaw: rng.unit() * std::f32::consts::TAU,
            pitch: 0.0,
            scale: 0.6 + rng.unit() * 0.4,
            variant: rng.next() as u32,
        }
    });
    trees.collect()
}

/// The trees standing in lines along the roads of a chunk: full-grown and
/// nearly alike, as they were planted together.
fn roadside_trees(
    height: &TerrainHeight,
    coord: ChunkCoord,
    rng: &mut SplitMix,
) -> Vec<PropPlacement> {
    let roadside = height.roads.roadside(coord.0, height);
    let trees = roadside.trees.iter().map(|&(at, variant)| {
        let local = at - coord.center();
        PropPlacement {
            kind: PropKind::Tree,
            position: Vec3::new(local.x, height.height(at.x, at.y), local.y),
            yaw: rng.unit() * std::f32::consts::TAU,
            pitch: 0.0,
            scale: 1.1 + rng.unit() * 0.2,
            variant,
        }
    });
    trees.collect()
}

/// One mesh of a prop's look, placed from the prop's origin.
pub(super) type Part = (Handle<Mesh>, Handle<StandardMaterial>, Transform);

/// Meshes and materials shared by every primitive prop, and the model
/// variants of each kind.
#[derive(Resource)]
pub struct PropAssets {
    tree_primitive: Vec<Part>,
    rock_primitive: Vec<Part>,
    dead_tree_primitives: Vec<Vec<Part>>,
    tree_models: PropModels,
    rock_models: PropModels,
    dead_tree_models: PropModels,
    /// Every tree look: the living, then `dead_trees` dead ones, assembled
    /// once the models are in.
    trees: Vec<Vec<Part>>,
    dead_trees: usize,
    pub(super) breakables: Breakables,
}

/// One kind's model files and, once they have loaded, each variant's
/// meshes and materials.
#[derive(Default)]
struct PropModels {
    files: Vec<Handle<Gltf>>,
    variants: Vec<Vec<Part>>,
}

impl PropModels {
    fn load(name: Option<&str>, asset_server: &AssetServer) -> Self {
        let files: Vec<Handle<Gltf>> = name
            .map(model_paths)
            .unwrap_or_default()
            .into_iter()
            .map(|path| asset_server.load(path))
            .collect();
        if let (Some(name), false) = (name, files.is_empty()) {
            info!("Using {} model variants for {name} props", files.len());
        }
        Self {
            files,
            variants: Vec::new(),
        }
    }

    fn ready(&self) -> bool {
        self.variants.len() == self.files.len()
    }

    /// Fills `variants` once every file has loaded with its textures. Every
    /// primitive of every mesh is drawn at the prop's origin, so models are
    /// authored with their transforms applied.
    fn resolve(&mut self, gltfs: &Assets<Gltf>, meshes: &Assets<GltfMesh>, server: &AssetServer) {
        // A file that fails to load is dropped instead of holding the
        // loading screen.
        self.files
            .retain(|file| !matches!(server.load_state(file), bevy::asset::LoadState::Failed(_)));
        // Textures must be in too, since imposters are baked from them; one
        // that fails leaves its parts untextured rather than waiting.
        let settled = |file: &Handle<Gltf>| {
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
            .map(|file| gltfs.get(file))
            .collect::<Option<Vec<_>>>()
        else {
            return;
        };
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

impl PropAssets {
    /// Whether every model file has loaded, so no prop falls back to
    /// primitives.
    pub fn ready(&self) -> bool {
        self.tree_models.ready()
            && self.rock_models.ready()
            && self.dead_tree_models.ready()
            && !self.trees.is_empty()
    }

    /// Puts every tree look in `trees` once their models are in: the models
    /// of each kind of tree where there are any, else its primitives.
    fn assemble_trees(&mut self) {
        if !(self.tree_models.ready() && self.dead_tree_models.ready()) {
            return;
        }
        let live = if self.tree_models.variants.is_empty() {
            vec![self.tree_primitive.clone()]
        } else {
            self.tree_models.variants.clone()
        };
        let dead = if self.dead_tree_models.variants.is_empty() {
            self.dead_tree_primitives.clone()
        } else {
            self.dead_tree_models.variants.clone()
        };
        self.dead_trees = dead.len();
        self.trees = live.into_iter().chain(dead).collect();
    }

    /// Which of `kind`'s looks a prop with `variant` takes: for a tree, a
    /// dead one when `DEAD` is set.
    fn look_index(&self, kind: PropKind, variant: u32) -> usize {
        let count = self.looks(kind).len();
        if kind != PropKind::Tree {
            return variant as usize % count;
        }
        let live = count - self.dead_trees;
        if variant & DEAD != 0 && self.dead_trees > 0 {
            live + (variant & !DEAD) as usize % self.dead_trees
        } else {
            (variant & !DEAD) as usize % live.max(1)
        }
    }

    /// Every look a tree or rock can take, one list of parts per variant: the
    /// models when there are any, else the primitive. Empty for other kinds.
    pub(super) fn looks(&self, kind: PropKind) -> &[Vec<Part>] {
        let (models, primitive) = match kind {
            PropKind::Tree => return &self.trees,
            PropKind::Rock => (&self.rock_models, &self.rock_primitive),
            _ => return &[],
        };
        if models.variants.is_empty() {
            std::slice::from_ref(primitive)
        } else {
            &models.variants
        }
    }
}

pub fn setup_prop_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    asset_server: Res<AssetServer>,
) {
    let breakables = Breakables::new(&mut meshes, &mut materials);
    let bark = materials.add(StandardMaterial {
        base_color: Color::srgb(0.36, 0.25, 0.16),
        perceptual_roughness: 0.95,
        ..default()
    });
    let leaves = materials.add(StandardMaterial {
        base_color: Color::srgb(0.13, 0.33, 0.15),
        perceptual_roughness: 0.9,
        ..default()
    });
    let dead_bark = materials.add(StandardMaterial {
        base_color: Color::srgb(0.42, 0.39, 0.34),
        perceptual_roughness: 0.95,
        ..default()
    });
    let stone = materials.add(StandardMaterial {
        base_color: Color::srgb(0.47, 0.45, 0.42),
        perceptual_roughness: 0.9,
        ..default()
    });
    let rock = meshes.add(
        Sphere::new(1.0)
            .mesh()
            .ico(1)
            .expect("one subdivision is within the icosphere limit"),
    );
    let mut assets = PropAssets {
        breakables,
        dead_tree_primitives: swamp::dead_tree_looks(&mut meshes, dead_bark),
        tree_primitive: vec![
            (
                meshes.add(Cylinder::new(0.22, 3.0)),
                bark,
                Transform::from_xyz(0.0, 1.5, 0.0),
            ),
            (
                meshes.add(Cone {
                    radius: 1.7,
                    height: 4.8,
                }),
                leaves,
                Transform::from_xyz(0.0, 4.6, 0.0),
            ),
        ],
        rock_primitive: vec![(
            rock,
            stone,
            Transform::from_xyz(0.0, 0.1, 0.0).with_scale(Vec3::new(1.1, 0.75, 0.95)),
        )],
        tree_models: PropModels::load(PropKind::Tree.model_name(), &asset_server),
        rock_models: PropModels::load(PropKind::Rock.model_name(), &asset_server),
        dead_tree_models: PropModels::load(Some("dead_tree"), &asset_server),
        trees: Vec::new(),
        dead_trees: 0,
    };
    assets.assemble_trees();
    commands.insert_resource(assets);
}

/// Turns loaded model files into the meshes and materials props draw.
pub fn resolve_prop_models(
    mut props: ResMut<PropAssets>,
    gltfs: Res<Assets<Gltf>>,
    meshes: Res<Assets<GltfMesh>>,
    server: Res<AssetServer>,
) {
    if props.ready() {
        return;
    }
    let props = props.as_mut();
    props.tree_models.resolve(&gltfs, &meshes, &server);
    props.rock_models.resolve(&gltfs, &meshes, &server);
    props.dead_tree_models.resolve(&gltfs, &meshes, &server);
    if props.trees.is_empty() {
        props.assemble_trees();
    }
}

/// Spawns `prop` as a child of the chunk entity `chunk`.
pub fn spawn_prop(
    commands: &mut Commands,
    assets: &PropAssets,
    imposters: &Imposters,
    chunk: Entity,
    prop: PropPlacement,
) {
    let transform = Transform::from_translation(prop.position)
        .with_rotation(Quat::from_rotation_y(prop.yaw) * Quat::from_rotation_z(prop.pitch))
        .with_scale(match prop.kind {
            PropKind::Fence => Vec3::new(prop.scale, 1.0, 1.0),
            _ => Vec3::splat(prop.scale),
        });
    let made = assets.breakables.look(prop.kind);
    let root = commands
        .spawn((
            transform,
            Visibility::default(),
            RigidBody::Static,
            StandingProp {
                kind: prop.kind,
                scale: prop.scale,
            },
            ChildOf(chunk),
        ))
        .id();
    // Standing props are sensors: the car knocks them over (`debris`)
    // instead of stopping dead. Only a tree's trunk counts, so foliage is
    // never hit.
    let (collider, place) = match (&made, prop.kind) {
        (Some((_, collider, place)), _) => (collider.clone(), *place),
        (_, PropKind::Tree) => (
            Collider::cylinder(0.3, 3.0),
            Transform::from_xyz(0.0, 1.5, 0.0),
        ),
        (_, PropKind::Rock) => (Collider::sphere(0.8), Transform::from_xyz(0.0, 0.1, 0.0)),
        _ => return,
    };
    commands.spawn((
        collider,
        place,
        Sensor,
        CollisionEventsEnabled,
        CollisionLayers::new(GameLayer::Prop, [GameLayer::Car]),
        ChildOf(root),
    ));
    if let Some((mesh, ..)) = made {
        commands.spawn((
            Mesh3d(mesh),
            super::DistanceFade,
            MeshMaterial3d(assets.breakables.material.clone()),
            ChildOf(root),
        ));
        return;
    }
    let looks = assets.looks(prop.kind);
    if looks.is_empty() {
        return;
    }
    let variant = assets.look_index(prop.kind, prop.variant);
    let imposter = imposters.get(prop.kind, variant);
    for (mesh, material, place) in &looks[variant] {
        let mut part = commands.spawn((
            Mesh3d(mesh.clone()),
            super::DistanceFade,
            MeshMaterial3d(material.clone()),
            *place,
            ChildOf(root),
        ));
        if let Some(imposter) = imposter {
            part.insert(Detail::Model(imposter.handoff));
        }
    }
    if let Some(imposter) = imposter {
        imposter.spawn(commands, root);
    }
}
