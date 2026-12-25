//! Model-only props: road furniture (electricity poles and the wires
//! between them, signs and posts at level crossings, lamps, fences and name boards on
//! station platforms, utility boxes, concrete barriers, old tyres) and farm kit
//! (tractors, trailers, a silo, a wind pump, a farm stand, barrels, crates,
//! sacks, gas bottles, generators, jerrycans), and the landmarks of the
//! countryside (`landmarks.rs`: forest lodges with their yards, radio masts,
//! hunting stands, fire lookouts), and the ground cover of `cover.rs`
//! (ferns, weeds, wild flowers, dry branches, mossy rocks) and of the swamps
//! (`marsh_cover.rs`), drawn only near the camera, what lines the sea road over the Spires, and what stands
//! round the lighthouse of the Reefs. A fixture stands only where
//! its `props/<name>.glb` exists, so without the models the world is as
//! plain as before. Light ones are knocked over like other props; machines
//! and structures are solid, and what is sturdy breaks into pieces (`shatter.rs`). Where they stand is in `fixtures/place.rs`, the
//! wires in `fixtures/wires.rs`.

mod kinds;
mod pier;
mod place;
mod wires;

use avian3d::prelude::*;
use bevy::{
    gltf::{Gltf, GltfMesh},
    prelude::*,
};

use super::{
    DistanceFade, PropKind, PropPlacement,
    debris::StandingProp,
    glow::GlowPart,
    imposters::Detail,
    parked,
    prop_models::{PropModels, bounds},
    shatter::Sturdy,
};
use crate::{
    lamps::{
        BEACON, BEACON_COLOR, LAMP_COLOR, LAMPLIGHT, LANTERN, LANTERN_COLOR, Lamp, LampGlass,
        LampPost, REACH, lamp_light,
    },
    layers::GameLayer,
};
pub use kinds::Fixture;
pub(super) use place::placed;
pub(super) use wires::{DownedPole, Span, drag_wires, wires};

/// Every fixture's model variants and the collider of each, and the
/// wires' material.
pub struct FixtureAssets {
    models: Vec<PropModels>,
    /// Per fixture and variant: its collider and where that sits.
    shapes: Vec<Vec<(Collider, Transform)>>,
    pub(super) wire: Handle<StandardMaterial>,
}

impl FixtureAssets {
    pub(super) fn load(server: &AssetServer, materials: &mut Assets<StandardMaterial>) -> Self {
        Self {
            models: Fixture::ALL
                .map(|fixture| PropModels::load(Some(fixture.model_name()), server))
                .into(),
            shapes: Vec::new(),
            wire: materials.add(StandardMaterial {
                base_color: Color::srgb(0.08, 0.08, 0.08),
                perceptual_roughness: 0.55,
                metallic: 0.6,
                ..default()
            }),
        }
    }

    pub(super) fn ready(&self) -> bool {
        self.shapes.len() == Fixture::ALL.len()
    }

    /// Whether `fixture` has a model, so it stands at all.
    pub(super) fn has(&self, fixture: Fixture) -> bool {
        !self.models[fixture.index()].variants.is_empty()
    }

    pub(super) fn resolve(
        &mut self,
        gltfs: &Assets<Gltf>,
        gltf_meshes: &Assets<GltfMesh>,
        meshes: &Assets<Mesh>,
        server: &AssetServer,
    ) {
        if self.ready() {
            return;
        }
        for models in &mut self.models {
            models.resolve(gltfs, gltf_meshes, server);
        }
        if !self.models.iter().all(PropModels::ready) {
            return;
        }
        self.shapes = Fixture::ALL
            .iter()
            .zip(&self.models)
            .map(|(&fixture, models)| {
                models
                    .variants
                    .iter()
                    .map(|parts| shape(fixture, bounds(parts, meshes)))
                    .collect()
            })
            .collect();
    }
}

