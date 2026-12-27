//! The player's car: its rigid body, tuning, durability, and spawning, and
//! computer-driven cars (`AiCar`) built the same way. Driving physics live in
//! `car/physics.rs`, input in `car/input.rs`, and visuals in
//! `car/visual.rs` and, for cars put together from parts, `car/look.rs`.

mod contacts;
mod damage;
mod effects;
mod feel;
mod input;
mod lights;
mod look;
mod physics;
pub mod preview;
mod refit;
mod skim;
mod swap;
mod visual;

pub use skim::{CarSkipped, SKIP_SPEED};
pub(crate) use swap::swap_car;

use avian3d::prelude::*;
use bevy::prelude::*;
use bevy_grass::prelude::GrassInteractor;

pub use contacts::CarContactHooks;
pub(crate) use damage::Blow;
pub(crate) use damage::untouchable;
pub use damage::{CarDamage, CarHit, CarWrecked};
pub use input::{CarControls, steer_limit};
pub use physics::{TireForces, tire_forces};

use crate::{
    GameMode, GameplaySet,
    layers::GameLayer,
    mode::racing,
    parts::RefitRequest,
    terrain::{Footing, Terrain, TerrainFocus, TerrainHeading},
    vehicle::{VehicleBuild, VehicleModel},
};
use mrow_core::state::AppState;

/// The running car's parameters, from the `VehicleBuild`. Lengths in
/// metres, forces in newtons.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct CarTuning {
    pub mass: f32,
    /// Half extents of the body collider.
    pub body_half_size: Vec3,
    /// Half the track (x) and half the wheelbase (y): where the wheels sit
    /// either side of the body's centre.
    pub axle: Vec2,
    pub wheel_radius: f32,
    /// Suspension travel from the mount point at full extension.
    pub rest_length: f32,
    pub spring: f32,
    pub damper: f32,
    pub engine_force: f32,
    pub reverse_force: f32,
    pub brake_force: f32,
    pub top_speed: f32,
    pub reverse_top_speed: f32,
    /// Fraction of sideways slip removed per step, front and rear.
    pub front_grip: f32,
    pub rear_grip: f32,
    /// Share of their friction the rear wheels slide with, locked by the
    /// handbrake.
    pub handbrake_grip: f32,
    /// Peak tire force as a multiple of the wheel's load.
    pub friction: f32,
    pub rolling_resistance: f32,
    pub air_drag: f32,
    /// Downward force per (m/s)², pressing the car onto the road at speed.
    pub downforce: f32,
    /// Share of velocity water removes per second when fully submerged.
    pub water_drag: f32,
    /// Engine force left when the body is fully under water.
    pub water_engine: f32,
    /// Multiplier on the steering lock.
    pub steering: f32,
    /// Share of grip left on the steepest slopes (`slope_traction`).
    pub slope_grip: f32,
    /// See `VehicleSpec::off_road`.
    pub off_road: f32,
    /// Damage the car takes before it is wrecked.
    pub durability: f32,
}

impl Default for CarTuning {
    fn default() -> Self {
        BASE_TUNING
    }
}

impl CarTuning {
    /// `slope_grip` in Zen.
    pub(crate) const ZEN_SLOPE_GRIP: f32 = 0.65;

    /// Zen mode's extras on top of a maxed build: more downforce and grip,
    /// and slopes that stay climbable, for carefree exploring.
    pub fn zen(self) -> Self {
        Self {
            downforce: self.downforce * 1.6,
            friction: self.friction * 1.15,
            front_grip: 1.0,
            rear_grip: 1.0,
            slope_grip: Self::ZEN_SLOPE_GRIP,
            ..self
        }
    }

    /// Where each wheel's suspension is mounted, in the car's local space
    /// (forward is -Z): front pair first.
    pub fn wheel_mounts(&self) -> [Vec3; 4] {
        let Vec2 { x, y: z } = self.axle;
        let y = -0.2;
        [
            Vec3::new(-x, y, -z),
            Vec3::new(x, y, -z),
            Vec3::new(-x, y, z),
            Vec3::new(x, y, z),
        ]
    }
}

