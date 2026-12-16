//! Roadside railings: steel beams on posts that hold a car scraping along
//! them and snap when one drives into them hard enough. Where they stand
//! comes from the terrain's roads (`terrain/roads/railings.rs`); each 4 m
//! length is a standing prop of its own (`PropKind::Rail`), so weapons
//! break it too, and streams with the chunk under it.

use avian3d::prelude::*;
use bevy::prelude::*;
use mrow_core::state::AppState;

use crate::{
    GameMode, GameplaySet,
    camera::CameraShake,
    car::{Car, CarHit},
    layers::GameLayer,
    terrain::{
        ChunkCoord, DistanceFade, PropKind, Rail, StandingProp, Terrain, TerrainChunk, topple,
    },
};

/// Momentum into a railing that breaks it, in N·s: a 1200 kg car at
/// 24 km/h, or at 100 km/h meeting it at 14 degrees.
const BREAKING: f32 = 8_000.0;
/// The same for the lengths beside a gap the car is already going through:
/// little enough that they never stop it, though it still slides along one
/// it only brushes.
const TORN: f32 = 1_500.0;
/// How closely a contact must push up or down to count as the car lying on
/// the railing, which crushes it.
const CRUSHED: f32 = 0.5;
/// Share of its speed the car loses breaking through (a full-grown tree
/// takes about 0.08 to 0.15) on top of what the fall costs it, and through each further length hit within
/// `SAME_CRASH` seconds.
const SLOWDOWN: f32 = 0.1;
const FURTHER_SLOWDOWN: f32 = 0.015;
const SAME_CRASH: f32 = 0.8;
/// The blow to the car, as `CarHit::impact`: a few points of durability.
const BLOW: f32 = 0.8;

/// Height of the beam's top, and the length the mesh is modelled at.
const TOP: f32 = 0.8;
const LENGTH: f32 = 4.0;
/// The collider stands a little taller than the beam, so a car leaning
/// into it is held rather than tripped.
const COLLIDER: Vec2 = Vec2::new(0.24, 1.1);

/// The collider of a standing length of railing. Its local X points across
/// the railing.
#[derive(Component, Debug)]
pub(crate) struct Railing;

/// A railing the car has just broken, and the car's velocity then. It no
/// longer holds the car.
#[derive(Component, Debug)]
pub(crate) struct Broken(pub Vec3);

/// Whether the car is going through a railing it has just broken.
#[derive(Resource, Debug, Default)]
pub(crate) struct RailCrash(pub bool);

/// Whether a car of `mass` moving at `velocity` breaks a railing turned by
/// `rotation` that it touches with these contact `normals`. What counts is
/// the speed into whatever face it meets: past a gap that is the end of the
/// next length, which a car grazing the railing hits nearly head-on.
pub(crate) fn breaks(
    rotation: Quat,
    normals: impl Iterator<Item = Vec3>,
    velocity: Vec3,
    mass: f32,
    crash: bool,
) -> bool {
    let mut speed = (rotation * Vec3::X).dot(velocity).abs();
    for normal in normals {
        if normal.y.abs() > CRUSHED {
            return true;
        }
        speed = speed.max(normal.dot(velocity).abs());
    }
    speed * mass > if crash { TORN } else { BREAKING }
}

pub struct RailingsPlugin;

impl Plugin for RailingsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<RailCrash>()
            .add_systems(Startup, setup_railing_assets)
            .add_systems(
                Update,
                (
                    spawn_railings.run_if(|state: Res<State<AppState>>| {
                        matches!(state.get(), AppState::Loading | AppState::InGame)
                    }),
                    break_railings
                        .in_set(GameplaySet::Simulation)
                        .run_if(in_state(AppState::InGame)),
                ),
            );
    }
}

#[derive(Resource)]
struct RailingAssets {
    mesh: Handle<Mesh>,
    steel: Handle<StandardMaterial>,
}

