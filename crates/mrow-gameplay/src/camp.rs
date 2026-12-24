//! The camp of the start area, as things that break by themselves: the shed,
//! the gateway, the fire, the signpost and the barrels are cut out of its one
//! model (`tools/blender_start.py`) once that has loaded.

use avian3d::prelude::*;
use bevy::{asset::RenderAssetUsages, prelude::*};

use crate::{
    layers::GameLayer,
    terrain::{
        DistanceFade, Fixture, PropKind, StandingProp, Structure, Triangle, mesh_of, sturdiness,
        triangles,
    },
};

/// The node of the model that is drawn, and what the names of its solid
/// parts begin with.
const DRAWN: &str = "0-camp";
const SOLID: &str = "solid-";

/// The start area until its camp is set out.
#[derive(Component)]
pub(crate) struct Camp;

/// What the camp is made of, and where each stands.
const THINGS: [(PropKind, Vec3); 6] = [
    (
        PropKind::Structure(Structure::Shed),
        Vec3::new(0.0, 0.0, 11.1),
    ),
    (
        PropKind::Structure(Structure::Gateway),
        Vec3::new(0.0, 0.0, -17.0),
    ),
    (
        PropKind::Fixture(Fixture::FirePit),
        Vec3::new(8.5, 0.0, -1.5),
    ),
    (
        PropKind::Fixture(Fixture::Signpost),
        Vec3::new(-4.8, 0.0, -6.5),
    ),
    (PropKind::Fixture(Fixture::Barrel), BARRELS[0]),
    (PropKind::Fixture(Fixture::Barrel), BARRELS[1]),
];
const BARRELS: [Vec3; 2] = [Vec3::new(3.75, 0.0, 9.0), Vec3::new(4.35, 0.0, 9.35)];

/// Which of `THINGS` something of the camp at `at` belongs to.
fn thing_at(at: Vec3) -> usize {
    if at.z < -12.0 {
        1
    } else if at.x > 5.5 {
        2
    } else if at.z < 0.0 {
        3
    } else if at.x > 3.4 && at.y < 0.95 {
        // They stand under the shed's eaves.
        let [near, far] = BARRELS.map(|barrel| barrel.xz().distance_squared(at.xz()));
        if near < far { 4 } else { 5 }
    } else {
        0
    }
}

/// Puts the camp's things in the place of its model.
pub(crate) fn set_out(
    mut commands: Commands,
    camps: Query<(Entity, &Transform, &ChildOf), With<Camp>>,
    children: Query<&Children>,
    names: Query<&Name>,
    solids: Query<&Collider>,
    drawn: Query<(&Mesh3d, &MeshMaterial3d<StandardMaterial>)>,
    places: TransformHelper,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    for (camp, stands, chunk) in &camps {
        let mut parts = Vec::new();
        let mut models = Vec::new();
        for node in children.iter_descendants(camp) {
            match names.get(node) {
                Ok(name) if name.starts_with(SOLID) => parts.push(node),
                Ok(name) if name.as_str() == DRAWN => models.push(node),
                _ => {}
            }
        }
        // Until the scene is there and Avian has built the shapes.
        if models.is_empty() || !parts.iter().all(|part| solids.contains(*part)) {
            continue;
        }
        commands.entity(camp).remove::<Camp>();
        let Ok(frame) = places.compute_global_transform(camp) else {
            continue;
        };
        let place_of = |node: Entity| {
            (places.compute_global_transform(node)).map(|place| place.reparented_to(&frame))
        };

        let mut shapes: [Vec<(Vec3, Quat, Collider)>; THINGS.len()] = default();
        for &part in &parts {
            if let (Ok(shape), Ok(place)) = (solids.get(part), place_of(part)) {
                let thing = thing_at(place.translation);
                let at = place.translation - THINGS[thing].1;
                shapes[thing].push((at, place.rotation, shape.clone()));
            }
        }
        let mut looks: [Vec<(Mesh, Handle<StandardMaterial>)>; THINGS.len()] = default();
        for part in (models.iter()).flat_map(|model| children.iter_descendants(*model)) {
            let (Ok((mesh, material)), Ok(place)) = (drawn.get(part), place_of(part)) else {
                continue;
            };
            let Some(mesh) = meshes.get(&mesh.0) else {
                continue;
            };
            let mut shares: [Vec<Triangle>; THINGS.len()] = default();
            for triangle in triangles(mesh, &place) {
                let middle = (triangle[0].at + triangle[1].at + triangle[2].at) / 3.0;
                shares[thing_at(middle)].push(triangle);
            }
            for (thing, share) in shares.iter().enumerate() {
                if !share.is_empty() {
                    let mut mesh = mesh_of(share, THINGS[thing].1);
                    // Kept here too, to be broken up (`terrain/shatter.rs`).
                    mesh.asset_usage = RenderAssetUsages::all();
                    looks[thing].push((mesh, material.0.clone()));
                }
            }
        }
        if looks.iter().any(Vec::is_empty) || shapes.iter().any(Vec::is_empty) {
            warn!("The camp's model does not match `camp.rs`; it stays in one piece");
            continue;
        }

        for node in parts.into_iter().chain(models) {
            commands.entity(node).despawn();
        }
        for (((kind, at), shapes), looks) in THINGS.into_iter().zip(shapes).zip(looks) {
            let mut thing = commands.spawn((
                Name::new("Camp"),
                stands.mul_transform(Transform::from_translation(at)),
                Visibility::default(),
                RigidBody::Static,
                StandingProp { kind, scale: 1.0 },
                Collider::compound(shapes),
                ChildOf(chunk.parent()),
            ));
            if let Some(sturdy) = sturdiness(kind) {
                thing.insert((sturdy, Structure::layers()));
            } else {
                thing.insert((
                    Sensor,
                    CollisionEventsEnabled,
                    CollisionLayers::new(GameLayer::Prop, [GameLayer::Car]),
                ));
            }
            thing.with_children(|thing| {
                for (mesh, material) in looks {
                    thing.spawn((
                        Mesh3d(meshes.add(mesh)),
                        MeshMaterial3d(material),
                        DistanceFade,
                    ));
                }
            });
        }
    }
}