const BASE_TUNING: CarTuning = CarTuning {
    mass: 1200.0,
    body_half_size: Vec3::new(0.9, 0.35, 2.05),
    axle: Vec2::new(0.82, 1.33),
    wheel_radius: 0.36,
    rest_length: 0.45,
    spring: 38_000.0,
    damper: 5_000.0,
    engine_force: 7_200.0,
    reverse_force: 4_000.0,
    brake_force: 40_000.0,
    top_speed: 48.0,
    reverse_top_speed: 11.0,
    front_grip: 1.0,
    rear_grip: 0.95,
    handbrake_grip: 0.7,
    friction: 1.6,
    rolling_resistance: 0.015,
    air_drag: 0.32,
    downforce: 4.0,
    water_drag: 0.45,
    water_engine: 0.7,
    steering: 1.0,
    slope_grip: 0.3,
    off_road: 0.0,
    durability: 100.0,
};

#[derive(Component, Debug, Default)]
#[require(WaterLine)]
pub struct Car;

/// The water under a car: the sea, or a river, lake, marsh pool or canal
/// (`physics::find_water_line`).
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct WaterLine {
    /// Height of its surface.
    pub height: f32,
    /// Its current on the XZ plane, in metres per second.
    pub current: Vec2,
}

impl Default for WaterLine {
    fn default() -> Self {
        Self {
            height: crate::terrain::WATER_LEVEL,
            current: Vec2::ZERO,
        }
    }
}

/// A car the computer drives: a `CarMake` with the player's physics, but
/// its own controls (written by its driver, read by the physics step) and
/// more tire grip, so it holds its line.
#[derive(Component, Clone, Copy, Debug, Default)]
#[require(WaterLine)]
pub struct AiCar {
    pub controls: CarControls,
    /// How far it has lost its grip to a shove, from 0 to 1.
    pub shoved: f32,
}

/// Which car an `AiCar` is, and how it drives; its wreck keeps it.
#[derive(Component, Clone, Copy, Debug)]
pub struct CarMake {
    pub model: VehicleModel,
    pub tuning: CarTuning,
}

impl CarMake {
    pub fn stock(model: VehicleModel) -> Self {
        Self {
            model,
            tuning: VehicleBuild::stock(model).tuning(),
        }
    }
}

/// A wheel of an `AiCar`, kept out of the player's telemetry and effects.
#[derive(Component, Debug)]
pub struct AiWheel;

/// One wheel's suspension state, written by the physics step and read by
/// the visuals.
#[derive(Component, Clone, Copy, Debug)]
pub struct Wheel {
    pub index: usize,
    pub front: bool,
    /// Current suspension length (mount to wheel centre).
    pub length: f32,
    pub grounded: bool,
    /// Wheel rotation about its axle, for display.
    pub spin: f32,
    /// `length` and `spin` before the last step, to draw the wheel between
    /// steps as the body is.
    pub before: (f32, f32),
    /// Where the wheel touches the ground, and the ground's normal there.
    pub contact: Vec3,
    pub normal: Vec3,
    /// How fast the tire slides over the ground, in m/s: sideways slip,
    /// plus forward slip when braking or the handbrake lock the wheel.
    pub slip: f32,
    /// Whether the wheel touches the ground under water.
    pub in_water: bool,
    /// The ground it last touched.
    pub footing: Footing,
    /// Velocity of what it stands on, where it touches it.
    pub carried: Vec3,
    /// Where it stands while it holds a stopped car.
    pub hold: Option<Vec3>,
}

/// Where a new car is placed: from the save, a Blender `CarSpawn`, or the
/// origin.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct StartPose {
    pub position: Vec3,
    pub yaw: f32,
    /// The position is authored or saved and already at ground height.
    pub exact: bool,
}

/// What the HUD shows about the car.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct CarTelemetry {
    /// Forward speed in m/s; negative when reversing.
    pub speed: f32,
    /// The same over what it stands on: what its wheels and engine turn at.
    pub rolling: f32,
    /// Velocity of what it stands on or last stood on: a train's, if it is
    /// on the roof of one.
    pub carried: Vec3,
    /// Distance driven in this save, in metres.
    pub odometer: f32,
    pub grounded_wheels: u8,
    /// A grounded wheel has used up its suspension travel, so the body is
    /// about to touch the ground.
    pub bottomed: bool,
}

/// The player's engine is off, for a race's own reasons, and stays silent.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct EngineCut(pub bool);

/// The car's fixed-step driving physics. What pushes the car runs before it.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct DrivePhysics;

pub struct CarPlugin;

