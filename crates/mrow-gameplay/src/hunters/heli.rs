//! The helicopter, which comes only when it is called over the transmitter: as
//! a boss that stays until it is shot down, then as a friend. The boss
//! circles the player with the gun under its belly firing in bursts, and now
//! and then flies straight at them to let off a string of rockets, whose
//! marks show where to drive clear. By night its lamp follows them. The
//! friend does the same to whoever is after the player, for a while.

mod arrive;
mod fire;

pub(super) use arrive::arrive;
pub(super) use fire::shoot;

use avian3d::prelude::*;
use bevy::{prelude::*, world_serialization::WorldInstanceReady};

use super::{Aim, Caller, Hunter, Look, Search, Spoils, clang, heading, sees, short};
use crate::{
    audio::{Drone, Sfx, SoundCue},
    bosses::{Boss, BossFight, Plated, PlatedDamage, Truce},
    camera::CameraShake,
    car::Car,
    enemies::Enemy,
    environment::MistBeam,
    notifications::GameNotice,
    particles::{self, Burst as _, Particles},
    places::StationClock,
    railways::shove,
    terrain::{Terrain, WATER_LEVEL},
    transmitter::Transmitter,
    weapons::{Caliber, Shootable, ShotRng, WeaponAssets, explosion},
    weather::Weather,
};

/// How far off it comes from and leaves to (m), and how high it comes.
const AFAR: f32 = 430.0;
const HIGH: f32 = 70.0;
/// Seconds after it comes in which one that searches may be moved to its place.
const UNSEEN: f32 = 3.0;
const HEALTH: f32 = 1_800.0;
const SCRAP: u32 = 300;
/// The damage a friend takes before it has to break off.
const ENDURES: f32 = 1_800.0;
/// Seconds a friend stays; the boss stays until the end.
const STAYS: f32 = 75.0;

/// Its speeds (m/s): cruising, circling and on a run; and how hard it can
/// pull (m/s²) and turn (radians/s).
const CRUISE: f32 = 42.0;
const CIRCLE: f32 = 19.0;
const RUN: f32 = 30.0;
const PULL: f32 = 11.0;
const TURN: f32 = 1.1;
/// How far off it circles, and its height over the ground and the player.
const RING: f32 = 58.0;
const OVER: (f32, f32) = (21.0, 25.0);
/// Seconds between its runs, and how many rockets it lets off in each, how
/// far apart in time, and from how far.
const RUNS: f32 = 13.0;
const ROCKETS: u8 = 8;
/// The same of a boss, and seconds between its runs once it is half broken.
const BOSS_RUNS: (f32, f32) = (10.0, 6.5);
const BOSS_ROCKETS: u8 = 12;
/// How far from the player a friend looks for foes, and lets them get (m).
const GUARDED: (f32, f32) = (170.0, 230.0);
/// The same of a big fight's hulls, whose guns reach farther, and how far
/// over the foot of one it aims.
const BESET: (f32, f32) = (340.0, 400.0);
const AMIDSHIPS: f32 = 1.5;
const APART: f32 = 0.17;
/// How far behind its light one that searches flies, and how far off it is
/// put there at once.
const TRAILS: f32 = 15.0;
const ASTRAY: f32 = 90.0;
const REACH: (f32, f32) = (45.0, 125.0);
const ROCKET: Caliber = Caliber {
    reach: 3.0,
    impact: 2.0,
    flight: 1.25,
};
/// How far to each side and along the way of the player rockets fall.
const STRING: (f32, f32) = (5.0, 26.0);

