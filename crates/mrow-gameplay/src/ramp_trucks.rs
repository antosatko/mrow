//! Ramp trucks parked on road shoulders, for jumping: a stunt ramp that
//! starts flush with the road and curves up ever more steeply (an
//! exponential) onto a flatbed trailer, ending in a lip above the cab, so a
//! fast car leaves it high and nose up. Where they stand comes from the
//! terrain's roads (`terrain/roads/ramps.rs`); each is built when the chunk
//! under its foot loads, as a child of that chunk, so it streams with it.
//! The ramp and trailer are `props/ramp-truck.glb` and the cab
//! `props/semi-truck.glb` when present, else plain shapes. Shots break a
//! truck to pieces, and so does a hard crash into its cab or trailer; the
//! ramp itself never gives way to a car.

use std::collections::HashMap;

use avian3d::prelude::*;
use bevy::{
    mesh::{Indices, PrimitiveTopology, VertexAttributeValues},
    prelude::*,
};
use mrow_core::state::AppState;

use crate::{
    assets::{asset_exists, model_material, model_mesh},
    terrain::{
        ChunkCoord, DistanceFade, Ramp, Structure, TRUCK_WIDTH, Terrain, TerrainChunk,
        TerrainHeight,
    },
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
/// What is drawn of a truck stays this far above the ground, and what would
/// lie lower is pressed together in as much again.
const CLEAR: f32 = 0.04;
const PRESSED: f32 = 0.06;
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
            (spawn_trucks, trim_ramps)
                .chain()
                .run_if(|state: Res<State<AppState>>| {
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
            Structure::RampTruck.standing(),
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
        Structure::layers(),
        Sunk(Transform::from_translation(foot).looking_to(ramp.forward, Vec3::Y)),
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
            solid(
                commands,
                assets,
                root,
                CAB_HALF * 2.0,
                Vec3::new(0.0, CAB_HALF.y, cab_z),
                None,
            );
            commands.spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material.clone()),
                DistanceFade,
                // The model stands on its origin, facing -Z.
                Transform::from_xyz(0.0, 0.0, cab_z),
                ChildOf(root),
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
    commands.spawn((
        Transform::from_translation(center),
        Collider::cuboid(size.x, size.y, size.z),
        Structure::layers(),
        Structure::RampTruck.sturdy(),
        ChildOf(root),
    ));
    let Some(material) = material else {
        return;
    };
    commands.spawn((
        Mesh3d(assets.block.clone()),
        MeshMaterial3d(material.clone()),
        DistanceFade,
        Transform::from_translation(center).with_scale(size),
        ChildOf(root),
    ));
}

/// A ramp as it was modelled, whose foot dips into the ground, standing here
/// in the world.
#[derive(Component)]
struct Sunk(Transform);

/// Gives each new ramp a mesh of its own that lies on the ground it stands on
/// where the model would go under. Its collider stays sunk, so that wheels
/// meet no ledge.
fn trim_ramps(
    mut commands: Commands,
    mut ramps: Query<(Entity, &Sunk, &mut Mesh3d)>,
    mut meshes: ResMut<Assets<Mesh>>,
    terrain: Res<Terrain>,
) {
    for (entity, Sunk(place), mut shown) in &mut ramps {
        let Some(mut mesh) = meshes.get(&shown.0).cloned() else {
            continue;
        };
        if let Some(VertexAttributeValues::Float32x3(positions)) =
            mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION)
        {
            let mut bed = Bed::new(place, &terrain.height);
            for position in positions {
                let [x, y, z] = *position;
                let floor = bed.floor(x, z);
                let above = y - floor;
                if above < CLEAR + PRESSED {
                    // Keeps what lies lower lower, so that nothing flickers.
                    position[1] = floor + CLEAR + PRESSED * ((above - CLEAR) / PRESSED - 1.0).exp();
                }
            }
        }
        shown.0 = meshes.add(mesh);
        commands.entity(entity).remove::<Sunk>();
    }
}

/// How far apart the ground under a ramp is looked at, across and along it.
const LOOK: f32 = 0.2;

/// What a ramp lies on, in its own frame: at each place along it a straight
/// line across, clear of all the ground there, since its planks are straight
/// and only their ends can be moved.
struct Bed<'a> {
    place: &'a Transform,
    height: &'a TerrainHeight,
    /// The ground at whole metres, between which it is drawn in triangles.
    corners: HashMap<IVec2, f32>,
    /// Height in the middle and slope of each line, by steps of `LOOK`.
    lines: HashMap<i32, (f32, f32)>,
}

impl<'a> Bed<'a> {
    fn new(place: &'a Transform, height: &'a TerrainHeight) -> Self {
        Self {
            place,
            height,
            corners: HashMap::new(),
            lines: HashMap::new(),
        }
    }

    fn floor(&mut self, x: f32, z: f32) -> f32 {
        let along = z / LOOK;
        let [near, far] = [along.floor(), along.floor() + 1.0].map(|step| {
            let (middle, slope) = self.line(step as i32);
            middle + slope * x
        });
        near + (far - near) * (along - along.floor())
    }

    fn line(&mut self, step: i32) -> (f32, f32) {
        if let Some(line) = self.lines.get(&step) {
            return *line;
        }
        let z = step as f32 * LOOK;
        let half = TRUCK_WIDTH / 2.0;
        let count = (TRUCK_WIDTH / LOOK).round() as i32;
        let across = (0..=count).map(|i| -half + i as f32 * LOOK);
        let ground: Vec<Vec2> = across.map(|x| Vec2::new(x, self.ground(x, z))).collect();
        let slope = (ground[ground.len() - 1].y - ground[0].y) / TRUCK_WIDTH;
        let middle = (ground.iter())
            .map(|at| at.y - slope * at.x)
            .fold(f32::MIN, f32::max);
        self.lines.insert(step, (middle, slope));
        (middle, slope)
    }

    /// Height of the drawn ground over the ramp's own level, whichever way
    /// the square there is halved.
    fn ground(&mut self, x: f32, z: f32) -> f32 {
        let level = self.place.transform_point(Vec3::new(x, 0.0, z));
        let cell = level.xz().floor();
        let Vec2 { x, y } = level.xz() - cell;
        let [a, b, c, d] = [IVec2::ZERO, IVec2::X, IVec2::Y, IVec2::ONE].map(|step| {
            let corner = cell.as_ivec2() + step;
            *(self.corners.entry(corner))
                .or_insert_with(|| self.height.height(corner.x as f32, corner.y as f32))
        });
        let falling = if x > y {
            a + (b - a) * x + (d - b) * y
        } else {
            a + (c - a) * y + (d - c) * x
        };
        let rising = if x + y < 1.0 {
            a + (b - a) * x + (c - a) * y
        } else {
            d + (c - d) * (1.0 - x) + (b - d) * (1.0 - y)
        };
        falling.max(rising) - level.y
    }
}