impl Plugin for CarPlugin {
    fn build(&self, app: &mut App) {
        crate::graphics::redraw_with_mirrors::<look::PaintMaterial>(app);
        app.add_plugins(preview::plugin)
            .add_plugins(look::plugin)
            .init_resource::<RefitRequest>()
            .init_resource::<StartPose>()
            .init_resource::<CarTuning>()
            .init_resource::<CarDamage>()
            .add_message::<CarWrecked>()
            .add_message::<CarHit>()
            .add_message::<CarSkipped>()
            .add_systems(Startup, (effects::setup_effects, lights::setup_lights))
            .add_systems(
                OnExit(AppState::InGame),
                (effects::clear_effects, feel::let_go),
            )
            .init_resource::<CarTelemetry>()
            .add_systems(OnEnter(AppState::InGame), spawn_car)
            .add_systems(
                Update,
                (
                    input::read_controls,
                    // A race puts the car back on its course.
                    input::reset_car_key.run_if(not(racing)),
                )
                    .in_set(GameplaySet::Input)
                    .run_if(in_state(AppState::InGame)),
            )
            .add_systems(
                FixedUpdate,
                (
                    physics::find_water_line,
                    physics::drive,
                    skim::skim,
                    physics::update_telemetry,
                    damage::apply_hits,
                )
                    .chain()
                    .in_set(DrivePhysics)
                    .run_if(in_state(AppState::InGame)),
            )
            .add_systems(
                Update,
                (
                    // Every frame, so cars spawned in play get their meshes.
                    (refit::refit, visual::spawn_car_visuals, look::follow_build).chain(),
                    (lights::fit_lights, lights::shine).chain(),
                    visual::place_wheels,
                    follow_car.run_if(not(crate::camera::flying)),
                    effects::skid_marks,
                    effects::tyre_dust,
                    effects::landing_dust,
                    effects::splash,
                    effects::engine_smoke,
                    effects::knock_sparks,
                    feel::feel,
                )
                    .in_set(GameplaySet::Simulation)
                    .run_if(in_state(AppState::InGame)),
            );
    }
}

/// The rotation for a car standing upright with heading `yaw`.
pub fn upright(yaw: f32) -> Quat {
    Quat::from_rotation_y(yaw)
}

/// Radius of the body collider's rounded edges, in metres.
const BODY_ROUNDING: f32 = 0.15;

/// Width of a tyre outside the body, in metres.
const TYRE_WIDTH: f32 = 0.3;

/// Height to drop a car from above the ground at `position`.
const DROP_HEIGHT: f32 = 1.2;
/// How far over the land a saved car may be (m).
const HIGHEST: f32 = 150.0;

pub fn spawn_position(terrain: &Terrain, pose: StartPose) -> Vec3 {
    if pose.exact {
        let ground = terrain.height.floor(pose.position);
        // A save from an older version may lie under this version's land.
        // and a damaged one far above it.
        let y = pose.position.y.clamp(ground, ground + HIGHEST) + 0.6;
        Vec3::new(pose.position.x, y, pose.position.z)
    } else {
        let ground = terrain.height.height(pose.position.x, pose.position.z);
        Vec3::new(pose.position.x, ground + DROP_HEIGHT, pose.position.z)
    }
}

fn spawn_car(
    mut commands: Commands,
    pose: Res<StartPose>,
    terrain: Res<Terrain>,
    build: Res<VehicleBuild>,
    mode: Res<GameMode>,
    mut tuning: ResMut<CarTuning>,
    mut controls: ResMut<CarControls>,
    mut cut: ResMut<EngineCut>,
) {
    *cut = EngineCut::default();
    *controls = CarControls::default();
    *tuning = player_tuning(&build, *mode);
    let position = spawn_position(&terrain, *pose);
    let place = Transform::from_translation(position).with_rotation(upright(pose.yaw));
    spawn_player(&mut commands, &tuning, place);
}

/// How the player's `build` drives in `mode`.
fn player_tuning(build: &VehicleBuild, mode: GameMode) -> CarTuning {
    let tuning = build.tuning();
    if mode.is_zen() { tuning.zen() } else { tuning }
}

/// Spawns the player's car at `place`. What it carries and how it looks and
/// sounds follow from the resources once it exists.
fn spawn_player(commands: &mut Commands, tuning: &CarTuning, place: Transform) -> Entity {
    let car = commands
        .spawn((
            Name::new("Car"),
            Car,
            place,
            CollisionLayers::new(GameLayer::Car, [GameLayer::Ground, GameLayer::Prop]),
            // Floor scrapes are dropped while driving (`contacts`).
            ActiveCollisionHooks::MODIFY_CONTACTS,
        ))
        .id();
    build_car(commands, car, tuning, false);
    car
}

