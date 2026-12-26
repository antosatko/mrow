//! Showing the Spires around the car: which rocks, viaducts and waterfalls
//! are built, how finely, and when they go again. What they are comes from
//! `terrain/spires/`; each piece is built on the async task pool, the nearest
//! first.

mod look;

use std::collections::{HashMap, HashSet};

use avian3d::prelude::*;
use bevy::{
    camera::visibility::VisibilityRange,
    light::NotShadowCaster,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
};
use mrow_core::state::AppState;

use crate::{
    GameplaySet,
    bridges::{BridgeAssets, COBBLES_TILE, STONES_TILE},
    particles::{self, Particles},
    settings::PlayerSettings,
    terrain::{
        Imposters, PropAssets, PropPlacement, Spires, SpiresPart, SpiresPiece, SpiresShape,
        Terrain, TerrainFocus, WATER_LEVEL, spawn_prop, visible_range,
    },
};
use look::SpiresLook;

/// Pieces built at once.
const TASKS: usize = 3;
/// Pieces shown in one frame: each may bring a hundred trees.
const SHOWN: usize = 2;
/// How far from a rock's side it hands over to its coarse mesh, and over how
/// many metres.
const HANDOFF: f32 = 130.0;
const BAND: f32 = 24.0;
/// How much farther fine rock is built, and kept.
const EARLY: f32 = 50.0;
const KEEP: f32 = 60.0;
/// Handoffs are rounded up to this, as Bevy never frees a range (see
/// `terrain/lod.rs`).
const STEP: f32 = 16.0;
/// Pieces this near must stand before play starts.
const NEAR: f32 = 90.0;
/// How far off the ways from a crossing to the roads are worked out ahead,
/// from its middle.
const AHEAD: f32 = 4500.0;

pub(crate) struct SpiresPlugin;

impl Plugin for SpiresPlugin {
    fn build(&self, app: &mut App) {
        crate::graphics::redraw_with_mirrors::<look::RockMaterial>(app);
        app.add_plugins(look::plugin)
            .init_resource::<SpiresShown>()
            .add_systems(OnEnter(AppState::Loading), forget)
            .add_systems(OnExit(AppState::InGame), forget)
            .add_systems(
                Update,
                (find, build, show, look::wet_the_rock)
                    .chain()
                    .in_set(GameplaySet::Simulation)
                    .run_if(|state: Res<State<AppState>>| {
                        matches!(state.get(), AppState::Loading | AppState::InGame)
                    })
                    .run_if(resource_exists::<SpiresLook>),
            )
            .add_systems(
                Update,
                spray
                    .in_set(GameplaySet::Simulation)
                    .run_if(in_state(AppState::InGame)),
            );
    }
}

/// Where one mesh of a piece is at.
#[derive(Default)]
enum Stage {
    #[default]
    Absent,
    Building(Task<Built>),
    Shown(Entity),
}

impl Stage {
    fn absent(&self) -> bool {
        matches!(self, Self::Absent)
    }

    fn clear(&mut self, commands: &mut Commands) {
        if let Self::Shown(entity) = std::mem::take(self) {
            commands.entity(entity).try_despawn();
        }
    }
}

/// A piece of a crossing in reach.
struct Standing {
    piece: SpiresPiece,
    /// The coarse mesh of a rock, or all of anything else.
    whole: Stage,
    /// A rock's fine mesh and its collider, a child of `whole`.
    fine: Stage,
}

/// Where a waterfall lands: how far it falls and how wide it is, in metres,
/// and the way it looks, about its rock.
#[derive(Component, Clone, Copy)]
pub(crate) struct Waterfall {
    pub height: f32,
    wide: f32,
    out: Vec3,
}

/// What a task makes. Meshes are placed about the piece's middle.
enum Built {
    Rock {
        mesh: Mesh,
        /// Of the fine mesh alone.
        collider: Option<Collider>,
        /// With the coarse mesh.
        plants: Vec<PropPlacement>,
        /// The falls down it, with the coarse mesh: they come and go with
        /// the rock.
        falls: Vec<(Mesh, Waterfall, Vec3)>,
    },
    Viaduct {
        deck: Mesh,
        stone: Mesh,
        collider: Option<Collider>,
    },
}

/// The Spires standing around the car.
#[derive(Resource, Default)]
pub(crate) struct SpiresShown {
    crossings: HashMap<IVec2, (std::sync::Arc<Spires>, Vec<Standing>)>,
    /// Crossings whose ways on have been asked for.
    prepared: HashSet<IVec2>,
}

