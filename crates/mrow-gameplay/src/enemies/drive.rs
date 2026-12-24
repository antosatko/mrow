//! The enemies' driver: writes each enemy's `AiCar` controls to chase the
//! player and ride alongside, or go home, along the streets in towns and
//! round buildings elsewhere, steering around the sea, reversing out when
//! stuck, and putting the car back on its wheels when it rolls. Enemies
//! knock over trees and rocks they drive into, as the player does.

use avian3d::prelude::*;
use bevy::{ecs::query::QueryFilter, prelude::*};

use super::{Enemy, LOST_DISTANCE, Mood, route};
use crate::{
    car::{AiCar, Car, CarControls, CarMake, CarTuning, reset_car, steer_limit},
    layers::GameLayer,
    terrain::{
        Fixture, PropKind, StandingProp, Terrain, TerrainChunks, WATER_LEVEL, sturdy, topple,
    },
};

/// Beyond this distance from the player, an enemy drives straight at it.
const CHASE_DISTANCE: f32 = 45.0;
/// Speed (m/s) an enemy asks for when far behind.
const CHASE_SPEED: f32 = 60.0;
/// In a town: within this distance an enemy that sees the player leaves the
/// streets for them, how far off it then stays, and the most it hurries.
const TOWN_CLOSE: f32 = 26.0;
const TOWN_GAP: f32 = 11.0;
const TOWN_SPEED: f32 = 24.0;
/// Speed on the way home, and how near it is there.
const HOME_SPEED: f32 = 15.0;
const AT_HOME: f32 = 7.0;
/// Seconds between looks for the player.
const LOOK: f32 = 0.3;
/// Seconds without moving before an enemy reverses out, and how long it
/// reverses.
const STUCK_TIME: f32 = 1.5;
const REVERSE_TIME: f32 = 1.4;
/// Seconds on its side or roof before an enemy is put back on its wheels.
const FLIPPED_TIME: f32 = 2.5;

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub(super) fn drive_enemies(
    mut commands: Commands,
    time: Res<Time>,
    terrain: Res<Terrain>,
    chunks: Res<TerrainChunks>,
    spatial: SpatialQuery,
    players: Query<(&Transform, &LinearVelocity), With<Car>>,
    mut enemies: Query<(Entity, &mut Enemy, &mut AiCar, &Transform, &LinearVelocity), Without<Car>>,
) {
    let Ok((player, player_velocity)) = players.single() else {
        return;
    };
    let dt = time.delta_secs();
    let player_forward = flat(player.rotation * Vec3::NEG_Z);
    let player_right = Vec3::new(-player_forward.z, 0.0, player_forward.x);
    let player_speed = player_velocity.0.dot(player_forward).max(0.0);
    for (entity, mut enemy, mut ai, transform, velocity) in &mut enemies {
        let position = transform.translation;
        let to_player = player.translation - position;
        // Far behind, or where the ground has streamed out from under it.
        if to_player.xz().length() > LOST_DISTANCE || !chunks.ready_around(position, 0) {
            commands.entity(entity).despawn();
            continue;
        }
        let forward = transform.rotation * Vec3::NEG_Z;
        let speed = velocity.0.dot(forward);

        enemy.look -= dt;
        if enemy.look <= 0.0 {
            enemy.look += LOOK;
            enemy.sees = route::in_sight(&spatial, position, player.translation);
        }
        if enemy.mood == Mood::Returning
            && (enemy.home).is_none_or(|home| home.at.xz().distance(position.xz()) < AT_HOME)
        {
            enemy.mood = Mood::Watching;
        }
        if enemy.mood == Mood::Watching {
            ai.controls = CarControls {
                brake: 1.0,
                handbrake: true,
                ..default()
            };
            continue;
        }

        let hunting = enemy.mood == Mood::Hunting;
        let goal = match enemy.home {
            Some(home) if !hunting => home.at,
            _ => player.translation,
        };
        let close = hunting && enemy.sees && to_player.length() < TOWN_CLOSE;
        let street = (enemy.route).follow(&terrain, (position, goal), speed, dt);
        let (target, mut wanted) = if let (Some(street), false) = (street, close) {
            street
        } else if !hunting {
            (goal, HOME_SPEED)
        } else if close && terrain.height.town_near(position.xz()).is_some() {
            // No room to ride alongside between houses.
            let gap = to_player.length() - TOWN_GAP;
            let aside = player_right * enemy.side * 2.5;
            let speed = (player_speed + gap * 0.7).clamp(0.0, TOWN_SPEED);
            (player.translation + aside, speed)
        } else {
            // Far off, head for where the player is going; close, ride
            // alongside, a little ahead.
            let target = if to_player.length() > CHASE_DISTANCE {
                player.translation + player_velocity.0
            } else {
                player.translation + player_right * enemy.side * enemy.gap + player_forward * 3.0
            };
            let distance = target.distance(position);
            let speed = if distance > 30.0 {
                CHASE_SPEED
            } else {
                (player_speed + distance * 0.6).min(CHASE_SPEED)
            };
            (target, speed)
        };
        let mut way = flat(target - position);
        if street.is_none() || close {
            let look = (7.0 + speed.max(0.0) * 0.6).min(target.distance(position));
            let round = route::around(&spatial, position, way, look);
            if round.dot(way) < 0.99 {
                wanted = wanted.min(13.0);
            }
            way = round;
        }
        let local = transform.rotation.inverse() * way;
        let mut angle = (-local.x).atan2(-local.z);

        // Turn away from the sea ahead, toward the drier side.
        let heading = flat(forward);
        let look = 8.0 + speed.max(0.0) * 0.6;
        let ground = |direction: Vec3| {
            let at = position + direction * look;
            terrain.height.height(at.x, at.z)
        };
        if ground(heading) < WATER_LEVEL + 0.3 {
            let left = Quat::from_rotation_y(0.8) * heading;
            let right = Quat::from_rotation_y(-0.8) * heading;
            angle = if ground(left) > ground(right) {
                1.0
            } else {
                -1.0
            };
            wanted = wanted.min(10.0);
        }
        // Slow for sharp turns.
        if angle.abs() > 1.0 {
            wanted = wanted.min(14.0);
        }

        let limit = steer_limit(speed);
        let mut steer_angle = (angle * 1.8).clamp(-limit, limit);
        let difference = wanted - speed;
        let (mut throttle, mut brake) = if difference > 0.0 {
            ((difference / 4.0).clamp(0.3, 1.0), 0.0)
        } else if difference < -3.0 {
            (0.0, ((-difference - 3.0) / 6.0).clamp(0.0, 1.0))
        } else {
            (0.0, 0.0)
        };

        // Stuck against something: back out, steering the other way.
        if enemy.reversing > 0.0 {
            enemy.reversing -= dt;
            throttle = -1.0;
            brake = 0.0;
            steer_angle = -steer_angle;
        } else if throttle > 0.5 && speed.abs() < 1.5 {
            enemy.stuck += dt;
            if enemy.stuck > STUCK_TIME {
                enemy.stuck = 0.0;
                enemy.reversing = REVERSE_TIME;
            }
        } else {
            enemy.stuck = 0.0;
        }

        ai.controls = CarControls {
            throttle,
            brake,
            handbrake: false,
            steer_input: steer_angle / limit,
            steer_angle,
        };
    }
}

