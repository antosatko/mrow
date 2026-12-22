//! Model-only props: road furniture (electricity poles and the wires
//! between them, signs and posts at level crossings, lamps, fences and name boards on
//! station platforms, utility boxes, concrete barriers, old tyres) and farm kit
//! (tractors, trailers, a silo, a wind pump, a farm stand, barrels, crates,
//! sacks, gas bottles, generators, jerrycans), and the landmarks of the
//! countryside (`landmarks.rs`: forest lodges with their yards, radio masts,
//! hunting stands, fire lookouts), and the ground cover of `cover.rs`
//! (ferns, weeds, wild flowers, dry branches, mossy rocks), drawn only near
//! the camera. A fixture stands only where
//! its `props/<name>.glb` exists, so without the models the world is as
//! plain as before. Light ones are knocked over like other props; machines
//! and structures are solid. Where they stand is in `fixtures/place.rs`, the
//! wires in `fixtures/wires.rs`.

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
    imposters::Detail,
    prop_models::{PropModels, bounds},
};
use crate::{audio::Sfx, layers::GameLayer};
pub(super) use place::placed;
pub(super) use wires::{DownedPole, Span, drag_wires, wires};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Fixture {
    // Roads.
    Pole,
    UtilityBox,
    Barrier,
    Tyre,
    CrossingSign,
    CrossingPost,
    // Railway stations.
    StationLamp,
    StationFence,
    StationBoard,
    // Farms.
    Tractor,
    Trailer,
    HayWagon,
    Silo,
    Windmill,
    FarmStand,
    Barrel,
    Crate,
    Sacks,
    GasBottle,
    Generator,
    Jerrycan,
    // Landmarks (`landmarks.rs`).
    Lodge,
    FirePit,
    Stump,
    Log,
    RadioMast,
    HuntingStand,
    Lookout,
    // Ground cover (`cover.rs`).
    Fern,
    Weeds,
    Flowers,
    Branches,
    MossRock,
}

impl Fixture {
    const ALL: [Self; 33] = [
        Self::Pole,
        Self::UtilityBox,
        Self::Barrier,
        Self::Tyre,
        Self::CrossingSign,
        Self::CrossingPost,
        Self::StationLamp,
        Self::StationFence,
        Self::StationBoard,
        Self::Tractor,
        Self::Trailer,
        Self::HayWagon,
        Self::Silo,
        Self::Windmill,
        Self::FarmStand,
        Self::Barrel,
        Self::Crate,
        Self::Sacks,
        Self::GasBottle,
        Self::Generator,
        Self::Jerrycan,
        Self::Lodge,
        Self::FirePit,
        Self::Stump,
        Self::Log,
        Self::RadioMast,
        Self::HuntingStand,
        Self::Lookout,
        Self::Fern,
        Self::Weeds,
        Self::Flowers,
        Self::Branches,
        Self::MossRock,
    ];

