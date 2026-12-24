//! Shows the rock of the Reefs around the car: which pieces are built, how
//! finely, and when they go again. What they are comes from
//! `terrain/reefs/`; each is built on the async task pool, nearest first.

use std::{collections::HashMap, sync::Arc};

use avian3d::prelude::*;
use bevy::{
    camera::visibility::VisibilityRange,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
};
use mrow_core::state::AppState;

use super::look::{self, RockMaterial};
use crate::{
    settings::PlayerSettings,
    terrain::{Reef, ReefPart, SpiresShape, Terrain, TerrainFocus, TerrainMaterial, visible_range},
};

/// Pieces built at once, and shown in one frame.
const TASKS: usize = 3;
const SHOWN: usize = 3;
/// How far from a piece's side it hands over to its coarse mesh, and over
/// how many metres.
const HANDOFF: f32 = 95.0;
const BAND: f32 = 20.0;
/// How much farther fine rock is built, and kept.
const EARLY: f32 = 40.0;
const KEEP: f32 = 60.0;
/// Handoffs are rounded up to this, as Bevy never frees a range (see
/// `terrain/lod.rs`).
const STEP: f32 = 16.0;
/// Pieces this near must stand before play starts.
const NEAR: f32 = 35.0;

#[derive(Default)]
enum Stage {
    #[default]
    Absent,
    Building(Task<(Mesh, Option<Collider>)>),
    Shown(Entity),
}

impl Stage {
    fn clear(&mut self, commands: &mut Commands) {
        if let Self::Shown(entity) = std::mem::take(self) {
            commands.entity(entity).try_despawn();
        }
    }
}

struct Standing {
    part: ReefPart,
    /// Its bounds in the coast's frame.
    low: Vec2,
    high: Vec2,
    coarse: Stage,
    /// The fine mesh and its collider, a child of `coarse`.
    fine: Stage,
}

impl Standing {
    fn off(&self, at: Vec2) -> f32 {
        at.distance(at.clamp(self.low, self.high))
    }

    fn middle(&self) -> Vec2 {
        (self.low + self.high) / 2.0
    }

    /// How far from its middle it hands over to its coarse mesh.
    fn handoff(&self) -> f32 {
        let far = self.low.distance(self.high) / 2.0 + HANDOFF;
        (far / STEP).ceil() * STEP
    }
}

struct Coast {
    reef: Arc<Reef>,
    pieces: Vec<Standing>,
    rock: Handle<RockMaterial>,
    basalt: Handle<RockMaterial>,
}

/// The coasts whose rocks are listed, and those being worked out.
#[derive(Resource, Default)]
pub(crate) struct ReefRocks {
    coasts: HashMap<IVec2, Coast>,
    listing: HashMap<IVec2, Task<Vec<(ReefPart, Vec2, Vec2)>>>,
}

impl ReefRocks {
    /// Whether every rock near `at` stands that a car could hit.
    pub(crate) fn ready_around(&self, at: Vec3, terrain: &Terrain) -> bool {
        let at = at.xz();
        (terrain.height.biomes.reefs(at, at, 1500.0).iter())
            .filter(|(_, reef)| reef.claims(at, NEAR))
            .all(|(cell, reef)| {
                let local = reef.to_local(at);
                self.coasts.get(cell).is_some_and(|coast| {
                    (coast.pieces.iter()).all(|piece| {
                        piece.off(local) > NEAR || matches!(piece.fine, Stage::Shown(_))
                    })
                })
            })
    }
}

pub(super) fn forget(mut rocks: ResMut<ReefRocks>) {
    *rocks = default();
}

/// Lists the rocks of coasts that come into view, and drops those that leave
/// it.
pub(super) fn find(
    mut rocks: ResMut<ReefRocks>,
    terrain: Res<Terrain>,
    focus: Res<TerrainFocus>,
    settings: Res<PlayerSettings>,
    ground: Res<TerrainMaterial>,
    grounds: Res<Assets<crate::terrain::GroundMaterial>>,
    mut materials: ResMut<Assets<RockMaterial>>,
    mut commands: Commands,
) {
    if !ground.textures_ready() {
        return;
    }
    let Some(textures) = ground.textures(&grounds) else {
        return;
    };
    let at = focus.0.xz();
    let view = visible_range(settings.graphics.view_chunks()).y;
    let rocks = &mut *rocks;
    for (cell, reef) in terrain.height.biomes.reefs(at, at, view + 1500.0) {
        if !reef.claims(at, view) || rocks.coasts.contains_key(&cell) {
            continue;
        }
        // Laying out a coast and its waves takes a while the first time.
        let listing = rocks.listing.entry(cell).or_insert_with(|| {
            let reef = reef.clone();
            AsyncComputeTaskPool::get().spawn(async move {
                reef.strikes();
                reef.parts()
            })
        });
        let Some(parts) = block_on(poll_once(listing)) else {
            continue;
        };
        rocks.listing.remove(&cell);
        let pieces = (parts.into_iter())
            .map(|(part, low, high)| Standing {
                part,
                low,
                high,
                coarse: default(),
                fine: default(),
            })
            .collect();
        let mut mix = |basalt| materials.add(look::rock(&textures, reef.dip(), basalt));
        let (rock, basalt) = (mix(false), mix(true));
        rocks.coasts.insert(
            cell,
            Coast {
                reef,
                pieces,
                rock,
                basalt,
            },
        );
    }
    rocks.coasts.retain(|_, coast| {
        let keep = coast.reef.claims(at, view + 200.0);
        if !keep {
            for piece in &mut coast.pieces {
                piece.coarse.clear(&mut commands);
            }
        }
        keep
    });
}

