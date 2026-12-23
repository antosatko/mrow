//! Model-only props: road furniture (electricity poles and the wires
//! between them, signs and posts at level crossings, lamps, fences and name boards on
//! station platforms, utility boxes, concrete barriers, old tyres) and farm kit
//! (tractors, trailers, a silo, a wind pump, a farm stand, barrels, crates,
//! sacks, gas bottles, generators, jerrycans), and the landmarks of the
//! countryside (`landmarks.rs`: forest lodges with their yards, radio masts,
//! hunting stands, fire lookouts), and the ground cover of `cover.rs`
//! (ferns, weeds, wild flowers, dry branches, mossy rocks), drawn only near
//! the camera, what lines the sea road over the Spires, and what stands
//! round the lighthouse of the Reefs. A fixture stands only where
//! its `props/<name>.glb` exists, so without the models the world is as
//! plain as before. Light ones are knocked over like other props; machines
//! and structures are solid, and what is sturdy breaks into pieces (`shatter.rs`). Where they stand is in `fixtures/place.rs`, the
//! wires in `fixtures/wires.rs`.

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
    imposters::Detail,
    parked,
    prop_models::{PropModels, bounds},
    shatter::Sturdy,
};
use crate::{
    audio::Sfx,
    lamps::{
        BEACON, BEACON_COLOR, LAMP_COLOR, LAMPLIGHT, LANTERN, LANTERN_COLOR, Lamp, LampGlass,
        LampPost, REACH, lamp_light,
    },
    layers::GameLayer,
};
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
    // Towns (`towns/streetscape.rs`, `parks.rs`, `gardens.rs`).
    StreetLamp,
    TownBench,
    LitterBin,
    Bollard,
    Planter,
    FlowerBed,
    GardenFence,
    ParkFence,
    Hedge,
    GatePost,
    Bandstand,
    Statue,
    Swings,
    Slide,
    BusShelter,
    PhoneBox,
    PostBox,
    CafeTable,
    BikeRack,
    Signpost,
    Topiary,
    ParkedCar,
    // The sea road over the Spires (`spires/wayside.rs`).
    SeaLantern,
    ParapetLantern,
    RuneStone,
    Cairn,
    WayShrine,
    Rowboat,
    SerpentPillar,
    SeaJaws,
    Pier,
    PierHead,
    // The Reefs' headland (`reefs/layout.rs`).
    OilStore,
    FogHorn,
    SignalMast,
    OldBuoy,
    SeaWall,
}