    /// The name of its model files (see `assets/props/CREDITS.md`).
    fn model_name(self) -> &'static str {
        match self {
            Self::Pole => "pole",
            Self::UtilityBox => "utility-box",
            Self::Barrier => "barrier",
            Self::Tyre => "tyre",
            Self::CrossingSign => "crossing-sign",
            Self::CrossingPost => "crossing-post",
            Self::StationLamp => "station-lamp",
            Self::StationFence => "station-fence",
            Self::StationBoard => "station-board",
            Self::Tractor => "tractor",
            Self::Trailer => "trailer",
            Self::HayWagon => "hay-wagon",
            Self::Silo => "silo",
            Self::Windmill => "windmill",
            Self::FarmStand => "farm-stand",
            Self::Barrel => "barrel",
            Self::Crate => "crate",
            Self::Sacks => "sacks",
            Self::GasBottle => "gas-bottle",
            Self::Generator => "generator",
            Self::Jerrycan => "jerrycan",
            Self::Lodge => "lodge",
            Self::FirePit => "fire-pit",
            Self::Stump => "stump",
            Self::Log => "log",
            Self::RadioMast => "radio-mast",
            Self::HuntingStand => "hunting-stand",
            Self::Lookout => "lookout",
            Self::Fern => "fern",
            Self::Weeds => "weeds",
            Self::Flowers => "flowers",
            Self::Branches => "branches",
            Self::MossRock => "moss-rock",
        }
    }

    /// Whether it stands solid like a building instead of being knocked
    /// over.
    fn solid(self) -> bool {
        matches!(
            self,
            Self::UtilityBox
                | Self::Barrier
                | Self::Tractor
                | Self::Trailer
                | Self::HayWagon
                | Self::Silo
                | Self::Windmill
                | Self::FarmStand
                | Self::Lodge
                | Self::FirePit
                | Self::RadioMast
                | Self::HuntingStand
                | Self::Lookout
        )
    }

    /// Mass of a light fixture, and the share of the car's speed hitting it
    /// costs.
    pub(super) fn impact(self) -> (f32, f32) {
        match self {
            Self::Pole => (300.0, 0.1),
            Self::Tyre => (12.0, 0.008),
            Self::CrossingSign => (90.0, 0.04),
            Self::CrossingPost => (12.0, 0.006),
            Self::StationLamp => (90.0, 0.04),
            Self::StationFence => (35.0, 0.015),
            Self::StationBoard => (50.0, 0.025),
            Self::Barrel => (60.0, 0.03),
            Self::Crate => (25.0, 0.012),
            Self::Sacks => (120.0, 0.03),
            Self::GasBottle => (30.0, 0.01),
            Self::Generator => (70.0, 0.025),
            Self::Jerrycan => (10.0, 0.004),
            Self::Stump => (150.0, 0.05),
            Self::Log => (90.0, 0.03),
            Self::MossRock => (400.0, 0.15),
            _ => (1000.0, 0.0),
        }
    }

    /// Weapon damage a light fixture takes before it falls.
    pub(super) fn toughness(self) -> f32 {
        match self {
            Self::Barrel | Self::Generator | Self::Sacks => 10.0,
            Self::MossRock => 60.0,
            Self::Pole => 25.0,
            Self::CrossingSign | Self::StationLamp => 15.0,
            Self::StationFence | Self::StationBoard => 8.0,
            _ => 5.0,
        }
    }

    /// The sound of knocking it over, and its loudness.
    pub(super) fn sound(self) -> (Sfx, f32) {
        match self {
            Self::Crate | Self::Stump | Self::Log => (Sfx::HitWood, 0.5),
            Self::Pole => (Sfx::HitWood, 0.9),
            Self::Sacks | Self::Tyre => (Sfx::HitDirt, 0.8),
            Self::MossRock => (Sfx::HitRock, 0.6),
            _ => (Sfx::HitMetal, 0.5),
        }
    }

    /// Whether it is made of wood, for what shots throw up.
    pub(crate) fn wooden(self) -> bool {
        matches!(
            self,
            Self::Pole
                | Self::Crate
                | Self::FarmStand
                | Self::Lodge
                | Self::Stump
                | Self::Log
                | Self::HuntingStand
                | Self::Lookout
        )
    }

    /// Whether it is ground cover the car passes through: no body at all.
    fn cover(self) -> bool {
        matches!(
            self,
            Self::Fern | Self::Weeds | Self::Flowers | Self::Branches
        )
    }

    /// How far from the camera it is drawn, if not as far as the land.
    fn reach(self) -> Option<f32> {
        match self {
            Self::MossRock => Some(70.0),
            _ if self.cover() => Some(45.0),
            _ => None,
        }
    }

    fn index(self) -> usize {
        self as usize
    }
}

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
    if matches!(fixture, Fixture::Pole | Fixture::StationLamp) {
        return (
            Collider::cylinder(0.16, size.y),
            Transform::from_xyz(0.0, low.y + size.y / 2.0, 0.0),
        );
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
    if fixture.solid() {
        commands.entity(root).insert((RigidBody::Static, collider));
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
    for (mesh, material, place) in &looks[variant] {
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
    }
}