/// A fixture's collider from the box around its model: a box, but what a
/// pole or a lamp carries is left out.
fn shape(fixture: Fixture, bounds: Option<(Vec3, Vec3)>) -> (Collider, Transform) {
    let (low, high) = bounds.unwrap_or((Vec3::new(-0.3, 0.0, -0.3), Vec3::new(0.3, 0.6, 0.3)));
    let size = (high - low).max(Vec3::splat(0.05));
    let post = matches!(
        fixture,
        Fixture::Pole
            | Fixture::StationLamp
            | Fixture::StreetLamp
            | Fixture::Signpost
            | Fixture::SeaLantern
    );
    if post {
        return (
            Collider::cylinder(0.16, size.y),
            Transform::from_xyz(0.0, low.y + size.y / 2.0, 0.0),
        );
    }
    if matches!(fixture, Fixture::Pier | Fixture::PierHead) {
        return (
            pier::shape(fixture == Fixture::PierHead),
            Transform::IDENTITY,
        );
    }
    if fixture == Fixture::ParkedCar {
        return (parked::shape(low, high), Transform::IDENTITY);
    }
    (
        Collider::cuboid(size.x, size.y, size.z),
        Transform::from_translation(low.midpoint(high)),
    )
}

/// Spawns the fixture `prop` as a child of the chunk entity `chunk`, if it
/// has a model.
pub(super) fn spawn(
    commands: &mut Commands,
    assets: &FixtureAssets,
    chunk: Entity,
    prop: PropPlacement,
    fixture: Fixture,
) {
    let looks = &assets.models[fixture.index()].variants;
    if looks.is_empty() {
        return;
    }
    let variant = prop.variant as usize % looks.len();
    let (collider, place) = assets.shapes[fixture.index()][variant].clone();
    let transform = Transform::from_translation(prop.position)
        .with_rotation(Quat::from_rotation_y(prop.yaw) * Quat::from_rotation_z(prop.pitch))
        .with_scale(Vec3::splat(prop.scale));
    let root = commands
        .spawn((
            Name::new(fixture.model_name()),
            transform,
            Visibility::default(),
            ChildOf(chunk),
        ))
        .id();
    let collider = super::scatter::body_collider(collider, place);
    // Ground cover has nothing to hit.
    if let Some((_, momentum)) = fixture.sturdiness() {
        commands.entity(root).insert((
            RigidBody::Static,
            StandingProp {
                kind: PropKind::Fixture(fixture),
                scale: prop.scale,
            },
            Sturdy(momentum),
            collider,
            CollisionLayers::new([GameLayer::Ground, GameLayer::Prop], LayerMask::ALL),
        ));
    } else if fixture.solid() {
        commands.entity(root).insert((RigidBody::Static, collider));
    } else if fixture == Fixture::ParkedCar {
        let standing = StandingProp {
            kind: PropKind::Fixture(fixture),
            scale: prop.scale,
        };
        let body = parked::body(&collider);
        commands.entity(root).insert((standing, body, collider));
    } else if !fixture.cover() {
        commands.entity(root).insert((
            RigidBody::Static,
            StandingProp {
                kind: PropKind::Fixture(fixture),
                scale: prop.scale,
            },
            collider,
            Sensor,
            CollisionEventsEnabled,
            CollisionLayers::new(GameLayer::Prop, [GameLayer::Car]),
        ));
    }
    if let Some(glows) = fixture.glow(variant) {
        commands.entity(root).insert(glows);
    }
    let lamp = fixture.lamp();
    let (light, color, glass) = if fixture == Fixture::RadioMast {
        (BEACON, BEACON_COLOR, LampGlass::BEACON)
    } else if fixture.by_the_sea_road() {
        (LANTERN, LANTERN_COLOR, LampGlass::LANTERN)
    } else {
        let lumens = LAMPLIGHT;
        let always = false;
        (
            Lamp {
                lumens,
                always,
                reach: REACH,
            },
            LAMP_COLOR,
            LampGlass::WARM,
        )
    };
    if let Some((at, _)) = lamp {
        commands.entity(root).insert(LampPost);
        commands.spawn((
            lamp_light(light, color, 18.0),
            Transform::from_translation(at),
            ChildOf(root),
        ));
    }
    for (index, (mesh, material, place)) in looks[variant].iter().enumerate() {
        let mut part = commands.spawn((
            Mesh3d(mesh.clone()),
            DistanceFade,
            MeshMaterial3d(material.clone()),
            *place,
            ChildOf(root),
        ));
        if let Some(reach) = fixture.reach() {
            part.insert(Detail::Model(reach));
        }
        // Mesh 1 of what glows is what shines.
        if index == 1 && fixture.glow(variant).is_some() {
            part.insert(GlowPart);
        }
        if lamp.is_some_and(|(_, part)| part == index) {
            part.insert(glass);
        }
    }
}
