//! The free camera: flies through the world apart from the car, which rolls
//! on without a driver. The driving keys fly it (`ActionInput::flying`), the
//! land follows it, and the car keeps some land of its own.

use bevy::{
    input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll},
    prelude::*,
};
use mrow_core::state::AppState;

use super::{GameplayCamera, LOOK_SENSITIVITY, smoothing};
use crate::{
    GameplaySet,
    car::Car,
    controls::{ActionInput, InputAction},
    settings::PlayerSettings,
    terrain::{Terrain, TerrainAnchor, TerrainFocus, TerrainHeading},
    ui_stack::UiStack,
};

/// Metres per second: at first, and the range the wheel sets it in.
const SPEED: f32 = 14.0;
const SPEED_RANGE: (f32, f32) = (0.5, 150.0);
/// How many times faster it flies while the front utility's key is held.
const HURRY: f32 = 4.0;
/// How fast it reaches the speed asked for, per second.
const EASE: f32 = 6.0;
/// How near the ground it comes, in metres.
const CLEARANCE: f32 = 0.25;
/// Steepest look up and down, in radians.
const STEEPEST: f32 = 1.54;

/// Whether the camera flies free.
#[derive(Resource, Debug, Default)]
pub struct Freecam(bool);

impl Freecam {
    pub fn flying(&self) -> bool {
        self.0
    }
}

/// How the camera moves while it flies.
#[derive(Component, Debug)]
struct Flight {
    velocity: Vec3,
    speed: f32,
}

/// Asks for the free camera to start (`true`) or end.
#[derive(Resource, Debug, Default)]
pub struct FreecamRequest(pub Option<bool>);

/// Run condition: the camera flies free.
pub(crate) fn flying(freecam: Res<Freecam>) -> bool {
    freecam.flying()
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Freecam>()
        .init_resource::<FreecamRequest>()
        .add_systems(OnEnter(AppState::Loading), land)
        .add_systems(OnExit(AppState::InGame), land)
        .add_systems(
            Update,
            (
                (ask, switch).chain().in_set(GameplaySet::Input),
                (fly, carry_land)
                    .chain()
                    .in_set(GameplaySet::Simulation)
                    .run_if(flying),
            )
                .run_if(in_state(AppState::InGame)),
        );
}

/// Ends the flight with the game.
fn land(
    mut freecam: ResMut<Freecam>,
    mut request: ResMut<FreecamRequest>,
    mut anchor: ResMut<TerrainAnchor>,
) {
    freecam.0 = false;
    request.0 = None;
    anchor.0 = None;
}

fn ask(
    input: ActionInput,
    ui: Res<UiStack>,
    mut request: ResMut<FreecamRequest>,
    on: Res<Freecam>,
) {
    if ui.is_empty() && input.just_pressed(InputAction::Freecam) {
        request.0 = Some(!on.flying());
    }
}

fn switch(
    mut request: ResMut<FreecamRequest>,
    mut freecam: ResMut<Freecam>,
    mut anchor: ResMut<TerrainAnchor>,
    cameras: Query<Entity, With<GameplayCamera>>,
    mut commands: Commands,
) {
    if request.0.is_none() {
        return;
    }
    let on = request.0.take() == Some(true);
    if on == freecam.0 {
        return;
    }
    freecam.0 = on;
    anchor.0 = None;
    for camera in &cameras {
        if on {
            commands.entity(camera).insert(Flight {
                velocity: Vec3::ZERO,
                speed: SPEED,
            });
        } else {
            commands.entity(camera).remove::<Flight>();
        }
    }
}

fn fly(
    input: ActionInput,
    ui: Res<UiStack>,
    (motion, scroll): (Res<AccumulatedMouseMotion>, Res<AccumulatedMouseScroll>),
    settings: Res<PlayerSettings>,
    // Slow motion does not slow the camera.
    time: Res<Time<Real>>,
    terrain: Res<Terrain>,
    mut cameras: Query<(&mut Transform, &mut Projection, &mut Flight)>,
) {
    let Ok((mut place, mut projection, mut flight)) = cameras.single_mut() else {
        return;
    };
    // Without what speed and aiming did to it.
    let fov = settings.graphics.field_of_view.to_radians();
    if matches!(&*projection, Projection::Perspective(view) if view.fov != fov)
        && let Projection::Perspective(view) = &mut *projection
    {
        view.fov = fov;
    }
    if !ui.is_empty() {
        flight.velocity = Vec3::ZERO;
        return;
    }
    let dt = time.delta_secs().min(0.1);

    let turn = motion.delta * LOOK_SENSITIVITY * settings.mouse_sensitivity;
    let (yaw, pitch, _) = place.rotation.to_euler(EulerRot::YXZ);
    let pitch = (pitch - turn.y).clamp(-STEEPEST, STEEPEST);
    place.rotation = Quat::from_euler(EulerRot::YXZ, yaw - turn.x, pitch, 0.0);

    let speed = flight.speed * 1.15_f32.powf(scroll.delta.y);
    flight.speed = speed.clamp(SPEED_RANGE.0, SPEED_RANGE.1);
    let held = |action| f32::from(u8::from(input.flying(action)));
    let along = |more, less| held(more) - held(less);
    let wish = place.rotation
        * Vec3::new(
            along(InputAction::SteerRight, InputAction::SteerLeft),
            0.0,
            along(InputAction::Brake, InputAction::Accelerate),
        )
        + Vec3::Y * along(InputAction::Handbrake, InputAction::FreecamDown);
    let hurry = 1.0 + (HURRY - 1.0) * held(InputAction::UseFront);
    let wanted = wish.clamp_length_max(1.0) * flight.speed * hurry;
    flight.velocity = flight.velocity.lerp(wanted, smoothing(EASE, dt));
    let mut next = place.translation + flight.velocity * dt;
    next.y = next
        .y
        .max(terrain.height.height(next.x, next.z) + CLEARANCE);
    place.translation = next;
}

/// Loads land around the camera, and keeps what the car stands on.
fn carry_land(
    cameras: Query<&Transform, With<GameplayCamera>>,
    cars: Query<&Transform, With<Car>>,
    mut focus: ResMut<TerrainFocus>,
    mut heading: ResMut<TerrainHeading>,
    mut anchor: ResMut<TerrainAnchor>,
) {
    if let Ok(camera) = cameras.single() {
        focus.0 = camera.translation;
        heading.0 = Vec3::ZERO;
    }
    anchor.0 = cars.single().ok().map(|car| car.translation);
}
