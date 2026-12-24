//! Rivals: computer drivers who follow the course's line at the speed it
//! allows. Near the player each drives a real car (`AiCar`); where the land
//! is not loaded it only moves along the course, and gets a car again when
//! it comes back into reach. One that is stuck, upside down or lost is set
//! back on the course the same way.

use avian3d::prelude::*;
use bevy::prelude::*;

use super::{Race, RaceMap, RacePhase, course::START_LINE};
use crate::{
    car::{AiCar, Car, CarControls, CarMake, CarTuning, spawn_ai_car, steer_limit},
    layers::GameLayer,
    terrain::TerrainChunks,
    vehicle::VehicleBuild,
};

/// Share of the course's speed the slowest rival drives at, and what each
/// faster one adds.
const SLOWEST: f32 = 0.82;
const FASTER: f32 = 0.035;
/// How much rivals ease off ahead of the player and push on behind, and the
/// gap in metres at which they do so fully.
const CATCH_UP: f32 = 0.12;
const CATCH_UP_GAP: f32 = 250.0;
/// Seconds without moving, or tipped over, before a rival is set back.
const STUCK: f32 = 3.0;
/// The same for one this far off the course, in metres, at once.
const LOST: f32 = 35.0;
/// Room a returning car needs around the player, in metres.
const ROOM: f32 = 12.0;
/// Height a car is set down from.
const CLEARANCE: f32 = 0.9;

#[derive(Component, Debug)]
pub(super) struct Rival {
    /// How far along the course it is, and how far right of it it keeps.
    along: f32,
    lane: f32,
    speed: f32,
    skill: f32,
    /// Its car, while near the player.
    pub body: Option<Entity>,
    stuck: f32,
    pub finished: bool,
    /// Metres left to the finish.
    remaining: f32,
    /// Where it is, seen from above.
    at: Vec2,
}