impl Fixture {
    const ALL: [Self; 70] = [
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
        Self::StreetLamp,
        Self::TownBench,
        Self::LitterBin,
        Self::Bollard,
        Self::Planter,
        Self::FlowerBed,
        Self::GardenFence,
        Self::ParkFence,
        Self::Hedge,
        Self::GatePost,
        Self::Bandstand,
        Self::Statue,
        Self::Swings,
        Self::Slide,
        Self::BusShelter,
        Self::PhoneBox,
        Self::PostBox,
        Self::CafeTable,
        Self::BikeRack,
        Self::Signpost,
        Self::Topiary,
        Self::ParkedCar,
        Self::SeaLantern,
        Self::ParapetLantern,
        Self::RuneStone,
        Self::Cairn,
        Self::WayShrine,
        Self::Rowboat,
        Self::SerpentPillar,
        Self::SeaJaws,
        Self::Pier,
        Self::PierHead,
        Self::OilStore,
        Self::FogHorn,
        Self::SignalMast,
        Self::OldBuoy,
        Self::SeaWall,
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
            Self::StreetLamp => "street-lamp",
            Self::TownBench => "town-bench",
            Self::LitterBin => "litter-bin",
            Self::Bollard => "bollard",
            Self::Planter => "planter",
            Self::FlowerBed => "flower-bed",
            Self::GardenFence => "garden-fence",
            Self::ParkFence => "park-fence",
            Self::Hedge => "hedge",
            Self::GatePost => "gate-post",
            Self::Bandstand => "bandstand",
            Self::Statue => "statue",
            Self::Swings => "swings",
            Self::Slide => "slide",
            Self::BusShelter => "bus-shelter",
            Self::PhoneBox => "phone-box",
            Self::PostBox => "post-box",
            Self::CafeTable => "cafe-table",
            Self::BikeRack => "bike-rack",
            Self::Signpost => "signpost",
            Self::Topiary => "topiary",
            Self::ParkedCar => "parked-car",
            Self::SeaLantern => "sea-lantern",
            Self::ParapetLantern => "parapet-lantern",
            Self::RuneStone => "rune-stone",
            Self::Cairn => "cairn",
            Self::WayShrine => "way-shrine",
            Self::Rowboat => "rowboat",
            Self::SerpentPillar => "serpent-pillar",
            Self::SeaJaws => "sea-jaws",
            Self::Pier => "pier",
            Self::PierHead => "pier-head",
            Self::OilStore => "oil-store",
            Self::FogHorn => "fog-horn",
            Self::SignalMast => "signal-mast",
            Self::OldBuoy => "old-buoy",
            Self::SeaWall => "sea-wall",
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
                | Self::Bandstand
                | Self::Statue
                | Self::GatePost
                | Self::RuneStone
                | Self::WayShrine
                | Self::Rowboat
                | Self::SerpentPillar
                | Self::SeaJaws
                | Self::Pier
                | Self::PierHead
                | Self::OilStore
                | Self::FogHorn
                | Self::SignalMast
                | Self::OldBuoy
                | Self::SeaWall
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
            Self::StreetLamp => (110.0, 0.04),
            Self::TownBench => (45.0, 0.015),
            Self::LitterBin | Self::Bollard => (30.0, 0.01),
            Self::Planter | Self::FlowerBed => (160.0, 0.04),
            Self::GardenFence => (35.0, 0.012),
            Self::ParkFence => (60.0, 0.02),
            Self::Hedge => (60.0, 0.02),
            Self::Swings | Self::Slide => (130.0, 0.05),
            Self::BusShelter => (260.0, 0.09),
            Self::PhoneBox => (220.0, 0.07),
            Self::PostBox => (90.0, 0.03),
            Self::CafeTable => (25.0, 0.008),
            Self::BikeRack | Self::Topiary | Self::Signpost => (45.0, 0.018),
            Self::SeaLantern => (90.0, 0.03),
            Self::ParapetLantern => (40.0, 0.01),
            Self::Cairn => (400.0, 0.12),
            _ => (1000.0, 0.0),
        }
    }

    /// Weapon damage a light fixture takes before it falls.
    pub(super) fn toughness(self) -> f32 {
        if let Some((damage, _)) = self.sturdiness() {
            return damage;
        }
        match self {
            Self::Barrel | Self::Generator | Self::Sacks => 10.0,
            Self::MossRock | Self::Cairn => 60.0,
            Self::Pole => 25.0,
            Self::CrossingSign | Self::StationLamp | Self::StreetLamp => 15.0,
            Self::ParkedCar => 60.0,
            Self::BusShelter | Self::PhoneBox => 25.0,
            Self::StationFence | Self::StationBoard => 8.0,
            _ => 5.0,
        }
    }

    /// The sound of knocking it over, and its loudness.
    pub(super) fn sound(self) -> (Sfx, f32) {
        match self {
            Self::Crate | Self::Stump | Self::Log | Self::TownBench | Self::GardenFence => {
                (Sfx::HitWood, 0.5)
            }
            Self::Hedge | Self::Topiary | Self::FlowerBed => (Sfx::Foliage, 0.8),
            Self::ParkedCar | Self::BusShelter => (Sfx::HitMetal, 1.0),
            Self::Pole => (Sfx::HitWood, 0.9),
            Self::Sacks | Self::Tyre => (Sfx::HitDirt, 0.8),
            Self::MossRock | Self::Cairn => (Sfx::HitRock, 0.6),
            Self::RuneStone | Self::SerpentPillar | Self::Statue => (Sfx::HitRock, 1.0),
            Self::GatePost | Self::Barrier | Self::FirePit => (Sfx::HitRock, 1.0),
            Self::OilStore | Self::SeaWall => (Sfx::HitRock, 1.0),
            Self::WayShrine | Self::Rowboat | Self::FarmStand => (Sfx::HitWood, 1.0),
            Self::HuntingStand | Self::HayWagon | Self::Bandstand => (Sfx::HitWood, 1.0),
            Self::SeaLantern => (Sfx::HitWood, 0.7),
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
                | Self::TownBench
                | Self::GardenFence
                | Self::SeaLantern
                | Self::WayShrine
                | Self::Rowboat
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
            Self::Bollard | Self::LitterBin | Self::CafeTable | Self::BikeRack => Some(90.0),
            Self::PostBox | Self::Signpost | Self::Planter | Self::Topiary => Some(110.0),
            Self::TownBench | Self::FlowerBed | Self::Swings | Self::Slide => Some(130.0),
            Self::GardenFence | Self::ParkFence | Self::Hedge => Some(150.0),
            Self::StreetLamp | Self::ParkedCar | Self::BusShelter | Self::PhoneBox => Some(220.0),
            _ => None,
        }
    }

    /// Whether its lamp lights the sea road, in mist day and night.
    fn by_the_sea_road(self) -> bool {
        matches!(
            self,
            Self::SeaLantern | Self::ParapetLantern | Self::WayShrine | Self::PierHead
        )
    }

    fn index(self) -> usize {
        self as usize
    }

    /// Where its lamp shines from, just clear of the glass, and which part
    /// of its models the glass is.
    const fn lamp(self) -> Option<(Vec3, usize)> {
        match self {
            Self::StationLamp => Some((Vec3::new(0.0, 3.2, 0.68), 0)),
            Self::StreetLamp => Some((Vec3::new(0.0, 4.1, 0.0), 2)),
            Self::RadioMast => Some((Vec3::new(0.0, 24.1, 0.0), 5)),
            Self::SeaLantern => Some((Vec3::new(0.62, 2.52, 0.0), 0)),
            Self::ParapetLantern => Some((Vec3::new(0.0, 0.62, 0.0), 0)),
            Self::WayShrine => Some((Vec3::new(0.75, 1.25, 0.0), 0)),
            Self::PierHead => Some((Vec3::new(38.8, 3.9, 6.6), 0)),
            _ => None,
        }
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
        if lamp.is_some_and(|(_, part)| part == index) {
            part.insert(glass);
        }
    }
}
