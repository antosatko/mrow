//! Rivals: computer drivers who follow the course's line at the speed it
//! allows. Near the player each drives a real car (`AiCar`); where the land
//! is not loaded it only moves along the course, and gets a car again when
//! it comes back into reach. One that is stuck, upside down or lost is set
//! back on the course the same way.

use avian3d::prelude::*;
use bevy::prelude::*;

use super::{Race, RaceEntry, RaceKind, RaceMap, RacePhase, course::START_LINE, relay};
use crate::{
    car::{AiCar, Car, CarControls, CarMake, StartPose, spawn_ai_car, steer_limit},
    layers::GameLayer,
    terrain::TerrainChunks,
    vehicle::{VehicleBuild, VehicleModel},
};

/// Share of the course's speed the slowest rival drives at, and what each
/// faster one adds.
const SLOWEST: f32 = 0.9;
const FASTER: f32 = 0.02;
/// Most over the course's speed one goes, however far behind.
const BOLDEST: f32 = 1.12;
/// How much rivals ease off ahead of the player and push on behind, and the
/// gap in metres at which they do so fully.
const EASE_OFF: f32 = 0.12;
const PUSH_ON: f32 = 0.22;
const CATCH_UP_GAP: f32 = 150.0;
/// The same ahead of the player on a course to be cut across, which is short:
/// one shove there must not decide the race.
const SHORT_EASE: f32 = 0.24;
const SHORT_GAP: f32 = 60.0;
/// Seconds without moving, or tipped over, before a rival is set back.
const STUCK: f32 = 3.0;
/// The same for one this far off the course, in metres, at once.
const LOST: f32 = 35.0;
/// Room a returning car needs around the player, in metres.
const ROOM: f32 = 12.0;
/// Height a car is set down from.
const CLEARANCE: f32 = 0.9;

/// Metres between the middles of two cars side by side.
const ABEAM: f32 = 2.7;
/// Seconds ahead a rival looks for cars in its way, and the least metres.
const LOOK: f32 = 1.4;
const LOOK_LEAST: f32 = 9.0;
/// Metres from the course's middle a rival goes to pass, on a road and off.
const ROAD_ROOM: f32 = 3.4;
const OPEN_ROOM: f32 = 9.0;
/// Metres to the side a rival moves in a second.
const SWERVE: f32 = 4.5;

/// A car on the course, as the others see it.
#[derive(Clone, Copy, Debug)]
struct Other {
    who: Entity,
    along: f32,
    side: f32,
    speed: f32,
}

/// The lane to take past what is in the way, and the speed to fall back to
/// if there is no room beside it. `gaps` gives the metres to each car ahead.
fn way_past(
    side: f32,
    lane: f32,
    speed: f32,
    room: f32,
    gaps: impl Iterator<Item = (f32, Other)> + Clone,
) -> (f32, Option<f32>) {
    let look = (speed * LOOK).max(LOOK_LEAST);
    let near = gaps.filter(|(gap, _)| (-3.0..look).contains(gap));
    let free = |to: f32| (near.clone()).all(|(_, other)| (other.side - to).abs() > ABEAM);
    // Only what it would catch up with, or already stands beside.
    let slowest = (near.clone())
        .filter(|(gap, other)| {
            (other.side - lane).abs() < ABEAM && (other.speed < speed + 0.5 || *gap < 3.0)
        })
        .map(|(_, other)| other.speed)
        .min_by(f32::total_cmp);
    let Some(slowest) = slowest else {
        return (lane, None);
    };
    let past = (near.clone())
        .flat_map(|(_, other)| [other.side - ABEAM - 0.2, other.side + ABEAM + 0.2])
        .filter(|to| to.abs() <= room && free(*to))
        .min_by(|a, b| (a - side).abs().total_cmp(&(b - side).abs()));
    match past {
        Some(to) => (to, None),
        None => (lane, Some(slowest)),
    }
}

fn rival_layers() -> CollisionLayers {
    CollisionLayers::new(
        GameLayer::Prop,
        [GameLayer::Ground, GameLayer::Car, GameLayer::Prop],
    )
}

