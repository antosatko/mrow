//! What the player's hands feel of the car: how the front tyres turn the
//! rim of a steering wheel (`WheelForce`), and jolts, slides, rough ground
//! and high speed as shakes, on a wheel or as a controller's rumble.
//!
//! The rim is not pulled to its middle but to where the front of the car is
//! going, so in a slide it turns into the countersteer by itself. Cornering
//! adds a pull back to straight, and a car that stands or flies has none.

use std::time::Duration;

use avian3d::prelude::*;
use bevy::{
    input::gamepad::{Gamepad, GamepadRumbleIntensity, GamepadRumbleRequest},
    prelude::*,
};

use super::{AiWheel, Car, CarControls, CarHit, CarTelemetry, CarTuning, Wheel};
use crate::{
    camera::CameraShake,
    controls::{ActivePad, PadKind, wheel::force::WheelForce},
    settings::PlayerSettings,
};

/// The angle between the front tyres and their way, in radians, at which
/// they pull hardest, and the share of that left when they slide far past it.
const PEAK_SLIP: f32 = 0.12;
const SLIDING: f32 = 0.45;
/// The hardest the tyres turn the rim, and the pull back to straight per g
/// of cornering.
const ALIGN: f32 = 0.5;
const CORNERING: f32 = 0.3;
/// Speed (m/s) from which the tyres pull with all they have.
const FULL_PULL: f32 = 22.0;
/// How heavy the rim is on a standing car, and on a fast one.
const DRAG: (f32, f32) = (0.45, 0.12);
/// Seconds the pull takes to follow the tyres.
const SMOOTH: f32 = 0.03;
/// A change of speed within a frame (m/s) that only a collision makes, and
/// the one that is felt in full.
const CRASH: (f32, f32) = (1.5, 11.0);
/// A car this much farther (m) than it can have driven was put there.
const PLACED: f32 = 3.0;
/// Seconds a jolt takes to fade, and how often it swings in one.
const JOLT_FADE: f32 = 0.14;
const JOLT_SWING: f32 = 9.0;
/// Share of the top speed from which the car starts to shiver, and how much.
const SPEEDING: f32 = 0.7;
const SHIVER: f32 = 0.16;
/// Shake of rough ground, and of sliding tyres.
const ROUGH: f32 = 0.16;
const SLIDE: f32 = 0.22;
/// How long each rumble is asked for: longer than any frame.
const RUMBLE: Duration = Duration::from_millis(200);

/// What lasts from frame to frame.
#[derive(Default)]
pub(super) struct Feeling {
    velocity: Vec3,
    position: Option<Vec3>,
    push: f32,
    /// The jolt fading now, from -1 to 1, and seconds since it hit.
    jolt: f32,
    since: f32,
    rumbling: bool,
}

/// How hard tyres turned `slip` radians off their way pull back to it.
fn aligning(slip: f32) -> f32 {
    let share = slip.abs() / PEAK_SLIP;
    let pull = if share < 1.0 {
        share * (2.0 - share)
    } else {
        (1.0 - (share - 1.0) * 0.2).max(SLIDING)
    };
    pull * slip.signum()
}

