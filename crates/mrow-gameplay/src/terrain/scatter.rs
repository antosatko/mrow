//! The props of each chunk: rocks (`rocks.rs`), wild
//! trees and bushes (`vegetation.rs`), and the trees and things people put
//! up. Placement is a pure function of the seed and the chunk, so a chunk
//! that streams back in looks the same.
//! Each prop is a primitive mesh unless `props/<kind>.glb` exists in the
//! assets folder; then that model, and any variants `props/<kind>-1.glb`,
//! `-2`, ... are used instead, one picked per prop (a tree's by its species
//! where it has one). Dead trees (`props/dead_tree.glb`) are looks of the
//! tree kind (`swamp.rs`).

use avian3d::prelude::*;
use bevy::{
    gltf::{Gltf, GltfMesh},
    platform::collections::HashMap,
    prelude::*,
};

use super::{
    CHUNK_SIZE, ChunkCoord, TownMap,
    breakables::Breakables,
    cover,
    debris::StandingProp,
    fixtures::{self, Fixture, FixtureAssets},
    furnishings,
    height::{TerrainHeight, in_tree_band},
    imposters::{Detail, Imposters, StandIn},
    landmarks, marsh_cover, plants,
    prop_models::{Part, PropModels},
    rocks, shores, spires,
    structures::Structure,
    swamp::{self, DEAD},
    thin, treelines,
    vegetation::{self, Species},
    wind::{self, Calm, Wind, WindMaterial},
};
use crate::layers::GameLayer;

/// No props this close to the world origin, where the car starts.
const CLEAR_START_RADIUS: f32 = 35.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PropKind {
    Tree,
    /// A wild bush (`vegetation.rs`).
    Bush,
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
    /// A clump of reeds and cattails at the edge of a marsh pool (`swamp.rs`),
    /// a lake or a slow river (`shores.rs`).
    Reeds,
    /// A model-only prop (`fixtures.rs`).
    Fixture(Fixture),
    /// Put up by another module (`structures.rs`), never scattered.
    Structure(Structure),
}

impl PropKind {
    /// The name of the kind's optional model files, if it has any.
    fn model_name(self) -> Option<&'static str> {
        match self {
            Self::Tree => Some("tree"),
            Self::Bush => Some("bush"),
            Self::Rock => Some("rock"),
            _ => None,
        }
    }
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
    props.extend(shores::reeds(height, seed, coord));
    props.extend(shores::stones(height, seed, coord));
    props.extend(fixtures::placed(height, coord));
    props.extend(vegetation::placed(height, seed, coord));
    props.extend(rocks::placed(height, seed, coord));
    props.extend(landmarks::placed(height, coord));
    props.extend(cover::placed(height, seed, coord));
    props.extend(marsh_cover::placed(height, seed, coord));
    if let Some(spires) = height.biomes.crossing_near(coord.center(), CHUNK_SIZE) {
        // Nothing stands inside its rock.
        props.retain(|prop| {
            let at = coord.center() + prop.position.xz();
            spires.open_ground(at, prop.position.y)
        });
        props.extend(spires::placed(height, coord));
    }
    if let Some(reef) = height.biomes.reef_near(coord.center(), CHUNK_SIZE) {
        // The lighthouse's yard, the road and the pier are kept clear.
        props.retain(|prop| {
            let at = coord.center() + prop.position.xz();
            reef_stand(prop.kind)
                || (reef.open_ground(at) && (prop.kind != PropKind::Tree || reef.sheltered(at)))
        });
    }
    props
}

