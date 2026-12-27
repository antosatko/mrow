//! The tank: it roams from wood to wood, crushing what trees stand in its
//! way, and is heard long before it is seen. It sees little, least of
//! all among trees, and only the way its turret looks; what it has seen or
//! been shot by it hunts, but stays in the woods to do so. It fights from far
//! off: it backs away from the player, best behind its spotter's smoke, which
//! its reflector (`hunters/reflector.rs`) sees through.

use avian3d::prelude::*;
use bevy::prelude::*;

use super::{
    Aim, Hunter, Look, Prowl, Spoils, Stalker, body, chase, clang,
    drive::{Crawler, fit_for},
    drone, due, heading, in_sight, model, reflector, roused, short,
    smoke::{Smoke, hides},
    tracks,
};
use crate::{
    audio::{Drone, Movement, Sfx, SoundCue},
    bosses::{Plated, PlatedDamage},
    camera::CameraShake,
    car::{AiCar, Car},
    enemies::EnemyOrders,
    mode::GameMode,
    particles::{self, Burst as _, Particles},
    race::{Race, RaceEntry, RaceKind},
    terrain::{Terrain, TerrainChunks, woodiness},
    weapons::{Bombard, Caliber, ShotRng, WeaponAssets, explosion, shoot as shoot_round},
    weather::Weather,
};

/// Seconds of driving until the first one; after one got away, or was killed.
pub(super) const FIRST: f32 = 75.0;
const AGAIN: f32 = 60.0;
const REPLACED: f32 = 300.0;
/// How far from the player it appears (m), how woody the place must be, and
/// how far off it is given up.
const APPEARS: (f32, f32) = (150.0, 270.0);
const WOODED: f32 = 0.5;
const LOST: f32 = 460.0;
const HEALTH: f32 = 900.0;
const SCRAP: u32 = 120;

/// Its speeds (m/s) on the prowl and on the hunt.
const PROWL: f32 = 4.0;
const HUNT: f32 = 9.0;
/// How far from the player it wants to be: nearer than the first it backs
/// away, behind smoke even within the second. And how fast.
const KEEPS: (f32, f32) = (135.0, 180.0);
const BACKS: f32 = 9.0;
/// One nearer than this charges it: it backs away faster, and aslant (radians)
/// behind the smoke, so as not to be where it was last seen.
pub(super) const RUSH: f32 = 125.0;
const FLEES: f32 = 13.0;
const ASLANT: f32 = 0.35;
/// It keeps this far from where the loaded land ends.
const MARGIN: f32 = 50.0;
/// While its reflector finds nothing it sweeps this far to either side, and
/// fires only near the middle.
const SWEEP: f32 = 0.26;
const MIDDLE: f32 = 0.07;

/// How far it sees in the open and into a wood, half the angle it sees, and
/// how near it hears an engine.
const SEES: (f32, f32) = (105.0, 55.0);
const SIGHT: f32 = 0.6;
const HEARS: f32 = 16.0;
/// Seconds it hunts on after it last saw or felt the player.
pub(super) const MEMORY: f32 = 14.0;