/// Seconds the belly gun fires and rests, how far, how fast it turns, how
/// well it must point.
const BURST: (f32, f32) = (1.5, 2.1);
const FAR: f32 = 110.0;
const TRAVERSE: f32 = 1.3;
const TILT: (f32, f32) = (-1.2, 0.15);
const TRUE: f32 = 0.12;
const MUZZLE: Vec3 = Vec3::new(0.0, 0.0, -1.4);
/// Places on it: the gun's mount, the rocket pods' mouths, the exhausts,
/// and the lamp.
const MOUNT: Vec3 = Vec3::new(0.0, -1.3, -2.38);
const POD: Vec3 = Vec3::new(1.62, -0.78, -1.3);
const PIPES: Vec3 = Vec3::new(1.0, -0.4, -3.3);
const LAMP: Vec3 = Vec3::new(0.0, -1.12, -3.5);
const LAMPLIGHT: f32 = 9.0e7;
const SEARCHLIGHT: f32 = 1.3e9;
/// How strong the lights beside the one to follow are, as a share of it.
const OTHERS: f32 = 0.22;
const SPREAD: f32 = 0.11;
/// The same of one that searches: its light is some nine metres across the
/// ground each way.
const WIDE: f32 = 0.31;
/// How fast the rotors turn (radians/s).
const ROTOR: f32 = 27.0;
const TAIL: f32 = 61.0;
/// How fast its wreck sinks (m/s).
const SINKS: f32 = 0.9;
/// How high its middle stands when it lies on the ground.
const BELLY: f32 = 1.2;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Task {
    Circling,
    /// On a run, with so many rockets left and seconds until the next.
    Running(u8, f32),
    Leaving,
    /// Shot down; seconds since it struck the ground.
    Falling(Option<f32>),
}

/// The light of one that searches, seen in the rain: a cone as long as it is
/// wide, stretched down to what it lights.
#[derive(Component)]
pub(super) struct Shaft;

#[derive(Component)]
pub(super) struct Heli {
    caller: Caller,
    /// Who it is after: where they are and how they move. A friend without
    /// a quarry keeps to the player.
    mark: Vec3,
    drive: Vec3,
    quarry: Option<Entity>,
    task: Task,
    at: Vec3,
    velocity: Vec3,
    /// How it pulls, eased, which it leans into.
    pull: Vec3,
    heading: f32,
    spin: f32,
    /// Which way round it circles.
    round: f32,
    clock: f32,
    next_run: f32,
    sees: bool,
    look: f32,
    aim: Aim,
    off: f32,
    trigger: f32,
    round_due: f32,
}

impl Heli {
    fn friend(&self) -> bool {
        self.caller == Caller::Friend
    }

    fn boss(&self) -> bool {
        self.caller == Caller::Boss
    }

    fn searches(&self) -> bool {
        matches!(self.caller, Caller::Search | Caller::Escort(_))
    }

    fn rockets(&self) -> u8 {
        if self.boss() { BOSS_ROCKETS } else { ROCKETS }
    }
}

/// What turns on it.
#[derive(Component)]
pub(super) enum Spinner {
    Rotor(Entity),
    Tail(Entity),
    Mount(Entity),
    Gun(Entity),
}

impl Spinner {
    const fn heli(&self) -> Entity {
        match self {
            Self::Rotor(heli) | Self::Tail(heli) | Self::Mount(heli) | Self::Gun(heli) => *heli,
        }
    }
}

fn fit(
    ready: On<WorldInstanceReady>,
    looks: Query<&ChildOf, With<Look>>,
    children: Query<&Children>,
    names: Query<&Name>,
    mut commands: Commands,
) {
    let Ok(heli) = looks.get(ready.entity).map(ChildOf::parent) else {
        return;
    };
    for part in children.iter_descendants(ready.entity) {
        let spinner = match names.get(part).map(Name::as_str) {
            Ok("rotor") => Spinner::Rotor(heli),
            Ok("tail-rotor") => Spinner::Tail(heli),
            Ok("mount") => Spinner::Mount(heli),
            Ok("guns") => Spinner::Gun(heli),
            _ => continue,
        };
        commands.entity(part).insert(spinner);
    }
}

