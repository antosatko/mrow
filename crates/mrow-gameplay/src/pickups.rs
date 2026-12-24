//! Upgrade pickups scattered over the world: rare glowing crates, at most one per
//! terrain chunk, placed from the seed so a chunk that streams back in has
//! the same one. Driving into a crate puts its upgrade in the `Armory`
//! stash; `FoundPickups` remembers which chunks' crates are taken, and is
//! saved with the game.

use std::collections::BTreeSet;

use bevy::prelude::*;

use crate::{
    GameplaySet,
    assets::{model_material, model_mesh},
    car::Car,
    notifications::GameNotice,
    terrain::{
        CHUNK_SIZE, ChunkCoord, Terrain, TerrainChunk, TerrainHeight, WATER_LEVEL, model_paths,
    },
    weapons::{Armory, Upgrade},
};
use mrow_core::state::AppState;

/// The crates' models, `props/upgrade-crate.glb` and its variants, which only
/// differ in looks: the case, then the parts that shine. Boxes without them.
const MODEL: &str = "upgrade-crate";
/// Chance that a chunk has a crate.
const CHANCE: f32 = 0.025;
/// How close the car must get to take a crate, in metres.
const REACH: f32 = 3.5;
/// How high a crate floats above the ground, in metres.
const HOVER: f32 = 1.1;
/// Chunks whose crate has been taken, as chunk coordinates.
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct FoundPickups(pub BTreeSet<(i32, i32)>);

#[derive(Component, Debug)]
struct Pickup {
    coord: (i32, i32),
    upgrade: Upgrade,
    /// Height of the crate's rest point in its chunk.
    rest: f32,
}

/// One kind of crate.
#[derive(Debug)]
struct CrateLook {
    case: Handle<Mesh>,
    material: Handle<StandardMaterial>,
    band: Handle<Mesh>,
}

#[derive(Resource, Debug)]
struct PickupAssets {
    looks: Vec<CrateLook>,
    beam_mesh: Handle<Mesh>,
    band_material: Handle<StandardMaterial>,
    beam_material: Handle<StandardMaterial>,
}

pub struct PickupsPlugin;

impl Plugin for PickupsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<FoundPickups>()
            .add_systems(Startup, setup_pickup_assets)
            .add_systems(
                Update,
                (spawn_pickups, collect_pickups, hover_pickups)
                    .chain()
                    .in_set(GameplaySet::Simulation)
                    .run_if(crate::mode::with_weapons)
                    .run_if(in_state(AppState::InGame)),
            );
    }
}

/// A well-mixed hash of the seed, a chunk, and a salt.
fn hash(seed: u32, coord: ChunkCoord, salt: u32) -> u32 {
    let mut x = seed ^ 0x5851_F42D ^ salt.wrapping_mul(0x9E37_79B9);
    x ^= (coord.0.x as u32).wrapping_mul(0x85EB_CA6B);
    x = x.rotate_left(13) ^ (coord.0.y as u32).wrapping_mul(0xC2B2_AE35);
    x ^= x >> 16;
    x = x.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 13;
    x = x.wrapping_mul(0xC2B2_AE35);
    x ^ (x >> 16)
}

/// Uniform in `0..1`.
fn unit(value: u32) -> f32 {
    (value >> 8) as f32 / (1u32 << 24) as f32
}

/// The crate in a chunk, if it has one: where it rests (chunk-local) and
/// what it holds.
fn placement(height: &TerrainHeight, seed: u32, coord: ChunkCoord) -> Option<(Vec3, Upgrade)> {
    if unit(hash(seed, coord, 0)) >= CHANCE {
        return None;
    }
    let local = Vec2::new(
        unit(hash(seed, coord, 1)) - 0.5,
        unit(hash(seed, coord, 2)) - 0.5,
    ) * CHUNK_SIZE
        * 0.8;
    let world = coord.center() + local;
    let ground = height.height(world.x, world.y);
    if ground < WATER_LEVEL + 0.3 || height.on_site(world, 2.0) {
        return None;
    }
    let upgrade = Upgrade::drawn(hash(seed, coord, 3));
    Some((Vec3::new(local.x, ground + HOVER, local.y), upgrade))
}