const TRAVERSE: f32 = 0.5;
const TILT: (f32, f32) = (-0.12, 0.45);
/// How well it must point to fire, and how far it does.
const TRUE: f32 = 0.09;
const FAR: f32 = 250.0;
const NEAR: f32 = 75.0;
/// Seconds between two shells, and that the machine gun fires and rests.
const RELOAD: f32 = 5.5;
const BURST: (f32, f32) = (1.3, 2.6);
const SHELL: f32 = 95.0;
const SCATTER: f32 = 4.0;
const LEAD: f32 = 0.55;
/// Where shells and rounds leave the gun, and how far it recoils.
const MUZZLE: Vec3 = Vec3::new(0.016, 0.0, -4.0);
const COAXIAL: Vec3 = Vec3::new(0.235, 0.0, -0.75);
const RECOIL: f32 = 0.32;
/// In a race: how far ahead on the course it lies in wait at first, and how far
/// off it to either side; how far it sees, and the share of the usual time it
/// loads in.
const AHEAD: (f32, f32) = (180.0, 260.0);
const ASIDE: (f32, f32) = (55.0, 95.0);
const TOLD: f32 = 220.0;
const LOADS: f32 = 0.8;
/// How often a second shell follows, where the car dodged to, and after how many
/// seconds; and the share of its time it loads in for one of the others.
const TWICE: f32 = 0.45;
const FOLLOWS: f32 = 1.5;
const EASY: f32 = 0.45;
/// Seconds until its first shell there.
const HOLDS: f32 = 1.5;
/// At first it only finds the range: how much further off its shells fall, and
/// for how many seconds.
const RANGING: (f32, f32) = (18.0, 8.0);
/// Among trees, where a car cannot dodge: how much further off they fall, how
/// much longer it loads, and the least seconds a shell takes there.
const TREES: f32 = 10.0;
const SLOWER: f32 = 0.5;
const NOTICE: (f32, f32) = (1.3, 2.3);
/// Woods this thick hide a car from it.
const THICK: f32 = 0.85;
/// There it aims well: how far off its shells fall, and how fast it lays.
const TRAINED: f32 = 2.4;
const LAYS: f32 = 2.4;
/// The turret's ring on the hull, about which its places are worked out.
const RING: Vec3 = Vec3::new(0.0, 1.772, 0.186);

#[derive(Component)]
pub(super) struct Tank {
    goal: Vec2,
    look: f32,
    /// Seconds it still hunts, and where it last knew the player to be.
    pub(super) alert: f32,
    sees: bool,
    pub(super) known: Vec3,
    aim: Aim,
    off: f32,
    shell: f32,
    trigger: f32,
    round: f32,
    kick: f32,
    /// Smoke stands between it and where it knows the player to be; then its
    /// reflector shines, this brightly, and it searches this far off.
    pub(super) screened: bool,
    pub(super) lit: f32,
    sweep: f32,
    /// Which side it slants to.
    side: f32,
    /// In a race: whether it has a shot at the player, which of the others it
    /// aims at instead, and how many shells in a row went to them.
    pub(super) clear: bool,
    prey: Option<Entity>,
    pub(super) strays: u32,
    /// Seconds since it was killed.
    pub(super) broken: Option<f32>,
}

/// The parts of its model that turn.
#[derive(Component)]
pub(super) struct Turret(pub Entity);

#[derive(Component)]
pub(super) struct Gun {
    pub tank: Entity,
    pub rest: Transform,
}

/// Its engine and its tracks, as heard.
#[derive(Component)]
pub(super) enum Voice {
    Engine,
    Tracks,
}

/// Whether a race past it is on.
fn raced(entry: &RaceEntry, race: &Race) -> bool {
    entry.0.kind == RaceKind::Tank && race.is_running()
}