/// Picks who each is after: the player, or for a friend whoever is after
/// the player and nearest, and the boss of a fight that is on.
#[allow(clippy::type_complexity)]
pub(super) fn mark(
    fight: Res<BossFight>,
    search: Res<Search>,
    cars: Query<(&Transform, &LinearVelocity), With<Car>>,
    raiders: Query<(Entity, &Transform, &LinearVelocity), (With<Enemy>, Without<Car>)>,
    plated: Query<
        (
            Entity,
            &GlobalTransform,
            Option<&LinearVelocity>,
            Has<Hunter>,
        ),
        (With<Plated>, Without<StationClock>, Without<Truce>),
    >,
    mut helis: Query<&mut Heli>,
) {
    let Ok((car, drive)) = cars.single() else {
        return;
    };
    for mut heli in &mut helis {
        (heli.mark, heli.drive) = (car.translation, drive.0);
        let shines = match heli.caller {
            Caller::Search => search.lit,
            Caller::Escort(number) => search.others.get(usize::from(number)).copied().flatten(),
            _ => None,
        };
        (heli.mark, heli.drive) = shines.unwrap_or((heli.mark, heli.drive));
        if !heli.friend() {
            continue;
        }
        let raiders = raiders
            .iter()
            .map(|(entity, place, drive)| (entity, place.translation, drive.0, GUARDED));
        let plated = plated
            .iter()
            .filter(|(.., hunter)| *hunter || fight.0.is_some())
            .map(|(entity, place, drive, hunter)| {
                let drive = drive.map_or(Vec3::ZERO, |drive| drive.0);
                let (up, reach) = if hunter {
                    (0.0, GUARDED)
                } else {
                    (AMIDSHIPS, BESET)
                };
                (entity, place.translation() + Vec3::Y * up, drive, reach)
            });
        let off = |at: Vec3| at.distance(car.translation);
        let foes: Vec<_> = raiders
            .chain(plated)
            .filter(|(_, at, _, reach)| off(*at) < reach.1)
            .collect();
        let kept = (foes.iter()).find(|(entity, ..)| Some(*entity) == heli.quarry);
        let nearest = || {
            (foes.iter())
                .filter(|(_, at, _, reach)| off(*at) < reach.0)
                .min_by(|a, b| off(a.1).total_cmp(&off(b.1)))
        };
        let foe = kept.or_else(nearest).copied();
        heli.quarry = foe.map(|(entity, ..)| entity);
        if let Some((_, at, drive, _)) = foe {
            (heli.mark, heli.drive) = (at, drive);
        }
    }
}

/// What it does next, and how it sounds from here.
#[allow(clippy::too_many_arguments)]
pub(super) fn think(
    mut commands: Commands,
    time: Res<Time>,
    spatial: SpatialQuery,
    bodies: Query<&ColliderOf>,
    cars: Query<&Transform, With<Car>>,
    ears: Query<&GlobalTransform, With<SpatialListener>>,
    mut helis: Query<(Entity, &mut Heli, &mut Hunter, Option<&Plated>), Without<Car>>,
    mut fight: ResMut<BossFight>,
    mut drones: Query<(&mut Drone, &ChildOf)>,
) {
    let Ok(car) = cars.single() else {
        return;
    };
    let dt = time.delta_secs();
    let ear = ears.iter().next().map(GlobalTransform::translation);
    for (entity, mut heli, mut hunter, hull) in &mut helis {
        heli.clock += dt;
        let left = hull.map_or(0.0, |hull| hull.health / HEALTH);
        let away = heli.at.xz().distance(car.translation.xz());
        let gone = match heli.task {
            Task::Leaving => away > AFAR,
            Task::Falling(down) => down.is_some_and(|down| down > 25.0),
            _ if heli.searches() => false,
            // Left behind by a teleport.
            _ => away > 2.5 * AFAR,
        };
        if gone {
            if heli.boss() && left > 0.0 {
                fight.0 = None;
            }
            commands.entity(entity).despawn();
            continue;
        }
        if heli.boss() && left > 0.0 {
            fight.0 = Some((Boss::Helicopter, left));
        }
        if let Some(ear) = ear {
            // Higher as it comes, lower as it goes.
            let closing = heli.velocity.dot((ear - heli.at).normalize_or_zero());
            for (mut drone, parent) in &mut drones {
                if parent.parent() == entity {
                    drone.speed = 343.0 / (343.0 - closing.clamp(-80.0, 80.0));
                }
            }
        }
        heli.look -= dt;
        if heli.look <= 0.0 {
            heli.look = 0.25;
            let line = (heli.at + MOUNT.y * Vec3::Y, heli.mark + Vec3::Y);
            heli.sees = sees(&spatial, &bodies, line, heli.quarry);
        }
        hunter.fighting = !heli.friend()
            && !heli.searches()
            && away < 170.0
            && matches!(heli.task, Task::Circling | Task::Running(..));
        let (stays, runs) = match heli.caller {
            Caller::Boss if left < 0.5 => (f32::INFINITY, BOSS_RUNS.1),
            Caller::Boss => (f32::INFINITY, BOSS_RUNS.0),
            Caller::Search | Caller::Escort(_) => (f32::INFINITY, f32::INFINITY),
            Caller::Friend => (STAYS, RUNS),
        };
        let prey = heli.boss() || heli.quarry.is_some();
        let away = heli.at.xz().distance(heli.mark.xz());
        match heli.task {
            Task::Circling => {
                heli.next_run -= dt;
                if heli.clock > stays {
                    heli.task = Task::Leaving;
                } else if heli.next_run <= 0.0 && prey && heli.sees && away < REACH.1 {
                    heli.next_run = runs;
                    heli.task = Task::Running(heli.rockets(), 1.2);
                }
            }
            // It flies on over the player before it circles again.
            Task::Running(0, _) if away > RING * 0.8 => heli.task = Task::Circling,
            Task::Running(_, wait) if wait < -7.0 => heli.task = Task::Circling,
            _ => {}
        }
    }
}

