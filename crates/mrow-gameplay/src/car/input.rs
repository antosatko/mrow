//! Turns driver input into `CarControls`: throttle, brake or reverse, a
//! steering angle (limited by speed, except from a steering wheel), the
//! handbrake, and the reset key.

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

/// A stick moves the front wheels at most this fast (full locks per second)
/// away from the middle, and faster back and across it to catch a slide.
const STICK_RATE: f32 = 6.0;
const STICK_RETURN: f32 = 14.0;
/// A stick steers finer near the middle.
const STICK_CURVE: f32 = 1.5;
/// The front wheels' angle with a steering wheel turned all the way. It is
/// passed on as it is, at any speed.
const WHEEL_LOCK: f32 = 0.74;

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
    cars: Query<&Rotation, With<Car>>,
    mut controls: ResMut<CarControls>,
    // How long the current steering direction has been held, in seconds.
    mut held: Local<f32>,
    // The brake pedal has been down since the car was rolling.
    mut stopping: Local<bool>,
) {
    if !ui.is_empty() {
        *held = 0.0;
        controls.set_if_neq(CarControls::default());
        return;
    }
    // On a train, over its roof.
    let forward = (cars.single()).map_or(Vec3::ZERO, |rotation| rotation.0 * Vec3::NEG_Z);
    let speed = telemetry.speed - telemetry.carried.dot(forward);
    let mut go = input.amount(InputAction::Accelerate);
    let mut stop = input.amount(InputAction::Brake);
    if input.pressed_key(InputAction::Accelerate) && input.pressed_key(InputAction::Brake) {
        (go, stop) = (0.0, 0.0);
    }
    // A brake pedal kept down after stopping holds the car; it reverses once
    // it is let go and pressed again.
    *stopping = input.at_wheel() && stop > 0.0 && (*stopping || speed > REVERSE_BELOW);
    let (throttle, braking) = if speed < -REVERSE_BELOW {
        (if go > 0.0 { 0.0 } else { -stop }, go)
    } else if speed > REVERSE_BELOW || *stopping {
        (go, stop)
    } else {
        (go - stop, 0.0)
    };

    let left = input.pressed_key(InputAction::SteerLeft);
    let right = input.pressed_key(InputAction::SteerRight);
    let turned =
        input.pad_amount(InputAction::SteerLeft) - input.pad_amount(InputAction::SteerRight);
    let dt = time.delta_secs();
    let mut steer_input = controls.steer_input;
    let mut limit = steer_limit(speed);
    if left != right {
        let wanted = if left { 1.0 } else { -1.0 };
        // Reversing direction counter-steers at full rate.
        if steer_input * wanted < 0.0 {
            *held = STEER_RAMP;
        }
        *held += dt;
        let ramp = (*held / STEER_RAMP).min(1.0);
        let rate = STEER_RATE_START + (STEER_RATE_FULL - STEER_RATE_START) * ramp;
        let step = rate * dt;
        steer_input += (wanted - steer_input).clamp(-step, step);
    } else if input.at_wheel() {
        *held = 0.0;
        steer_input = turned;
        limit = WHEEL_LOCK;
    } else if turned != 0.0 {
        *held = 0.0;
        let wanted = turned.signum() * turned.abs().powf(STICK_CURVE);
        let outward = wanted * steer_input >= 0.0 && wanted.abs() > steer_input.abs();
        let step = if outward { STICK_RATE } else { STICK_RETURN } * dt;
        steer_input += (wanted - steer_input).clamp(-step, step);
    } else {
        *held = 0.0;
        let step = RETURN_RATE * dt;
        steer_input -= steer_input.clamp(-step, step);
    }
    let steer_angle = steer_input * limit * tuning.steering;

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
