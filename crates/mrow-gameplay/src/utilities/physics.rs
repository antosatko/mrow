//! What utilities do to the car's motion, in the fixed step before the
//! driving physics: rockets, springs, suction, the glider, the gyro, and
//! the propeller's floating.

use avian3d::prelude::*;
use bevy::prelude::*;

use super::{Utility, UtilitySlots, UtilityUsed};
use crate::{
    camera::{CameraShake, GameplayCamera},
    car::{Car, CarControls, CarTelemetry, CarTuning},
    layers::GameLayer,
    terrain::{Terrain, WATER_LEVEL},
};

const GRAVITY: f32 = 9.81;
/// Acceleration of the rocket boost, in m/s².
const BOOST: f32 = 13.0;
/// Speed a rocket burst adds, in m/s, and how far up it points at least
/// while the car stands on the ground (the chase camera looks down).
const BURST: f32 = 22.0;
const BURST_LIFT: f32 = 0.12;
/// Speed the springs throw the car up with: about 6 m high.
const SPRING: f32 = 11.5;
/// Suction's pull toward the ground, in m/s², and how far it reaches.
const SUCTION: f32 = 22.0;
const SUCTION_REACH: f32 = 4.0;
/// Fastest the glider lets the car fall, how hard it holds it up, and its
/// thrust, in m/s and m/s².
const GLIDE_FALL: f32 = 2.5;
const GLIDE_LIFT: f32 = 24.0;
const GLIDE_THRUST: f32 = 3.5;
/// Flat speed at which the wings carry fully, in m/s.
const GLIDE_SPEED: f32 = 16.0;
/// How hard the gyro turns the car level, and damps its spin, per second.
const LEVEL: f32 = 14.0;
const LEVEL_DAMPING: f32 = 5.0;
/// Seconds ahead the gyro looks for the ground it will land on.
const LOOK_AHEAD: f32 = 0.5;
/// How deep the floating body sits, as a share of its height.
const DRAUGHT: f32 = 0.45;
/// The propeller's thrust in m/s², and its turning rate in radians per
/// second at full lock.
const PROPELLER: f32 = 11.0;
/// Share of its forward speed the hull loses per second.
const WATER_DRAG: f32 = 0.3;
const RUDDER: f32 = 1.3;

/// The turn, as an angular acceleration, that brings `up` onto `target`.
fn level(up: Vec3, target: Vec3, spare: Vec3, spin: Vec3) -> Vec3 {
    // Exactly upside down, any axis will do: roll about the car's length.
    let axis = up.cross(target).try_normalize().unwrap_or(spare);
    axis * up.angle_between(target) * LEVEL - (spin - Vec3::Y * spin.y) * LEVEL_DAMPING
}

#[allow(clippy::too_many_arguments)]
pub(super) fn push_car(
    physics: Res<Time<Physics>>,
    slots: Res<UtilitySlots>,
    telemetry: Res<CarTelemetry>,
    controls: Res<CarControls>,
    terrain: Res<Terrain>,
    cameras: Query<&GlobalTransform, With<GameplayCamera>>,
    spatial: SpatialQuery,
    mut used: MessageReader<UtilityUsed>,
    mut shake: ResMut<CameraShake>,
    mut cars: Query<Forces, With<Car>>,
) {
    let Ok(mut car) = cars.single_mut() else {
        used.clear();
        return;
    };
    if physics.is_paused() {
        return;
    }
    let rotation = car.rotation();
    let position = car.position();
    let forward = rotation * Vec3::NEG_Z;
    let up = rotation * Vec3::Y;
    let airborne = telemetry.grounded_wheels == 0;

    for UtilityUsed(utility) in used.read() {
        match utility {
            Utility::RocketBurst => {
                let mut aim = cameras
                    .single()
                    .map_or(forward, |camera| camera.forward().as_vec3());
                if !airborne {
                    aim.y = aim.y.max(BURST_LIFT);
                }
                *car.linear_velocity_mut() += aim.normalize_or(forward) * BURST;
                shake.add(0.25);
            }
            Utility::Springs => {
                *car.linear_velocity_mut() += (up * 0.5 + Vec3::Y * 0.5) * SPRING;
                shake.add(0.1);
            }
            _ => {}
        }
    }

    if slots.working(Utility::RocketBoost) {
        car.apply_linear_acceleration(forward * BOOST);
        shake.add(0.012);
    }
    if slots.working(Utility::Suction)
        && let Ok(down) = Dir3::new(-up)
    {
        let filter = SpatialQueryFilter::from_mask(GameLayer::Ground);
        // Only a surface the car's belly faces holds it: from inside
        // something solid the hit has no direction.
        if let Some(hit) = spatial
            .cast_ray(position, down, SUCTION_REACH, true, &filter)
            .filter(|hit| hit.normal.dot(up) > 0.3)
        {
            // Stronger close up. On a slope it also carries the car's own
            // weight, so a wall can be driven up.
            let close = 1.0 - 0.5 * hit.distance / SUCTION_REACH;
            let weight = Vec3::Y * GRAVITY * (1.0 - hit.normal.y.clamp(0.0, 1.0));
            car.apply_linear_acceleration(-hit.normal * SUCTION * close + weight);
        }
    }
    if !airborne {
        return;
    }
    let velocity = car.linear_velocity();
    let spin = car.angular_velocity();
    if slots.working(Utility::Glider) {
        let carried = (velocity.xz().length() / GLIDE_SPEED).min(1.0);
        let lift = ((-GLIDE_FALL - velocity.y) * 3.0 + GRAVITY).clamp(0.0, GLIDE_LIFT);
        car.apply_linear_acceleration(Vec3::Y * lift * carried + forward * GLIDE_THRUST);
        // The wings level the car and steer it, banking into the turn.
        let bank = rotation * Vec3::X * controls.steer_input * -0.35;
        let turn = Vec3::Y * (controls.steer_input * 0.9 - spin.y) * 3.0;
        car.apply_angular_acceleration(
            level(up, (Vec3::Y + bank).normalize(), forward, spin) + turn,
        );
        // The path follows the nose.
        let flat = velocity.with_y(0.0);
        let wanted = forward.with_y(0.0).normalize_or_zero() * flat.length();
        car.apply_linear_acceleration((wanted - flat) * 0.9 * carried);
    } else if slots.working(Utility::Gyro) {
        let landing = position + velocity * LOOK_AHEAD;
        let ground = terrain.height.normal(landing.x, landing.z, 2.0);
        // High up, plain level; near the ground, along the slope.
        let high = position.y - terrain.height.height(position.x, position.z);
        let target = ground.lerp(Vec3::Y, (high / 15.0).clamp(0.0, 1.0));
        let mut turn = level(up, target.normalize_or(Vec3::Y), forward, spin);
        // The nose turns to where the car is going.
        let heading = forward.with_y(0.0).normalize_or_zero();
        let course = velocity.with_y(0.0);
        if course.length() > 6.0 && up.y > 0.3 {
            let off = heading.cross(course.normalize()).y;
            turn += Vec3::Y * (off * 6.0 - spin.y * 3.0);
        }
        car.apply_angular_acceleration(turn);
    }
}