/// Starts on the nearest pieces still to build, and drops what is out of
/// reach.
pub(super) fn build(
    mut rocks: ResMut<ReefRocks>,
    focus: Res<TerrainFocus>,
    settings: Res<PlayerSettings>,
    mut commands: Commands,
) {
    let view = visible_range(settings.graphics.view_chunks()).y;
    let mut busy = 0;
    let mut wanted = Vec::new();
    for (cell, coast) in &mut rocks.coasts {
        let at = coast.reef.to_local(focus.0.xz());
        for (index, piece) in coast.pieces.iter_mut().enumerate() {
            let away = piece.off(at);
            let from_middle = piece.middle().distance(at);
            let near = piece.handoff() + BAND + EARLY;
            if away > view + KEEP {
                piece.coarse.clear(&mut commands);
                piece.fine = Stage::Absent;
            } else if away < view && matches!(piece.coarse, Stage::Absent) {
                wanted.push((away, *cell, index, false));
            }
            if from_middle > near + KEEP {
                if let (Stage::Shown(coarse), Stage::Shown(_)) = (&piece.coarse, &piece.fine) {
                    commands.entity(*coarse).try_insert(range(None, view));
                }
                piece.fine.clear(&mut commands);
            } else if from_middle < near
                && matches!(piece.fine, Stage::Absent)
                && !matches!(piece.coarse, Stage::Absent)
            {
                wanted.push((away, *cell, index, true));
            }
            busy += [&piece.coarse, &piece.fine]
                .into_iter()
                .filter(|stage| matches!(stage, Stage::Building(_)))
                .count();
        }
    }
    wanted.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, cell, index, fine) in wanted.into_iter().take(TASKS.saturating_sub(busy)) {
        let Some(coast) = rocks.coasts.get_mut(&cell) else {
            continue;
        };
        let reef = coast.reef.clone();
        let piece = &mut coast.pieces[index];
        let (part, middle) = (piece.part, piece.middle());
        let task = AsyncComputeTaskPool::get().spawn(async move {
            let shape = reef.rock(part, middle, fine);
            let collider = fine.then(|| solid(&shape)).flatten();
            (mesh(shape), collider)
        });
        let stage = if fine {
            &mut piece.fine
        } else {
            &mut piece.coarse
        };
        *stage = Stage::Building(task);
    }
}

/// Smooth over the seams between triangles, as the ground is.
fn solid(shape: &SpiresShape) -> Option<Collider> {
    let corners = shape.indices.chunks_exact(3);
    let triangles: Vec<_> = corners.map(|t| [t[0], t[1], t[2]]).collect();
    if triangles.is_empty() {
        return None;
    }
    Collider::try_trimesh_with_config(
        shape.positions.clone(),
        triangles,
        TrimeshFlags::FIX_INTERNAL_EDGES,
    )
    .inspect_err(|error| warn!("A rock of the Reefs is not solid: {error}"))
    .ok()
}

fn mesh(shape: SpiresShape) -> Mesh {
    Mesh::new(PrimitiveTopology::TriangleList, crate::graphics::BUILT_MESH)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, shape.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, shape.normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, shape.uvs)
        .with_inserted_indices(Indices::U32(shape.indices))
}

/// Where a coarse mesh draws: from the handoff `from`, if the fine one
/// stands, out to where the land is gone.
fn range(from: Option<f32>, view: f32) -> VisibilityRange {
    let near = from.unwrap_or(0.0);
    let band = if from.is_some() { BAND } else { 0.0 };
    let far = view.max(near + band);
    VisibilityRange {
        start_margin: near..near + band,
        end_margin: far..far + BAND * 4.0,
        use_aabb: false,
    }
}

/// Puts up what is built.
pub(super) fn show(
    mut rocks: ResMut<ReefRocks>,
    settings: Res<PlayerSettings>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut commands: Commands,
) {
    let view = visible_range(settings.graphics.view_chunks()).y;
    let mut count = 0;
    for coast in rocks.coasts.values_mut() {
        for piece in &mut coast.pieces {
            if count >= SHOWN {
                return;
            }
            let material = match piece.part {
                ReefPart::Basalt(_) => &coast.basalt,
                _ => &coast.rock,
            };
            if let Stage::Building(task) = &mut piece.coarse
                && let Some((mesh, _)) = block_on(poll_once(task))
            {
                count += 1;
                let at = coast.reef.to_world(piece.middle());
                let root = commands.spawn((
                    Name::new(format!("Reefs {:?}", piece.part)),
                    Transform::from_translation(at.extend(0.0).xzy()),
                    Visibility::default(),
                    RigidBody::Static,
                    Mesh3d(meshes.add(mesh)),
                    MeshMaterial3d(material.clone()),
                    range(None, view),
                    DespawnOnExit::<AppState>(AppState::InGame),
                ));
                piece.coarse = Stage::Shown(root.id());
            }
            // The fine mesh is the coarse one's child, so it waits for it.
            if let Stage::Shown(root) = piece.coarse
                && let Stage::Building(task) = &mut piece.fine
                && let Some((mesh, collider)) = block_on(poll_once(task))
            {
                count += 1;
                let from = piece.handoff();
                let mut fine = commands.spawn((
                    Name::new("Close"),
                    Mesh3d(meshes.add(mesh)),
                    MeshMaterial3d(material.clone()),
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
                piece.fine = Stage::Shown(fine.id());
                commands.entity(root).insert(range(Some(from), view));
            }
        }
    }
}