/// Brings one on in a wood near the player, or in a race beside the way ahead.
#[allow(clippy::too_many_arguments)]
pub(super) fn arrive(
    mut commands: Commands,
    time: Res<Time>,
    mut prowl: ResMut<Prowl>,
    mut orders: ResMut<EnemyOrders>,
    server: Res<AssetServer>,
    terrain: Res<Terrain>,
    chunks: Res<TerrainChunks>,
    (entry, race): (Res<RaceEntry>, Res<Race>),
    mut rng: ResMut<ShotRng>,
    cars: Query<&Transform, With<Car>>,
    tanks: Query<(), With<Tank>>,
) {
    let (Ok(car), true) = (cars.single(), tanks.is_empty()) else {
        return;
    };
    let roused = roused(&orders);
    let ordered = orders.tank;
    if !due(&mut prowl.tank, &mut orders.tank, roused, time.delta_secs()) {
        return;
    }
    let here = car.translation.xz();
    let ambush = raced(&entry, &race);
    // The first tries want a wood to hide it.
    let beside = |index: usize, rng: &mut ShotRng| {
        let along = race.along() + AHEAD.0.lerp(AHEAD.1, rng.next());
        let forward = race.course().direction(along).xz();
        let side = if rng.next() < 0.5 { 1.0 } else { -1.0 };
        let off = ASIDE.0.lerp(ASIDE.1, rng.next()) * side;
        let at = race.course().at(along).xz() + forward.perp() * off;
        let hidden = index >= 24 || woodiness(&terrain.height, at) > WOODED * 0.6;
        (hidden && fit_for(&terrain, &chunks, at) && !terrain.height.on_road(at)).then_some(at)
    };
    let found = if ambush {
        (0..48).find_map(|index| beside(index, &mut rng))
    } else {
        None
    };
    let found = found.or_else(|| {
        if ambush {
            return None;
        }
        (0..10)
            .map(|_| {
                let way = Vec2::from_angle(rng.next() * std::f32::consts::TAU);
                here + way * APPEARS.0.lerp(APPEARS.1, rng.next())
            })
            .find(|at| {
                fit_for(&terrain, &chunks, *at)
                    && !terrain.height.on_road(*at)
                    && woodiness(&terrain.height, *at) > WOODED
            })
    });
    let Some(at) = found else {
        // No wood here: it waits for one, and so does an order.
        prowl.tank = 2.0;
        orders.tank = ordered;
        return;
    };
    let ground = Vec3::new(at.x, terrain.height.height(at.x, at.y), at.y);
    let heading = if ambush {
        heading(car.translation - ground)
    } else {
        rng.next() * std::f32::consts::TAU
    };
    let shapes = vec![
        (
            Vec3::new(0.0, 1.11, 0.24),
            Quat::IDENTITY,
            Collider::cuboid(2.64, 1.32, 5.9),
        ),
        (
            RING + Vec3::new(0.0, 0.35, -0.09),
            Quat::IDENTITY,
            Collider::cuboid(2.1, 0.7, 2.7),
        ),
    ];
    let tank = Tank {
        goal: at,
        look: 0.0,
        alert: 0.0,
        sees: false,
        known: ground,
        aim: default(),
        off: 1.0,
        shell: if ambush { HOLDS } else { 2.0 },
        trigger: 0.0,
        round: 0.0,
        kick: 0.0,
        screened: false,
        lit: 0.0,
        sweep: 0.0,
        side: 1.0,
        clear: true,
        prey: None,
        strays: 0,
        broken: None,
    };
    info!("A tank is about at {at}");
    commands
        .spawn((
            Name::new("Tank"),
            tank,
            Crawler::new(&tracks::TANK, ground, heading),
            Plated { health: HEALTH },
            body(
                Movement::Tank,
                ground,
                Quat::from_rotation_y(heading),
                shapes,
            ),
        ))
        .with_children(|tank| {
            tank.spawn(model(&server, "hunters/tank.glb"))
                .observe(tracks::fit);
            tank.spawn((
                Voice::Engine,
                drone(Sfx::TankEngine, 55.0),
                Transform::from_xyz(0.0, 1.2, 2.0),
            ));
            tank.spawn((
                Voice::Tracks,
                drone(Sfx::TankTracks, 45.0),
                Transform::from_xyz(0.0, 0.5, 0.0),
            ));
        });
}

