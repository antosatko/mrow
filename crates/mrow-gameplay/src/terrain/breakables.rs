//! The props people put up: fences, bales, haystacks, potato piles, and
//! picnic tables, and the swamp's reed clumps (`swamp.rs`), which break
//! alike. How each looks (`props/<name>.glb` and its variants, built by
//! `tools/blender_fields.py`, or the shapes made here), and how all but
//! bales (which roll away whole) and fences (which fall over) fly into
//! pieces when something breaks them.

use std::f32::consts::{FRAC_PI_2, TAU};

use avian3d::prelude::*;
use bevy::prelude::*;
use mrow_core::state::AppState;

use super::{
    DistanceFade, PropKind, SplitMix,
    debris::{Debris, StandingProp},
    prop_models::model_paths,
    scatter::PropAssets,
};
use crate::{
    assets::{model_material, model_mesh},
    layers::GameLayer,
};

/// The length of fence the mesh is modelled at, along local X.
pub(super) const PANEL: f32 = 3.0;

const WOOD: [f32; 3] = [0.43, 0.31, 0.2];
const HAY: [f32; 3] = [0.7, 0.6, 0.38];
const POTATO: [f32; 3] = [0.58, 0.46, 0.31];
const REED: [f32; 3] = [0.38, 0.46, 0.2];
const CATTAIL: [f32; 3] = [0.3, 0.19, 0.1];

type Look = (Handle<Mesh>, Handle<StandardMaterial>);

/// What each kind is drawn with, one look per variant, and what their pieces
/// are: meshes coloured by vertex, and the one material those share.
pub(super) struct Breakables {
    fence: Vec<Look>,
    bale: Vec<Look>,
    haystack: Vec<Look>,
    potatoes: Vec<Look>,
    table: Vec<Look>,
    reeds: Vec<Look>,
    /// What the pieces are scaled from, each a metre across.
    plank: Handle<Mesh>,
    clump: Handle<Mesh>,
    potato: Handle<Mesh>,
    material: Handle<StandardMaterial>,
}

/// A piece of something broken, so that its many pieces do not count as as
/// many things broken.
#[derive(Component, Debug)]
pub(crate) struct Fragment;

impl Breakables {
    pub fn new(
        meshes: &mut Assets<Mesh>,
        materials: &mut Assets<StandardMaterial>,
        server: &AssetServer,
    ) -> Self {
        let material = materials.add(StandardMaterial {
            perceptual_roughness: 0.95,
            ..default()
        });
        let mut looks = |name: &str, made: fn() -> Mesh| {
            let mut looks: Vec<Look> = model_paths(name)
                .iter()
                .map(|path| (model_mesh(server, path, 0), model_material(server, path)))
                .collect();
            if looks.is_empty() {
                looks.push((meshes.add(made()), material.clone()));
            }
            looks
        };
        Self {
            fence: looks("field-fence", fence),
            bale: looks("bale", bale),
            haystack: looks("haystack", haystack),
            potatoes: looks("potato-pile", potatoes),
            table: looks("picnic-table", table),
            reeds: looks("reeds", reeds),
            plank: meshes.add(tinted(Cuboid::from_length(1.0).into(), WOOD)),
            clump: meshes.add(clump()),
            potato: meshes.add(tinted(ball(0.5), POTATO)),
            material,
        }
    }

    /// What a standing prop is drawn with, and its collider and where that
    /// sits.
    pub fn look(&self, kind: PropKind, variant: u32) -> Option<(Look, Collider, Transform)> {
        let up = |y: f32| Transform::from_xyz(0.0, y, 0.0);
        let (looks, collider, place) = match kind {
            PropKind::Fence => (&self.fence, Collider::cuboid(PANEL, 1.1, 0.2), up(0.55)),
            PropKind::Bale => (
                &self.bale,
                Collider::cylinder(0.75, 1.3),
                up(0.72).with_rotation(Quat::from_rotation_z(FRAC_PI_2)),
            ),
            PropKind::Haystack => (&self.haystack, Collider::cylinder(1.2, 2.4), up(1.2)),
            PropKind::Potatoes => (&self.potatoes, Collider::cylinder(1.1, 0.8), up(0.4)),
            PropKind::Table => (&self.table, Collider::cuboid(1.9, 0.8, 1.7), up(0.4)),
            PropKind::Reeds => (&self.reeds, Collider::cylinder(0.6, 1.6), up(0.8)),
            PropKind::Tree
            | PropKind::Bush
            | PropKind::Rock
            | PropKind::Rail
            | PropKind::Fixture(_)
            | PropKind::Structure(_) => return None,
        };
        let look = looks[variant as usize % looks.len()].clone();
        Some((look, collider, place))
    }
}