fn setup_railing_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // Two ridges and the web between them, and a post down into the ground.
    let block = |size: Vec3, y: f32| Mesh::from(Cuboid::from_size(size)).translated_by(Vec3::Y * y);
    let mut mesh = block(Vec3::new(0.06, 0.3, LENGTH), TOP - 0.16);
    for part in [
        block(Vec3::new(0.14, 0.09, LENGTH), TOP - 0.05),
        block(Vec3::new(0.14, 0.09, LENGTH), TOP - 0.27),
        block(Vec3::new(0.1, TOP + 0.5, 0.14), (TOP - 0.5) / 2.0 - 0.02),
    ] {
        if let Err(error) = mesh.merge(&part) {
            error!("Railing mesh parts do not match: {error}");
        }
    }
    commands.insert_resource(RailingAssets {
        mesh: meshes.add(mesh),
        steel: materials.add(StandardMaterial {
            base_color: Color::srgb(0.62, 0.64, 0.66),
            metallic: 0.6,
            perceptual_roughness: 0.5,
            ..default()
        }),
    });
}

/// Builds the railings on each newly loaded chunk.
fn spawn_railings(
    chunks: Query<(Entity, &TerrainChunk), Added<TerrainChunk>>,
    terrain: Res<Terrain>,
    assets: Res<RailingAssets>,
    mut commands: Commands,
) {
    for (entity, chunk) in &chunks {
        let height = &terrain.height;
        for rail in height.roads.rails(chunk.0.0, height).iter() {
            spawn_railing(&mut commands, &assets, entity, chunk.0, rail);
        }
    }
}

fn spawn_railing(
    commands: &mut Commands,
    assets: &RailingAssets,
    chunk: Entity,
    coord: ChunkCoord,
    rail: &Rail,
) {
    let along = rail.end - rail.start;
    let length = along.length();
    if length < 0.5 {
        return;
    }
    let origin = coord.center();
    let middle = (rail.start + rail.end) / 2.0 - Vec3::new(origin.x, 0.0, origin.y);
    let root = commands
        .spawn((
            Name::new("Railing"),
            Transform::from_translation(middle).looking_to(along, Vec3::Y),
            Visibility::default(),
            RigidBody::Static,
            StandingProp {
                kind: PropKind::Rail,
                scale: 1.0,
            },
            ChildOf(chunk),
        ))
        .id();
    commands.spawn((
        Railing,
        Collider::cuboid(COLLIDER.x, COLLIDER.y, length),
        Transform::from_xyz(0.0, COLLIDER.y / 2.0, 0.0),
        // Slick, so a car slides along it instead of spinning off it.
        Friction::new(0.05).with_combine_rule(CoefficientCombine::Min),
        CollisionLayers::new(GameLayer::Prop, [GameLayer::Car]),
        ChildOf(root),
    ));
    commands.spawn((
        Mesh3d(assets.mesh.clone()),
        MeshMaterial3d(assets.steel.clone()),
        DistanceFade,
        Transform::from_scale(Vec3::new(1.0, 1.0, length / LENGTH)),
        ChildOf(root),
    ));
}

/// Knocks broken railings away and takes their toll on the car: a good bit
/// of speed and a little durability, once per crash however many lengths
/// it takes out.
fn break_railings(
    time: Res<Time>,
    mode: Res<GameMode>,
    mut last: Local<f32>,
    mut crash: ResMut<RailCrash>,
    mut commands: Commands,
    broken: Query<(Entity, &ChildOf, &Broken), With<Railing>>,
    props: Query<(&StandingProp, &GlobalTransform)>,
    mut cars: Query<&mut LinearVelocity, With<Car>>,
    mut shake: ResMut<CameraShake>,
    mut hits: MessageWriter<CarHit>,
) {
    let now = time.elapsed_secs();
    for (collider, parent, broken) in &broken {
        let Ok((prop, global)) = props.get(parent.parent()) else {
            continue;
        };
        let push = broken.0 * 0.6 + Vec3::Y * 1.5;
        topple(
            &mut commands,
            parent.parent(),
            collider,
            global,
            *prop,
            push,
        );
        // Zen's car breaks through without feeling it.
        if mode.is_zen() {
            continue;
        }
        let first = *last == 0.0 || now - *last > SAME_CRASH;
        *last = now;
        if let Ok(mut velocity) = cars.single_mut() {
            velocity.0 *= 1.0 - if first { SLOWDOWN } else { FURTHER_SLOWDOWN };
        }
        if first {
            hits.write(CarHit { impact: BLOW });
            shake.add(0.45);
        }
    }
    crash.0 = *last > 0.0 && now - *last < SAME_CRASH;
}
