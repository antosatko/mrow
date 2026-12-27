//! The ghost: a car that glides over mud and water, and that only weapons can
//! touch. How it comes, stands by, fights and goes. Its moods follow the act
//! (`Event`); what it says is in `swamp/talk.rs`.

mod look;
mod racer;
mod spectre;

use avian3d::prelude::*;
use bevy::prelude::*;

use super::{
    Act, Event,
    story::{Ending, Grave, Story},
    talk::Line,
};
use crate::{
    audio::{GhostMotor, Sfx, SoundCue},
    bosses::{Boss, BossFight, Plated, PlatedDamage, Truce},
    camera::CameraShake,
    car::{Car, CarHit},
    notifications::GameNotice,
    particles::{self, Burst as _},
    railways::shove,
    terrain::{Terrain, TerrainHeight},
    weather::Weather,
};

use look::{HANGS, RADIUS, shed_wheel, summon};
pub(super) use look::{Look, load_look, show};
pub(crate) use racer::GhostRun;
pub(super) use racer::race;
use spectre::SpectreMaterial;
pub(super) use spectre::plugin as looks;

/// How high it floats over the ground or the water.
const FLOATS: f32 = 0.12;
/// Seconds after the hooks until it comes, from how far, and how near.
const COMES: f32 = 2.4;
const FROM: f32 = 46.0;
const NEAR: f32 = 8.5;
/// It talks at the latest after so many seconds.
const PATIENCE: f32 = 9.0;
/// How far from its body it waits for its parts.
const BESIDE: f32 = 6.5;
/// Health when it was refused, and when it was robbed.
const HEALTH: f32 = 950.0;
const RAGING: f32 = 800.0;
/// How near it rams, seconds until it can again, and what that does.
const RAMS: f32 = 3.5;
const APART: f32 = 2.2;
const BLOW: f32 = 4.0;
const HARDER: f32 = 1.6;
/// Metres and seconds it keeps off between two charges, and how long one is.
const CIRCLE: f32 = 21.0;
const REST: f32 = 2.3;
const CHARGE: f32 = 2.8;
/// Seconds before a charge in which its looks give warning.
const WARNS: f32 = 0.8;
/// Its speed as it comes, circles and charges, and how fast it gains it.
const CALM: f32 = 9.0;
const PROWL: f32 = 15.0;
const RUSH: f32 = 21.0;
const GAIN: f32 = 26.0;
/// Seconds it breaks down for when it rages.
const STALL: f32 = 3.0;
/// Seconds its engine cranks before it catches again.
const CRANKS: f32 = 1.8;
/// Seconds between two misfires as it rages.
const MISFIRES: f32 = 2.7;
/// Seconds it stays by the player after it took a blow for them.
const GUARDS: f32 = 3.5;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Mood {
    /// Comes up to the car, or stands by.
    Calm,
    /// Keeps off for so long before the next charge.
    Circling(f32),
    /// Rushes on for so long.
    Charging(f32),
    /// Broken down for so long.
    Stalled(f32),
    /// Beside the car it has just saved, for so long.
    Guarding(f32),
    /// In a race (`racer.rs`).
    Racing,
    /// Fading away: down into the mud, or up, once it is free.
    Leaving { up: bool },
}

#[derive(Component)]
pub(super) struct Ghost {
    at: Vec3,
    yaw: f32,
    velocity: Vec2,
    mood: Mood,
    /// How far it has appeared, 0 to 1.
    shown: f32,
    /// Seconds until it can ram again, and since it came.
    apart: f32,
    clock: f32,
    /// Charges begun, which tells one from the next.
    charges: u32,
    /// Wheels it has lost while it raged.
    shed: usize,
    /// How far its light has turned to that of a charge, 0 to 1, and whether
    /// its lamps have flared for this one.
    heat: f32,
    warned: bool,
    paint: Handle<SpectreMaterial>,
    glow: Handle<SpectreMaterial>,
}

impl Ghost {
    pub(super) fn at(&self) -> Vec3 {
        self.at
    }

    fn leaves(&self) -> bool {
        matches!(self.mood, Mood::Leaving { .. })
    }

    /// Whether it charges, or is just about to.
    fn threatens(&self) -> bool {
        match self.mood {
            Mood::Circling(left) => left < WARNS,
            Mood::Charging(_) => true,
            _ => false,
        }
    }
}

/// Height of the ground or of the water over it.
fn surface(height: &TerrainHeight, at: Vec2) -> f32 {
    height.height(at.x, at.y).max(height.water_surface(at))
}