impl Rival {
    /// Rival `number` starts in front of those after it and is a little
    /// faster, so the field strings out.
    pub fn new(number: usize, along: f32, lane: f32) -> Self {
        let rank = usize::from(super::MAX_RIVALS).saturating_sub(1 + number);
        Self {
            along,
            lane,
            speed: 0.0,
            skill: SLOWEST + FASTER * rank as f32,
            body: None,
            stuck: 0.0,
            finished: false,
            remaining: f32::INFINITY,
            at: Vec2::ZERO,
        }
    }
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub(super) fn drive_rivals(
    mut commands: Commands,
    time: Res<Time>,
    race: Res<Race>,
    tuning: Res<CarTuning>,
    build: Res<VehicleBuild>,
    chunks: Res<TerrainChunks>,
    players: Query<&Transform, With<Car>>,
    mut rivals: Query<&mut Rival>,
    mut cars: Query<(&mut AiCar, &Transform, &LinearVelocity), Without<Car>>,
) {
    let Ok(player) = players.single() else {
        return;
    };
    let dt = time.delta_secs();
    let waiting = matches!(race.phase, RacePhase::Grid(_));
    let course = &race.course;
    let player_left = race.remaining(player.translation.xz(), race.along);
    let Some(finish) = course.gates.last() else {
        return;
    };
    for mut rival in &mut rivals {
        let gap = if rival.remaining.is_finite() {
            ((player_left - rival.remaining) / CATCH_UP_GAP).clamp(-1.0, 1.0)
        } else {
            0.0
        };
        let skill = rival.skill * (1.0 - CATCH_UP * gap);
        let allowed = course.speed(rival.along + rival.speed * 0.3);
        let wanted = if waiting {
            0.0
        } else if rival.finished {
            8.0
        } else {
            allowed.min(tuning.top_speed) * skill
        };

        // A car spawned this frame is not in the world yet.
        let body = rival.body.and_then(|body| cars.get_mut(body).ok());
        let Some((mut ai, transform, velocity)) = body else {
            // Out of reach: it keeps its pace along the course.
            let change = (wanted - rival.speed).clamp(-7.0 * dt, 4.5 * dt);
            rival.speed = (rival.speed + change).max(0.0);
            rival.along += rival.speed * dt;
            rival.finished |= rival.along >= finish.along;
            let pose = race.pose(rival.along, rival.lane);
            rival.at = pose.position.xz();
            rival.remaining = race.remaining(rival.at, rival.along);
            let clear = waiting || player.translation.distance(pose.position) > ROOM;
            let over = rival.along >= course.length() - 16.0;
            if clear && !over && chunks.ready_around(pose.position, 0) {
                let layers = CollisionLayers::new(
                    GameLayer::Prop,
                    [GameLayer::Ground, GameLayer::Car, GameLayer::Prop],
                );
                let at = pose.position + Vec3::Y * CLEARANCE;
                let make = CarMake {
                    model: build.model,
                    tuning: *tuning,
                };
                let body = spawn_ai_car(&mut commands, make, at, pose.yaw, layers);
                let velocity = course.direction(rival.along) * rival.speed;
                commands
                    .entity(body)
                    .insert((Name::new("Rival car"), LinearVelocity(velocity)));
                rival.body = Some(body);
                rival.stuck = 0.0;
            }
            continue;
        };

        let position = transform.translation;
        let speed = velocity.dot(transform.rotation * Vec3::NEG_Z);
        rival.speed = speed.max(0.0);
        let (along, off) = course.nearest(position.xz(), rival.along, 20.0, 60.0);
        rival.along = along;
        rival.at = position.xz();
        rival.remaining = race.remaining(rival.at, along);
        rival.finished |= along >= finish.along
            || (!course.on_road && finish.at.xz().distance(position.xz()) < finish.radius);

        let tipped = (transform.rotation * Vec3::Y).y < 0.3;
        let standing = speed.abs() < 1.5 && wanted > 3.0 && along > START_LINE * 0.2;
        rival.stuck = if tipped || standing {
            rival.stuck + dt
        } else {
            0.0
        };
        let done = along >= course.length() - 12.0;
        if rival.stuck > STUCK || off > LOST || done || !chunks.ready_around(position, 0) {
            if let Some(body) = rival.body.take() {
                commands.entity(body).try_despawn();
            }
            // Past whatever it was stuck on.
            if rival.stuck > STUCK {
                rival.along += 10.0;
                rival.speed = rival.speed.min(8.0);
            }
            rival.stuck = 0.0;
            continue;
        }

        // Aim at a point on the line ahead, further the faster it goes.
        let ahead = race.pose(along + 7.0 + rival.speed * 0.45, rival.lane);
        let local = transform.rotation.inverse() * (ahead.position - position);
        let angle = (-local.x).atan2(-local.z);
        let limit = steer_limit(speed);
        let steer_angle = (angle * 1.6).clamp(-limit, limit);
        let difference = wanted - speed;
        let (throttle, brake) = if waiting {
            (0.0, 1.0)
        } else if difference > 0.0 {
            ((difference / 3.0).clamp(0.2, 1.0), 0.0)
        } else {
            (0.0, ((-difference - 1.5) / 5.0).clamp(0.0, 1.0))
        };
        ai.controls = CarControls {
            throttle,
            brake,
            handbrake: waiting,
            steer_input: steer_angle / limit,
            steer_angle,
        };
    }
}

/// The player's place among the rivals, and the rivals' on the map.
pub(super) fn rank(
    mut race: ResMut<Race>,
    mut map: ResMut<RaceMap>,
    players: Query<&Transform, With<Car>>,
    rivals: Query<&Rival>,
) {
    map.rivals.clear();
    map.rivals.extend(rivals.iter().map(|rival| rival.at));
    let Ok(player) = players.single() else {
        return;
    };
    if race.phase != RacePhase::Running {
        return;
    }
    let left = race.remaining(player.translation.xz(), race.along);
    let ahead = rivals
        .iter()
        .filter(|rival| rival.finished || rival.remaining < left)
        .count();
    if race.place != ahead + 1 {
        race.place = ahead + 1;
    }
}
