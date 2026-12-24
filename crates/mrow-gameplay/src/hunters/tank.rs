//! The tank: it roams from wood to wood, crushing what trees stand in its
//! way, and is heard long before it is seen. Its crew sees little, least of
//! all among trees, and only the way its turret looks; what it has seen or
//! been shot by it hunts, but stays in the woods to do so.

mod drive;

use avian3d::prelude::*;
use bevy::prelude::*;

use super::{
    Aim, Hunter, Look, Prowl, Spoils, body, clang, drone, due, heading, in_sight, model, roused,
    short, tracks,
};
use crate::{
    audio::{Drone, Movement, Sfx, SoundCue},
    bosses::{Plated, PlatedDamage},
    camera::CameraShake,
    car::Car,
    enemies::EnemyOrders,
    layers::GameLayer,
    particles::{self, Burst as _, Particles},
    terrain::{Terrain, TerrainChunks, WATER_LEVEL, woodiness},
    weapons::{Bombard, Caliber, ShotRng, WeaponAssets, explosion, shoot as shoot_round},
    weather::Weather,
};
pub(super) use drive::{drive, place};

/// Seconds of driving until the first one; after one got away, or was killed.
pub(super) const FIRST: f32 = 75.0;
const AGAIN: f32 = 60.0;
const REPLACED: f32 = 300.0;
/// How far from the player it appears (m), how woody the place must be, and
/// how far off it is given up.
const APPEARS: (f32, f32) = (110.0, 240.0);
const WOODED: f32 = 0.5;
const LOST: f32 = 420.0;
const HEALTH: f32 = 900.0;
const SCRAP: u32 = 120;

/// Its speeds (m/s) on the prowl and on the hunt.
const PROWL: f32 = 4.0;
const HUNT: f32 = 7.5;
/// How far ahead it feels its way, and the turns it tries.
const FEELS: [f32; 2] = [5.0, 10.0];
const TRIES: [f32; 9] = [0.0, 0.5, -0.5, 1.0, -1.0, 1.6, -1.6, 2.4, -2.4];
const STEEP: f32 = 0.55;

/// How far it sees in the open and into a wood, half the angle it sees, and
/// how near it hears an engine.
const SEES: (f32, f32) = (105.0, 55.0);
const SIGHT: f32 = 0.6;
const HEARS: f32 = 16.0;
/// Seconds it hunts on after it last saw or felt the player.
const MEMORY: f32 = 14.0;

const TRAVERSE: f32 = 0.5;
const TILT: (f32, f32) = (-0.12, 0.45);
/// How well it must point to fire, and how far it does.
const TRUE: f32 = 0.09;
const FAR: f32 = 150.0;
const NEAR: f32 = 75.0;
/// Seconds between two shells, and that the machine gun fires and rests.
const RELOAD: f32 = 5.5;
const BURST: (f32, f32) = (1.3, 2.6);
const SHELL: f32 = 95.0;
const SCATTER: f32 = 4.0;
const LEAD: f32 = 0.55;
/// Where shells and rounds leave the gun, and how far it recoils.
const MUZZLE: Vec3 = Vec3::new(0.0, 0.0, -2.55);
const COAXIAL: Vec3 = Vec3::new(0.2, 0.02, -0.75);
const RECOIL: f32 = 0.32;
/// The turret's ring on the hull, about which its places are worked out.
const RING: Vec3 = Vec3::new(0.0, 1.67, -0.55);