impl SpiresShown {
    /// Whether everything near `at` stands that a car could hit or drive on.
    pub(crate) fn ready_around(&self, at: Vec3, terrain: &Terrain) -> bool {
        let at = at.xz();
        (terrain
            .height
            .biomes
            .crossings(at - NEAR, at + NEAR, 1500.0))
        .iter()
        .filter(|(_, crossing)| crossing.claims(at, NEAR))
        .all(|(cell, crossing)| {
            let local = crossing.to_local(at);
            self.crossings.get(cell).is_some_and(|(_, pieces)| {
                pieces.iter().all(|standing| {
                    let far = off(&standing.piece, local) > NEAR;
                    let stands = match standing.piece.part {
                        SpiresPart::Rock(_) => &standing.fine,
                        _ => &standing.whole,
                    };
                    far || matches!(stands, Stage::Shown(_))
                })
            })
        })
    }
}

/// How far `at` is from the box around `piece`, both in the crossing's frame.
fn off(piece: &SpiresPiece, at: Vec2) -> f32 {
    at.distance(at.clamp(piece.low, piece.high))
}

fn middle(piece: &SpiresPiece) -> Vec2 {
    (piece.low + piece.high) / 2.0
}

/// How far from its middle a rock hands over to its coarse mesh.
fn handoff(piece: &SpiresPiece) -> f32 {
    let far = piece.low.distance(piece.high) / 2.0 + HANDOFF;
    (far / STEP).ceil() * STEP
}

fn forget(mut shown: ResMut<SpiresShown>) {
    *shown = default();
}

/// Lists the pieces of crossings that come into view, and drops those that
/// leave it.
fn find(
    mut shown: ResMut<SpiresShown>,
    terrain: Res<Terrain>,
    focus: Res<TerrainFocus>,
    settings: Res<PlayerSettings>,
    mut commands: Commands,
) {
    let at = focus.0.xz();
    let view = visible_range(settings.graphics.view_chunks()).y;
    let biomes = &terrain.height.biomes;
    let near = biomes.crossings(at, at, AHEAD);
    for (cell, _) in &near {
        if shown.prepared.insert(*cell) {
            // The first chunk to need them would wait for them otherwise.
            let (height, cell) = (terrain.height.clone(), *cell);
            AsyncComputeTaskPool::get()
                .spawn(async move { height.roads.prepare_sea_road(cell, &height) })
                .detach();
        }
    }
    for (cell, crossing) in near {
        if crossing.claims(at, view) && !shown.crossings.contains_key(&cell) {
            let pieces = (crossing.pieces().into_iter())
                .map(|piece| Standing {
                    piece,
                    whole: default(),
                    fine: default(),
                })
                .collect();
            shown.crossings.insert(cell, (crossing, pieces));
        }
    }
    shown.crossings.retain(|_, (crossing, pieces)| {
        let keep = crossing.claims(at, view + 200.0);
        if !keep {
            for standing in pieces {
                standing.whole.clear(&mut commands);
            }
        }
        keep
    });
}

/// Starts on the nearest pieces still to build, and drops what is out of
/// reach.
fn build(
    mut shown: ResMut<SpiresShown>,
    focus: Res<TerrainFocus>,
    settings: Res<PlayerSettings>,
    mut commands: Commands,
) {
    let view = visible_range(settings.graphics.view_chunks()).y;
    let mut busy = 0;
    let mut wanted = Vec::new();
    for (cell, (crossing, pieces)) in &mut shown.crossings {
        let at = crossing.to_local(focus.0.xz());
        for (index, standing) in pieces.iter_mut().enumerate() {
            let away = off(&standing.piece, at);
            let rock = matches!(standing.piece.part, SpiresPart::Rock(_));
            let from_middle = middle(&standing.piece).distance(at);
            let fine = handoff(&standing.piece) + BAND + EARLY;
            if away > view + KEEP {
                standing.whole.clear(&mut commands);
                standing.fine = Stage::Absent;
            } else if away < view && standing.whole.absent() {
                wanted.push((away, *cell, index, false));
            }
            if rock && from_middle > fine + KEEP {
                if let Stage::Shown(whole) = &standing.whole
                    && !standing.fine.absent()
                {
                    commands.entity(*whole).try_insert(coarse_range(None, view));
                }
                standing.fine.clear(&mut commands);
            } else if rock
                && from_middle < fine
                && standing.fine.absent()
                // It hangs on the coarse one, which comes first.
                && !standing.whole.absent()
            {
                wanted.push((away, *cell, index, true));
            }
            busy += [&standing.whole, &standing.fine]
                .into_iter()
                .filter(|stage| matches!(stage, Stage::Building(_)))
                .count();
        }
    }
    wanted.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, cell, index, fine) in wanted.into_iter().take(TASKS.saturating_sub(busy)) {
        let Some((crossing, pieces)) = shown.crossings.get_mut(&cell) else {
            continue;
        };
        let standing = &mut pieces[index];
        let (crossing, piece) = (crossing.clone(), standing.piece);
        let task = AsyncComputeTaskPool::get().spawn(async move { make(&crossing, &piece, fine) });
        let stage = if fine {
            &mut standing.fine
        } else {
            &mut standing.whole
        };
        *stage = Stage::Building(task);
    }
}