/// The driest place beside its body.
fn beside(height: &TerrainHeight, spot: Vec3) -> Vec2 {
    let depth = |at: &Vec2| height.water_surface(*at) - height.height(at.x, at.y);
    (0..8)
        .map(|step| {
            spot.xz() + Vec2::from_angle(step as f32 * std::f32::consts::FRAC_PI_4) * BESIDE
        })
        .min_by(|a, b| depth(a).total_cmp(&depth(b)))
        .unwrap_or(spot.xz())
}

/// Brings it when the act calls for it, and lets it go when it no longer
/// does.
#[allow(clippy::too_many_arguments)]
pub(super) fn come(
    mut commands: Commands,
    look: Res<Look>,
    terrain: Res<Terrain>,
    event: Res<Event>,
    story: Res<Story>,
    mut spared: MessageReader<super::blessing::Spared>,
    paints: Res<Assets<StandardMaterial>>,
    mut materials: ResMut<Assets<SpectreMaterial>>,
    cars: Query<&Transform, With<Car>>,
    mut ghosts: Query<&mut Ghost>,
) {
    let Ok(car) = cars.single() else {
        return;
    };
    let height = &terrain.height;
    let here = car.translation.xz();
    if spared.read().count() > 0 {
        let at = here + car.right().xz() * 3.4;
        let ahead = at + car.forward().xz() * 10.0;
        let mood = Mood::Guarding(GUARDS);
        summon(
            &mut commands,
            &look,
            (&paints, &mut materials),
            height,
            (at, ahead),
            mood,
        );
    }
    let wanted = match event.act {
        Act::Hooked => event.clock > COMES,
        Act::Talking | Act::Fighting { .. } | Act::Errand => true,
        Act::Quiet | Act::Lurking | Act::Left => false,
    };
    let mut there = false;
    for mut ghost in &mut ghosts {
        if ghost.leaves() || matches!(ghost.mood, Mood::Guarding(_)) {
            continue;
        }
        if wanted {
            there = true;
        } else {
            ghost.mood = Mood::Leaving {
                up: story.blessed(),
            };
        }
    }
    if !wanted || there {
        return;
    }
    let at = if event.act == Act::Errand {
        beside(height, event.spot)
    } else {
        let way = (event.spot.xz() - here).try_normalize();
        here + way.unwrap_or(car.forward().xz().normalize_or(Vec2::X)) * FROM
    };
    let came = summon(
        &mut commands,
        &look,
        (&paints, &mut materials),
        height,
        (at, here),
        Mood::Calm,
    );
    if came && event.act == Act::Hooked {
        commands.write_message(SoundCue::at(
            Sfx::GhostArrive,
            at.extend(car.translation.y).xzy(),
        ));
    }
}

/// What the acts ask of it: to speak up once it is there, and to fight.
pub(super) fn act(
    mut commands: Commands,
    mut event: ResMut<Event>,
    mut fight: ResMut<BossFight>,
    cars: Query<&Transform, With<Car>>,
    mut ghosts: Query<(Entity, &mut Ghost, &mut Plated)>,
) {
    let mut left = None;
    if let (Ok(car), Some((entity, mut ghost, mut hull))) = (
        cars.single(),
        ghosts.iter_mut().find(|(_, ghost, _)| !ghost.leaves()),
    ) {
        match event.act {
            Act::Hooked
                if ghost.at.xz().distance(car.translation.xz()) < NEAR + 2.0
                    || event.clock > PATIENCE =>
            {
                event.enter(Act::Talking);
                event.talk.say(&[Line::Stay, Line::Cold, Line::Offer]);
            }
            Act::Fighting { angry } => {
                let most = if angry { RAGING } else { HEALTH };
                if ghost.mood == Mood::Calm {
                    ghost.mood = Mood::Circling(REST * 0.6);
                    // Now the helicopter and auto aim may take it on.
                    commands.entity(entity).remove::<Truce>();
                }
                hull.health = hull.health.min(most);
                left = Some(hull.health.max(0.0) / most);
            }
            _ => {}
        }
    }
    let ours = matches!(fight.0, Some((Boss::Ghost, _)));
    if let Some(left) = left {
        fight.set_if_neq(BossFight(Some((Boss::Ghost, left))));
    } else if ours {
        fight.0 = None;
    }
}