/// Spawns a computer-driven car of `make` at `position`
/// (dropped from there) facing `yaw`, on `layers`.
pub(crate) fn spawn_ai_car(
    commands: &mut Commands,
    make: CarMake,
    position: Vec3,
    yaw: f32,
    layers: CollisionLayers,
) -> Entity {
    let car = commands
        .spawn((
            Name::new("AI car"),
            AiCar::default(),
            make,
            Transform::from_translation(position).with_rotation(upright(yaw)),
            layers,
        ))
        .id();
    build_car(commands, car, &make.tuning, true);
    car
}

/// Adds the body and wheels every car shares to `car`; `ai` marks the
/// wheels as an `AiCar`'s.
fn build_car(commands: &mut Commands, car: Entity, tuning: &CarTuning, ai: bool) {
    commands
        .entity(car)
        .insert((
            Visibility::default(),
            RigidBody::Dynamic,
            // Rounded edges slide over ridges instead of catching on them.
            // The rounding is added outside the inner box, so the outer size
            // still matches the body.
            Collider::round_cuboid(
                (tuning.body_half_size.x - BODY_ROUNDING) * 2.0,
                (tuning.body_half_size.y - BODY_ROUNDING) * 2.0,
                (tuning.body_half_size.z - BODY_ROUNDING) * 2.0,
                BODY_ROUNDING,
            ),
        ))
        .insert((
            Mass(tuning.mass),
            // A low centre of mass keeps the car from rolling in corners.
            CenterOfMass::new(0.0, -0.7 - tuning.body_half_size.y + 0.35, 0.0),
            // The body collider must not pull the centre of mass back up.
            NoAutoCenterOfMass,
            AngularDamping(1.4),
            Friction::new(0.2),
            SweptCcd::default(),
            TransformInterpolation,
            DespawnOnExit::<AppState>(AppState::InGame),
        ));
    // Wheels standing outside the body weigh on how it turns. Left out, their
    // grip would swing the light body to and fro instead of holding it.
    if tuning.axle.x > tuning.body_half_size.x {
        let reach = Vec3::new(
            tuning.axle.x + TYRE_WIDTH / 2.0,
            tuning.body_half_size.y,
            tuning.body_half_size.z,
        );
        let shape = Collider::cuboid(reach.x * 2.0, reach.y * 2.0, reach.z * 2.0);
        commands.entity(car).insert((
            AngularInertia::from_shape(&shape, tuning.mass),
            NoAutoAngularInertia,
        ));
    }
    for (index, mount) in tuning.wheel_mounts().into_iter().enumerate() {
        let mut wheel = commands.spawn((
            Name::new(format!("Wheel {index}")),
            Wheel {
                index,
                front: index < 2,
                length: tuning.rest_length,
                grounded: false,
                spin: 0.0,
                before: (tuning.rest_length, 0.0),
                contact: Vec3::ZERO,
                normal: Vec3::Y,
                slip: 0.0,
                in_water: false,
                footing: Footing::PAVED,
                carried: Vec3::ZERO,
                hold: None,
            },
            Transform::from_translation(mount),
            Visibility::default(),
            ChildOf(car),
        ));
        if ai {
            wheel.insert(AiWheel);
        } else {
            // Presses the grass flat under the tyre while it is on the
            // ground, leaving a track.
            wheel.insert(GrassInteractor {
                radius: 0.4,
                strength: 1.0,
                max_height: Some(tuning.rest_length + tuning.wheel_radius + 0.3),
            });
        }
    }
}

/// Streams terrain around the car.
fn follow_car(
    car: Query<(&Transform, &LinearVelocity), With<Car>>,
    mut focus: ResMut<TerrainFocus>,
    mut heading: ResMut<TerrainHeading>,
) {
    if let Ok((transform, velocity)) = car.single() {
        focus.0 = transform.translation;
        heading.0 = velocity.0;
    }
}

/// The heading of `rotation`: the yaw that `upright` turns back into it.
pub fn heading(rotation: Quat) -> f32 {
    let forward = rotation * Vec3::NEG_Z;
    (-forward.x).atan2(-forward.z)
}

/// Puts the car upright a little above the ground where it is, keeping its
/// heading, and stops it.
pub(crate) fn reset_car(
    position: &mut Position,
    rotation: &mut Rotation,
    linear: &mut LinearVelocity,
    angular: &mut AngularVelocity,
    terrain: &Terrain,
) {
    let ground = terrain.height.floor(position.0);
    position.0.y = position.0.y.max(ground) + DROP_HEIGHT;
    rotation.0 = upright(heading(rotation.0));
    linear.0 = Vec3::ZERO;
    angular.0 = Vec3::ZERO;
}