/// Flies it, or lets it fall.
pub(super) fn fly(
    mut commands: Commands,
    time: Res<Time>,
    physics: Res<Time<Physics>>,
    terrain: Res<Terrain>,
    assets: Res<WeaponAssets>,
    mut rng: ResMut<ShotRng>,
    cars: Query<(&Position, &LinearVelocity), (With<Car>, Without<Heli>)>,
    mut helis: Query<(
        &mut Heli,
        &mut Position,
        &mut Rotation,
        &mut LinearVelocity,
        &mut AngularVelocity,
    )>,
) {
    let (Ok((car, drive)), dt) = (cars.single(), time.delta_secs()) else {
        return;
    };
    if dt <= 0.0 || physics.is_paused() {
        return;
    }
    let ground = |at: Vec3| terrain.height.height(at.x, at.z).max(WATER_LEVEL);
    for (mut heli, mut position, mut rotation, mut velocity, mut spin) in &mut helis {
        // The steps between two frames are too fine for a friend to mind.
        let (mark, drive) = if !heli.boss() {
            (heli.mark, heli.drive)
        } else {
            (car.0, drive.0)
        };
        let to = (mark - heli.at).with_y(0.0);
        let away = to.length();
        let toward = to.normalize_or(Vec3::NEG_Z);
        let ahead = Quat::from_rotation_y(heli.heading) * Vec3::NEG_Z;
        let mut facing = toward;
        let wanted = match heli.task {
            Task::Falling(down) => {
                let floor = ground(heli.at) + BELLY * 0.7;
                if down.is_none() {
                    heli.velocity.y -= 9.0 * dt;
                    heli.velocity *= 1.0 - 0.25 * dt;
                    heli.spin = (heli.spin + 2.2 * dt).min(4.5);
                    let (turn, step) = (heli.spin * dt, heli.velocity * dt);
                    heli.heading = short(heli.heading + turn);
                    heli.at += step;
                    if heli.at.y <= floor {
                        heli.at.y = floor;
                        heli.velocity = Vec3::ZERO;
                        heli.task = Task::Falling(Some(0.0));
                        for up in [0.5, 2.0] {
                            let at = heli.at + Vec3::Y * up;
                            explosion(&mut commands, &assets, &mut rng, at, Vec3::Y, 5.5);
                        }
                        commands.write_message(SoundCue::at(Sfx::TrainBlown, heli.at));
                    }
                } else if let Task::Falling(Some(down)) = &mut heli.task {
                    *down += dt;
                    // In water it sinks to the bed.
                    let bed = terrain.height.height(heli.at.x, heli.at.z) + BELLY * 0.7;
                    heli.at.y = (heli.at.y - SINKS * dt).max(bed.min(heli.at.y));
                }
                let lean = if down.is_some() { 0.32 } else { 0.25 };
                let turned = Quat::from_rotation_y(heli.heading)
                    * Quat::from_rotation_z(lean)
                    * Quat::from_rotation_x(-0.18);
                shove(
                    (heli.at, turned),
                    dt,
                    &mut position,
                    &mut rotation,
                    &mut velocity,
                    &mut spin,
                );
                continue;
            }
            Task::Leaving => {
                facing = -toward;
                -toward * CRUISE
            }
            Task::Running(0, _) => {
                // Straight on, over the player.
                facing = heli.velocity.with_y(0.0).normalize_or(ahead);
                facing * RUN
            }
            Task::Running(..) => toward * RUN,
            Task::Circling if heli.searches() => {
                // Behind the light, looking on where it goes.
                facing = drive.with_y(0.0).normalize_or(toward);
                let place = to - facing * TRAILS;
                // It is only put there before anyone has seen it.
                let far = place.length();
                if far > ASTRAY && (heli.clock < UNSEEN || far > AFAR * 2.0) {
                    heli.at += place;
                    heli.velocity = Vec3::ZERO;
                }
                drive.with_y(0.0) + (place * 0.9).clamp_length_max(CIRCLE.max(far * 0.5))
            }
            Task::Circling if away > RING * 2.2 => toward * CRUISE + drive.with_y(0.0) * 0.5,
            Task::Circling => {
                let side = Vec3::Y.cross(toward) * heli.round;
                let gap = ((away - RING) / 20.0).clamp(-1.0, 1.0);
                side * CIRCLE + toward * gap * CIRCLE + drive.with_y(0.0) * 0.85
            }
        };
        let soon = heli.at + heli.velocity.with_y(0.0) * 1.6;
        let far = heli.at + heli.velocity.with_y(0.0) * 3.2;
        let over = ground(heli.at).max(ground(soon)).max(ground(far)) + OVER.0;
        let sway = (heli.clock * 0.6).sin() * 2.5;
        let height = over.max(mark.y + OVER.1) + sway;
        let climb = ((height - heli.at.y) * 0.7).clamp(-7.0, 12.0);
        let pull = ((wanted.with_y(climb) - heli.velocity) * 1.1).clamp_length_max(PULL);
        heli.velocity += pull * dt;
        let ease = 1.0 - (-2.5 * dt).exp();
        let (held, step) = (heli.pull, heli.velocity * dt);
        heli.pull = held + (pull - held) * ease;
        heli.at += step;
        let turn = (short(heading(facing) - heli.heading) * 1.8).clamp(-TURN, TURN);
        heli.spin += (turn - heli.spin) * ease;
        heli.heading = short(heli.heading + heli.spin * dt);
        // It leans the way it pulls, and holds its nose down at speed.
        let flat = Quat::from_rotation_y(heli.heading);
        let own = flat.inverse() * (heli.pull + heli.velocity * 0.09).with_y(0.0);
        let turned = flat
            * Quat::from_rotation_x((own.z * 0.035).clamp(-0.42, 0.3))
            * Quat::from_rotation_z((-own.x * 0.035).clamp(-0.42, 0.42));
        shove(
            (heli.at, turned),
            dt,
            &mut position,
            &mut rotation,
            &mut velocity,
            &mut spin,
        );
    }
}

