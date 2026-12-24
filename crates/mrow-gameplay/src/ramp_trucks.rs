//! Ramp trucks parked on road shoulders, for jumping: a stunt ramp that
//! starts flush with the road and curves up ever more steeply (an
//! exponential) onto a flatbed trailer, ending in a lip above the cab, so a
//! fast car leaves it high and nose up. Where they stand comes from the
//! terrain's roads (`terrain/roads/ramps.rs`); each is built when the chunk
//! under its foot loads, as a child of that chunk, so it streams with it.
//! The ramp and trailer are `props/ramp-truck.glb` and the cab
//! `props/semi-truck.glb` when present, else plain shapes.

use avian3d::prelude::*;
use bevy::{
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};
use mrow_core::state::AppState;

use crate::{
    assets::{asset_exists, model_material, model_mesh},
    terrain::{ChunkCoord, DistanceFade, Ramp, TRUCK_WIDTH, Terrain, TerrainChunk},
};

/// Ramp length along the road, from its foot to the lip.
const RAMP_LENGTH: f32 = 16.0;
/// Lip height above the road.
const RAMP_HEIGHT: f32 = 4.4;
/// How sharply the ramp steepens: its height is
/// `(e^(CURVE t) - 1) / (e^CURVE - 1)` of the lip's, `t` from foot to lip,
/// which starts at about 3 degrees and ends at about 38.
const CURVE: f32 = 2.6;
/// How far below the lowest ground under it the ramp's foot is sunk.
const FOOT_SINK: f32 = 0.12;
/// Steps the curve is drawn and collided with.
const STATIONS: usize = 40;
/// Height of the trailer's deck, which carries the ramp's upper part.
const DECK: f32 = 1.3;
/// The trailer's rear and front ends, along the ramp (local -Z forward).
/// The rear starts where the ramp's top is already above the deck, so the
/// deck's edge stays tucked under the ramp instead of standing up through it.
const TRAILER: (f32, f32) = (-10.0, -21.0);
/// The cab's half size, for its collider and stand-in box.
const CAB_HALF: Vec3 = Vec3::new(1.35, 1.8, 3.04);
/// How far the cab's rear reaches under the trailer's front.
const CAB_OVERLAP: f32 = 1.5;
const CAB_MODEL: &str = "props/semi-truck.glb";
/// The ramp and trailer in the truck's frame. `tools/blender_stunts.py`
/// repeats the measures above.
const RAMP_MODEL: &str = "props/ramp-truck.glb";

pub struct RampTrucksPlugin;

impl Plugin for RampTrucksPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup_truck_assets).add_systems(
            Update,
            spawn_trucks.run_if(|state: Res<State<AppState>>| {
                matches!(state.get(), AppState::Loading | AppState::InGame)
            }),
        );
    }
}

#[derive(Resource)]
struct TruckAssets {
    ramp: Handle<Mesh>,
    /// The ramp's collider, built once from the same curve as its mesh.
    ramp_shape: Collider,
    block: Handle<Mesh>,
    wheel: Handle<Mesh>,
    paint: Handle<StandardMaterial>,
    steel: Handle<StandardMaterial>,
    rubber: Handle<StandardMaterial>,
    /// The cab model's mesh and material, or `None` to draw a box.
    cab: Option<(Handle<Mesh>, Handle<StandardMaterial>)>,
    /// The ramp and trailer model's, or `None` to draw plain shapes.
    body: Option<(Handle<Mesh>, Handle<StandardMaterial>)>,
}

