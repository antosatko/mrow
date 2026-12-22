//! What rays hit: a copy (`copies.rs`) of every opaque mesh around the
//! camera, as a child of the mesh it stands for. Land and what stands on it
//! come and go by chunk; anything else that appears is copied as it does.

use std::sync::Arc;

use bevy::{prelude::*, solari::prelude::RaytracingMesh3d};

use super::{Raytracing, copies::Copies};
use crate::{
    lamps::LampGlass,
    terrain::{ChunkCoord, TerrainChunk, TerrainFocus},
    tuning::tune,
};

/// Chunks around the camera whose land and props rays can hit.
const REACH: i32 = 5;
/// Seconds between looks at which chunks those are.
const PAUSE: f32 = 0.25;
/// How far the ground's copy lies below the ground drawn, in metres, and per
/// metre of distance: drawn more coarsely far off, ground could otherwise
/// lie below its copy and in its shade.
const SINK: f32 = 0.3;
const SINK_AWAY: f32 = 0.002;

/// A mesh for rays that the entity it is on keeps ready, as what it draws is
/// in no form to copy. In the colours of the palette.
#[derive(Component, Clone)]
pub(crate) struct RaySource {
    pub mesh: Arc<Mesh>,
    /// It is the ground, whose copy lies a little lower.
    pub ground: bool,
}

/// The copy of its parent that rays hit.
#[derive(Component)]
pub(super) struct RayCopy {
    pub ground: bool,
}

/// A chunk whose meshes have copies.
#[derive(Component)]
struct Copied;

/// Meshes whose copies must wait until they have loaded.
#[derive(Resource, Default)]
struct Waiting(Vec<Entity>);

/// The material of every `RaySource`.
#[derive(Resource)]
struct Plain(Handle<StandardMaterial>);

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Waiting>().add_systems(
        Update,
        (
            setup.run_if(not(resource_exists::<Copies>)),
            (
                clear,
                (find_chunks, find_loose, copy_waiting, sink_ground)
                    .chain()
                    .run_if(on),
            )
                .chain(),
        )
            .chain(),
    );
}

fn on(raytracing: Res<Raytracing>) -> bool {
    raytracing.0
}

fn setup(world: &mut World) {
    let copies = Copies::from_world(world);
    let plain = copies.plain(&mut world.resource_mut::<Assets<StandardMaterial>>());
    world.insert_resource(copies);
    world.insert_resource(Plain(plain));
}

/// Drops every copy when raytracing ends.
fn clear(
    raytracing: Res<Raytracing>,
    copies: Query<Entity, With<RayCopy>>,
    chunks: Query<Entity, With<Copied>>,
    mut waiting: ResMut<Waiting>,
    mut commands: Commands,
) {
    if !raytracing.is_changed() || raytracing.0 {
        return;
    }
    waiting.0.clear();
    for copy in &copies {
        commands.entity(copy).try_despawn();
    }
    for chunk in &chunks {
        commands.entity(chunk).remove::<Copied>();
    }
}

/// Copies what stands on chunks that come near, and drops the copies of
/// those that fall behind.
fn find_chunks(
    time: Res<Time<Real>>,
    focus: Res<TerrainFocus>,
    chunks: Query<(Entity, &TerrainChunk, Has<Copied>)>,
    children: Query<&Children>,
    copies: Query<(), With<RayCopy>>,
    mut waiting: ResMut<Waiting>,
    mut next: Local<f32>,
    mut commands: Commands,
) {
    if time.elapsed_secs() < *next {
        return;
    }
    *next = time.elapsed_secs() + PAUSE;
    let center = ChunkCoord::containing(focus.0).0;
    for (entity, chunk, copied) in &chunks {
        let away = (chunk.0.0 - center).length_squared();
        if !copied && away <= REACH * REACH {
            commands.entity(entity).insert(Copied);
            waiting.0.extend(children.iter_descendants(entity));
        } else if copied && away > (REACH + 1) * (REACH + 1) {
            commands.entity(entity).remove::<Copied>();
            for copy in children
                .iter_descendants(entity)
                .filter(|at| copies.contains(*at))
            {
                commands.entity(copy).try_despawn();
            }
        }
    }
}

/// Copies meshes that belong to no chunk, such as cars, as they appear, and
/// what appears on a chunk already copied.
fn find_loose(
    raytracing: Res<Raytracing>,
    fresh: Query<Entity, Added<Mesh3d>>,
    all: Query<Entity, With<Mesh3d>>,
    parents: Query<&ChildOf>,
    chunks: Query<Has<Copied>, With<TerrainChunk>>,
    mut waiting: ResMut<Waiting>,
) {
    let ours = |entity: &Entity| {
        parents
            .iter_ancestors(*entity)
            .find_map(|above| chunks.get(above).ok())
            .unwrap_or(true)
    };
    if raytracing.is_changed() {
        waiting.0.extend(all.iter().filter(ours));
    } else {
        waiting.0.extend(fresh.iter().filter(ours));
    }
}

fn copy_waiting(
    mut waiting: ResMut<Waiting>,
    sources: Query<
        (
            Option<&RaySource>,
            Option<&Mesh3d>,
            Option<&MeshMaterial3d<StandardMaterial>>,
        ),
        Without<LampGlass>,
    >,
    children: Query<&Children>,
    copied: Query<(), With<RayCopy>>,
    plain: Res<Plain>,
    mut copies: ResMut<Copies>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut commands: Commands,
) {
    let entities = std::mem::take(&mut waiting.0);
    for entity in entities {
        // Gone meanwhile, or glass that a lamp must shine through.
        let Ok((source, mesh, material)) = sources.get(entity) else {
            continue;
        };
        if children
            .get(entity)
            .is_ok_and(|below| below.iter().any(|at| copied.contains(at)))
        {
            continue;
        }
        let (mesh, paint, ground) = if let Some(source) = source {
            (
                meshes.add(Mesh::clone(&source.mesh)),
                plain.0.clone(),
                source.ground,
            )
        } else if let (Some(mesh), Some(material)) = (mesh, material) {
            let (Some(look), true) = (materials.get(&material.0), meshes.contains(&mesh.0)) else {
                waiting.0.push(entity);
                continue;
            };
            let solid = matches!(look.alpha_mode, AlphaMode::Opaque | AlphaMode::Mask(_));
            if !solid || look.unlit {
                continue;
            }
            let Some((mesh, tint)) = copies.mesh(mesh.0.id(), look, &mut meshes) else {
                continue;
            };
            let Some(paint) = copies.paint(material.0.id(), tint, &mut materials) else {
                continue;
            };
            (mesh, paint, false)
        } else {
            continue;
        };
        commands.spawn((
            RayCopy { ground },
            RaytracingMesh3d(mesh),
            MeshMaterial3d(paint),
            Transform::default(),
            ChildOf(entity),
        ));
    }
}

/// Keeps the ground's copy under the ground drawn.
fn sink_ground(
    focus: Res<TerrainFocus>,
    mut copies: Query<(&RayCopy, &GlobalTransform, &mut Transform)>,
) {
    for (copy, place, mut transform) in &mut copies {
        if !copy.ground {
            continue;
        }
        let away = place.translation().xz().distance(focus.0.xz());
        // In steps, so near chunks do not move with every frame.
        let sunk = -(tune("sink", SINK) + (away / 32.0).floor() * 32.0 * SINK_AWAY);
        if transform.translation.y != sunk {
            transform.translation.y = sunk;
        }
    }
}