/// Whether `kind` is one of what the Reefs set up round their lighthouse and road.
fn reef_stand(kind: PropKind) -> bool {
    use super::Fixture::*;
    matches!(
        kind,
        PropKind::Fence
            | PropKind::Fixture(
                OilStore
                    | FogHorn
                    | SignalMast
                    | OldBuoy
                    | SeaWall
                    | SeaLantern
                    | GatePost
                    | ParkedCar
                    | Barrel
                    | Crate
                    | TownBench
            )
    )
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

/// The trees in a town's gardens and parks.
fn town_trees(height: &TerrainHeight, coord: ChunkCoord, rng: &mut SplitMix) -> Vec<PropPlacement> {
    let half = Vec2::splat(CHUNK_SIZE / 2.0);
    let (low, high) = (coord.center() - half, coord.center() + half);
    let Some(town) = height.town_in_cell(TownMap::cell_of(coord.center())) else {
        return Vec::new();
    };
    let trees = town.trees_in(low, high).into_iter().map(|(at, look)| {
        let local = at - coord.center();
        PropPlacement {
            kind: PropKind::Tree,
            position: Vec3::new(local.x, height.height(at.x, at.y), local.y),
            yaw: rng.unit() * std::f32::consts::TAU,
            pitch: 0.0,
            scale: match look {
                // Planted in one year.
                Some(_) => 1.15 + rng.unit() * 0.2,
                None => 0.6 + rng.unit() * 0.4,
            },
            // Dead ones are felled.
            variant: look.unwrap_or(Species::any(rng.next() as u32)) & !DEAD,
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
            variant: Species::any(variant) & !DEAD,
        }
    });
    trees.collect()
}

/// Meshes and materials shared by every primitive prop, and the model
/// variants of each kind.
#[derive(Resource)]
pub struct PropAssets {
    /// One per species, in `Species::ALL` order.
    tree_primitives: Vec<Vec<Part>>,
    bush_primitives: Vec<Vec<Part>>,
    rock_primitive: Vec<Part>,
    dead_tree_primitives: Vec<Vec<Part>>,
    tree_models: PropModels,
    bush_models: PropModels,
    rock_models: PropModels,
    dead_tree_models: PropModels,
    /// Every tree look: the living, then `dead_trees` dead ones, assembled
    /// once the models are in.
    trees: Vec<Vec<Part>>,
    dead_trees: usize,
    /// The living tree looks of each species, as indices into `trees`.
    species: [Vec<usize>; Species::ALL.len()],
    /// What draws the parts of tree and bush models.
    greenery: Greenery,
    pub(super) breakables: Breakables,
    pub(super) fixtures: FixtureAssets,
}

/// The lighter copies of plant models' meshes (`thin.rs`) and the materials
/// that sway them (`wind.rs`), by the ones they stand for.
#[derive(Default)]
struct Greenery {
    thin: HashMap<AssetId<Mesh>, Handle<Mesh>>,
    windy: HashMap<AssetId<StandardMaterial>, Handle<WindMaterial>>,
}

impl Greenery {
    fn add(
        &mut self,
        models: &PropModels,
        meshes: &mut Assets<Mesh>,
        materials: &Assets<StandardMaterial>,
        winds: &mut Assets<WindMaterial>,
    ) {
        for (mesh, material, _) in models.variants.iter().flatten() {
            let Some(look) = materials.get(material) else {
                continue;
            };
            let leaves = matches!(look.alpha_mode, AlphaMode::Mask(_));
            if leaves && let Some(mut mesh) = meshes.get_mut(mesh) {
                wind::loosen(&mut mesh);
            }
            let lighter = meshes.get(mesh).and_then(|mesh| {
                if leaves {
                    thin::leaves(mesh)
                } else {
                    thin::bark(mesh)
                }
            });
            if let Some(lighter) = lighter {
                self.thin.insert(mesh.id(), meshes.add(lighter));
            }
            self.windy.entry(material.id()).or_insert_with(|| {
                winds.add(WindMaterial {
                    base: look.clone(),
                    extension: Wind::default(),
                })
            });
        }
    }
}

/// Gives the crowns of `models` more leaves.
fn thicken(models: &PropModels, meshes: &mut Assets<Mesh>, materials: &Assets<StandardMaterial>) {
    for (mesh, material, _) in models.variants.iter().flatten() {
        let leaves = materials
            .get(material)
            .is_some_and(|look| matches!(look.alpha_mode, AlphaMode::Mask(_)));
        if leaves && let Some(mut mesh) = meshes.get_mut(mesh) {
            thin::thicken(&mut mesh);
        }
    }
}

/// Metres from the camera where the lighter model takes over.
fn thins_at(kind: PropKind) -> f32 {
    match kind {
        PropKind::Bush => 8.0,
        _ => 20.0,
    }
}

impl PropAssets {
    /// Whether every model file has loaded, so no prop falls back to
    /// primitives.
    pub fn ready(&self) -> bool {
        self.tree_models.ready()
            && self.bush_models.ready()
            && self.rock_models.ready()
            && self.dead_tree_models.ready()
            && self.fixtures.ready()
            && !self.trees.is_empty()
    }

    /// Puts every tree look in `trees` once their models are in: the models
    /// of each kind of tree where there are any, else its primitives.
    fn assemble_trees(&mut self) {
        if !(self.tree_models.ready() && self.dead_tree_models.ready()) {
            return;
        }
        let (live, species): (Vec<_>, Vec<_>) = if self.tree_models.variants.is_empty() {
            let looks = self.tree_primitives.clone();
            looks.into_iter().zip(Species::ALL).collect()
        } else {
            let names = self.tree_models.names.iter();
            let species = names.map(|name| Species::of_model(name));
            self.tree_models
                .variants
                .clone()
                .into_iter()
                .zip(species)
                .collect()
        };
        for (pool, kind) in self.species.iter_mut().zip(Species::ALL) {
            *pool = (0..species.len()).filter(|&i| species[i] == kind).collect();
        }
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
        // Willows come last and grow only where they are asked for.
        let anywhere = live - self.species[Species::Willow.index()].len();
        let pool = Species::of_variant(variant).map(|species| &self.species[species.index()]);
        if variant & DEAD != 0 && self.dead_trees > 0 {
            live + (variant & !DEAD) as usize % self.dead_trees
        } else if let Some(pool) = pool.filter(|pool| !pool.is_empty()) {
            pool[(variant & 0x0FFF_FFFF) as usize % pool.len()]
        } else {
            (variant & !DEAD) as usize % anywhere.max(1)
        }
    }

    /// Every look a tree, bush or rock can take, one list of parts per
    /// variant: the models when there are any, else the primitives. Empty
    /// for other kinds.
    pub(super) fn looks(&self, kind: PropKind) -> &[Vec<Part>] {
        let (models, primitives) = match kind {
            PropKind::Tree => return &self.trees,
            PropKind::Bush => (&self.bush_models, self.bush_primitives.as_slice()),
            PropKind::Rock => (
                &self.rock_models,
                std::slice::from_ref(&self.rock_primitive),
            ),
            _ => return &[],
        };
        if models.variants.is_empty() {
            primitives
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
    let breakables = Breakables::new(&mut meshes, &mut materials, &asset_server);
    // Plants are coloured by vertex.
    let foliage = materials.add(StandardMaterial {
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
        greenery: Greenery::default(),
        dead_tree_primitives: swamp::dead_tree_looks(&mut meshes, dead_bark),
        tree_primitives: plants::tree_looks(&mut meshes, &foliage),
        bush_primitives: plants::bush_looks(&mut meshes, &foliage),
        rock_primitive: vec![(
            rock,
            stone,
            Transform::from_xyz(0.0, 0.1, 0.0).with_scale(Vec3::new(1.1, 0.75, 0.95)),
        )],
        tree_models: PropModels::load(PropKind::Tree.model_name(), &asset_server),
        bush_models: PropModels::load(PropKind::Bush.model_name(), &asset_server),
        rock_models: PropModels::load(PropKind::Rock.model_name(), &asset_server),
        dead_tree_models: PropModels::load(Some("dead_tree"), &asset_server),
        fixtures: FixtureAssets::load(&asset_server, &mut materials),
        trees: Vec::new(),
        dead_trees: 0,
        species: Default::default(),
    };
    assets.assemble_trees();
    commands.insert_resource(assets);
}

/// Turns loaded model files into the meshes and materials props draw.
pub fn resolve_prop_models(
    mut props: ResMut<PropAssets>,
    gltfs: Res<Assets<Gltf>>,
    gltf_meshes: Res<Assets<GltfMesh>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut winds: ResMut<Assets<WindMaterial>>,
    server: Res<AssetServer>,
) {
    if props.ready() {
        return;
    }
    let props = props.as_mut();
    for models in [&mut props.tree_models, &mut props.bush_models] {
        let waiting = !models.ready();
        models.resolve(&gltfs, &gltf_meshes, &server);
        if waiting && models.ready() {
            if models.names.iter().any(|name| name.starts_with("tree")) {
                thicken(models, &mut meshes, &materials);
            }
            super::leaf_normals::round_leaves(models, &mut meshes, &mut materials);
            props
                .greenery
                .add(models, &mut meshes, &materials, &mut winds);
        }
    }
    props.rock_models.resolve(&gltfs, &gltf_meshes, &server);
    props
        .dead_tree_models
        .resolve(&gltfs, &gltf_meshes, &server);
    props
        .fixtures
        .resolve(&gltfs, &gltf_meshes, &meshes, &server);
    if props.trees.is_empty() {
        props.assemble_trees();
    }
}

/// `collider` placed at `place` in its body's frame, to go on the body
/// itself. Avian rewrites the position of a collider on a child entity of
/// its body every physics step, and so refits its bounds, even when nothing
/// moved; with thousands of standing props that took most of the physics.
pub(crate) fn body_collider(collider: Collider, place: Transform) -> Collider {
    if place.translation == Vec3::ZERO && place.rotation == Quat::IDENTITY {
        collider
    } else {
        Collider::compound(vec![(place.translation, place.rotation, collider)])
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
    if let PropKind::Fixture(fixture) = prop.kind {
        fixtures::spawn(commands, &assets.fixtures, chunk, prop, fixture);
        return;
    }
    let transform = Transform::from_translation(prop.position)
        .with_rotation(Quat::from_rotation_y(prop.yaw) * Quat::from_rotation_z(prop.pitch))
        .with_scale(match prop.kind {
            PropKind::Fence => Vec3::new(prop.scale, 1.0, 1.0),
            _ => Vec3::splat(prop.scale),
        });
    let made = assets.breakables.look(prop.kind, prop.variant);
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
        (_, PropKind::Bush) => (Collider::sphere(0.7), Transform::from_xyz(0.0, 0.7, 0.0)),
        (_, PropKind::Rock) => (Collider::sphere(0.8), Transform::from_xyz(0.0, 0.1, 0.0)),
        _ => return,
    };
    commands.entity(root).insert((
        body_collider(collider, place),
        Sensor,
        CollisionEventsEnabled,
        CollisionLayers::new(GameLayer::Prop, [GameLayer::Car]),
    ));
    if let Some(((mesh, material), ..)) = made {
        commands.spawn((
            Mesh3d(mesh),
            super::DistanceFade,
            MeshMaterial3d(material),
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
    let greenery = &assets.greenery;
    let handoff = imposter.map(|imposter| imposter.handoff);
    let thinned = looks[variant]
        .iter()
        .any(|(mesh, ..)| greenery.thin.contains_key(&mesh.id()));
    let near = if thinned {
        Some(thins_at(prop.kind))
    } else {
        handoff
    };
    for (mesh, material, place) in &looks[variant] {
        let mut draw = |mesh: &Handle<Mesh>| {
            let mut part = commands.spawn((
                Mesh3d(mesh.clone()),
                super::DistanceFade,
                *place,
                ChildOf(root),
            ));
            match greenery.windy.get(&material.id()) {
                Some(windy) => {
                    part.insert((MeshMaterial3d(windy.clone()), Calm(material.clone())));
                }
                None => {
                    part.insert(MeshMaterial3d(material.clone()));
                }
            }
            part.id()
        };
        let full = draw(mesh);
        let light = thinned.then(|| draw(greenery.thin.get(&mesh.id()).unwrap_or(mesh)));
        if let Some(near) = near {
            commands.entity(full).insert(Detail::Model(near));
        }
        if let (Some(light), Some(near)) = (light, near) {
            commands
                .entity(light)
                .insert((Detail::Middle(near, handoff), StandIn));
        }
    }
    if let Some(imposter) = imposter {
        imposter.spawn(commands, root);
    }
}