impl PropKind {
    /// Whether it flies into pieces instead of falling over whole.
    pub(super) fn crumbles(self) -> bool {
        matches!(
            self,
            Self::Haystack | Self::Potatoes | Self::Table | Self::Reeds
        )
    }
}

/// Breaks the standing prop `root`, hit at `velocity`, into pieces.
pub(super) fn crumble(world: &mut World, root: Entity, velocity: Vec3) {
    // Two blows in one frame break it once.
    let (Some(prop), Some(global)) = (
        world.get::<StandingProp>(root).copied(),
        world.get::<GlobalTransform>(root).copied(),
    ) else {
        return;
    };
    let Some(assets) = world.get_resource::<PropAssets>() else {
        return;
    };
    let looks = &assets.breakables;
    let mesh = match prop.kind {
        PropKind::Haystack => looks.clump.clone(),
        PropKind::Potatoes => looks.potato.clone(),
        _ => looks.plank.clone(),
    };
    let material = looks.material.clone();
    let frame = global.compute_transform();
    let at = frame.translation;
    let mut rng = SplitMix::from_key(u64::from(at.x.to_bits()) << 32 | u64::from(at.z.to_bits()));
    let middle = at + Vec3::Y * 0.5;
    for piece in pieces(prop.kind, &mut rng) {
        let position = frame.transform_point(piece.translation);
        let jitter = Vec3::new(rng.unit() - 0.5, rng.unit(), rng.unit() - 0.5);
        let spin = Vec3::new(rng.unit() - 0.5, rng.unit() - 0.5, rng.unit() - 0.5);
        let thrown = velocity * (0.5 + 0.6 * rng.unit())
            + (position - middle).with_y(0.0) * 1.5
            + jitter * Vec3::new(3.0, 3.5, 3.0);
        let (collider, density) = match prop.kind {
            PropKind::Potatoes => (Collider::sphere(0.5), 600.0),
            PropKind::Haystack => (Collider::cuboid(0.9, 0.4, 0.7), 60.0),
            _ => (Collider::cuboid(1.0, 1.0, 1.0), 500.0),
        };
        world.spawn((
            Fragment,
            Transform::from_translation(position)
                .with_rotation(frame.rotation * piece.rotation)
                .with_scale(piece.scale),
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            DistanceFade,
            RigidBody::Dynamic,
            collider,
            ColliderDensity(density),
            CollisionLayers::new(GameLayer::Debris, [GameLayer::Ground]),
            LinearVelocity(thrown),
            AngularVelocity(spin * 12.0),
            // Round ones would roll on for ever.
            AngularDamping(1.5),
            Debris::lasting(6.0 + 2.0 * rng.unit()),
            DespawnOnExit::<AppState>(AppState::InGame),
        ));
    }
    // What is left is gone by the next frame, so whatever else hits it or
    // burns on it in this one still finds it.
    world.entity_mut(root).despawn_children();
    world
        .entity_mut(root)
        .remove::<StandingProp>()
        .insert(Debris::lasting(0.0));
}

