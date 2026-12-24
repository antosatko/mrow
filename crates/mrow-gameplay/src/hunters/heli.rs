//! The helicopter: it comes over the trees, circles the player with the gun
//! under its belly firing in bursts, and now and then flies straight at them
//! to let off a string of rockets, whose marks show where to drive clear. By
//! night its lamp follows the player. After a while it runs low on fuel.

use avian3d::prelude::*;
use bevy::{prelude::*, world_serialization::WorldInstanceReady};

use super::{
    Aim, Hunter, Look, Prowl, Spoils, body, clang, drone, due, heading, in_sight, model, roused,
    short,
};
use crate::{
    audio::{Drone, Movement, Sfx, SoundCue},
    bosses::{BossFight, Plated, PlatedDamage},
    camera::CameraShake,
    car::Car,
    enemies::{Danger, EnemyOrders},
    environment::MistBeam,
    particles::{self, Burst as _, Particles},
    railways::shove,
    terrain::{Terrain, WATER_LEVEL},
    weapons::{Bombard, Caliber, ShotRng, WeaponAssets, explosion, shoot as shoot_round},
    weather::Weather,
};

/// Seconds of driving until the first one, and until the next once one has
/// left or was shot down; and the threat level before which none comes.
pub(super) const FIRST: f32 = 200.0;
const AGAIN: f32 = 280.0;
const THREAT: usize = 3;
/// How far off it comes from and leaves to (m), and how high it comes.
const AFAR: f32 = 430.0;
const HIGH: f32 = 70.0;
const HEALTH: f32 = 420.0;
const SCRAP: u32 = 100;
/// Seconds it stays.
const STAYS: f32 = 85.0;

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
const APART: f32 = 0.17;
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
const SPREAD: f32 = 0.11;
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

