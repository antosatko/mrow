//! Turns driver input into `CarControls`: throttle, brake or reverse, a
//! speed-limited steering angle, the handbrake, and the reset key.

use avian3d::prelude::*;
use bevy::prelude::*;

use super::{Car, CarTelemetry, reset_car};
use crate::{
    controls::{ActionInput, InputAction},
    notifications::GameNotice,
    terrain::Terrain,
    ui_stack::UiStack,
};

/// Below this forward speed (m/s), holding Brake reverses instead.
const REVERSE_BELOW: f32 = 1.0;
/// Progressive steering: the steering input (`-1..=1`) starts moving at
/// `STEER_RATE_START` per second and speeds up to `STEER_RATE_FULL` over
/// `STEER_RAMP` seconds of holding, so taps make small corrections and a
/// held key reaches full lock quickly.
const STEER_RATE_START: f32 = 3.5;
const STEER_RATE_FULL: f32 = 12.0;
const STEER_RAMP: f32 = 0.25;
/// How fast the steering input returns to centre when released, per second.
const RETURN_RATE: f32 = 9.0;

/// What the driver asks of the car this frame.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct CarControls {
    /// `[-1, 1]`; negative reverses.
    pub throttle: f32,
    /// `[0, 1]`.
    pub brake: f32,
    pub handbrake: bool,
    /// Steering input in `[-1, 1]`; positive turns left.
    pub steer_input: f32,
    /// Front wheel angle in radians; positive turns left.
    pub steer_angle: f32,
}

/// The largest steering angle at `speed` m/s: full lock when slow, less at
/// speed so the car stays controllable.
pub fn steer_limit(speed: f32) -> f32 {
    let t = (speed.abs() / 40.0).clamp(0.0, 1.0);
    0.74 + (0.27 - 0.74) * t
}

pub(super) fn read_controls(
    input: ActionInput,
    ui: Res<UiStack>,
    time: Res<Time>,
    telemetry: Res<CarTelemetry>,
    tuning: Res<super::CarTuning>,
    mut controls: ResMut<CarControls>,
    // How long the current steering direction has been held, in seconds.
    mut held: Local<f32>,
) {
    if !ui.is_empty() {
        *held = 0.0;
        controls.set_if_neq(CarControls::default());
        return;
    }
    let accelerate = input.pressed(InputAction::Accelerate);
    let brake = input.pressed(InputAction::Brake);
    let speed = telemetry.speed;
    let (throttle, braking) = match (accelerate, brake) {
        (true, false) if speed < -REVERSE_BELOW => (0.0, 1.0),
        (true, false) => (1.0, 0.0),
        (false, true) if speed > REVERSE_BELOW => (0.0, 1.0),
        (false, true) => (-1.0, 0.0),
        _ => (0.0, 0.0),
    };

    let wanted = match (
        input.pressed(InputAction::SteerLeft),
        input.pressed(InputAction::SteerRight),
    ) {
        (true, false) => 1.0,
        (false, true) => -1.0,
        _ => 0.0,
    };
    let dt = time.delta_secs();
    let mut steer_input = controls.steer_input;
    if wanted == 0.0 {
        *held = 0.0;
        let step = RETURN_RATE * dt;
        steer_input -= steer_input.clamp(-step, step);
    } else {
        // Reversing direction counter-steers at full rate.
        if steer_input * wanted < 0.0 {
            *held = STEER_RAMP;
        }
        *held += dt;
        let ramp = (*held / STEER_RAMP).min(1.0);
        let rate = STEER_RATE_START + (STEER_RATE_FULL - STEER_RATE_START) * ramp;
        let step = rate * dt;
        steer_input += (wanted - steer_input).clamp(-step, step);
    }
    let steer_angle = steer_input * steer_limit(speed) * tuning.steering;

    controls.set_if_neq(CarControls {
        throttle,
        brake: braking,
        handbrake: input.pressed(InputAction::Handbrake),
        steer_input,
        steer_angle,
    });
}

pub(super) fn reset_car_key(
    input: ActionInput,
    ui: Res<UiStack>,
    terrain: Res<Terrain>,
    mut cars: Query<
        (
            &mut Position,
            &mut Rotation,
            &mut LinearVelocity,
            &mut AngularVelocity,
        ),
        With<Car>,
    >,
    mut notices: MessageWriter<GameNotice>,
) {
    if !ui.is_empty() || !input.just_pressed(InputAction::ResetCar) {
        return;
    }
    for (mut position, mut rotation, mut linear, mut angular) in &mut cars {
        reset_car(
            &mut position,
            &mut rotation,
            &mut linear,
            &mut angular,
            &terrain,
        );
        notices.write(GameNotice::CarReset);
    }
}
