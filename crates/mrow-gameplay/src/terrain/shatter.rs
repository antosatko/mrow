//! Fixtures that break into pieces: stones, shrines, boats, statues and the
//! like, and structures (`structures.rs`), shot down or driven into hard
//! enough. The pieces are cut from the
//! model itself, so they keep its textures.

use std::collections::HashMap;

use avian3d::prelude::*;
use bevy::{
    mesh::{Indices, PrimitiveTopology, VertexAttributeValues},
    prelude::*,
};
use mrow_core::state::AppState;

use super::{
    DistanceFade, PropKind, SplitMix,
    breakables::Fragment,
    debris::{Debris, StandingProp, topple},
    fixtures::Fixture,
};
use crate::{
    camera::CameraShake,
    car::{Car, CarHit},
    layers::GameLayer,
};

/// Fewest and most pieces, and about how many metres each is across.
const PIECES: (f32, f32) = (7.0, 16.0);
const ACROSS: f32 = 0.55;
/// Triangles longer than this share of a piece are cut up first.
const CUT: f32 = 0.8;
const MOST_TRIANGLES: usize = 24_000;
/// Share of the momentum something takes to break that the car loses, and
/// most of its speed it can lose; what of that hurts it.
const TOLL: f32 = 0.45;
const MOST_LOST: f32 = 0.45;
const HURT: f32 = 0.35;

/// A collider that a car breaks what it belongs to by driving into, with this
/// much momentum (N·s).
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct Sturdy(pub f32);

/// A body that a car has just broken, moving like this, and its mass. None of
/// its colliders holds the car any longer.
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct Smashed {
    pub velocity: Vec3,
    pub mass: f32,
}

impl Fixture {
    /// For what stands solid but can be broken: the weapon damage and the
    /// momentum (N·s) that takes.
    pub(super) fn sturdiness(self) -> Option<(f32, f32)> {
        Some(match self {
            Self::Rowboat => (25.0, 7_000.0),
            Self::UtilityBox => (25.0, 9_000.0),
            Self::FarmStand => (35.0, 9_000.0),
            Self::WayShrine => (35.0, 10_000.0),
            Self::HuntingStand => (35.0, 10_000.0),
            Self::FirePit => (40.0, 14_000.0),
            Self::HayWagon => (40.0, 14_000.0),
            Self::GatePost => (50.0, 14_000.0),
            Self::RuneStone => (80.0, 17_000.0),
            Self::Statue => (90.0, 19_000.0),
            Self::SerpentPillar => (100.0, 20_000.0),
            Self::Barrier => (90.0, 26_000.0),
            Self::Trailer => (90.0, 26_000.0),
            Self::Bandstand => (160.0, 30_000.0),
            Self::Tractor => (150.0, 34_000.0),
            _ => return None,
        })
    }
}

impl PropKind {
    /// For what stands solid but can be broken: the weapon damage and the
    /// momentum (N·s) that takes.
    pub(super) fn sturdiness(self) -> Option<(f32, f32)> {
        match self {
            Self::Fixture(fixture) => fixture.sturdiness(),
            Self::Structure(structure) => Some(structure.sturdiness()),
            _ => None,
        }
    }

    /// Whether it breaks into pieces of its model instead of falling over.
    pub(super) fn shatters(self) -> bool {
        self == Self::Fixture(Fixture::Cairn) || self.sturdiness().is_some()
    }
}

/// What lets a car break something of `kind`, if one can.
pub(crate) fn sturdiness(kind: PropKind) -> Option<Sturdy> {
    kind.sturdiness().map(|(_, momentum)| Sturdy(momentum))
}