/// Builds one mesh of `piece`, about its middle.
fn make(crossing: &Spires, piece: &SpiresPiece, fine: bool) -> Built {
    let middle = middle(piece).extend(0.0).xzy();
    match piece.part {
        SpiresPart::Rock(index) => {
            let shape = crossing.rock(index, !fine);
            let (mut plants, mut falls) = (Vec::new(), Vec::new());
            if !fine {
                plants = crossing.plants(index, &shape);
                for plant in &mut plants {
                    plant.position -= middle;
                }
                falls = (crossing.falls(index).into_iter())
                    .map(|fall| {
                        let foot = fall.foot.extend(WATER_LEVEL + 3.0).xzy() - middle;
                        let top = fall.water.positions.iter().map(|p| p.y);
                        let height = top.fold(WATER_LEVEL, f32::max) - WATER_LEVEL;
                        let lands = Waterfall {
                            height,
                            wide: fall.wide,
                            out: fall.out.extend(0.0).xzy(),
                        };
                        (mesh(fall.water, middle, 1.0), lands, foot)
                    })
                    .collect();
            }
            Built::Rock {
                collider: fine.then(|| solid(&[&shape], middle)).flatten(),
                mesh: mesh(shape, middle, 1.0),
                plants,
                falls,
            }
        }
        SpiresPart::Viaduct(first, last) => {
            let viaduct = crossing.viaduct(first, last);
            Built::Viaduct {
                collider: solid(&[&viaduct.deck, &viaduct.stone], middle),
                deck: tangents(mesh(viaduct.deck, middle, 1.0 / COBBLES_TILE)),
                stone: tangents(mesh(viaduct.stone, middle, 1.0 / STONES_TILE)),
            }
        }
    }
}

/// Smooth over the seams between triangles, as the ground is.
fn solid(shapes: &[&SpiresShape], middle: Vec3) -> Option<Collider> {
    let mut points = Vec::new();
    let mut triangles = Vec::new();
    for shape in shapes {
        let first = points.len() as u32;
        points.extend(shape.positions.iter().map(|p| *p - middle));
        let corners = shape.indices.chunks_exact(3);
        triangles.extend(corners.map(|t| [t[0] + first, t[1] + first, t[2] + first]));
    }
    Collider::try_trimesh_with_config(points, triangles, TrimeshFlags::FIX_INTERNAL_EDGES)
        .inspect_err(|error| warn!("A piece of the Spires is not solid: {error}"))
        .ok()
}

fn mesh(shape: SpiresShape, middle: Vec3, scale: f32) -> Mesh {
    let place = |p: Vec3| (p - middle).to_array();
    let positions: Vec<_> = shape.positions.into_iter().map(place).collect();
    let uvs: Vec<_> = shape
        .uvs
        .iter()
        .map(|uv| (*uv * scale).to_array())
        .collect();
    Mesh::new(PrimitiveTopology::TriangleList, crate::graphics::BUILT_MESH)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, shape.normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_indices(Indices::U32(shape.indices))
}

fn tangents(mut mesh: Mesh) -> Mesh {
    if let Err(error) = mesh.generate_tangents() {
        warn!("A viaduct has no tangents, so it looks flat: {error}");
    }
    mesh
}

/// Where a coarse mesh draws: from the handoff `from`, if the fine one
/// stands, out to where the land is gone.
fn coarse_range(from: Option<f32>, view: f32) -> VisibilityRange {
    // Dithered by the distance to the rock's origin, as the shader does.
    let near = from.unwrap_or(0.0);
    let band = if from.is_some() { BAND } else { 0.0 };
    VisibilityRange {
        start_margin: near..near + band,
        end_margin: view.max(near + band)..view.max(near + band) + BAND * 4.0,
        use_aabb: false,
    }
}