#[derive(Component, Debug)]
pub(super) struct Rival {
    /// How far along the course it is, and how far right of it it keeps.
    along: f32,
    lane: f32,
    /// Where it steers for now, off its lane to pass others.
    aim: f32,
    speed: f32,
    skill: f32,
    make: CarMake,
    /// Its car, while near the player.
    pub body: Option<Entity>,
    stuck: f32,
    pub finished: bool,
    /// Taken out of the race: it rolls to a stop and stays.
    pub out: bool,
    /// Its car has blown up.
    pub burst: bool,
    /// Where it stands since then.
    rest: Option<StartPose>,
    /// Metres left to the finish.
    remaining: f32,
    /// Where it is, seen from above.
    pub at: Vec2,
}

impl Rival {
    /// Rival `number` starts in front of those after it and is a little
    /// faster, so the field strings out.
    pub fn new(number: usize, along: f32, lane: f32, build: VehicleBuild) -> Self {
        let rank = usize::from(super::MAX_RIVALS).saturating_sub(1 + number);
        Self {
            along,
            lane,
            aim: lane,
            speed: 0.0,
            skill: SLOWEST + FASTER * rank as f32,
            make: CarMake {
                model: build.model,
                tuning: build.tuning(),
            },
            body: None,
            stuck: 0.0,
            finished: false,
            out: false,
            burst: false,
            rest: None,
            remaining: f32::INFINITY,
            at: Vec2::ZERO,
        }
    }
}

impl Rival {
    pub fn model(&self) -> VehicleModel {
        self.make.model
    }

