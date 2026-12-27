//! What rays hit: a copy (`copies.rs`) of every opaque mesh around the
//! camera, as a child of the mesh it stands for. Land and what stands on it
//! come and go by chunk; anything else that appears is copied as it does.

use std::{ops::Range, sync::Arc};

use bevy::{camera::visibility::VisibilityRange, prelude::*, solari::prelude::RaytracingMesh3d};

use super::{Raytracing, Tinting, copies::Copies, tints::RayPaint};
use crate::{
    camera::GameplayCamera,
    lamps::LampGlass,
    terrain::{ChunkCoord, Detail, TerrainChunk, TerrainFocus},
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
/// How far off the middle of a chunk may be for its ground to be copied in
/// every detail: about as far as it is drawn so (`terrain/lod.rs`).
const CLOSE: f32 = 110.0;

/// The ground as rays hit it, which the chunk's entity keeps ready, as what
/// is drawn is in no form to copy. In the colours of the palette.
#[derive(Component, Clone)]
pub(crate) struct RaySource {
    pub usual: Arc<Mesh>,
    /// The same with every detail, where near the camera that matters.
    pub close: Option<Arc<Mesh>>,
}

/// The copy of its parent that rays hit.
#[derive(Component)]
pub(super) struct RayCopy;

/// The versions of a ground copy.
#[derive(Component)]
struct GroundCopy {
    usual: Handle<Mesh>,
    close: Handle<Mesh>,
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
                (find_chunks, find_loose, renew, copy_waiting, sink_ground)
                    .chain()
                    .after(Tinting)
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
    meshes: Res<Assets<Mesh>>,
    mut known: ResMut<Copies>,
    mut waiting: ResMut<Waiting>,
    mut next: Local<f32>,
    mut commands: Commands,
) {
    if time.elapsed_secs() < *next {
        return;
    }
    *next = time.elapsed_secs() + PAUSE;
    known.forget_gone(&meshes);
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

/// Copies again what rays now see in another colour, and keeps copies of
/// rocks in the version that is drawn: a finer or coarser one would lie
/// partly before it and shade it.
fn renew(
    cameras: Query<&GlobalTransform, With<GameplayCamera>>,
    rocks: Query<(
        Entity,
        Ref<RayPaint>,
        &GlobalTransform,
        Option<&VisibilityRange>,
        Option<&Children>,
    )>,
    copies: Query<(), With<RayCopy>>,
    mut waiting: ResMut<Waiting>,
    mut commands: Commands,
) {
    let Ok(camera) = cameras.single() else {
        return;
    };
    for (entity, paint, place, range, children) in &rocks {
        let copy = (children.into_iter().flatten()).find(|at| copies.contains(**at));
        let wanted = range.is_none_or(|range| {
            let away = place.translation().distance(camera.translation());
            let middle = |margin: &Range<f32>| margin.start.midpoint(margin.end);
            away >= middle(&range.start_margin) && away < middle(&range.end_margin)
        });
        if copy.is_some() == wanted && !paint.is_changed() {
            continue;
        }
        if let Some(copy) = copy {
            commands.entity(*copy).try_despawn();
        }
        if wanted {
            waiting.0.push(entity);
        }
    }
}

fn copy_waiting(
    mut waiting: ResMut<Waiting>,
    sources: Query<
        (
            Option<&RaySource>,
            Option<&Mesh3d>,
            Option<&MeshMaterial3d<StandardMaterial>>,
            Option<&RayPaint>,
            Option<&Detail>,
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
    let mut entities = std::mem::take(&mut waiting.0);
    entities.sort_unstable();
    entities.dedup();
    for entity in entities {
        // Gone meanwhile, or glass that a lamp must shine through.
        let Ok((source, mesh, material, paint, detail)) = sources.get(entity) else {
            continue;
        };
        if children
            .get(entity)
            .is_ok_and(|below| below.iter().any(|at| copied.contains(at)))
        {
            continue;
        }
        let (mesh, paint) = if let Some(source) = source {
            let usual = meshes.add(Mesh::clone(&source.usual));
            let close = match &source.close {
                Some(close) => meshes.add(Mesh::clone(close)),
                None => usual.clone(),
            };
            commands.spawn((
                RayCopy,
                RaytracingMesh3d(usual.clone()),
                GroundCopy { usual, close },
                MeshMaterial3d(plain.0.clone()),
                Transform::default(),
                ChildOf(entity),
            ));
            continue;
        } else if matches!(detail, Some(Detail::Imposter(_) | Detail::Middle(..))) {
            // Drawn far off only, where rays may as well hit the version for
            // close up; close up this one would shade that.
            continue;
        } else if let (Some(mesh), Some(material)) = (
            mesh,
            paint.map(|paint| &paint.0).or(material.map(|own| &own.0)),
        ) {
            let (Some(look), true) = (materials.get(material), meshes.contains(&mesh.0)) else {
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
            let Some(paint) = copies.paint(material.id(), tint, &mut materials) else {
                continue;
            };
            (mesh, paint)
        } else {
            continue;
        };
        commands.spawn((
            RayCopy,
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
    mut copies: Query<(
        &GroundCopy,
        &GlobalTransform,
        &mut RaytracingMesh3d,
        &mut Transform,
    )>,
) {
    for (copy, place, mut mesh, mut transform) in &mut copies {
        let away = place.translation().xz().distance(focus.0.xz());
        let fitting = if away < CLOSE {
            &copy.close
        } else {
            &copy.usual
        };
        if mesh.0 != *fitting {
            mesh.0 = fitting.clone();
        }
        // In steps, so near chunks do not move with every frame.
        let sunk = -(tune("sink", SINK) + (away / 32.0).floor() * 32.0 * SINK_AWAY);
        if transform.translation.y != sunk {
            transform.translation.y = sunk;
        }
    }
}