fn setup_truck_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    asset_server: Res<AssetServer>,
) {
    let (positions, triangles) = ramp_shape();
    let ramp = Mesh::new(PrimitiveTopology::TriangleList, crate::graphics::BUILT_MESH)
        .with_inserted_attribute(
            Mesh::ATTRIBUTE_POSITION,
            positions.iter().map(|p| p.to_array()).collect::<Vec<_>>(),
        )
        .with_inserted_indices(Indices::U32(triangles.iter().flatten().copied().collect()))
        .with_duplicated_vertices()
        .with_computed_flat_normals();
    let model = |path: &str| {
        asset_exists(path).then(|| {
            (
                model_mesh(&asset_server, path, 0),
                model_material(&asset_server, path),
            )
        })
    };
    commands.insert_resource(TruckAssets {
        ramp: meshes.add(ramp),
        // Without the internal-edge fix a car catches on the seams between
        // the curve's steps as if on a ledge.
        ramp_shape: Collider::trimesh_with_config(
            positions,
            triangles,
            TrimeshFlags::FIX_INTERNAL_EDGES,
        ),
        block: meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
        wheel: meshes.add(Cylinder::new(0.55, 0.4)),
        paint: materials.add(StandardMaterial {
            base_color: Color::srgb(0.9, 0.62, 0.08),
            perceptual_roughness: 0.6,
            ..default()
        }),
        steel: materials.add(StandardMaterial {
            base_color: Color::srgb(0.22, 0.23, 0.25),
            metallic: 0.6,
            perceptual_roughness: 0.5,
            ..default()
        }),
        rubber: materials.add(StandardMaterial {
            base_color: Color::srgb(0.04, 0.04, 0.04),
            perceptual_roughness: 0.9,
            ..default()
        }),
        cab: model(CAB_MODEL),
        body: model(RAMP_MODEL),
    });
}

/// Height of the ramp's top `t` (0 at the foot, 1 at the lip) along it.
fn ramp_height(t: f32) -> f32 {
    RAMP_HEIGHT * (CURVE * t).exp_m1() / CURVE.exp_m1()
}

/// The ramp as a closed solid in its own frame (foot at the origin, lip
/// along -Z): its top on the curve, its floor on the road until the curve
/// rises past the trailer's deck and on the deck after.
fn ramp_shape() -> (Vec<Vec3>, Vec<[u32; 3]>) {
    let half = TRUCK_WIDTH / 2.0 - 0.1;
    let mut positions = Vec::with_capacity((STATIONS + 1) * 4);
    for station in 0..=STATIONS {
        let t = station as f32 / STATIONS as f32;
        let (z, top) = (-RAMP_LENGTH * t, ramp_height(t));
        let floor = if top > DECK && z < TRAILER.0 {
            DECK
        } else {
            0.0
        };
        // Top left, top right, floor left, floor right.
        positions.extend([
            Vec3::new(-half, top, z),
            Vec3::new(half, top, z),
            Vec3::new(-half, floor, z),
            Vec3::new(half, floor, z),
        ]);
    }
    let mut triangles = Vec::new();
    for station in 0..STATIONS as u32 {
        let [tl, tr, fl, fr] = [0, 1, 2, 3].map(|corner| station * 4 + corner);
        let [ntl, ntr, nfl, nfr] = [tl + 4, tr + 4, fl + 4, fr + 4];
        triangles.extend([
            // Top, right side, left side, floor: all facing out.
            [tl, tr, ntr],
            [tl, ntr, ntl],
            [fr, nfr, ntr],
            [fr, ntr, tr],
            [fl, ntl, nfl],
            [fl, tl, ntl],
            [fl, nfr, fr],
            [fl, nfl, nfr],
        ]);
    }
    // The lip's face, down to the deck.
    let last = STATIONS as u32 * 4;
    triangles.extend([[last + 2, last + 1, last + 3], [last + 2, last, last + 1]]);
    (positions, triangles)
}

/// Builds the ramp trucks whose foot is on each newly loaded chunk.
fn spawn_trucks(
    chunks: Query<(Entity, &TerrainChunk), Added<TerrainChunk>>,
    terrain: Res<Terrain>,
    assets: Res<TruckAssets>,
    mut commands: Commands,
) {
    for (entity, chunk) in &chunks {
        for ramp in terrain
            .height
            .roads
            .ramps(chunk.0.0, &terrain.height)
            .iter()
        {
            spawn_truck(&mut commands, &assets, &terrain, entity, chunk.0, ramp);
        }
    }
}