    /// Metres left to the finish.
    pub fn left(&self) -> f32 {
        self.remaining
    }
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub(super) fn drive_rivals(
    mut commands: Commands,
    time: Res<Time>,
    race: Res<Race>,
    chunks: Res<TerrainChunks>,
    players: Query<(Entity, &Transform, &LinearVelocity), With<Car>>,
    mut rivals: Query<(Entity, &mut Rival)>,
    mut cars: Query<(&mut AiCar, &Transform, &LinearVelocity), Without<Car>>,
) {
    let Ok((player_car, player, player_velocity)) = players.single() else {
        return;
    };
    let dt = time.delta_secs();
    let waiting = matches!(race.phase, RacePhase::Grid(_));
    let course = &race.course;
    let player_left = race.remaining(player.translation.xz(), race.along);
    let Some(finish) = course.gates.last() else {
        return;
    };
    let beside = |who, at: Vec2, along: f32, speed| Other {
        who,
        along,
        side: course.side(at, along),
        speed,
    };
    let here = player.translation.xz();
    let (along, _) = race.nearest(here);
    let pace = player_velocity.dot(course.direction(along));
    let others: Vec<Other> = (rivals.iter())
        .filter(|(_, rival)| rival.body.is_some())
        .map(|(who, rival)| beside(who, rival.at, rival.along, rival.speed))
        .chain([beside(player_car, here, along, pace)])
        .collect();
    let room = if course.on_road { ROAD_ROOM } else { OPEN_ROOM };
    let layers = rival_layers();
    for (who, mut rival) in &mut rivals {
        if rival.out {
            let body = rival.body.and_then(|body| cars.get_mut(body).ok());
            if let Some((mut ai, transform, velocity)) = body {
                rival.speed = velocity.length();
                rival.at = transform.translation.xz();
                rival.along = course.nearest(rival.at, rival.along, 20.0, 60.0).0;
                ai.controls = CarControls {
                    brake: 0.3,
                    ..default()
                };
                let forward = transform.forward();
                let rest = StartPose {
                    position: transform.translation,
                    yaw: (-forward.x).atan2(-forward.z),
                    exact: true,
                };
                rival.rest = Some(rest);
                // Without land under it, it would fall.
                if !chunks.ready_around(rest.position, 0)
                    && let Some(body) = rival.body.take()
                {
                    commands.entity(body).try_despawn();
                }
                continue;
            }
            // Out of the player's sight it stops where it was; its car stands
            // there again whenever the land does.
            let rest = match rival.rest {
                Some(rest) => rest,
                None => {
                    let mut rest = race.pose(rival.along, rival.lane);
                    rest.position.y += CLEARANCE;
                    rest
                }
            };
            rival.rest = Some(rest);
            rival.speed = 0.0;
            if player.translation.distance(rest.position) > ROOM
                && chunks.ready_around(rest.position, 0)
            {
                let body = spawn_ai_car(&mut commands, rival.make, rest.position, rest.yaw, layers);
                commands.entity(body).insert(Name::new("Rival car"));
                rival.body = Some(body);
            }
            continue;
        }
        let gap = if rival.remaining.is_finite() {
            let ahead = player_left - rival.remaining;
            let reach = if course.cuts && ahead > 0.0 {
                SHORT_GAP
            } else {
                CATCH_UP_GAP
            };
            (ahead / reach).clamp(-1.0, 1.0)
        } else {
            0.0
        };
        let catch_up = match (gap > 0.0, course.cuts) {
            (true, true) => SHORT_EASE,
            (true, false) => EASE_OFF,
            _ => PUSH_ON,
        };
        let skill = rival.skill * (1.0 - catch_up * gap);
        let allowed = course.speed(rival.along + rival.speed * 0.3);
        let wanted = if waiting {
            0.0
        } else if rival.finished {
            8.0
        } else {
            allowed.min(rival.make.tuning.top_speed) * skill.min(BOLDEST)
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
                let at = pose.position + Vec3::Y * CLEARANCE;
                let body = spawn_ai_car(&mut commands, rival.make, at, pose.yaw, layers);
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

        let gaps = (others.iter())
            .filter(|other| other.who != who)
            .map(|other| (course.gap(along, other.along), *other));
        let side = course.side(rival.at, along);
        let (to, behind) = if waiting {
            (rival.lane, None)
        } else {
            way_past(side, rival.lane, rival.speed, room, gaps)
        };
        rival.aim += (to - rival.aim).clamp(-SWERVE * dt, SWERVE * dt);
        let wanted = behind.map_or(wanted, |behind| wanted.min((behind - 1.0).max(0.0)));

        // Aim at a point on the line ahead, further the faster it goes.
        let ahead = race.pose(along + 7.0 + rival.speed * 0.45, rival.aim);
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

/// Puts rivals into the car for where they are, in a relay.
pub(super) fn change_cars(
    mut commands: Commands,
    entry: Res<RaceEntry>,
    race: Res<Race>,
    mut rivals: Query<&mut Rival>,
    places: Query<(&Transform, &LinearVelocity)>,
) {
    if entry.0.kind != RaceKind::Relay {
        return;
    }
    for mut rival in &mut rivals {
        let build = relay::car(&race.course, rival.along);
        if rival.make.model == build.model {
            continue;
        }
        rival.make = CarMake {
            model: build.model,
            tuning: build.tuning(),
        };
        let Some(old) = rival.body.take() else {
            continue;
        };
        commands.entity(old).try_despawn();
        if let Ok((place, velocity)) = places.get(old) {
            let forward = place.forward();
            let yaw = (-forward.x).atan2(-forward.z);
            let at = place.translation + Vec3::Y * 0.2;
            let body = spawn_ai_car(&mut commands, rival.make, at, yaw, rival_layers());
            commands
                .entity(body)
                .insert((Name::new("Rival car"), LinearVelocity(velocity.0)));
            rival.body = Some(body);
        }
    }
}

/// Takes the last car out each time the cut comes, while it is not the
/// player's. Gives whether it is.
pub(super) fn cut_last(rivals: &mut Query<&mut Rival>, player_left: f32) -> bool {
    let last = (rivals.iter_mut())
        .filter(|rival| !rival.out)
        .max_by(|a, b| a.remaining.total_cmp(&b.remaining));
    match last {
        Some(mut rival) if rival.remaining > player_left => {
            rival.out = true;
            false
        }
        _ => true,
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
    map.rivals.extend(
        rivals
            .iter()
            // Else they would be taken for what is hunting the player.
            .filter(|rival| race.ranked && !rival.out)
            .map(|rival| rival.at),
    );
    map.rivals.extend(&race.trains);
    let Ok(player) = players.single() else {
        return;
    };
    if race.phase != RacePhase::Running {
        return;
    }
    let left = race.remaining(player.translation.xz(), race.along);
    let ahead = rivals
        .iter()
        .filter(|rival| !rival.out && (rival.finished || rival.remaining < left))
        .count();
    let race = race.bypass_change_detection();
    race.place = ahead + 1;
    let running = || rivals.iter().filter(|rival| !rival.out);
    race.running = running().count() + 1;
    let last = running().map(|rival| rival.remaining).fold(left, f32::max);
    race.last_behind = last - left;
}