/// Turns the rotors and lays the gun and the lamp on the player.
#[allow(clippy::type_complexity)]
pub(super) fn turn(
    time: Res<Time>,
    weather: Res<Weather>,
    mut helis: Query<(&mut Heli, &GlobalTransform)>,
    mut spinners: Query<(&Spinner, &mut Transform), (Without<SpotLight>, Without<Shaft>)>,
    mut lamps: Query<(
        &mut SpotLight,
        &mut MistBeam,
        &mut Transform,
        &ChildOf,
        Option<&Children>,
    )>,
    mut shafts: Query<&mut Transform, (With<Shaft>, Without<SpotLight>)>,
) {
    let dt = time.delta_secs();
    for (spinner, mut place) in &mut spinners {
        let Ok((mut heli, global)) = helis.get_mut(spinner.heli()) else {
            continue;
        };
        let power = match heli.task {
            Task::Falling(Some(_)) => 0.0,
            Task::Falling(None) => 0.45,
            _ => 1.0,
        };
        match spinner {
            Spinner::Rotor(_) => place.rotate_y(ROTOR * power * dt),
            Spinner::Tail(_) => place.rotate_x(TAIL * power * dt),
            Spinner::Mount(_) => {
                let from = global.transform_point(MOUNT);
                let way = global.rotation().inverse() * (heli.mark + Vec3::Y * 0.4 - from);
                heli.off = heli.aim.follow(way, TILT, TRAVERSE * power * dt);
                place.rotation = Quat::from_rotation_y(heli.aim.turn);
            }
            Spinner::Gun(_) => place.rotation = Quat::from_rotation_x(heli.aim.tilt),
        }
    }
    let night = weather.day().night;
    for (mut lamp, mut beam, mut place, parent, cones) in &mut lamps {
        let Ok((heli, global)) = helis.get(parent.parent()) else {
            continue;
        };
        let works = !matches!(heli.task, Task::Falling(_));
        let lit = if works { night } else { 0.0 };
        let strong = match heli.caller {
            Caller::Search => SEARCHLIGHT,
            Caller::Escort(_) => SEARCHLIGHT * OTHERS,
            _ => LAMPLIGHT,
        };
        lamp.intensity = strong * lit;
        beam.tint = lamp.color.to_linear() * lit;
        let way = global.rotation().inverse() * (heli.mark - global.transform_point(LAMP));
        place.look_to(way.normalize_or(Vec3::NEG_Z), Vec3::Y);
        if heli.searches() {
            for cone in cones.into_iter().flatten() {
                let Ok(mut shaft) = shafts.get_mut(*cone) else {
                    continue;
                };
                let long = way.length().max(1.0);
                shaft.translation = Vec3::NEG_Z * long * 0.5;
                shaft.scale = Vec3::splat(long);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn hurt(
    mut commands: Commands,
    time: Res<Time>,
    mut damage: MessageReader<PlatedDamage>,
    mut helis: Query<(Entity, &mut Heli, Option<&mut Plated>, &GlobalTransform)>,
    friends: Query<(Entity, &Shootable)>,
    drones: Query<(Entity, &ChildOf), With<Drone>>,
    assets: Res<WeaponAssets>,
    mut rng: ResMut<ShotRng>,
    mut particles: ResMut<Particles>,
    mut spoils: Spoils,
    mut transmitter: ResMut<Transmitter>,
    mut fight: ResMut<BossFight>,
    mut shake: ResMut<CameraShake>,
    mut cues: MessageWriter<SoundCue>,
) {
    for hit in damage.read() {
        let Ok((entity, mut heli, Some(mut hull), _)) = helis.get_mut(hit.body) else {
            continue;
        };
        if matches!(heli.task, Task::Falling(_)) {
            continue;
        }
        clang(&mut cues, heli.at, hit.amount);
        hull.health -= hit.amount;
        if hull.health > 0.0 {
            continue;
        }
        heli.task = Task::Falling(None);
        fight.0 = None;
        transmitter.won = true;
        transmitter.wait = 0.0;
        spoils.pay(SCRAP, &mut rng, &mut cues);
        spoils.find(&mut rng);
        cues.write(SoundCue::flat(Sfx::ScoreWon));
        spoils.notices.write(GameNotice::SkyWon);
        shake.add(0.35);
        explosion(&mut commands, &assets, &mut rng, heli.at, Vec3::Y, 4.0);
        commands.entity(entity).remove::<Plated>();
        for (drone, parent) in &drones {
            if parent.parent() == entity {
                commands.entity(drone).despawn();
            }
        }
    }
    for (entity, friend) in &friends {
        if friend.taken >= ENDURES
            && let Ok((_, mut heli, ..)) = helis.get_mut(entity)
            && heli.task != Task::Leaving
        {
            heli.task = Task::Leaving;
            info!(
                "The friendly helicopter is driven off after {:.0} s",
                heli.clock
            );
            spoils.notices.write(GameNotice::DrivenOff);
        }
    }
    let dt = time.delta_secs();
    for (entity, heli, hull, place) in &helis {
        let health = match friends.get(entity) {
            Ok((_, friend)) => 1.0 - (friend.taken / ENDURES).min(1.0),
            Err(_) => hull.map_or(0.0, |hull| hull.health / HEALTH),
        };
        let down = matches!(heli.task, Task::Falling(Some(_)));
        if health > 0.5 && !down {
            continue;
        }
        for side in [-1.0, 1.0] {
            let pipe = place.transform_point(PIPES * Vec3::new(side, 1.0, 1.0));
            particles::failing_engine(&mut particles, pipe, heli.velocity, 1.0 - health, dt);
        }
        if down && rng.next() < dt * 9.0 {
            let at = heli.at + Vec3::Y * 0.8;
            commands.burst(move |p| particles::flames(p, at, 1.8));
        }
    }
}