fn spawn_truck(
    commands: &mut Commands,
    assets: &TruckAssets,
    terrain: &Terrain,
    chunk: Entity,
    coord: ChunkCoord,
    ramp: &Ramp,
) {
    let origin = coord.center();
    // The shoulder under the ramp's first metres is seldom exactly the road
    // centre's height: sink the foot a little below the lowest ground there,
    // so its front edge is buried rather than standing up as a ledge.
    let ahead = ramp.forward.xz().normalize();
    let across = Vec2::new(-ahead.y, ahead.x) * (TRUCK_WIDTH / 2.0);
    let lowest = [-1.0, 0.0, 1.0, 3.0]
        .into_iter()
        .flat_map(|along| {
            let at = ramp.foot.xz() + ahead * along;
            [at - across, at, at + across]
        })
        .map(|at| terrain.height.height(at.x, at.y))
        .fold(ramp.foot.y, f32::min);
    let foot = ramp.foot.with_y(lowest - FOOT_SINK);
    // Local -Z runs along the ramp, foot to lip, pitched with the road.
    let frame = Transform::from_translation(foot - Vec3::new(origin.x, 0.0, origin.y))
        .looking_to(ramp.forward, Vec3::Y);
    let root = commands
        .spawn((
            Name::new("Ramp truck"),
            frame,
            Visibility::default(),
            RigidBody::Static,
            ChildOf(chunk),
        ))
        .id();
    let (mesh, material) = match &assets.body {
        Some((mesh, material)) => (mesh, material),
        None => (&assets.ramp, &assets.paint),
    };
    commands.spawn((
        Mesh3d(mesh.clone()),
        MeshMaterial3d(material.clone()),
        assets.ramp_shape.clone(),
        DistanceFade,
        Transform::default(),
        ChildOf(root),
    ));
    let plain = assets.body.is_none();
    // The trailer's bed, on its wheels.
    let length = TRAILER.0 - TRAILER.1;
    let middle = (TRAILER.0 + TRAILER.1) / 2.0;
    solid(
        commands,
        assets,
        root,
        Vec3::new(TRUCK_WIDTH - 0.2, 0.45, length),
        Vec3::new(0.0, DECK - 0.225, middle),
        plain.then_some(&assets.steel),
    );
    let axles = [TRAILER.0 - 1.2, TRAILER.0 - 2.5];
    for z in axles.into_iter().filter(|_| plain) {
        for side in [-1.0, 1.0] {
            commands.spawn((
                Mesh3d(assets.wheel.clone()),
                MeshMaterial3d(assets.rubber.clone()),
                DistanceFade,
                Transform::from_xyz(side * (TRUCK_WIDTH / 2.0 - 0.3), 0.55, z)
                    .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)),
                ChildOf(root),
            ));
        }
    }
    // The cab, ahead of the trailer and below the lip.
    let cab_z = TRAILER.1 + CAB_OVERLAP - CAB_HALF.z;
    match &assets.cab {
        Some((mesh, material)) => {
            let body = commands
                .spawn((
                    Transform::from_xyz(0.0, CAB_HALF.y, cab_z),
                    Visibility::default(),
                    Collider::cuboid(CAB_HALF.x * 2.0, CAB_HALF.y * 2.0, CAB_HALF.z * 2.0),
                    ChildOf(root),
                ))
                .id();
            commands.spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material.clone()),
                DistanceFade,
                // The model stands on its origin, facing -Z.
                Transform::from_xyz(0.0, -CAB_HALF.y, 0.0),
                ChildOf(body),
            ));
        }
        None => solid(
            commands,
            assets,
            root,
            CAB_HALF * 2.0,
            Vec3::new(0.0, CAB_HALF.y, cab_z),
            Some(&assets.steel),
        ),
    }
}

/// A solid box of `size` centred at `center` in the truck's frame, drawn in
/// `material` if given.
fn solid(
    commands: &mut Commands,
    assets: &TruckAssets,
    root: Entity,
    size: Vec3,
    center: Vec3,
    material: Option<&Handle<StandardMaterial>>,
) {
    let body = commands
        .spawn((
            Transform::from_translation(center),
            Visibility::default(),
            Collider::cuboid(size.x, size.y, size.z),
            ChildOf(root),
        ))
        .id();
    let Some(material) = material else {
        return;
    };
    commands.spawn((
        Mesh3d(assets.block.clone()),
        MeshMaterial3d(material.clone()),
        DistanceFade,
        Transform::from_scale(size),
        ChildOf(body),
    ));
}