/// Height of the water surface at `point`, if it is over the sea, a river,
/// a lake or a canal.
fn water_surface(terrain: &Terrain, point: Vec3) -> Option<f32> {
    let height = &terrain.height;
    let ground = height.height(point.x, point.z);
    let fresh = height.water(point.xz());
    let surface = if fresh.outside <= 0.0 {
        fresh.surface.max(WATER_LEVEL)
    } else {
        (height.road(point.xz()))
            .and_then(|road| road.canal_water())
            .unwrap_or(WATER_LEVEL)
    };
    (surface > ground).then_some(surface)
}

/// Holds the car up at its corners with the propeller fitted, and drives
/// and steers it across the water.
pub(super) fn float_car(
    physics: Res<Time<Physics>>,
    slots: Res<UtilitySlots>,
    tuning: Res<CarTuning>,
    controls: Res<CarControls>,
    terrain: Res<Terrain>,
    mut cars: Query<Forces, With<Car>>,
) {
    if physics.is_paused() || !slots.working(Utility::Propeller) {
        return;
    }
    let Ok(mut car) = cars.single_mut() else {
        return;
    };
    let rotation = car.rotation();
    let position = car.position();
    let half = tuning.body_half_size;
    let mut wet = 0.0;
    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let corner = position + rotation * Vec3::new(x * half.x, -half.y, z * half.z);
        let Some(surface) = water_surface(&terrain, corner) else {
            continue;
        };
        let draught = half.y * 2.0 * DRAUGHT;
        // Falling into a river from a bridge, the water is far above only
        // for a moment; the push stops growing so it does not throw the car.
        let depth = ((surface - corner.y) / draught).clamp(0.0, 3.0);
        if depth <= 0.0 {
            continue;
        }
        wet += 0.25;
        let rise = car.velocity_at_point(corner).y;
        let lift = (GRAVITY * depth - rise * 3.5).max(0.0);
        car.apply_force_at_point(Vec3::Y * lift * tuning.mass * 0.25, corner);
    }
    if wet <= 0.0 {
        return;
    }
    let forward = (rotation * Vec3::NEG_Z).with_y(0.0).normalize_or_zero();
    let right = forward.cross(Vec3::Y);
    let velocity = car.linear_velocity();
    let throttle = controls.throttle.max(-0.5) - controls.brake;
    let drag = velocity.dot(forward) * WATER_DRAG;
    let slide = velocity.dot(right);
    car.apply_linear_acceleration(
        (forward * (throttle * PROPELLER - drag) - right * slide * 1.4) * wet,
    );
    let reverse = if velocity.dot(forward) < -0.5 {
        -1.0
    } else {
        1.0
    };
    let moving = (velocity.length() / 5.0).min(1.0);
    let turn = controls.steer_input * RUDDER * moving * reverse;
    let spin = car.angular_velocity();
    let steer = Vec3::Y * (turn - spin.y) * 4.0;
    let calm = (Vec3::Y * spin.y - spin) * 2.0;
    car.apply_angular_acceleration((steer + calm) * wet);
}