/// What it knows of the player, where it wants to be, and the way there.
#[allow(clippy::too_many_arguments)]
pub(super) fn think(
    mut commands: Commands,
    time: Res<Time>,
    terrain: Res<Terrain>,
    chunks: Res<TerrainChunks>,
    (mode, entry, race): (Res<GameMode>, Res<RaceEntry>, Res<Race>),
    mut stalker: ResMut<Stalker>,
    weather: Res<Weather>,
    spatial: SpatialQuery,
    smoke: Query<&Smoke>,
    mut prowl: ResMut<Prowl>,
    mut rng: ResMut<ShotRng>,
    cars: Query<(&Transform, &LinearVelocity), With<Car>>,
    mut tanks: Query<(Entity, &mut Tank, &mut Crawler, &mut Hunter), Without<Car>>,
    mut voices: Query<(&Voice, &mut Drone, &ChildOf)>,
) {
    let Ok((car, velocity)) = cars.single() else {
        return;
    };
    let dt = time.delta_secs();
    let player = car.translation;
    stalker.0 = None;
    for (entity, mut tank, mut crawler, mut hunter) in &mut tanks {
        let away = crawler.at.distance(player);
        let ambush = mode.is_race() && raced(&entry, &race);
        if ambush {
            stalker.0 = Some(crawler.at);
        }
        if ambush && chase::cut_across(&mut crawler, &race, &terrain, &chunks, player, velocity) {
            tank.look = 0.0;
            continue;
        }
        if away > LOST || !chunks.ready_around(crawler.at, 0) {
            commands.entity(entity).despawn();
            if tank.broken.is_none() {
                prowl.tank = AGAIN;
            }
            continue;
        }
        let pull = (crawler.speed.abs() + crawler.turning.abs() * 2.0) / HUNT;
        for (voice, mut drone, parent) in &mut voices {
            if parent.parent() != entity {
                continue;
            }
            match voice {
                Voice::Engine => {
                    drone.speed = 0.72 + 0.5 * pull;
                    drone.level = 0.7 + 0.5 * pull;
                }
                Voice::Tracks => {
                    drone.speed = 0.75 + 0.45 * pull;
                    drone.level = (pull * 1.6).min(1.1);
                }
            }
        }
        if tank.broken.is_some() {
            hunter.fighting = false;
            continue;
        }

        tank.alert = (tank.alert - dt).max(0.0);
        hunter.fighting = tank.alert > 0.0 && away < FAR;
        tank.look -= dt;
        if tank.look > 0.0 {
            continue;
        }
        tank.look = 0.3;
        let to = player - crawler.at;
        let wood = woodiness(&terrain.height, player.xz());
        let sight = SEES.0.lerp(SEES.1, wood) * (1.0 - 0.35 * weather.day().night);
        let gaze = short(heading(to) - crawler.heading - tank.aim.turn).abs();
        let eye = crawler.at + Vec3::Y * 2.5;
        // On the hunt it looks harder.
        let far = if tank.alert > 0.0 {
            sight * 1.35
        } else {
            sight
        };
        let shown = reflector::shows(tank.lit, away, gaze);
        tank.sees = (shown || away < HEARS || (away < far && gaze < SIGHT))
            && in_sight(&spatial, eye, player + Vec3::Y * 0.6)
            && (shown || !hides(&smoke, eye, player));
        if tank.sees {
            tank.alert = MEMORY;
            tank.known = player;
        }

        let at = crawler.at.xz();
        if ambush {
            // Here it knows where the player is. It waits until they are past,
            // and then comes after them.
            tank.alert = MEMORY;
            tank.known = player;
            tank.sees = away < TOLD;
            tank.clear =
                tank.sees && wood < THICK && in_sight(&spatial, eye, player + Vec3::Y * 0.6);
            tank.screened = false;
            tank.goal = chase::pursue(&mut crawler, &race, &terrain, &spatial, player, velocity);
            continue;
        }
        let hunting = tank.alert > 0.0;
        tank.screened = hunting && hides(&smoke, eye, tank.known);
        let gap = at - tank.known.xz();
        let room = if tank.screened { KEEPS.1 } else { KEEPS.0 };
        if hunting && gap.length() < room {
            let rushed = gap.length() < RUSH;
            if !rushed {
                tank.side = if rng.next() < 0.5 { -1.0 } else { 1.0 };
            }
            let aslant = if rushed { ASLANT * tank.side } else { 0.0 };
            let way = Vec2::from_angle(aslant).rotate(gap.normalize_or(Vec2::X));
            let back = at + way * 20.0;
            // Not to where the land ends that is loaded.
            let edge = (at + way * MARGIN).extend(0.0).xzy();
            if chunks.ready_around(edge, 0) && crawler.withdraw(&terrain, &spatial, back) {
                crawler.wanted = if rushed { -FLEES } else { -BACKS };
                tank.goal = at;
                continue;
            }
        } else if tank.screened {
            // Far enough: it stays behind the smoke.
            crawler.wanted = 0.0;
            tank.goal = at;
            continue;
        }

        // On to the next stand of trees; on the hunt to one in range.
        let there = at.distance(tank.goal) < 7.0;
        let left_behind = hunting && tank.goal.distance(tank.known.xz()) > KEEPS.1 + 30.0;
        if there || left_behind || rng.next() < 0.004 {
            let about = if hunting { tank.known.xz() } else { at };
            let room = if hunting { KEEPS } else { (35.0, 110.0) };
            let worth = |spot: Vec2| {
                let walk = if hunting { 0.012 } else { 0.0 };
                woodiness(&terrain.height, spot) - walk * spot.distance(at)
            };
            let spots = (0..12).filter_map(|_| {
                let way = Vec2::from_angle(rng.next() * std::f32::consts::TAU);
                let spot = about + way * room.0.lerp(room.1, rng.next());
                fit_for(&terrain, &chunks, spot).then(|| (spot, worth(spot)))
            });
            if let Some((spot, _)) = spots.max_by(|a, b| a.1.total_cmp(&b.1)) {
                tank.goal = spot;
            }
        }
        let to = tank.goal - at;
        if !crawler.steer(&terrain, &spatial, tank.goal) {
            tank.goal = at;
        }
        crawler.wanted = if to.length() < 5.0 {
            0.0
        } else if hunting {
            HUNT
        } else {
            PROWL
        };
    }
}