#[allow(clippy::type_complexity)]
pub(super) fn feel(
    time: Res<Time>,
    physics: Res<Time<Physics>>,
    (controls, telemetry, tuning): (Res<CarControls>, Res<CarTelemetry>, Res<CarTuning>),
    cars: Query<(&Position, &Rotation, &LinearVelocity, &AngularVelocity), With<Car>>,
    wheels: Query<&Wheel, Without<AiWheel>>,
    shake: Res<CameraShake>,
    mut hits: MessageReader<CarHit>,
    mut force: ResMut<WheelForce>,
    (active, settings): (Res<ActivePad>, Res<PlayerSettings>),
    gamepads: Query<Entity, With<Gamepad>>,
    mut rumbles: MessageWriter<GamepadRumbleRequest>,
    mut feeling: Local<Feeling>,
) {
    let feeling = &mut *feeling;
    let dt = time.delta_secs();
    let car = cars.single().ok().filter(|_| !physics.is_paused());
    let Some((position, rotation, velocity, spin)) = car else {
        hits.clear();
        rest(feeling, &mut force, &gamepads, &mut rumbles);
        return;
    };

    // Collisions, told from what they do to the car's speed.
    let change = velocity.0 - feeling.velocity;
    let moved = (feeling.position).is_some_and(|last| {
        let driven = velocity.length().max(feeling.velocity.length()) * dt;
        position.0.distance(last) < driven + PLACED
    });
    feeling.velocity = velocity.0;
    feeling.position = Some(position.0);
    let local = rotation.0.inverse() * change;
    let crash = local.xz().length();
    feeling.since += dt;
    let mut jolt = ((crash - CRASH.0) / (CRASH.1 - CRASH.0)).clamp(0.0, 1.0);
    if jolt > 0.0 {
        jolt = 0.3 + 0.7 * jolt;
    }
    let shot = hits.read().map(|hit| hit.impact * 0.05).fold(0.0, f32::max);
    jolt = jolt.max(shot.min(0.6));
    let fading = feeling.jolt.abs() * (-feeling.since / JOLT_FADE).exp();
    if moved && jolt > fading {
        // The rim is thrown the way the car is.
        feeling.jolt = if local.x > 0.0 { -jolt } else { jolt };
        feeling.since = 0.0;
    }
    let fade = (-feeling.since / JOLT_FADE).exp();
    let swing = (feeling.since * JOLT_SWING * std::f32::consts::TAU).cos();
    let kick = feeling.jolt * fade;

    // The front tyres.
    let forward = telemetry.rolling;
    let front = rotation.0 * Vec3::NEG_Z * tuning.axle.y;
    let going = rotation.0.inverse() * (velocity.0 - telemetry.carried + spin.0.cross(front));
    let (mut touching, mut grip, mut slide, mut rough) = (0.0, 0.0, 0.0, 0.0);
    for wheel in wheels.iter().filter(|wheel| wheel.grounded) {
        if wheel.front {
            touching += 0.5;
            grip += 0.5 * wheel.footing.grip.min(1.0);
        }
        slide += 0.25 * wheel.slip;
        rough += 0.25 * ((wheel.footing.drag - 1.0) / 5.0).clamp(0.0, 1.0);
    }
    let pace = (forward / FULL_PULL).clamp(0.0, 1.0).sqrt();
    let slip = if forward > 1.0 {
        // Positive to the left, like the steering.
        controls.steer_angle - (-going.x).atan2(-going.z)
    } else {
        0.0
    };
    let up = rotation.0 * Vec3::Y;
    let cornering = forward.max(0.0) * spin.0.dot(up) / 9.81;
    let pull = -(ALIGN * aligning(slip) * grip + CORNERING * cornering.clamp(-1.0, 1.0) * touching);
    let smooth = 1.0 - (-dt / SMOOTH).exp();
    feeling.push += (pull * pace - feeling.push) * smooth;

    // Shakes.
    let speed = velocity.length();
    let speeding = ((speed / tuning.top_speed.max(1.0) - SPEEDING) / (1.0 - SPEEDING)).max(0.0);
    let shiver = SHIVER * speeding.min(1.2).powi(2);
    let ground = ROUGH * rough * (speed / 20.0).min(1.0);
    let sliding = SLIDE * ((slide - 1.5) / 8.0).clamp(0.0, 1.0);
    let blast = shake.felt();
    let next = WheelForce {
        push: (feeling.push + kick * swing).clamp(-1.0, 1.0),
        shake: (shiver + ground + sliding + blast * 0.6).min(1.0),
        hertz: 14.0 + speed * 0.5,
        drag: DRAG.0.lerp(DRAG.1, (speed / 10.0).min(1.0)) * touching.max(0.2),
    };
    force.set_if_neq(next);

    // A controller only rumbles for what happens: one that shivers all
    // along the road tires the hands.
    let strength = settings.feedback / 100.0;
    let strong = quantize((kick.abs() + blast * 0.8) * strength);
    let weak = quantize((kick.abs() * 0.6 + sliding * 1.5 + blast * 0.4) * strength);
    let on = active.0 == Some(PadKind::Pad) && (strong > 0.0 || weak > 0.0);
    if !on {
        quiet(feeling, &gamepads, &mut rumbles);
        return;
    }
    feeling.rumbling = true;
    for gamepad in &gamepads {
        rumbles.write(GamepadRumbleRequest::Stop { gamepad });
        rumbles.write(GamepadRumbleRequest::Add {
            gamepad,
            duration: RUMBLE,
            intensity: GamepadRumbleIntensity {
                strong_motor: strong,
                weak_motor: weak,
            },
        });
    }
}

/// In steps of a sixteenth, so a controller is only told of real changes.
fn quantize(share: f32) -> f32 {
    (share.clamp(0.0, 1.0) * 16.0).round() / 16.0
}

fn quiet(
    feeling: &mut Feeling,
    gamepads: &Query<Entity, With<Gamepad>>,
    rumbles: &mut MessageWriter<GamepadRumbleRequest>,
) {
    if std::mem::take(&mut feeling.rumbling) {
        for gamepad in gamepads {
            rumbles.write(GamepadRumbleRequest::Stop { gamepad });
        }
    }
}

fn rest(
    feeling: &mut Feeling,
    force: &mut ResMut<WheelForce>,
    gamepads: &Query<Entity, With<Gamepad>>,
    rumbles: &mut MessageWriter<GamepadRumbleRequest>,
) {
    force.set_if_neq(WheelForce::default());
    quiet(feeling, gamepads, rumbles);
    *feeling = Feeling::default();
}

/// Lets go of the rim when the drive ends.
pub(super) fn let_go(
    mut force: ResMut<WheelForce>,
    gamepads: Query<Entity, With<Gamepad>>,
    mut rumbles: MessageWriter<GamepadRumbleRequest>,
) {
    force.set_if_neq(WheelForce::default());
    for gamepad in &gamepads {
        rumbles.write(GamepadRumbleRequest::Stop { gamepad });
    }
}