/// Where each piece of a prop starts, and its size, in the prop's frame.
fn pieces(kind: PropKind, rng: &mut SplitMix) -> Vec<Transform> {
    let plank = |at: Vec3, size: Vec3| Transform::from_translation(at).with_scale(size);
    match kind {
        PropKind::Table => vec![
            plank(Vec3::new(0.0, 0.78, -0.2), Vec3::new(1.9, 0.07, 0.38)),
            plank(Vec3::new(0.0, 0.78, 0.2), Vec3::new(1.9, 0.07, 0.38)),
            plank(Vec3::new(0.0, 0.5, -0.72), Vec3::new(1.9, 0.07, 0.28)),
            plank(Vec3::new(0.0, 0.5, 0.72), Vec3::new(1.9, 0.07, 0.28)),
            plank(Vec3::new(-0.65, 0.4, 0.0), Vec3::new(0.09, 0.1, 1.6)),
            plank(Vec3::new(0.65, 0.4, 0.0), Vec3::new(0.09, 0.1, 1.6)),
        ],
        PropKind::Haystack => (0..16)
            .map(|i| {
                let up = i as f32 / 16.0;
                let out = Vec2::from_angle(rng.unit() * TAU) * (1.0 - up * 0.8);
                Transform::from_xyz(out.x, 0.4 + up * 1.8, out.y)
                    .with_scale(Vec3::splat(0.5 + 0.6 * rng.unit()))
            })
            .collect(),
        PropKind::Potatoes => (0..18)
            .map(|_| {
                let out = Vec2::from_angle(rng.unit() * TAU) * rng.unit();
                Transform::from_xyz(out.x, 0.25 + rng.unit() * 0.5, out.y)
                    .with_scale(Vec3::splat(0.16 + 0.1 * rng.unit()))
            })
            .collect(),
        PropKind::Reeds => (0..5)
            .map(|_| {
                let out = Vec2::from_angle(rng.unit() * TAU) * 0.4 * rng.unit();
                Transform::from_xyz(out.x, 0.6, out.y)
                    .with_rotation(Quat::from_rotation_x(rng.unit() - 0.5))
                    .with_scale(Vec3::new(0.05, 1.0 + 0.4 * rng.unit(), 0.05))
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// `mesh` in an sRGB `color` that varies a little from vertex to vertex.
pub(super) fn tinted(mut mesh: Mesh, color: [f32; 3]) -> Mesh {
    let Some(positions) = mesh
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .and_then(|positions| positions.as_float3())
    else {
        return mesh;
    };
    let [r, g, b] = color;
    let base = Color::srgb(r, g, b).to_linear();
    let colors: Vec<[f32; 4]> = positions
        .iter()
        .map(|at| {
            let key = Vec3::from(*at).dot(Vec3::new(127.1, 311.7, 74.7));
            let shade = 0.78 + 0.4 * (key.sin() * 4375.85).rem_euclid(1.0);
            [base.red * shade, base.green * shade, base.blue * shade, 1.0]
        })
        .collect();
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh
}

fn ball(radius: f32) -> Mesh {
    Sphere::new(radius)
        .mesh()
        .ico(1)
        .expect("one subdivision is within the icosphere limit")
}

pub(super) fn join(parts: impl IntoIterator<Item = Mesh>) -> Mesh {
    let mut parts = parts.into_iter();
    let mut whole = parts.next().expect("a prop has at least one part");
    for part in parts {
        if let Err(error) = whole.merge(&part) {
            error!("Prop mesh parts do not match: {error}");
        }
    }
    whole
}

fn board(center: Vec3, size: Vec3, turn: Quat) -> Mesh {
    let place = Transform::from_translation(center).with_rotation(turn);
    tinted(Cuboid::from_size(size).into(), WOOD).transformed_by(place)
}

/// A post in the middle and two rails, not quite level.
fn fence() -> Mesh {
    let rail = |y: f32, lean: f32| {
        board(
            Vec3::new(0.0, y, 0.1),
            Vec3::new(PANEL + 0.08, 0.14, 0.05),
            Quat::from_rotation_z(lean),
        )
    };
    join([
        board(
            Vec3::Y * 0.4,
            Vec3::new(0.14, 1.64, 0.14),
            Quat::from_rotation_x(0.03),
        ),
        rail(0.95, 0.014),
        rail(0.5, -0.01),
    ])
}

/// A round bale lying on its side, its axis along local X.
fn bale() -> Mesh {
    let roll = Cylinder::new(0.75, 1.3).mesh().resolution(20).build();
    let heart = Cylinder::new(0.45, 1.34).mesh().resolution(14).build();
    let lie = Transform::from_xyz(0.0, 0.72, 0.0).with_rotation(Quat::from_rotation_z(FRAC_PI_2));
    join([
        tinted(roll, HAY),
        tinted(heart, HAY.map(|channel| channel * 0.8)),
    ])
    .transformed_by(lie)
}

/// A ball of loose hay, its points moved by `shape`, which is given each
/// with a random number from 0 to 1. Faceted, so each tuft catches the light
/// on its own.
fn shaggy(detail: u32, shape: impl Fn(Vec3, f32) -> Vec3) -> Mesh {
    let mut mesh = Sphere::new(1.0)
        .mesh()
        .ico(detail)
        .expect("hay is within the icosphere limit");
    if let Some(bevy::mesh::VertexAttributeValues::Float32x3(positions)) =
        mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION)
    {
        for at in positions {
            let point = Vec3::from(*at);
            let tuft = point.dot(Vec3::new(91.7, 47.3, 63.1)).sin() * 917.3;
            *at = shape(point, tuft.rem_euclid(1.0)).to_array();
        }
    }
    tinted(
        mesh.with_duplicated_vertices().with_computed_flat_normals(),
        HAY,
    )
}

fn haystack() -> Mesh {
    shaggy(9, |at, tuft| {
        let up = (at.y * 0.5 + 0.5).clamp(0.0, 1.0);
        let out = at.xz().normalize_or_zero();
        let shag = 0.93 + 0.04 * (out.to_angle() * 5.0 + up * 11.0).sin() + 0.12 * tuft;
        let radius = 1.5 * (1.0 - up.powf(2.2)).max(0.0).powf(0.6) * shag;
        Vec3::new(out.x * radius, up * 2.6 - 0.1, out.y * radius)
    })
}

/// A flat tuft of hay, about a metre across.
fn clump() -> Mesh {
    shaggy(3, |at, tuft| {
        at * Vec3::new(0.6, 0.3, 0.45) * (0.6 + 0.65 * tuft)
    })
}

/// Potatoes heaped on a mound of them.
fn potatoes() -> Mesh {
    const COUNT: usize = 110;
    let mound = Cone {
        radius: 1.35,
        height: 1.0,
    };
    let heart = Mesh::from(mound).translated_by(Vec3::Y * 0.42);
    let mut rng = SplitMix::from_key(0x9074);
    let heap = (0..COUNT).map(|i| {
        let out = (i as f32 / COUNT as f32).sqrt() * 1.35;
        let at = Vec2::from_angle(i as f32 * 2.4) * out;
        let size = 0.17 + 0.08 * rng.unit();
        let place = Transform::from_xyz(at.x, 0.08 + 0.9 * (1.0 - out / 1.4), at.y)
            .with_rotation(Quat::from_rotation_y(rng.unit() * TAU))
            .with_scale(Vec3::new(1.35, 0.85, 1.0) * size);
        tinted(ball(0.5), POTATO).transformed_by(place)
    });
    let heart = tinted(heart, POTATO.map(|channel| channel * 0.5));
    join(std::iter::once(heart).chain(heap.collect::<Vec<_>>()))
}

/// A clump of reed blades leaning out from its middle, with a few cattails
/// standing above them.
fn reeds() -> Mesh {
    const BLADES: usize = 22;
    let mut rng = SplitMix::from_key(0x2EED);
    let mut parts: Vec<Mesh> = (0..BLADES)
        .map(|i| {
            let turn = i as f32 * 2.4;
            let out = Vec2::from_angle(turn) * 0.45 * rng.unit().sqrt();
            let tall = 1.1 + 0.8 * rng.unit();
            let lean =
                Quat::from_rotation_y(-turn) * Quat::from_rotation_x(0.12 + 0.2 * rng.unit());
            let place = Transform::from_xyz(out.x, 0.0, out.y).with_rotation(lean);
            let blade = Cuboid::new(0.04, tall, 0.012);
            tinted(Mesh::from(blade).translated_by(Vec3::Y * tall / 2.0), REED)
                .transformed_by(place)
        })
        .collect();
    for i in 0..5 {
        let at = Vec2::from_angle(i as f32 * 1.3 + 0.4) * 0.3 * rng.unit();
        let tall = 1.6 + 0.4 * rng.unit();
        let stalk = Mesh::from(Cylinder::new(0.012, tall)).translated_by(Vec3::Y * tall / 2.0);
        let head = Mesh::from(Cylinder::new(0.045, 0.26)).translated_by(Vec3::Y * (tall - 0.2));
        let place = Transform::from_xyz(at.x, 0.0, at.y);
        parts.push(tinted(stalk, REED).transformed_by(place));
        parts.push(tinted(head, CATTAIL).transformed_by(place));
    }
    join(parts)
}

/// A picnic table with a bench on either side.
fn table() -> Mesh {
    let flat = |center: Vec3, size: Vec3| board(center, size, Quat::IDENTITY);
    let mut parts = vec![
        flat(Vec3::new(0.0, 0.78, -0.2), Vec3::new(1.9, 0.07, 0.38)),
        flat(Vec3::new(0.0, 0.78, 0.2), Vec3::new(1.9, 0.07, 0.38)),
        flat(Vec3::new(0.0, 0.47, -0.72), Vec3::new(1.9, 0.07, 0.28)),
        flat(Vec3::new(0.0, 0.47, 0.72), Vec3::new(1.9, 0.07, 0.28)),
    ];
    for x in [-0.65, 0.65] {
        parts.push(flat(Vec3::new(x, 0.39, 0.0), Vec3::new(0.08, 0.1, 1.6)));
        for side in [-1.0, 1.0] {
            parts.push(board(
                Vec3::new(x, 0.34, side * 0.42),
                Vec3::new(0.1, 0.95, 0.1),
                Quat::from_rotation_x(side * -0.45),
            ));
        }
    }
    join(parts)
}