/// Puts an enemy that has rolled over back on its wheels after a moment.
pub(super) fn right_enemies(
    time: Res<Time>,
    terrain: Res<Terrain>,
    mut enemies: Query<(
        &mut Enemy,
        &mut Position,
        &mut Rotation,
        &mut LinearVelocity,
        &mut AngularVelocity,
    )>,
) {
    for (mut enemy, mut position, mut rotation, mut linear, mut angular) in &mut enemies {
        if (rotation.0 * Vec3::Y).y > 0.3 {
            enemy.flipped = 0.0;
            continue;
        }
        enemy.flipped += time.delta_secs();
        if enemy.flipped > FLIPPED_TIME {
            enemy.flipped = 0.0;
            reset_car(
                &mut position,
                &mut rotation,
                &mut linear,
                &mut angular,
                &terrain,
            );
        }
    }
}

/// Topples standing props that the cars `F` picks run into, costing them some
/// speed. Parked cars collide for real instead.
pub(crate) fn knock_props<F: QueryFilter>(
    mut commands: Commands,
    tuning: Res<CarTuning>,
    spatial: SpatialQuery,
    colliders: Query<&ColliderOf>,
    props: Query<(&StandingProp, &GlobalTransform)>,
    mut cars: Query<(&Transform, &mut LinearVelocity, Option<&CarMake>), F>,
) {
    let filter = SpatialQueryFilter::from_mask(GameLayer::Prop);
    for (transform, mut velocity, make) in &mut cars {
        if velocity.length() < 0.5 {
            continue;
        }
        let half = make.map_or(tuning.body_half_size, |make| make.tuning.body_half_size);
        let size = half * 2.0 + Vec3::new(0.2, 0.0, 0.4);
        let shape = Collider::cuboid(size.x, size.y, size.z);
        let hits =
            spatial.shape_intersections(&shape, transform.translation, transform.rotation, &filter);
        for collider in hits {
            let root = colliders.get(collider).map_or(collider, |of| of.body);
            let Ok((prop, global)) = props.get(root) else {
                continue;
            };
            if prop.kind == PropKind::Fixture(Fixture::ParkedCar) || sturdy(prop.kind) {
                continue;
            }
            topple(
                &mut commands,
                root,
                collider,
                global,
                *prop,
                velocity.0 * 0.6 + Vec3::Y * 0.5,
            );
            velocity.0 *= match prop.kind {
                PropKind::Tree | PropKind::Rock | PropKind::Fixture(Fixture::Pole) => 0.85,
                PropKind::Rail => 0.92,
                _ => 0.97,
            };
        }
    }
}

/// `v` flattened onto the ground plane and normalised.
fn flat(v: Vec3) -> Vec3 {
    Vec3::new(v.x, 0.0, v.z).normalize_or(Vec3::NEG_Z)
}
