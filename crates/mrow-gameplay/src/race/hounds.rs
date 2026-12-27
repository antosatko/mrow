//! The race with six unarmed raiders after the player (`RaceKind::Hounds`):
//! they start later and drive to box the car in. Held still between them for
//! long enough, it is caught.

use avian3d::prelude::*;
use bevy::prelude::*;

use super::{Loss, Race, RaceEntry, RaceKind, RaceNote, RacePart, RacePhase, Verdict};
use crate::{
    car::{AiCar, Car, CarControls, CarMake, spawn_ai_car, steer_limit},
    layers::GameLayer,
    terrain::{Terrain, TerrainChunks, WATER_LEVEL},
    vehicle::{STAT_COUNT, VehicleBuild, VehicleModel},
};

const PACK: usize = 6;
/// Seconds the player is ahead of them.
const HEAD_START: f32 = 10.0;
/// Seconds between two of them.
const APART: f32 = 0.5;
/// Slower than `HELD` (m/s) with two of them this near (m), the car is held,
/// and caught after so many seconds.
const HELD: f32 = 4.0;
const NEAR: f32 = 6.5;
const CAUGHT: f32 = 3.0;
/// One this far behind is brought back this far behind the player.
const LOST: f32 = 170.0;
const BACK: f32 = 95.0;
/// How each wants to stand to the car, right of it and ahead.
const PLACES: [Vec2; PACK] = [
    Vec2::new(-1.6, 8.0),
    Vec2::new(1.6, 8.0),
    Vec2::new(-3.0, 1.0),
    Vec2::new(3.0, 1.0),
    Vec2::new(-1.2, -6.0),
    Vec2::new(1.2, -6.0),
];
/// From this far off they go straight for the car.
const CLOSES_IN: f32 = 28.0;
/// Seconds without moving until one backs out, and for how long; and seconds
/// tipped over until it is put back.
const STUCK: f32 = 1.4;
const REVERSE: f32 = 1.2;
const TIPPED: f32 = 2.5;

#[derive(Component)]
pub(super) struct Hound {
    place: usize,
    stuck: f32,
    reversing: f32,
    tipped: f32,
}

fn make(number: usize) -> CarMake {
    let model = [VehicleModel::Rally, VehicleModel::Buggy][number % 2];
    let mut levels = [1; STAT_COUNT];
    levels[..4].copy_from_slice(&[8, 7, 7, 7]);
    let build = VehicleBuild {
        model,
        levels,
        custom: None,
    };
    CarMake {
        model,
        tuning: build.tuning(),
    }
}

/// Lets them loose, one after the other, and brings back those left behind.
pub(super) fn loose(
    mut commands: Commands,
    entry: Res<RaceEntry>,
    race: Res<Race>,
    chunks: Res<TerrainChunks>,
    terrain: Res<Terrain>,
    cars: Query<&Transform, With<Car>>,
    hounds: Query<(Entity, &Hound, &Transform), Without<Car>>,
) {
    if entry.0.kind != RaceKind::Hounds || race.phase != RacePhase::Running {
        return;
    }
    let Ok(car) = cars.single() else {
        return;
    };
    let here = car.translation;
    let mut about = [false; PACK];
    for (entity, hound, place) in &hounds {
        let lost = place.translation.distance(here) > LOST
            || place.translation.y < WATER_LEVEL - 1.0
            || !chunks.ready_around(place.translation, 0);
        if lost {
            commands.entity(entity).despawn();
        } else {
            about[hound.place] = true;
        }
    }
    let Some(place) = about.iter().position(|there| !there) else {
        return;
    };
    if race.clock < HEAD_START + place as f32 * APART {
        return;
    }
    // From the start, or along the way the player came.
    let along = race.along - BACK - place as f32 * 6.0;
    let side = PLACES[place].x * 1.5;
    let pose = race.pose(along.max(0.0), side);
    // Behind where the course begins, straight on back.
    let spot = pose.position + race.course.direction(0.0) * along.min(0.0);
    let ground = terrain.height.floor(spot);
    let at = spot.with_y(ground + 0.9);
    if ground < WATER_LEVEL || at.distance(here) < 45.0 || !chunks.ready_around(at, 0) {
        return;
    }
    let layers = CollisionLayers::new(
        GameLayer::Prop,
        [GameLayer::Ground, GameLayer::Car, GameLayer::Prop],
    );
    let body = spawn_ai_car(&mut commands, make(place), at, pose.yaw, layers);
    let velocity = race.course.direction(along) * 20.0;
    commands.entity(body).insert((
        Name::new("Hound"),
        Hound {
            place,
            stuck: 0.0,
            reversing: 0.0,
            tipped: 0.0,
        },
        RacePart,
        LinearVelocity(velocity),
    ));
}