/// Breaks what the car went through, and takes the toll on the car.
pub(super) fn smash(
    mut commands: Commands,
    smashed: Query<(Entity, &Smashed, &StandingProp, &GlobalTransform)>,
    mut cars: Query<&mut LinearVelocity, With<Car>>,
    mut shake: ResMut<CameraShake>,
    mut hits: MessageWriter<CarHit>,
) {
    for (root, smashed, prop, global) in &smashed {
        let Some((_, momentum)) = prop.kind.sturdiness() else {
            continue;
        };
        let push = smashed.velocity * 0.6 + Vec3::Y * 1.5;
        topple(&mut commands, root, root, global, *prop, push);
        let speed = smashed.velocity.length().max(0.1);
        let lost = (momentum * TOLL / smashed.mass.max(1.0)).min(speed * MOST_LOST);
        if let Ok(mut velocity) = cars.single_mut() {
            velocity.0 *= 1.0 - lost / speed;
        }
        hits.write(CarHit {
            impact: lost * HURT,
        });
        shake.add((0.2 + lost * 0.05).min(0.6));
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Corner {
    pub at: Vec3,
    normal: Vec3,
    uv: Vec2,
}

impl Corner {
    fn between(self, other: Self) -> Self {
        Self {
            at: self.at.midpoint(other.at),
            normal: (self.normal + other.normal).normalize_or(self.normal),
            uv: self.uv.midpoint(other.uv),
        }
    }
}

pub(crate) type Triangle = [Corner; 3];

/// The triangles of `mesh`, moved by `place`.
pub(crate) fn triangles(mesh: &Mesh, place: &Transform) -> Vec<Triangle> {
    let (
        Some(VertexAttributeValues::Float32x3(positions)),
        Some(VertexAttributeValues::Float32x3(normals)),
        Some(VertexAttributeValues::Float32x2(uvs)),
        Some(indices),
    ) = (
        mesh.attribute(Mesh::ATTRIBUTE_POSITION),
        mesh.attribute(Mesh::ATTRIBUTE_NORMAL),
        mesh.attribute(Mesh::ATTRIBUTE_UV_0),
        mesh.indices(),
    )
    else {
        return Vec::new();
    };
    let corner = |i: usize| Corner {
        at: place.transform_point(positions[i].into()),
        normal: place.rotation * Vec3::from(normals[i]),
        uv: uvs[i].into(),
    };
    let indices: Vec<usize> = indices.iter().collect();
    (indices.as_chunks::<3>().0.iter())
        .map(|t| t.map(corner))
        .collect()
}

/// Halves triangles across their longest side until none is over `longest`.
fn cut_up(mut waiting: Vec<Triangle>, longest: f32) -> Vec<Triangle> {
    let mut done = Vec::with_capacity(waiting.len());
    while let Some(triangle) = waiting.pop() {
        let side = |i: usize| triangle[i].at.distance_squared(triangle[(i + 1) % 3].at);
        let long = (0..3)
            .max_by(|a, b| side(*a).total_cmp(&side(*b)))
            .unwrap_or(0);
        if side(long) <= longest * longest || done.len() + waiting.len() > MOST_TRIANGLES {
            done.push(triangle);
            continue;
        }
        let [a, b, c] = [0, 1, 2].map(|i| triangle[(long + i) % 3]);
        let middle = a.between(b);
        waiting.extend([[a, middle, c], [middle, b, c]]);
    }
    done
}

/// A mesh of `triangles`, with `middle` as its origin.
pub(crate) fn mesh_of(triangles: &[Triangle], middle: Vec3) -> Mesh {
    let corners = || triangles.iter().flatten();
    let positions: Vec<Vec3> = corners().map(|corner| corner.at - middle).collect();
    let normals: Vec<Vec3> = corners().map(|corner| corner.normal).collect();
    let uvs: Vec<Vec2> = corners().map(|corner| corner.uv).collect();
    let count = positions.len() as u32;
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, crate::graphics::BUILT_MESH)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_indices(Indices::U32((0..count).collect()));
    if let Err(error) = mesh.generate_tangents() {
        debug!("A mesh of triangles has no tangents: {error}");
    }
    mesh
}

/// The same with the open sides closed toward `middle`, so that it looks
/// solid.
fn lump(triangles: &[Triangle], middle: Vec3) -> Mesh {
    let key = |at: Vec3| (at * 500.0).round().as_ivec3();
    let mut sides: HashMap<(IVec3, IVec3), (Corner, Corner)> = HashMap::new();
    for triangle in triangles {
        for i in 0..3 {
            let (a, b) = (triangle[i], triangle[(i + 1) % 3]);
            if sides.remove(&(key(b.at), key(a.at))).is_none() {
                sides.insert((key(a.at), key(b.at)), (a, b));
            }
        }
    }
    let mut closed = triangles.to_vec();
    for (a, b) in sides.into_values() {
        let normal = (a.at - b.at).cross(middle - b.at).normalize_or(Vec3::Y);
        // The heart shows a little more of the same surface.
        let uv = a.uv.midpoint(b.uv) + (a.uv - b.uv).perp();
        closed.push(
            [(b.at, b.uv), (a.at, a.uv), (middle, uv)].map(|(at, uv)| Corner { at, normal, uv }),
        );
    }
    mesh_of(&closed, middle)
}

/// Breaks the standing prop `root`, hit at `velocity`, into pieces of its
/// own model.
pub(super) fn shatter(world: &mut World, root: Entity, velocity: Vec3) {
    // Two blows in one frame break it once.
    let (Some(StandingProp { kind, .. }), Some(global)) = (
        world.get::<StandingProp>(root).copied(),
        world.get::<GlobalTransform>(root).copied(),
    ) else {
        return;
    };
    let frame = global.compute_transform();
    if let PropKind::Structure(structure) = kind {
        world.write_message(super::Collapsed {
            structure,
            at: frame.translation,
        });
    }
    let parts: Vec<(Vec<Triangle>, Handle<StandardMaterial>)> = {
        let meshes = world.resource::<Assets<Mesh>>();
        let children = world.get::<Children>(root).into_iter().flatten();
        children
            .filter_map(|&child| {
                let mesh = meshes.get(&world.get::<Mesh3d>(child)?.0)?;
                let look = world.get::<MeshMaterial3d<StandardMaterial>>(child)?;
                let place = world.get::<Transform>(child)?;
                let place = Transform::from_scale(frame.scale) * *place;
                Some((triangles(mesh, &place), look.0.clone()))
            })
            .collect()
    };
    let corners = || (parts.iter()).flat_map(|(part, _)| part.iter().flatten().map(|c| c.at));
    let low = corners().fold(Vec3::MAX, Vec3::min);
    let high = corners().fold(Vec3::MIN, Vec3::max);
    if low.cmplt(high).any() {
        let size = high - low;
        let volume = size.max(Vec3::splat(0.2)).element_product();
        let count = (volume / ACROSS.powi(3)).clamp(PIECES.0, PIECES.1);
        let across = (volume / count).cbrt();
        let mut rng = SplitMix::from_key(
            u64::from(frame.translation.x.to_bits()) << 32
                | u64::from(frame.translation.z.to_bits()),
        );
        // Each piece is what lies nearest to one of these.
        let hearts: Vec<Vec3> = (0..count as usize)
            .map(|_| low + size * Vec3::new(rng.unit(), rng.unit(), rng.unit()))
            .collect();
        let mut pieces: Vec<Vec<(Vec<Triangle>, Handle<StandardMaterial>)>> =
            vec![Vec::new(); hearts.len()];
        for (part, look) in parts {
            let mut shares = vec![Vec::new(); hearts.len()];
            for triangle in cut_up(part, across * CUT) {
                let at = (triangle[0].at + triangle[1].at + triangle[2].at) / 3.0;
                let nearest = (hearts.iter().enumerate())
                    .min_by(|a, b| {
                        let away = |heart: &Vec3| heart.distance_squared(at);
                        away(a.1).total_cmp(&away(b.1))
                    })
                    .map_or(0, |(i, _)| i);
                shares[nearest].push(triangle);
            }
            for (piece, share) in pieces.iter_mut().zip(shares) {
                if !share.is_empty() {
                    piece.push((share, look.clone()));
                }
            }
        }
        let wooden = match kind {
            PropKind::Fixture(fixture) => fixture.wooden(),
            PropKind::Structure(structure) => structure.wooden(),
            _ => false,
        };
        let density = if wooden { 500.0 } else { 1800.0 };
        let foot = low.midpoint(high).with_y(low.y);
        for piece in pieces.into_iter().filter(|piece| !piece.is_empty()) {
            let corners = || (piece.iter()).flat_map(|(part, _)| part.iter().flatten());
            let low = corners().map(|c| c.at).fold(Vec3::MAX, Vec3::min);
            let high = corners().map(|c| c.at).fold(Vec3::MIN, Vec3::max);
            let middle = low.midpoint(high);
            // A little small, so that neighbours do not start inside each other.
            let solid = ((high - low) * 0.8).max(Vec3::splat(0.08));
            let looks: Vec<_> = {
                let mut meshes = world.resource_mut::<Assets<Mesh>>();
                (piece.iter())
                    .map(|(part, look)| (meshes.add(lump(part, middle)), look.clone()))
                    .collect()
            };
            let out = frame.rotation * (middle - foot).normalize_or(Vec3::Y);
            let jitter = Vec3::new(rng.unit() - 0.5, rng.unit(), rng.unit() - 0.5);
            let spin = Vec3::new(rng.unit() - 0.5, rng.unit() - 0.5, rng.unit() - 0.5);
            let thrown = velocity * (0.35 + 0.5 * rng.unit()) + out * 1.8 + jitter * 2.2;
            let body = world
                .spawn((
                    Name::new("Broken piece"),
                    Fragment,
                    Transform::from_translation(frame.translation + frame.rotation * middle)
                        .with_rotation(frame.rotation),
                    Visibility::default(),
                    RigidBody::Dynamic,
                    Collider::cuboid(solid.x, solid.y, solid.z),
                    ColliderDensity(density),
                    CollisionLayers::new(GameLayer::Debris, [GameLayer::Ground]),
                    LinearVelocity(thrown),
                    AngularVelocity(spin * 7.0),
                    AngularDamping(0.8),
                    Debris::lasting(8.0 + 3.0 * rng.unit()),
                    DespawnOnExit::<AppState>(AppState::InGame),
                ))
                .id();
            for (mesh, look) in looks {
                world.spawn((
                    Mesh3d(mesh),
                    MeshMaterial3d(look),
                    DistanceFade,
                    Transform::default(),
                    ChildOf(body),
                ));
            }
        }
    }
    // Gone by the next frame, as in `breakables::crumble`.
    world.entity_mut(root).despawn_children();
    world
        .entity_mut(root)
        .remove::<(StandingProp, Collider)>()
        .insert(Debris::lasting(0.0));
}