/// Puts up what is built.
fn show(
    mut shown: ResMut<SpiresShown>,
    settings: Res<PlayerSettings>,
    look: Res<SpiresLook>,
    bridges: Res<BridgeAssets>,
    props: Res<PropAssets>,
    imposters: Res<Imposters>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut commands: Commands,
) {
    if !props.ready() || !imposters.ready() {
        return;
    }
    let view = visible_range(settings.graphics.view_chunks()).y;
    let mut count = 0;
    for (crossing, pieces) in shown.crossings.values_mut() {
        for standing in pieces {
            if count >= SHOWN {
                return;
            }
            let piece = standing.piece;
            if let Stage::Building(task) = &mut standing.whole
                && let Some(built) = block_on(poll_once(task))
            {
                count += 1;
                let root = commands
                    .spawn((
                        Name::new(format!("Spires {:?}", piece.part)),
                        crossing.transform_at(middle(&piece)),
                        Visibility::default(),
                        RigidBody::Static,
                        DespawnOnExit::<AppState>(AppState::InGame),
                    ))
                    .id();
                standing.whole = Stage::Shown(root);
                match built {
                    Built::Rock {
                        mesh,
                        plants,
                        falls,
                        ..
                    } => {
                        commands.entity(root).insert((
                            Mesh3d(meshes.add(mesh)),
                            MeshMaterial3d(look.rock.clone()),
                            coarse_range(None, view),
                        ));
                        for plant in plants {
                            spawn_prop(&mut commands, &props, &imposters, root, plant);
                        }
                        for (_, fall, foot) in &falls {
                            commands.spawn((
                                *fall,
                                Transform::from_translation(*foot),
                                ChildOf(root),
                            ));
                        }
                        for (mesh, ..) in falls {
                            commands.spawn((
                                Mesh3d(meshes.add(mesh)),
                                MeshMaterial3d(look.water.clone()),
                                NotShadowCaster,
                                coarse_range(None, view),
                                Transform::default(),
                                ChildOf(root),
                            ));
                        }
                    }
                    Built::Viaduct {
                        deck,
                        stone,
                        collider,
                    } => {
                        if let Some(collider) = collider {
                            commands.entity(root).insert(collider);
                        }
                        let parts = [(deck, &bridges.cobbles), (stone, &bridges.stones)];
                        for (mesh, material) in parts {
                            commands.spawn((
                                Mesh3d(meshes.add(mesh)),
                                MeshMaterial3d(material.clone()),
                                Transform::default(),
                                ChildOf(root),
                            ));
                        }
                    }
                }
            }
            // The fine mesh is the coarse one's child, so it waits for it.
            if let Stage::Shown(root) = standing.whole
                && let Stage::Building(task) = &mut standing.fine
                && let Some(built) = block_on(poll_once(task))
            {
                count += 1;
                let Built::Rock { mesh, collider, .. } = built else {
                    continue;
                };
                let from = handoff(&piece);
                let mut fine = commands.spawn((
                    Name::new("Close"),
                    Mesh3d(meshes.add(mesh)),
                    MeshMaterial3d(look.rock.clone()),
                    VisibilityRange {
                        start_margin: 0.0..0.0,
                        end_margin: from..from + BAND,
                        use_aabb: false,
                    },
                    Transform::default(),
                    ChildOf(root),
                ));
                if let Some(collider) = collider {
                    fine.insert(collider);
                }
                standing.fine = Stage::Shown(fine.id());
                commands.entity(root).insert(coarse_range(Some(from), view));
            }
        }
    }
}

/// How far away the spray of the waterfalls shows.
const SPRAY_SEEN: f32 = 900.0;

/// Spray and vapour where the waterfalls land.
fn spray(
    time: Res<Time<avian3d::prelude::Physics>>,
    mut particles: ResMut<Particles>,
    falls: Query<(&Waterfall, &GlobalTransform)>,
) {
    // A slow frame need not make up for all it missed.
    let dt = time.delta_secs().min(0.05);
    for (fall, place) in &falls {
        let foot = place.translation().with_y(WATER_LEVEL);
        if dt > 0.0 && particles.seen_within(foot, SPRAY_SEEN) {
            let out = place.rotation() * fall.out;
            particles::waterfall(&mut particles, foot, out, fall.wide, fall.height, dt);
        }
    }
}