/// Drives them, and tells whether they have the car.
pub(super) fn hunt(
    mut commands: Commands,
    time: Res<Time>,
    entry: Res<RaceEntry>,
    terrain: Res<Terrain>,
    mut race: ResMut<Race>,
    cars: Query<(&Transform, &LinearVelocity), With<Car>>,
    mut hounds: Query<(Entity, &mut Hound, &mut AiCar, &Transform, &LinearVelocity), Without<Car>>,
) {
    if entry.0.kind != RaceKind::Hounds {
        return;
    }
    let Ok((car, velocity)) = cars.single() else {
        return;
    };
    let dt = time.delta_secs();
    let running = race.phase == RacePhase::Running;
    let (forward, right) = (car.forward().as_vec3(), car.right().as_vec3());
    let mut nearest = f32::INFINITY;
    let mut around = 0;
    race.trains.clear();
    for (entity, mut hound, mut ai, place, own) in &mut hounds {
        let at = place.translation;
        let away = at.distance(car.translation);
        nearest = nearest.min(away);
        around += usize::from(away < NEAR);
        race.trains.push(at.xz());
        if !running {
            ai.controls = CarControls {
                brake: 1.0,
                ..default()
            };
            continue;
        }
        hound.tipped = if place.up().y < 0.3 {
            hound.tipped + dt
        } else {
            0.0
        };
        if hound.tipped > TIPPED {
            commands.entity(entity).despawn();
            continue;
        }
        let speed = own.0.dot(place.forward().as_vec3());
        let wish = PLACES[hound.place];
        let target = if away > CLOSES_IN {
            // Where the car will be.
            car.translation + velocity.0 * (away / 40.0).min(1.6)
        } else {
            car.translation + right * wish.x + forward * wish.y + velocity.0 * 0.25
        };
        let to = target - at;
        let pace = velocity.0.dot(to.normalize_or_zero()).max(0.0);
        let mut wanted = if away > CLOSES_IN {
            60.0
        } else {
            pace + to.length() * 0.9 + 2.0
        };
        let local = place.rotation.inverse() * to;
        let mut angle = (-local.x).atan2(-local.z);
        // Not into the water.
        let look = 8.0 + speed.max(0.0) * 0.6;
        let ground = |way: Vec3| {
            let ahead = at + way * look;
            terrain.height.height(ahead.x, ahead.z)
        };
        let ahead = place.forward().as_vec3();
        if ground(ahead) < WATER_LEVEL + 0.3 {
            let turned = |by: f32| ground(Quat::from_rotation_y(by) * ahead);
            angle = if turned(0.8) > turned(-0.8) {
                1.0
            } else {
                -1.0
            };
            wanted = wanted.min(10.0);
        }
        if angle.abs() > 1.0 {
            wanted = wanted.min(13.0);
        }
        let limit = steer_limit(speed);
        let mut steer_angle = (angle * 1.7).clamp(-limit, limit);
        let short = wanted - speed;
        let (mut throttle, mut brake) = if short > 0.0 {
            ((short / 4.0).clamp(0.3, 1.0), 0.0)
        } else {
            (0.0, ((-short - 2.0) / 6.0).clamp(0.0, 1.0))
        };
        if hound.reversing > 0.0 {
            hound.reversing -= dt;
            (throttle, brake) = (-1.0, 0.0);
            steer_angle = -steer_angle;
        } else if throttle > 0.5 && speed.abs() < 1.5 && away > NEAR {
            hound.stuck += dt;
            if hound.stuck > STUCK {
                hound.stuck = 0.0;
                hound.reversing = REVERSE;
            }
        } else {
            hound.stuck = 0.0;
        }
        ai.controls = CarControls {
            throttle,
            brake,
            handbrake: false,
            steer_input: steer_angle / limit,
            steer_angle,
        };
    }
    if !running {
        return;
    }
    let held = around >= 2 && velocity.length() < HELD;
    race.astray = if held {
        race.astray + dt
    } else {
        (race.astray - dt * 2.0).max(0.0)
    };
    race.note = Some(if race.astray > 0.0 {
        RaceNote::BoxedIn((CAUGHT - race.astray).max(0.0))
    } else if race.clock < HEAD_START {
        RaceNote::HeadStart(HEAD_START - race.clock)
    } else if nearest.is_finite() {
        RaceNote::PackBehind(nearest)
    } else {
        RaceNote::PackLost
    });
    if race.astray > CAUGHT {
        race.verdict = Some(Verdict::Lost(Loss::Boxed));
    }
}