#[derive(Component)]
pub(super) struct Tank {
    heading: f32,
    speed: f32,
    turning: f32,
    /// Where it stands, and the way up there, eased.
    at: Vec3,
    up: Vec3,
    turned: Quat,
    /// How far each road wheel is pushed up, by side, and how far each track
    /// has run.
    pub(super) lift: [[f32; 5]; 2],
    pub(super) run: [f32; 2],
    goal: Vec2,
    course: f32,
    wanted: f32,
    look: f32,
    /// Seconds it still backs out.
    backing: f32,
    /// Seconds it still hunts, and where it last knew the player to be.
    alert: f32,
    sees: bool,
    known: Vec3,
    aim: Aim,
    off: f32,
    shell: f32,
    trigger: f32,
    round: f32,
    kick: f32,
    /// Seconds since it was killed.
    broken: Option<f32>,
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

/// Whether a tank can stand at `at`: dry, off places and roads, not steep.
fn fit_for(terrain: &Terrain, chunks: &TerrainChunks, at: Vec2) -> bool {
    let height = &terrain.height;
    chunks.ready_around(at.extend(0.0).xzy(), 0)
        && height.height(at.x, at.y) > WATER_LEVEL + 0.6
        && !height.on_site(at, 8.0)
        && !height.near_water(at, 4.0)
        && height.normal(at.x, at.y, 3.0).y > 0.88
}

/// Brings one on in a wood near the player.
#[allow(clippy::too_many_arguments)]
pub(super) fn arrive(
    mut commands: Commands,
    time: Res<Time>,
    mut prowl: ResMut<Prowl>,
    mut orders: ResMut<EnemyOrders>,
    server: Res<AssetServer>,
    terrain: Res<Terrain>,
    chunks: Res<TerrainChunks>,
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
    let found = (0..10)
        .map(|_| {
            let way = Vec2::from_angle(rng.next() * std::f32::consts::TAU);
            here + way * APPEARS.0.lerp(APPEARS.1, rng.next())
        })
        .find(|at| {
            fit_for(&terrain, &chunks, *at)
                && !terrain.height.on_road(*at)
                && woodiness(&terrain.height, *at) > WOODED
        });
    let Some(at) = found else {
        // No wood here: it waits for one, and so does an order.
        prowl.tank = 2.0;
        orders.tank = ordered;
        return;
    };
    let ground = Vec3::new(at.x, terrain.height.height(at.x, at.y), at.y);
    let heading = rng.next() * std::f32::consts::TAU;
    let shapes = vec![
        (
            Vec3::new(0.0, 1.02, 0.0),
            Quat::IDENTITY,
            Collider::cuboid(2.95, 1.25, 5.8),
        ),
        (
            RING + Vec3::Y * 0.38,
            Quat::IDENTITY,
            Collider::cuboid(1.8, 0.76, 2.1),
        ),
    ];
    let tank = Tank {
        heading,
        speed: 0.0,
        turning: 0.0,
        at: ground,
        up: Vec3::Y,
        turned: Quat::from_rotation_y(heading),
        lift: default(),
        run: default(),
        goal: at,
        course: heading,
        wanted: 0.0,
        look: 0.0,
        backing: 0.0,
        alert: 0.0,
        sees: false,
        known: ground,
        aim: default(),
        off: 1.0,
        shell: 2.0,
        trigger: 0.0,
        round: 0.0,
        kick: 0.0,
        broken: None,
    };
    info!("A tank is about at {at}");
    commands
        .spawn((
            Name::new("Tank"),
            tank,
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
    weather: Res<Weather>,
    spatial: SpatialQuery,
    mut prowl: ResMut<Prowl>,
    mut rng: ResMut<ShotRng>,
    cars: Query<&Transform, With<Car>>,
    mut tanks: Query<(Entity, &mut Tank, &mut Hunter), Without<Car>>,
    mut voices: Query<(&Voice, &mut Drone, &ChildOf)>,
) {
    let Ok(car) = cars.single() else {
        return;
    };
    let dt = time.delta_secs();
    let player = car.translation;
    for (entity, mut tank, mut hunter) in &mut tanks {
        let away = tank.at.distance(player);
        if away > LOST || !chunks.ready_around(tank.at, 0) {
            commands.entity(entity).despawn();
            if tank.broken.is_none() {
                prowl.tank = AGAIN;
            }
            continue;
        }
        let pull = (tank.speed.abs() + tank.turning.abs() * 2.0) / HUNT;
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
        tank.backing = (tank.backing - dt).max(0.0);
        hunter.fighting = tank.alert > 0.0 && away < FAR;
        tank.look -= dt;
        if tank.look > 0.0 {
            continue;
        }
        tank.look = 0.3;
        let to = player - tank.at;
        let wood = woodiness(&terrain.height, player.xz());
        let sight = SEES.0.lerp(SEES.1, wood) * (1.0 - 0.35 * weather.day().night);
        let gaze = short(heading(to) - tank.heading - tank.aim.turn).abs();
        let eye = tank.at + Vec3::Y * 2.3;
        // On the hunt it looks harder.
        let far = if tank.alert > 0.0 {
            sight * 1.35
        } else {
            sight
        };
        tank.sees = (away < HEARS || (away < far && gaze < SIGHT))
            && in_sight(&spatial, eye, player + Vec3::Y * 0.6);
        if tank.sees {
            tank.alert = MEMORY;
            tank.known = player;
        }

        // On to the next stand of trees; on the hunt to one near the player.
        let at = tank.at.xz();
        let hunting = tank.alert > 0.0;
        let there = at.distance(tank.goal) < 7.0;
        let left_behind = hunting && tank.goal.distance(tank.known.xz()) > 85.0;
        if there || left_behind || rng.next() < 0.004 {
            let about = if hunting { tank.known.xz() } else { at };
            let room = if hunting { (25.0, 70.0) } else { (35.0, 110.0) };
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
        let course = heading(to.extend(0.0).xzy());
        let free = |turn: f32| free(&terrain, &spatial, tank.at, course + turn);
        match TRIES.into_iter().find(|turn| free(*turn)) {
            Some(turn) => tank.course = course + turn,
            None => {
                tank.backing = 2.5;
                tank.goal = at;
            }
        }
        tank.wanted = if to.length() < 5.0 {
            0.0
        } else if hunting {
            HUNT
        } else {
            PROWL
        };
    }
}

/// Whether the way at `turn` is clear of water, walls and cliffs.
fn free(terrain: &Terrain, spatial: &SpatialQuery, from: Vec3, turn: f32) -> bool {
    let way = Quat::from_rotation_y(turn) * Vec3::NEG_Z;
    let height = &terrain.height;
    let open = FEELS.into_iter().all(|far| {
        let at = (from + way * far).xz();
        let ground = height.height(at.x, at.y);
        ground > WATER_LEVEL + 0.4
            && (ground - from.y).abs() < STEEP * far
            && !height.near_water(at, 1.5)
            && (!height.on_site(at, 4.0) || height.on_site(from.xz(), 4.0))
    });
    let filter = SpatialQueryFilter::from_mask(GameLayer::Ground);
    open && Dir3::new(way).is_ok_and(|way| {
        spatial
            .cast_ray(from + Vec3::Y * 1.3, way, FEELS[1], true, &filter)
            .is_none_or(|hit| hit.normal.y.abs() > 0.6)
    })
}

/// Lays the gun and fires: shells at what it hunts, and the machine gun when
/// that is near.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn shoot(
    mut commands: Commands,
    time: Res<Time>,
    assets: Res<WeaponAssets>,
    mut rng: ResMut<ShotRng>,
    cars: Query<(&Transform, &LinearVelocity), With<Car>>,
    mut tanks: Query<(&mut Tank, &GlobalTransform)>,
    mut turrets: Query<(&Turret, &mut Transform), (Without<Car>, Without<Gun>)>,
    mut guns: Query<(&Gun, &mut Transform, &GlobalTransform), Without<Car>>,
    mut bombard: MessageWriter<Bombard>,
    mut cues: MessageWriter<SoundCue>,
) {
    let Ok((car, velocity)) = cars.single() else {
        return;
    };
    let dt = time.delta_secs();
    for (turret, mut place) in &mut turrets {
        let Ok((mut tank, global)) = tanks.get_mut(turret.0) else {
            continue;
        };
        if tank.broken.is_some() {
            continue;
        }
        let hunting = tank.alert > 0.0;
        let way = if hunting {
            let target = if tank.sees {
                car.translation
            } else {
                tank.known
            };
            let ring = global.transform_point(RING + Vec3::Y * 0.37);
            let mut way = target - ring;
            // Shells drop a little on the way.
            way.y += way.length() * 0.06;
            global.rotation().inverse() * way
        } else {
            // On the prowl it looks about.
            Quat::from_rotation_y((time.elapsed_secs() * 0.23).sin() * 0.9) * Vec3::NEG_Z
        };
        let step = TRAVERSE * dt * if hunting { 1.0 } else { 0.5 };
        tank.off = tank.aim.follow(way, TILT, step);
        place.rotation = Quat::from_rotation_y(tank.aim.turn);
    }
    for (gun, mut place, global) in &mut guns {
        let Ok((mut tank, _)) = tanks.get_mut(gun.tank) else {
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
        let away = car.translation.distance(tank.at);
        if tank.alert <= 0.0 || tank.off > TRUE {
            continue;
        }
        if tank.sees && away < NEAR {
            tank.trigger = (tank.trigger + dt) % (BURST.0 + BURST.1);
            if tank.trigger < BURST.0 && tank.round <= 0.0 {
                let from = global.transform_point(COAXIAL);
                let way = (car.translation + Vec3::Y * 0.4 - from).normalize_or(Vec3::NEG_Z);
                tank.round = shoot_round(&mut commands, &assets, &mut rng, from, way);
            }
        }
        // It still fires where it lost sight of the player, for a while.
        if tank.shell > 0.0 || away > FAR || tank.alert < MEMORY * 0.5 {
            continue;
        }
        tank.shell = RELOAD * (0.85 + 0.35 * rng.next());
        tank.kick = 1.0;
        let from = global.transform_point(MUZZLE);
        let caliber = Caliber {
            reach: 4.2,
            impact: 3.8,
            flight: (away / SHELL).clamp(0.75, 1.8),
        };
        let (target, lead) = if tank.sees {
            let lead = velocity.0.with_y(0.0) * caliber.flight * LEAD;
            (car.translation, lead)
        } else {
            (tank.known, Vec3::ZERO)
        };
        let off = rng.jitter() * Vec3::new(1.0, 0.0, 1.0) * SCATTER;
        bombard.write(Bombard {
            from,
            to: target + lead + off,
            caliber,
        });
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
    mut tanks: Query<(&mut Tank, &mut Plated)>,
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
        let Ok((mut tank, mut hull)) = tanks.get_mut(hit.body) else {
            continue;
        };
        if tank.broken.is_some() {
            continue;
        }
        clang(&mut cues, tank.at + Vec3::Y, hit.amount);
        hull.health -= hit.amount;
        tank.alert = MEMORY;
        if let Ok(car) = cars.single() {
            tank.known = car.translation;
        }
        if hull.health > 0.0 {
            continue;
        }
        tank.broken = Some(0.0);
        prowl.tank = REPLACED;
        spoils.pay(SCRAP, &mut rng, &mut cues);
        shake.add(0.5);
        cues.write(SoundCue::at(Sfx::TrainBlown, tank.at));
        for up in [1.0, 2.4] {
            let at = tank.at + Vec3::Y * up;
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
    for (mut tank, hull, place, velocity) in &mut tanks {
        let Some(gone) = tank.broken.as_mut() else {
            let health = hull.map_or(1.0, |hull| hull.health / HEALTH);
            let pull = 0.1 + 0.35 * tank.speed.abs() / HUNT + 0.5 * (1.0 - health);
            for x in [-0.52, 0.52] {
                let pipe = place.transform_point(Vec3::new(x, 1.3, 2.95));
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