/// Lays the gun and fires: shells at what it hunts, and the machine gun when
/// that is near.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn shoot(
    mut commands: Commands,
    time: Res<Time>,
    assets: Res<WeaponAssets>,
    (mode, entry, race): (Res<GameMode>, Res<RaceEntry>, Res<Race>),
    terrain: Res<Terrain>,
    mut rng: ResMut<ShotRng>,
    (cars, others, spatial): (
        Query<(&Transform, &LinearVelocity), With<Car>>,
        Query<(Entity, &Transform, &LinearVelocity), (With<AiCar>, Without<Car>)>,
        SpatialQuery,
    ),
    mut tanks: Query<(&mut Tank, &Crawler, &GlobalTransform)>,
    mut turrets: Query<(&Turret, &mut Transform), (Without<Car>, Without<AiCar>, Without<Gun>)>,
    mut guns: Query<(&Gun, &mut Transform, &GlobalTransform), (Without<Car>, Without<AiCar>)>,
    mut bombard: MessageWriter<Bombard>,
    mut cues: MessageWriter<SoundCue>,
) {
    let Ok((car, velocity)) = cars.single() else {
        return;
    };
    let dt = time.delta_secs();
    for (turret, mut place) in &mut turrets {
        let Ok((mut tank, _, global)) = tanks.get_mut(turret.0) else {
            continue;
        };
        if tank.broken.is_some() {
            continue;
        }
        let hunting = tank.alert > 0.0;
        let way = if hunting {
            let prey = tank.prey.and_then(|prey| others.get(prey).ok());
            let target = if let Some((_, prey, _)) = prey {
                prey.translation
            } else if tank.sees {
                car.translation
            } else {
                tank.known
            };
            let ring = global.transform_point(RING + Vec3::Y * 0.33);
            let mut way = target - ring;
            let lost = tank.lit > 0.5 && !tank.sees;
            tank.sweep = if lost {
                (time.elapsed_secs() * 0.8).sin() * SWEEP
            } else {
                0.0
            };
            way = Quat::from_rotation_y(tank.sweep) * way;
            // Shells drop a little on the way.
            way.y += way.length() * 0.06;
            global.rotation().inverse() * way
        } else {
            // On the prowl it looks about.
            Quat::from_rotation_y((time.elapsed_secs() * 0.23).sin() * 0.9) * Vec3::NEG_Z
        };
        let lays = if mode.is_race() && raced(&entry, &race) {
            LAYS
        } else {
            1.0
        };
        let step = TRAVERSE * lays * dt * if hunting { 1.0 } else { 0.5 };
        tank.off = tank.aim.follow(way, TILT, step);
        place.rotation = Quat::from_rotation_y(tank.aim.turn);
    }
    for (gun, mut place, global) in &mut guns {
        let Ok((mut tank, crawler, _)) = tanks.get_mut(gun.tank) else {
            continue;
        };
        if tank.broken.is_some() {
            continue;
        }
        tank.kick *= (-3.5 * dt).exp();
        place.rotation = Quat::from_rotation_x(tank.aim.tilt);
        place.translation = gun.rest.translation + place.rotation * Vec3::Z * RECOIL * tank.kick;
        tank.shell -= dt;
        tank.round -= dt;
        let prey = tank.prey.and_then(|prey| others.get(prey).ok());
        let (_, aimed, pace) = prey.unwrap_or((gun.tank, car, velocity));
        let away = aimed.translation.distance(crawler.at);
        if tank.alert <= 0.0 || tank.off > TRUE {
            continue;
        }
        if tank.sees && prey.is_none() && away < NEAR {
            tank.trigger = (tank.trigger + dt) % (BURST.0 + BURST.1);
            if tank.trigger < BURST.0 && tank.round <= 0.0 {
                let from = global.transform_point(COAXIAL);
                let way = (car.translation + Vec3::Y * 0.4 - from).normalize_or(Vec3::NEG_Z);
                tank.round = shoot_round(&mut commands, &assets, &mut rng, from, way);
            }
        }
        // It still fires where it lost sight of the player, for a while.
        let aside = tank.sweep.abs() > MIDDLE;
        if tank.shell > 0.0 || away > FAR || aside || tank.alert < MEMORY * 0.5 {
            continue;
        }
        let ambush = mode.is_race() && raced(&entry, &race);
        let wood = if ambush && prey.is_none() {
            woodiness(&terrain.height, car.translation.xz()).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let loads = if ambush { LOADS + SLOWER * wood } else { 1.0 };
        tank.shell = RELOAD * (0.85 + 0.35 * rng.next()) * loads;
        tank.kick = 1.0;
        let from = global.transform_point(MUZZLE);
        let caliber = Caliber {
            reach: 4.2,
            impact: 3.8,
            flight: if ambush {
                (away / SHELL).clamp(NOTICE.0.lerp(NOTICE.1, wood), 2.6)
            } else {
                (away / SHELL).clamp(0.75, 2.6)
            },
        };
        let (target, lead) = if tank.sees || prey.is_some() {
            let lead = pace.0.with_y(0.0) * caliber.flight * if ambush { 1.0 } else { LEAD };
            (aimed.translation, lead)
        } else {
            (tank.known, Vec3::ZERO)
        };
        let spread = if ambush {
            let ranging = if prey.is_some() {
                0.0
            } else {
                RANGING.0 * (1.0 - race.clock / RANGING.1).max(0.0)
            };
            TRAINED + TREES * wood + ranging
        } else {
            SCATTER
        };
        let off = rng.jitter() * Vec3::new(1.0, 0.0, 1.0) * spread;
        bombard.write(Bombard {
            from,
            to: target + lead + off,
            caliber,
        });
        if ambush {
            let (ranging, chance) = (race.clock < RANGING.1, rng.next());
            let next = chase::prey(&mut tank, crawler.at, ranging, chance, &spatial, &others);
            tank.prey = next;
            if next.is_some() {
                tank.shell *= EASY;
            } else if prey.is_none() && rng.next() < TWICE {
                tank.shell = FOLLOWS;
            }
        }
        cues.write(SoundCue::at(Sfx::TankGun, from));
        let way = global.forward().as_vec3();
        commands.burst(move |p| {
            particles::muzzle_flash(p, from, way, 2.6);
            particles::gun_smoke(p, from, way, 2.0);
        });
    }
}

/// Takes damage off it, which also tells it where the player is.
#[allow(clippy::too_many_arguments)]
pub(super) fn hurt(
    mut commands: Commands,
    mut damage: MessageReader<PlatedDamage>,
    mut tanks: Query<(&mut Tank, &mut Crawler, &mut Plated)>,
    cars: Query<&Transform, With<Car>>,
    voices: Query<(Entity, &ChildOf), With<Voice>>,
    assets: Res<WeaponAssets>,
    mut rng: ResMut<ShotRng>,
    mut prowl: ResMut<Prowl>,
    mut spoils: Spoils,
    mut shake: ResMut<CameraShake>,
    mut cues: MessageWriter<SoundCue>,
) {
    for hit in damage.read() {
        let Ok((mut tank, mut crawler, mut hull)) = tanks.get_mut(hit.body) else {
            continue;
        };
        if tank.broken.is_some() {
            continue;
        }
        clang(&mut cues, crawler.at + Vec3::Y, hit.amount);
        hull.health -= hit.amount;
        tank.alert = MEMORY;
        if let Ok(car) = cars.single() {
            tank.known = car.translation;
        }
        if hull.health > 0.0 {
            continue;
        }
        tank.broken = Some(0.0);
        crawler.dead = true;
        prowl.tank = REPLACED;
        spoils.pay(SCRAP, &mut rng, &mut cues);
        shake.add(0.5);
        cues.write(SoundCue::at(Sfx::TrainBlown, crawler.at));
        for up in [1.0, 2.4] {
            let at = crawler.at + Vec3::Y * up;
            explosion(&mut commands, &assets, &mut rng, at, Vec3::Y, 4.0);
        }
        commands.entity(hit.body).remove::<Plated>();
        for (voice, parent) in &voices {
            if parent.parent() == hit.body {
                commands.entity(voice).despawn();
            }
        }
    }
}

/// Exhaust while it runs, smoke when it is badly hurt, and once it is killed
/// a fire, with its turret thrown off.
pub(super) fn burn(
    mut commands: Commands,
    time: Res<Time>,
    mut particles: ResMut<Particles>,
    mut tanks: Query<(
        &mut Tank,
        &Crawler,
        Option<&Plated>,
        &GlobalTransform,
        &LinearVelocity,
    )>,
    mut turrets: Query<(&Turret, &mut Transform), Without<Look>>,
    mut wait: Local<f32>,
) {
    let dt = time.delta_secs();
    *wait -= dt;
    let puff = *wait <= 0.0;
    if puff {
        *wait = 0.12;
    }
    for (mut tank, crawler, hull, place, velocity) in &mut tanks {
        let Some(gone) = tank.broken.as_mut() else {
            let health = hull.map_or(1.0, |hull| hull.health / HEALTH);
            let pull = 0.1 + 0.35 * crawler.speed.abs() / HUNT + 0.5 * (1.0 - health);
            for x in [-0.6, 0.6] {
                let pipe = place.transform_point(Vec3::new(x, 1.7, 2.95));
                particles::failing_engine(&mut particles, pipe, velocity.0, pull.min(0.69), dt);
            }
            continue;
        };
        *gone += dt;
        if puff && *gone < 90.0 {
            let at = place.transform_point(Vec3::new(0.0, 1.5, 0.2));
            commands.burst(move |p| particles::flames(p, at, 1.4));
        }
    }
    for (turret, mut place) in &mut turrets {
        let Some(gone) = (tanks.get(turret.0).ok()).and_then(|(tank, ..)| tank.broken) else {
            continue;
        };
        // Up, over once, and down askew on the hull.
        const FLIGHT: f32 = 1.5;
        let t = (gone / FLIGHT).min(1.0);
        let high = 4.0 * 2.7 * t * (1.0 - t);
        place.translation = RING + Vec3::new(0.45 * t, high + 0.12 * t, 0.7 * t);
        place.rotation = Quat::from_rotation_y(
            tanks.get(turret.0).map_or(0.0, |(tank, ..)| tank.aim.turn) + 0.9 * t,
        ) * Quat::from_rotation_z(-0.22 * t)
            * Quat::from_rotation_x(std::f32::consts::TAU * t);
    }
}