#[derive(Component)]
pub(super) struct Heli {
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

#[allow(clippy::too_many_arguments)]
pub(super) fn arrive(
    mut commands: Commands,
    time: Res<Time>,
    mut prowl: ResMut<Prowl>,
    mut orders: ResMut<EnemyOrders>,
    danger: Res<Danger>,
    boss: Res<BossFight>,
    server: Res<AssetServer>,
    terrain: Res<Terrain>,
    mut rng: ResMut<ShotRng>,
    cars: Query<&Transform, With<Car>>,
    helis: Query<(), With<Heli>>,
) {
    let (Ok(car), true) = (cars.single(), helis.is_empty()) else {
        return;
    };
    let roused = roused(&orders) && danger.threat() >= THREAT && boss.0.is_none();
    if !due(&mut prowl.heli, &mut orders.heli, roused, time.delta_secs()) {
        return;
    }
    prowl.heli = AGAIN;
    let way = Quat::from_rotation_y(rng.next() * std::f32::consts::TAU) * Vec3::NEG_Z;
    let from = car.translation - way * AFAR;
    let ground = terrain.height.height(from.x, from.z).max(WATER_LEVEL);
    let at = from.with_y(ground.max(car.translation.y) + HIGH);
    let shapes = vec![
        (
            Vec3::new(0.0, 0.1, -0.7),
            Quat::IDENTITY,
            Collider::cuboid(2.1, 2.7, 7.0),
        ),
        (
            Vec3::new(0.0, 0.7, 5.4),
            Quat::IDENTITY,
            Collider::cuboid(0.8, 0.9, 6.0),
        ),
    ];
    info!("A helicopter comes from {from}");
    commands
        .spawn((
            Name::new("Helicopter"),
            Heli {
                task: Task::Circling,
                at,
                velocity: way * CRUISE,
                pull: Vec3::ZERO,
                heading: heading(way),
                spin: 0.0,
                round: if rng.next() < 0.5 { 1.0 } else { -1.0 },
                clock: 0.0,
                next_run: RUNS * 0.7,
                sees: false,
                look: 0.0,
                aim: default(),
                off: 1.0,
                trigger: 0.0,
                round_due: 0.0,
            },
            Plated { health: HEALTH },
            body(
                Movement::Heli,
                at,
                Quat::from_rotation_y(heading(way)),
                shapes,
            ),
        ))
        .with_children(|heli| {
            heli.spawn(model(&server, "hunters/heli.glb")).observe(fit);
            heli.spawn((
                drone(Sfx::Helicopter, 60.0),
                Transform::from_xyz(0.0, 2.0, 0.0),
            ));
            heli.spawn((
                SpotLight {
                    color: Color::srgb(1.0, 0.96, 0.86),
                    intensity: 0.0,
                    range: 170.0,
                    inner_angle: SPREAD * 0.5,
                    outer_angle: SPREAD,
                    ..default()
                },
                MistBeam {
                    tint: LinearRgba::BLACK,
                    spread: SPREAD,
                    length: 120.0,
                },
                Transform::from_translation(LAMP),
            ));
        });
}

/// What it does next, and how it sounds from here.
#[allow(clippy::too_many_arguments)]
pub(super) fn think(
    mut commands: Commands,
    time: Res<Time>,
    spatial: SpatialQuery,
    cars: Query<&Transform, With<Car>>,
    ears: Query<&GlobalTransform, With<SpatialListener>>,
    mut helis: Query<(Entity, &mut Heli, &mut Hunter), Without<Car>>,
    mut drones: Query<(&mut Drone, &ChildOf)>,
) {
    let Ok(car) = cars.single() else {
        return;
    };
    let dt = time.delta_secs();
    let ear = ears.iter().next().map(GlobalTransform::translation);
    for (entity, mut heli, mut hunter) in &mut helis {
        heli.clock += dt;
        let away = heli.at.xz().distance(car.translation.xz());
        let gone = match heli.task {
            Task::Leaving => away > AFAR,
            Task::Falling(down) => down.is_some_and(|down| down > 25.0),
            // Left behind by a teleport.
            _ => away > 2.5 * AFAR,
        };
        if gone {
            commands.entity(entity).despawn();
            continue;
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
            heli.sees = in_sight(
                &spatial,
                heli.at + MOUNT.y * Vec3::Y,
                car.translation + Vec3::Y,
            );
        }
        hunter.fighting = away < 170.0 && matches!(heli.task, Task::Circling | Task::Running(..));
        match heli.task {
            Task::Circling => {
                heli.next_run -= dt;
                if heli.clock > STAYS {
                    heli.task = Task::Leaving;
                } else if heli.next_run <= 0.0 && heli.sees && away < REACH.1 {
                    heli.next_run = RUNS;
                    heli.task = Task::Running(ROCKETS, 1.2);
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
        let to = (car.0 - heli.at).with_y(0.0);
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
            Task::Circling if away > RING * 2.2 => toward * CRUISE + drive.0.with_y(0.0) * 0.5,
            Task::Circling => {
                let side = Vec3::Y.cross(toward) * heli.round;
                let gap = ((away - RING) / 20.0).clamp(-1.0, 1.0);
                side * CIRCLE + toward * gap * CIRCLE + drive.0.with_y(0.0) * 0.85
            }
        };
        let soon = heli.at + heli.velocity.with_y(0.0) * 1.6;
        let far = heli.at + heli.velocity.with_y(0.0) * 3.2;
        let over = ground(heli.at).max(ground(soon)).max(ground(far)) + OVER.0;
        let sway = (heli.clock * 0.6).sin() * 2.5;
        let height = over.max(car.0.y + OVER.1) + sway;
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
    cars: Query<&Transform, (With<Car>, Without<Spinner>, Without<SpotLight>)>,
    mut helis: Query<(&mut Heli, &GlobalTransform)>,
    mut spinners: Query<(&Spinner, &mut Transform), Without<SpotLight>>,
    mut lamps: Query<(&mut SpotLight, &mut MistBeam, &mut Transform, &ChildOf)>,
) {
    let Ok(car) = cars.single() else {
        return;
    };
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
                let way = global.rotation().inverse() * (car.translation + Vec3::Y * 0.4 - from);
                heli.off = heli.aim.follow(way, TILT, TRAVERSE * power * dt);
                place.rotation = Quat::from_rotation_y(heli.aim.turn);
            }
            Spinner::Gun(_) => place.rotation = Quat::from_rotation_x(heli.aim.tilt),
        }
    }
    let night = weather.day().night;
    for (mut lamp, mut beam, mut place, parent) in &mut lamps {
        let Ok((heli, global)) = helis.get(parent.parent()) else {
            continue;
        };
        let works = !matches!(heli.task, Task::Falling(_));
        let lit = if works { night } else { 0.0 };
        lamp.intensity = LAMPLIGHT * lit;
        beam.tint = lamp.color.to_linear() * lit;
        let way = global.rotation().inverse() * (car.translation - global.transform_point(LAMP));
        place.look_to(way.normalize_or(Vec3::NEG_Z), Vec3::Y);
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn shoot(
    mut commands: Commands,
    time: Res<Time>,
    assets: Res<WeaponAssets>,
    mut rng: ResMut<ShotRng>,
    cars: Query<(&Transform, &LinearVelocity), With<Car>>,
    mut helis: Query<(&mut Heli, &GlobalTransform)>,
    guns: Query<(&Spinner, &GlobalTransform)>,
    mut bombard: MessageWriter<Bombard>,
    mut cues: MessageWriter<SoundCue>,
) {
    let Ok((car, drive)) = cars.single() else {
        return;
    };
    let dt = time.delta_secs();
    for (spinner, gun) in &guns {
        let Spinner::Gun(entity) = spinner else {
            continue;
        };
        let Ok((mut heli, _)) = helis.get_mut(*entity) else {
            continue;
        };
        heli.round_due -= dt;
        heli.trigger = (heli.trigger + dt) % (BURST.0 + BURST.1);
        let away = heli.at.distance(car.translation);
        if heli.task != Task::Circling
            || !heli.sees
            || away > FAR
            || heli.off > TRUE
            || heli.trigger > BURST.0
            || heli.round_due > 0.0
        {
            continue;
        }
        let from = gun.transform_point(MUZZLE);
        // A third of the lead it would take, so that driving on helps.
        let lead = drive.0 * away / 300.0 * 0.35;
        let way = (car.translation + lead - from).normalize_or(Vec3::NEG_Y);
        heli.round_due = shoot_round(&mut commands, &assets, &mut rng, from, way);
    }
    for (mut heli, place) in &mut helis {
        let Task::Running(left, wait) = heli.task else {
            continue;
        };
        let wait = wait - dt;
        heli.task = Task::Running(left, wait);
        let away = (car.translation - heli.at).with_y(0.0);
        let nose = (place.forward().as_vec3())
            .with_y(0.0)
            .normalize_or(Vec3::NEG_Z);
        let ready = (REACH.0..REACH.1).contains(&away.length())
            && nose.dot(away.normalize_or(Vec3::NEG_Z)) > 0.95;
        if left == 0 || wait > 0.0 || !(ready || left < ROCKETS) {
            continue;
        }
        heli.task = Task::Running(left - 1, APART);
        let side = if left % 2 == 0 { 1.0 } else { -1.0 };
        let from = place.transform_point(POD * Vec3::new(side, 1.0, 1.0));
        // They walk up to the player and past them.
        let part = f32::from(ROCKETS - left) / f32::from(ROCKETS - 1) - 0.55;
        let ahead = drive.0.with_y(0.0) * ROCKET.flight * 0.6;
        let across = nose.cross(Vec3::Y) * (rng.next() * 2.0 - 1.0) * STRING.0;
        let to = car.translation + ahead + nose * part * STRING.1 + across;
        bombard.write(Bombard {
            from,
            to,
            caliber: ROCKET,
        });
        cues.write(SoundCue::at(Sfx::RocketFire, from));
        commands.burst(move |p| {
            particles::muzzle_flash(p, from, nose, 1.3);
            particles::gun_smoke(p, from, -nose, 1.2);
        });
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn hurt(
    mut commands: Commands,
    time: Res<Time>,
    mut damage: MessageReader<PlatedDamage>,
    mut helis: Query<(Entity, &mut Heli, Option<&mut Plated>, &GlobalTransform)>,
    drones: Query<(Entity, &ChildOf), With<Drone>>,
    assets: Res<WeaponAssets>,
    mut rng: ResMut<ShotRng>,
    mut particles: ResMut<Particles>,
    mut spoils: Spoils,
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
        spoils.pay(SCRAP, &mut rng, &mut cues);
        shake.add(0.35);
        explosion(&mut commands, &assets, &mut rng, heli.at, Vec3::Y, 4.0);
        commands.entity(entity).remove::<Plated>();
        for (drone, parent) in &drones {
            if parent.parent() == entity {
                commands.entity(drone).despawn();
            }
        }
    }
    let dt = time.delta_secs();
    for (_, heli, hull, place) in &helis {
        let health = hull.map_or(0.0, |hull| hull.health / HEALTH);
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
