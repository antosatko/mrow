//! The race with six unarmed raiders after the player (`RaceKind::Hounds`):
//! they start later, come past, and throw themselves at the car, which they
//! often miss. One that hits something hard blows up, and another comes. Held
//! still between them for long enough, the car is caught. Four of them also
//! guard the farm of `RaceKind::Harvest`, where ramming the car hurts it.

use avian3d::prelude::*;
use bevy::prelude::*;

use super::{
    Loss, Race, RaceEntry, RaceKind, RaceNote, RacePart, RacePhase, Verdict, wreck::Burnt,
};
use crate::{
    audio::{Sfx, SoundCue},
    camera::CameraShake,
    car::{AiCar, Car, CarControls, CarHit, CarMake, spawn_ai_car, steer_limit},
    layers::GameLayer,
    particles::{self, Burst as _},
    terrain::{Terrain, TerrainChunks, WATER_LEVEL},
    vehicle::{STAT_COUNT, VehicleBuild, VehicleModel},
    weapons::ShotRng,
};

const PACK: usize = 6;
const GUARDS: usize = 4;
/// So near (m) and so much faster than the car (m/s) one rams it, and seconds
/// until the same one can again.
const RAMS: (f32, f32) = (4.4, 6.5);
const AGAIN: f32 = 1.5;
/// Seconds the player is ahead of them.
const HEAD_START: f32 = 7.0;
/// Seconds between two of them.
const APART: f32 = 0.5;
/// Slower than `HELD` (m/s) with two of them this near (m), the car is held,
/// and caught after so many seconds.
const HELD: f32 = 4.0;
const NEAR: f32 = 6.5;
const CAUGHT: f32 = 3.0;
/// One this far behind is brought back this far behind the player.
const LOST: f32 = 130.0;
const BACK: f32 = 62.0;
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
/// They get this much more push (m/s²) than their engines have while they are
/// slower than the car and this much (m/s).
const PUSH: f32 = 8.0;
const FASTER: f32 = 13.0;
/// Nearer than this one lunges at the car: for so many seconds, after a wait of
/// at least and at most so many more. It goes for where it takes the car to
/// be, give or take half of this (m), and does not think again.
const LUNGES: f32 = 24.0;
const LUNGE: f32 = 1.1;
const WAITS: (f32, f32) = (0.9, 1.8);
const MISSES: f32 = 9.0;
/// How far their steering wanders, in radians.
const WANDERS: f32 = 0.13;
/// Losing this much speed (m/s) at once wrecks one; it is thrown up and about,
/// and lies there for so many seconds.
const CRASH: f32 = 8.5;
const THROWN: f32 = 6.5;
const TUMBLES: f32 = 5.0;
const LIES: f32 = 4.0;
/// A crash is felt this far off.
const FELT: f32 = 45.0;
/// Seconds without moving until one backs out, and for how long; and seconds
/// tipped over until it is put back.
const STUCK: f32 = 1.4;
const REVERSE: f32 = 1.2;
const TIPPED: f32 = 1.2;

#[derive(Component)]
pub(super) struct Hound {
    place: usize,
    stuck: f32,
    reversing: f32,
    tipped: f32,
    /// Where it throws itself, and for how long yet; less than nothing is the
    /// wait for the next time.
    lunge: (Vec3, f32),
    /// How fast it was a moment ago.
    was: Vec3,
    /// Seconds until it can hurt the car again.
    spent: f32,
    /// Seconds since it crashed.
    wrecked: Option<f32>,
}

/// How many of them there are in a race.
fn pack(kind: RaceKind) -> usize {
    match kind {
        RaceKind::Hounds => PACK,
        RaceKind::Harvest => GUARDS,
        _ => 0,
    }
}