fn setup_pickup_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    server: Res<AssetServer>,
) {
    let accent = Color::srgb(1.0, 0.62, 0.15);
    let mut looks: Vec<CrateLook> = model_paths(MODEL)
        .iter()
        .map(|path| CrateLook {
            case: model_mesh(&server, path, 0),
            material: model_material(&server, path),
            band: model_mesh(&server, path, 1),
        })
        .collect();
    if looks.is_empty() {
        looks.push(CrateLook {
            case: meshes.add(Cuboid::new(0.9, 0.9, 0.9)),
            material: materials.add(StandardMaterial {
                base_color: Color::srgb(0.16, 0.17, 0.19),
                metallic: 0.7,
                perceptual_roughness: 0.45,
                ..default()
            }),
            band: meshes.add(Cuboid::new(0.95, 0.16, 0.95)),
        });
    }
    commands.insert_resource(PickupAssets {
        looks,
        beam_mesh: meshes.add(Cylinder::new(0.07, 40.0)),
        band_material: materials.add(StandardMaterial {
            base_color: accent,
            emissive: LinearRgba::from(accent) * 8.0,
            ..default()
        }),
        beam_material: materials.add(StandardMaterial {
            base_color: accent.with_alpha(0.25),
            emissive: LinearRgba::from(accent) * 3.0,
            alpha_mode: AlphaMode::Add,
            unlit: true,
            ..default()
        }),
    });
}

fn spawn_pickups(
    mut commands: Commands,
    chunks: Query<(Entity, &TerrainChunk), Added<TerrainChunk>>,
    terrain: Res<Terrain>,
    found: Res<FoundPickups>,
    assets: Res<PickupAssets>,
) {
    for (chunk, TerrainChunk(coord)) in &chunks {
        let key = (coord.0.x, coord.0.y);
        if found.0.contains(&key) {
            continue;
        }
        let Some((rest, upgrade)) = placement(&terrain.height, terrain.seed, *coord) else {
            continue;
        };
        let pick = hash(terrain.seed, *coord, 4) as usize % assets.looks.len();
        let look = &assets.looks[pick];
        commands.spawn((
            Name::new("Upgrade crate"),
            Pickup {
                coord: key,
                upgrade,
                rest: rest.y,
            },
            Transform::from_translation(rest),
            Visibility::default(),
            ChildOf(chunk),
            children![
                (
                    Mesh3d(look.case.clone()),
                    MeshMaterial3d(look.material.clone()),
                ),
                (
                    Mesh3d(look.band.clone()),
                    MeshMaterial3d(assets.band_material.clone()),
                ),
                (
                    Mesh3d(assets.beam_mesh.clone()),
                    MeshMaterial3d(assets.beam_material.clone()),
                    Transform::from_xyz(0.0, 20.0, 0.0),
                ),
            ],
        ));
    }
}

fn collect_pickups(
    mut commands: Commands,
    cars: Query<&GlobalTransform, With<Car>>,
    pickups: Query<(Entity, &Pickup, Ref<GlobalTransform>)>,
    mut armory: ResMut<Armory>,
    mut found: ResMut<FoundPickups>,
    mut notices: MessageWriter<GameNotice>,
) {
    let Ok(car) = cars.single() else {
        return;
    };
    let car = car.translation();
    for (entity, pickup, global) in &pickups {
        // A crate just spawned has not had its world position worked out
        // yet: it still reads as the world origin, next to the start.
        if global.is_added() {
            continue;
        }
        let offset = global.translation() - car;
        if offset.xz().length() > REACH || offset.y.abs() > 4.0 {
            continue;
        }
        armory.stash.push(pickup.upgrade);
        found.0.insert(pickup.coord);
        commands.entity(entity).despawn();
        notices.write(GameNotice::Found(pickup.upgrade));
    }
}

/// Crates turn slowly and bob, so they catch the eye.
fn hover_pickups(time: Res<Time>, mut pickups: Query<(&Pickup, &mut Transform)>) {
    let t = time.elapsed_secs();
    for (pickup, mut transform) in &mut pickups {
        let phase = (pickup.coord.0 * 7 + pickup.coord.1 * 13) as f32;
        transform.translation.y = pickup.rest + 0.25 * (t * 1.8 + phase).sin();
        transform.rotation = Quat::from_rotation_y(t * 0.9 + phase);
    }
}