/// Moves it, and has it ram the car.
#[allow(clippy::type_complexity)]
pub(super) fn glide(
    time: Res<Time>,
    physics: Res<Time<Physics>>,
    terrain: Res<Terrain>,
    event: Res<Event>,
    mut shake: ResMut<CameraShake>,
    mut hits: MessageWriter<CarHit>,
    mut cues: MessageWriter<SoundCue>,
    mut cars: Query<(&Position, &Rotation, &mut LinearVelocity), (With<Car>, Without<Ghost>)>,
    mut ghosts: Query<
        (
            &mut Ghost,
            &mut Position,
            &mut Rotation,
            &mut LinearVelocity,
            &mut AngularVelocity,
            &mut GhostMotor,
        ),
        Without<Car>,
    >,
) {
    let Ok((car, heading, mut car_velocity)) = cars.single_mut() else {
        return;
    };
    let dt = time.delta_secs();
    if physics.is_paused() || dt <= 0.0 {
        return;
    }
    let angry = event.act == Act::Fighting { angry: true };
    for (mut ghost, mut position, mut rotation, mut velocity, mut spin, mut motor) in &mut ghosts {
        let ghost = &mut *ghost;
        ghost.clock += dt;
        ghost.apart -= dt;
        let to_car = car.xz() - ghost.at.xz();
        let away = to_car.length();
        let way = to_car / away.max(0.1);
        let ahead = Vec2::from_angle(-ghost.yaw - std::f32::consts::FRAC_PI_2);
        // The speed it wants, and whether it looks at the car meanwhile.
        let (wanted, faces) = match ghost.mood {
            Mood::Calm if event.act == Act::Errand => {
                let home = beside(&terrain.height, event.spot) - ghost.at.xz();
                (home.clamp_length_max(CALM), home.length() < 1.0)
            }
            Mood::Calm => {
                let left = away - NEAR;
                (way * (left * 0.8).clamp(-2.0, CALM), left < 6.0)
            }
            Mood::Circling(left) => {
                ghost.mood = Mood::Circling(left - dt);
                if left <= 0.0 {
                    ghost.charges += 1;
                    ghost.mood = Mood::Charging(CHARGE);
                    cues.write(SoundCue::at(Sfx::GhostAnger, ghost.at));
                }
                let side = if ghost.charges % 2 == 0 { 1.0 } else { -1.0 };
                let out = (CIRCLE - away) / CIRCLE;
                let round = way.perp() * side - way * out * 2.5;
                (round.normalize_or_zero() * PROWL, false)
            }
            Mood::Charging(left) => {
                ghost.mood = Mood::Charging(left - dt);
                let mut rush = ahead;
                // It turns after the car until it is past it.
                if way.dot(ahead) > 0.2 || left > CHARGE - 0.6 {
                    rush = way;
                } else if left <= 0.0 || away > 12.0 {
                    ghost.mood = if angry && ghost.charges % 2 == 1 {
                        cues.write(SoundCue::at(Sfx::GhostStall, ghost.at));
                        Mood::Stalled(STALL)
                    } else {
                        Mood::Circling(REST)
                    };
                }
                let mut top = RUSH;
                if angry {
                    // It cannot hold a line any more.
                    let veer = 0.45 * (ghost.clock * 3.1).sin() * (away / 14.0).min(1.0);
                    rush = Vec2::from_angle(veer).rotate(rush);
                    top *= 1.15;
                }
                (rush * top, false)
            }
            Mood::Stalled(left) => {
                if left >= CRANKS && left - dt < CRANKS {
                    cues.write(SoundCue::at(Sfx::GhostStart, ghost.at));
                }
                ghost.mood = if left > 0.0 {
                    Mood::Stalled(left - dt)
                } else {
                    Mood::Circling(REST * 0.4)
                };
                (Vec2::ZERO, false)
            }
            Mood::Guarding(left) => {
                ghost.mood = if left > 0.0 {
                    Mood::Guarding(left - dt)
                } else {
                    Mood::Leaving { up: true }
                };
                let side = car.xz() + (heading.0 * Vec3::X).xz() * 3.4;
                let gone = (side - ghost.at.xz()) * 3.0;
                (car_velocity.xz() + gone.clamp_length_max(12.0), false)
            }
            Mood::Leaving { .. } | Mood::Racing => (ghost.velocity * 0.97, false),
        };
        let gain = if matches!(ghost.mood, Mood::Guarding(_)) {
            80.0
        } else {
            GAIN
        };
        let stalled = matches!(ghost.mood, Mood::Stalled(_));
        *motor = GhostMotor {
            speed: ghost.velocity.length() / (RUSH * 1.15),
            throttle: if wanted.length() > ghost.velocity.length() + 1.0 {
                1.0
            } else {
                0.25
            },
            wear: if angry {
                (0.55 + 0.12 * ghost.shed as f32).min(1.0)
            } else {
                0.15
            },
            running: !stalled && !ghost.leaves(),
        };
        let beat = |clock: f32| (clock / MISFIRES).floor();
        if angry && motor.running && beat(ghost.clock) > beat(ghost.clock - dt) {
            cues.write(SoundCue::at(Sfx::GhostMisfire, ghost.at));
        }
        ghost.velocity += (wanted - ghost.velocity).clamp_length_max(gain * dt);
        let look = if faces { way } else { ghost.velocity };
        if look.length_squared() > 0.25 {
            let turn = crate::hunters::short((-look.x).atan2(-look.y) - ghost.yaw);
            ghost.yaw += turn * (4.5 * dt).min(1.0);
        }
        let at = ghost.at.xz() + ghost.velocity * dt;
        let ground = surface(&terrain.height, at) + RADIUS + HANGS + FLOATS;
        let up = match ghost.mood {
            Mood::Leaving { up: true } => ghost.at.y + 1.8 * dt,
            Mood::Leaving { up: false } => ghost.at.y - 0.9 * dt,
            _ => ghost.at.y + (ground - ghost.at.y) * (7.0 * dt).min(1.0),
        };
        ghost.at = Vec3::new(at.x, up, at.y);
        let bob = 0.05 * (ghost.clock * 1.7).sin();
        let limp = if angry {
            0.05 * (ghost.clock * 9.0).sin()
        } else {
            0.0
        };
        let turned = Quat::from_rotation_y(ghost.yaw)
            * Quat::from_rotation_z(0.03 * (ghost.clock * 1.1).sin() + limp);
        shove(
            (ghost.at + Vec3::Y * bob, turned),
            dt,
            &mut position,
            &mut rotation,
            &mut velocity,
            &mut spin,
        );

        let rams = matches!(ghost.mood, Mood::Charging(_)) && ghost.apart <= 0.0;
        if rams && away < RAMS && (car.y - ghost.at.y).abs() < 3.0 {
            ghost.apart = APART;
            let harder = if angry { HARDER } else { 1.0 };
            let from = Vec3::new(-way.x, 0.0, -way.y);
            hits.write(CarHit::enemy(BLOW * harder).toward(from));
            let push = ghost.velocity.normalize_or(way) * 6.0 * harder;
            car_velocity.0 += Vec3::new(push.x, 1.5, push.y);
            shake.add(0.6);
            cues.write(SoundCue::flat(Sfx::Crash));
        }
    }
}