fn make(number: usize) -> CarMake {
    let model = [VehicleModel::Rally, VehicleModel::Buggy][number % 2];
    let mut levels = [1; STAT_COUNT];
    levels[..4].copy_from_slice(&[10, 10, 7, 6]);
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
    let pack = pack(entry.0.kind);
    if pack == 0 || race.phase != RacePhase::Running {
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
    let Some(place) = about[..pack].iter().position(|there| !there) else {
        return;
    };
    if race.clock < HEAD_START + place as f32 * APART {
        return;
    }
    // From the start, or along the way the player came.
    let along = race.along - BACK - place as f32 * 6.0;
    let side = PLACES[place].x * 1.5;
    let pose = race.pose(along.max(0.0), side);
    let mut yaw = pose.yaw;
    let mut way = race.course.direction(along);
    // Behind where the course begins, straight on back.
    let mut spot = pose.position + race.course.direction(0.0) * along.min(0.0);
    if entry.0.kind == RaceKind::Harvest || spot.xz().distance(here.xz()) > LOST * 0.8 {
        // The car is off the course: behind it, then.
        way = car.forward().with_y(0.0).normalize_or_zero();
        spot = here - way * BACK + way.cross(Vec3::Y) * side;
        yaw = (-way.x).atan2(-way.z);
    }
    let ground = terrain.height.floor(spot);
    let at = spot.with_y(ground + 0.9);
    if ground < WATER_LEVEL || at.distance(here) < 45.0 || !chunks.ready_around(at, 0) {
        return;
    }
    let layers = CollisionLayers::new(
        GameLayer::Prop,
        [GameLayer::Ground, GameLayer::Car, GameLayer::Prop],
    );
    let body = spawn_ai_car(&mut commands, make(place), at, yaw, layers);
    let velocity = way * 27.0;
    commands.entity(body).insert((
        Name::new("Hound"),
        Hound {
            place,
            stuck: 0.0,
            reversing: 0.0,
            tipped: 0.0,
            lunge: (Vec3::ZERO, -WAITS.0),
            was: velocity,
            spent: 0.0,
            wrecked: None,
        },
        RacePart,
        LinearVelocity(velocity),
    ));
}

/// Drives them, and tells whether they have the car.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn hunt(
    mut commands: Commands,
    time: Res<Time>,
    entry: Res<RaceEntry>,
    terrain: Res<Terrain>,
    mut race: ResMut<Race>,
    cars: Query<(&Transform, &LinearVelocity), With<Car>>,
    mut rng: ResMut<ShotRng>,
    mut shake: ResMut<CameraShake>,
    mut hits: MessageWriter<CarHit>,
    mut hounds: Query<
        (
            Entity,
            &mut Hound,
            &mut AiCar,
            &Transform,
            &mut LinearVelocity,
            &mut AngularVelocity,
        ),
        Without<Car>,
    >,
) {
    if pack(entry.0.kind) == 0 {
        return;
    }
    let guards = entry.0.kind == RaceKind::Harvest;
    let Ok((car, velocity)) = cars.single() else {
        return;
    };
    let dt = time.delta_secs();
    let running = race.phase == RacePhase::Running;
    let (forward, right) = (car.forward().as_vec3(), car.right().as_vec3());
    let mut nearest = f32::INFINITY;
    let mut around = 0;
    race.trains.clear();
    for (entity, mut hound, mut ai, place, mut own, mut spin) in &mut hounds {
        let at = place.translation;
        let away = at.distance(car.translation);
        if let Some(lain) = &mut hound.wrecked {
            *lain += dt;
            if *lain > LIES {
                commands.entity(entity).despawn();
            }
            ai.controls = CarControls::default();
            continue;
        }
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
        let was = std::mem::replace(&mut hound.was, own.0);
        if (was - own.0).length() > CRASH || hound.tipped > TIPPED {
            hound.wrecked = Some(0.0);
            commands.entity(entity).insert(Burnt);
            commands.write_message(SoundCue::at(Sfx::Explosion, at));
            commands.burst(move |p| particles::explosion(p, at, Vec3::Y, 3.4));
            own.0 = own.0.lerp(was, 0.5) + Vec3::Y * THROWN;
            spin.0 += place.rotation * (rng.jitter() + Vec3::Z * 0.6) * TUMBLES;
            shake.add(0.4 * (1.0 - away / FELT).max(0.0));
            continue;
        }
        hound.spent -= dt;
        let rams = away < RAMS.0 && (was - velocity.0).length() > RAMS.1;
        if guards && rams && hound.spent <= 0.0 {
            hound.spent = AGAIN;
            hits.write(CarHit::enemy(3.0).toward(at - car.translation));
        }
        let speed = own.0.dot(place.forward().as_vec3());
        let wish = PLACES[hound.place];
        let (aim, left) = hound.lunge;
        let mut left = left - dt;
        if left > 0.0 || left < -WAITS.1 {
            // Mid-lunge, or it has waited long enough.
        } else if left + dt > 0.0 {
            left = -rng.next() * (WAITS.1 - WAITS.0);
        }
        let mut aim = aim;
        if left < -WAITS.1 {
            left = -WAITS.1;
            if away < LUNGES && speed > 6.0 {
                let miss = (rng.jitter() * MISSES).with_y(0.0);
                aim = car.translation + velocity.0 * (away / 26.0 + 0.35) + miss;
                left = LUNGE;
            }
        }
        hound.lunge = (aim, left);
        let lunging = left > 0.0;
        let target = if lunging {
            // Through that place and on.
            aim + (aim - at).with_y(0.0).normalize_or_zero() * 12.0
        } else if away > CLOSES_IN {
            // Where the car will be.
            car.translation + velocity.0 * (away / 40.0).min(1.6)
        } else {
            car.translation + right * wish.x + forward * wish.y + velocity.0 * 0.25
        };
        let to = target - at;
        let pace = velocity.0.dot(to.normalize_or_zero()).max(0.0);
        let mut wanted = if away > CLOSES_IN || lunging {
            60.0
        } else {
            pace + to.length() * 1.3 + 4.0
        };
        let local = place.rotation.inverse() * to;
        let mut angle = (-local.x).atan2(-local.z);
        angle += WANDERS * (race.clock * 2.3 + hound.place as f32 * 1.7).sin();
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
            wanted = wanted.min(19.0);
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
        let ground_here = terrain.height.floor(at);
        let rolls = place.up().y > 0.7 && at.y - ground_here < 1.6;
        if rolls && throttle > 0.5 && speed < velocity.length() + FASTER {
            own.0 += place.forward().as_vec3() * PUSH * dt;
            // Its own doing, not a crash.
            hound.was = own.0;
        }
        ai.controls = CarControls {
            throttle,
            brake,
            handbrake: false,
            steer_input: steer_angle / limit,
            steer_angle,
        };
    }
    if !running || guards {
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