/// Takes shots: refusing its question by gun starts the fight, and in the
/// fight they beat it. While it waits for its parts they go through it.
#[allow(clippy::too_many_arguments)]
pub(super) fn hurt(
    mut commands: Commands,
    server: Res<AssetServer>,
    weather: Res<Weather>,
    mut damage: MessageReader<PlatedDamage>,
    mut event: ResMut<Event>,
    mut story: ResMut<Story>,
    mut ghosts: Query<(&mut Ghost, &mut Plated)>,
    mut notices: MessageWriter<GameNotice>,
) {
    for hit in damage.read() {
        let Ok((mut ghost, mut hull)) = ghosts.get_mut(hit.body) else {
            continue;
        };
        let at = ghost.at;
        let angry = match event.act {
            _ if ghost.leaves() => continue,
            Act::Hooked | Act::Talking => {
                event.enter(Act::Fighting { angry: false });
                event.talk.say(&[Line::Refused]);
                continue;
            }
            Act::Fighting { angry } => angry,
            _ => continue,
        };
        hull.health -= hit.amount;
        // It falls apart as it rages, a wheel at a time.
        let shed = ((1.0 - hull.health / RAGING) * 4.0) as usize;
        if angry && shed > ghost.shed && hull.health > 0.0 {
            ghost.shed = shed;
            ghost.mood = Mood::Stalled(CRANKS);
            shed_wheel(&mut commands, &server, at, ghost.velocity);
        }
        if hull.health <= 0.0 {
            let tint = Vec3::new(0.35, 0.75, 1.0);
            commands.burst(move |p| {
                p.flare(at, tint, 22.0, 0.9);
                particles::ring(p, at, 7.0);
                particles::steam(p, at);
            });
            commands.write_message(SoundCue::flat(Sfx::Kill));
            commands.write_message(SoundCue::at(Sfx::GhostDefeat, at));
            if story.ending.is_none() {
                story.ending = Some(Ending::Beaten);
                story.grave = Some(Grave {
                    spot: event.spot,
                    night: weather.tonight(),
                });
            }
            event.enter(Act::Left);
            event.released = true;
            event.talk.say(&[Line::Beaten]);
            notices.write(GameNotice::GhostBeaten);
        }
    }
}
