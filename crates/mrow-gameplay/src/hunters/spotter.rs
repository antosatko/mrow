//! The tank's apprentice, a tankette with good eyes. It keeps by the tank,
//! spots the player for it, hides it in smoke when it is hurt, and leaves
//! mines in the player's way. Its turret has a machine gun; the two in its
//! hull only fire at what is ahead.

use avian3d::prelude::*;
use bevy::prelude::*;

use super::{
    Aim, Hunter, Smoke, Spoils, body, clang,
    drive::{Crawler, fit_for},
    drone, heading, hides, in_sight, model, short,
    tank::{Gun, MEMORY, Tank, Turret, Voice},
    tracks,
};
use crate::{
    audio::{Drone, Movement, Sfx, SoundCue},
    bosses::{Plated, PlatedDamage},
    car::Car,
    particles::{self, Burst as _, Particles},
    terrain::{Terrain, TerrainChunks, woodiness},
    weapons::{HostileMine, ShotRng, WeaponAssets, explosion, lay_mine, shoot as shoot_round},
    weather::Weather,
};

const HEALTH: f32 = 220.0;
const SCRAP: u32 = 40;
/// How far from the player it is given up.
const LOST: f32 = 440.0;
/// Its speed (m/s) at most, and how near the tank it gives way to it.
const DASH: f32 = 9.5;
const ROOM: f32 = 8.0;

/// How far it sees in the open and into a wood, half the angle it sees, how
/// near it hears an engine, and seconds it watches before it tells the tank.
const SEES: (f32, f32) = (150.0, 85.0);
const SIGHT: f32 = 1.3;
const HEARS: f32 = 20.0;
const TELLS: f32 = 1.5;

const TRAVERSE: f32 = 1.5;
const TILT: (f32, f32) = (-0.15, 0.5);
const TRUE: f32 = 0.1;
/// How far the guns fire, seconds they fire and rest, and how far off the
/// bow the hull's still bear.
const REACH: f32 = 70.0;
const BURST: (f32, f32) = (1.0, 2.2);
const BOW: f32 = 0.22;
/// The turret's ring on the hull, and where rounds leave the guns: of the
/// turret's on its mount, of the hull's on the hull.
const RING: Vec3 = Vec3::new(0.0, 1.337, 0.026);
const MUZZLE: Vec3 = Vec3::new(0.0, 0.1155, -1.27);
const HULL_GUNS: [Vec3; 2] = [
    Vec3::new(-0.14, 1.091, -1.88),
    Vec3::new(0.52, 1.091, -1.88),
];

/// The harm to the tank and to itself that calls for smoke, seconds between
/// two clouds, and how far it throws them.
const HARM: (f32, f32) = (110.0, 50.0);
const SMOKES: f32 = 20.0;
const THROWS: f32 = 60.0;
/// Seconds between two mines, how many may lie about, and how near the
/// player must be.
const MINES: f32 = 8.0;
const MOST_MINES: usize = 4;
const TRAP: f32 = 85.0;

#[derive(Component)]
pub(super) struct Spotter {
    /// The tank it follows.
    elder: Entity,
    goal: Vec2,
    look: f32,
    /// Which side of the tank it keeps to.
    side: f32,
    /// Seconds it still hunts, where it last knew the player to be, and how
    /// long it has watched it.
    alert: f32,
    sees: bool,
    known: Vec3,
    watched: f32,
    aim: Aim,
    off: f32,
    trigger: f32,
    rounds: [f32; 3],
    /// The health of the tank and its own when it last laid smoke, and
    /// seconds until it can again.
    hale: (f32, f32),
    smoke: f32,
    mine: f32,
    /// Seconds since it was killed.
    broken: Option<f32>,
}

/// Every tank brings one along.
pub(super) fn arrive(
    mut commands: Commands,
    server: Res<AssetServer>,
    terrain: Res<Terrain>,
    chunks: Res<TerrainChunks>,
    tanks: Query<(Entity, &Crawler, &Plated), Added<Tank>>,
) {
    for (elder, tank, hull) in &tanks {
        let here = tank.at.xz();
        let spots = (0..12).map(|i| here + Vec2::from_angle(i as f32 * 0.52) * 11.0);
        let at = { spots }
            .find(|at| fit_for(&terrain, &chunks, *at))
            .unwrap_or(here + Vec2::X * 11.0);
        let ground = Vec3::new(at.x, terrain.height.height(at.x, at.y), at.y);
        let shapes = vec![
            (
                Vec3::new(0.0, 0.85, 0.05),
                Quat::IDENTITY,
                Collider::cuboid(1.95, 1.1, 3.7),
            ),
            (
                RING + Vec3::new(0.0, 0.35, 0.0),
                Quat::IDENTITY,
                Collider::cuboid(1.3, 0.7, 1.4),
            ),
        ];
        let spotter = Spotter {
            elder,
            goal: at,
            look: 0.0,
            side: 1.0,
            alert: 0.0,
            sees: false,
            known: ground,
            watched: 0.0,
            aim: default(),
            off: 1.0,
            trigger: 0.0,
            rounds: default(),
            hale: (hull.health, HEALTH),
            smoke: 0.0,
            mine: 0.0,
            broken: None,
        };
        commands
            .spawn((
                Name::new("Spotter"),
                spotter,
                Crawler::new(&tracks::SPOTTER, ground, tank.heading),
                Plated { health: HEALTH },
                body(
                    Movement::Tank,
                    ground,
                    Quat::from_rotation_y(tank.heading),
                    shapes,
                ),
            ))
            .with_children(|spotter| {
                spotter
                    .spawn(model(&server, "hunters/mu6.glb"))
                    .observe(tracks::fit);
                spotter.spawn((
                    Voice::Engine,
                    drone(Sfx::TankEngine, 35.0),
                    Transform::from_xyz(0.0, 0.9, 1.3),
                ));
            });
    }
}

/// What it knows of the player and tells the tank, and where it goes.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn think(
    mut commands: Commands,
    time: Res<Time>,
    terrain: Res<Terrain>,
    chunks: Res<TerrainChunks>,
    weather: Res<Weather>,
    spatial: SpatialQuery,
    smoke: Query<&Smoke>,
    cars: Query<&Transform, With<Car>>,
    mut tanks: Query<(&mut Tank, &Crawler), Without<Spotter>>,
    mut spotters: Query<(Entity, &mut Spotter, &mut Crawler, &mut Hunter), Without<Car>>,
    mut voices: Query<(&mut Drone, &ChildOf), With<Voice>>,
) {
    let Ok(car) = cars.single() else {
        return;
    };
    let dt = time.delta_secs();
    let player = car.translation;
    for (entity, mut spotter, mut crawler, mut hunter) in &mut spotters {
        let away = crawler.at.distance(player);
        if away > LOST || !chunks.ready_around(crawler.at, 0) {
            commands.entity(entity).despawn();
            continue;
        }
        let pull = (crawler.speed.abs() + crawler.turning.abs()) / DASH;
        for (mut drone, parent) in &mut voices {
            if parent.parent() == entity {
                // The same engine, only smaller.
                drone.speed = 1.35 + 0.6 * pull;
                drone.level = 0.3 + 0.35 * pull;
            }
        }
        if spotter.broken.is_some() {
            hunter.fighting = false;
            continue;
        }
        spotter.alert = (spotter.alert - dt).max(0.0);
        hunter.fighting = spotter.alert > 0.0 && away < SEES.0;
        spotter.look -= dt;
        if spotter.look > 0.0 {
            continue;
        }
        const LOOKS: f32 = 0.25;
        spotter.look = LOOKS;

        let wood = woodiness(&terrain.height, player.xz());
        let far = SEES.0.lerp(SEES.1, wood) * (1.0 - 0.35 * weather.day().night);
        let gaze = short(heading(player - crawler.at) - crawler.heading - spotter.aim.turn).abs();
        let eye = crawler.at + Vec3::Y * 2.2;
        spotter.sees = (away < HEARS || (away < far && gaze < SIGHT))
            && in_sight(&spatial, eye, player + Vec3::Y * 0.6)
            && !hides(&smoke, eye, player);
        if spotter.sees {
            spotter.alert = MEMORY;
            spotter.known = player;
            spotter.watched += LOOKS;
        } else {
            spotter.watched = 0.0;
        }

        let mut tank =
            (tanks.get_mut(spotter.elder).ok()).filter(|(tank, _)| tank.broken.is_none());
        if let Some((tank, _)) = &mut tank {
            if spotter.watched >= TELLS {
                tank.alert = MEMORY;
                tank.known = spotter.known;
            } else if tank.alert > spotter.alert {
                spotter.alert = tank.alert;
                spotter.known = tank.known;
            }
        }

        let at = crawler.at.xz();
        let hunting = spotter.alert > 0.0;
        let known = spotter.known.xz();
        // Behind the tank, or between it and the player, out of its line of
        // fire; alone it goes round the player.
        let post = |side: f32| match &tank {
            Some((_, elder)) if hunting => {
                let to = known - elder.at.xz();
                let way = to.normalize_or(Vec2::X);
                elder.at.xz() + way * (to.length() * 0.5).min(32.0) + way.perp() * side * 13.0
            }
            Some((_, elder)) => {
                let ahead = (Quat::from_rotation_y(elder.heading) * Vec3::NEG_Z).xz();
                elder.at.xz() - ahead * 11.0 + ahead.perp() * side * 4.0
            }
            None if hunting => {
                let way = (at - known).normalize_or(Vec2::X);
                known + Vec2::from_angle(0.7 * side).rotate(way) * 28.0
            }
            None => at,
        };
        let wanted = post(spotter.side);
        if fit_for(&terrain, &chunks, wanted) {
            // It holds a post for a while, and only then takes a new one.
            if !hunting || tank.is_none() || spotter.goal.distance(wanted) > 14.0 {
                spotter.goal = wanted;
            }
        } else {
            spotter.side = -spotter.side;
        }
        let elder = tank.as_ref().map(|(_, elder)| elder.at.xz());
        // With no good post to be had it closes up to the tank.
        if let Some(elder) = elder.filter(|elder| !hunting && elder.distance(at) > 17.0) {
            spotter.goal = elder;
        }
        let crowded = elder.filter(|elder| elder.distance(at) < ROOM);
        let goal = crowded.map_or(spotter.goal, |elder| {
            at + (at - elder).normalize_or(Vec2::X) * ROOM
        });
        let far = goal.distance(at);
        if !crawler.steer(&terrain, &spatial, goal) {
            spotter.side = -spotter.side;
        }
        crawler.wanted = if far < 4.0 {
            0.0
        } else {
            (far * 0.45).clamp(2.0, DASH)
        };
    }
}

/// Lays its guns and fires.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn shoot(
    mut commands: Commands,
    time: Res<Time>,
    assets: Res<WeaponAssets>,
    mut rng: ResMut<ShotRng>,
    cars: Query<&Transform, With<Car>>,
    mut spotters: Query<(&mut Spotter, &Crawler, &GlobalTransform)>,
    mut turrets: Query<(&Turret, &mut Transform), (Without<Car>, Without<Gun>)>,
    mut guns: Query<(&Gun, &mut Transform, &GlobalTransform), Without<Car>>,
) {
    let Ok(car) = cars.single() else {
        return;
    };
    let dt = time.delta_secs();
    let target = car.translation + Vec3::Y * 0.4;
    for (turret, mut place) in &mut turrets {
        let Ok((mut spotter, _, global)) = spotters.get_mut(turret.0) else {
            continue;
        };
        if spotter.broken.is_some() {
            continue;
        }
        let way = if spotter.alert > 0.0 {
            let known = if spotter.sees { target } else { spotter.known };
            let ring = global.transform_point(RING + Vec3::Y * 0.35);
            global.rotation().inverse() * (known - ring)
        } else {
            // It looks about eagerly.
            Quat::from_rotation_y((time.elapsed_secs() * 0.6).sin() * 2.2) * Vec3::NEG_Z
        };
        spotter.off = spotter.aim.follow(way, TILT, TRAVERSE * dt);
        place.rotation = Quat::from_rotation_y(spotter.aim.turn);
    }
    for (gun, mut place, global) in &mut guns {
        let Ok((mut spotter, crawler, hull)) = spotters.get_mut(gun.tank) else {
            continue;
        };
        if spotter.broken.is_some() {
            continue;
        }
        place.rotation = Quat::from_rotation_x(spotter.aim.tilt);
        for wait in &mut spotter.rounds {
            *wait -= dt;
        }
        if !spotter.sees || target.distance(crawler.at) > REACH {
            continue;
        }
        spotter.trigger = (spotter.trigger + dt) % (BURST.0 + BURST.1);
        if spotter.trigger > BURST.0 {
            continue;
        }
        let mut fire = |from: Vec3, wait: &mut f32| {
            if *wait <= 0.0 {
                let way = (target - from).normalize_or(Vec3::NEG_Z);
                *wait = shoot_round(&mut commands, &assets, &mut rng, from, way);
            }
        };
        if spotter.off < TRUE {
            fire(global.transform_point(MUZZLE), &mut spotter.rounds[0]);
        }
        let bow = short(heading(target - crawler.at) - crawler.heading).abs();
        if bow < BOW {
            for (i, muzzle) in HULL_GUNS.into_iter().enumerate() {
                fire(hull.transform_point(muzzle), &mut spotter.rounds[i + 1]);
            }
        }
    }
}

/// Throws smoke before the tank, or itself, once hurt, and drops mines
/// behind it while the player is about.
#[allow(clippy::too_many_arguments)]
pub(super) fn cover(
    mut commands: Commands,
    time: Res<Time>,
    terrain: Res<Terrain>,
    assets: Res<WeaponAssets>,
    cars: Query<&Transform, With<Car>>,
    tanks: Query<(&Crawler, &Plated), With<Tank>>,
    mut spotters: Query<(&mut Spotter, &Crawler, &Plated)>,
    mines: Query<&HostileMine>,
    mut cues: MessageWriter<SoundCue>,
) {
    let Ok(car) = cars.single() else {
        return;
    };
    let dt = time.delta_secs();
    let ground = |at: Vec2| Vec3::new(at.x, terrain.height.height(at.x, at.y), at.y);
    for (mut spotter, crawler, hull) in &mut spotters {
        spotter.smoke -= dt;
        spotter.mine -= dt;
        if spotter.broken.is_some() || spotter.alert <= 0.0 {
            continue;
        }
        let elder = (tanks.get(spotter.elder).ok())
            .filter(|(elder, _)| elder.at.distance(crawler.at) < THROWS);
        let hurt = elder.filter(|(_, hull)| hull.health < spotter.hale.0 - HARM.0);
        let hidden = match hurt {
            Some((elder, _)) => Some(elder.at),
            None => (hull.health < spotter.hale.1 - HARM.1).then_some(crawler.at),
        };
        if let Some(hidden) = hidden
            && spotter.smoke <= 0.0
        {
            spotter.smoke = SMOKES;
            spotter.hale = (elder.map_or(0.0, |(_, hull)| hull.health), hull.health);
            let way = (car.translation - hidden).xz().normalize_or(Vec2::X);
            for side in [-1.0, 0.0, 1.0] {
                let at = hidden.xz() + way * 9.0 + way.perp() * side * 8.0;
                commands.spawn((
                    Name::new("Smoke pot"),
                    Smoke::new(ground(at)),
                    DespawnOnExit(mrow_core::state::AppState::InGame),
                ));
            }
            let from = crawler.at + Vec3::Y * 2.0;
            commands.burst(move |p| particles::gun_smoke(p, from, Vec3::Y, 0.8));
            cues.write(SoundCue::at(Sfx::Mortar, from).gain(0.6));
        }

        let near = car.translation.distance(crawler.at) < TRAP;
        let laid = mines.iter().filter(|mine| mine.ashore).count();
        if spotter.mine <= 0.0 && near && laid < MOST_MINES && crawler.speed > 3.0 {
            spotter.mine = MINES;
            let back = Quat::from_rotation_y(crawler.heading) * Vec3::Z;
            lay_mine(
                &mut commands,
                &assets,
                ground((crawler.at + back * 2.6).xz()),
            );
        }
    }
}

/// Takes damage off it, which also tells it where the player is.
#[allow(clippy::too_many_arguments)]
pub(super) fn hurt(
    mut commands: Commands,
    mut damage: MessageReader<PlatedDamage>,
    mut spotters: Query<(&mut Spotter, &mut Crawler, &mut Plated)>,
    cars: Query<&Transform, With<Car>>,
    voices: Query<(Entity, &ChildOf), With<Voice>>,
    assets: Res<WeaponAssets>,
    mut rng: ResMut<ShotRng>,
    mut spoils: Spoils,
    mut cues: MessageWriter<SoundCue>,
) {
    for hit in damage.read() {
        let Ok((mut spotter, mut crawler, mut hull)) = spotters.get_mut(hit.body) else {
            continue;
        };
        if spotter.broken.is_some() {
            continue;
        }
        clang(&mut cues, crawler.at + Vec3::Y, hit.amount);
        hull.health -= hit.amount;
        spotter.alert = MEMORY;
        if let Ok(car) = cars.single() {
            spotter.known = car.translation;
        }
        if hull.health > 0.0 {
            continue;
        }
        spotter.broken = Some(0.0);
        crawler.dead = true;
        spoils.salvage(SCRAP, &mut cues);
        let at = crawler.at + Vec3::Y;
        cues.write(SoundCue::at(Sfx::Explosion, at));
        explosion(&mut commands, &assets, &mut rng, at, Vec3::Y, 3.0);
        commands.entity(hit.body).remove::<Plated>();
        for (voice, parent) in &voices {
            if parent.parent() == hit.body {
                commands.entity(voice).despawn();
            }
        }
    }
}

/// Exhaust while it runs, and a fire once it is killed.
pub(super) fn burn(
    mut commands: Commands,
    time: Res<Time>,
    mut particles: ResMut<Particles>,
    mut spotters: Query<(
        &mut Spotter,
        &Crawler,
        Option<&Plated>,
        &GlobalTransform,
        &LinearVelocity,
    )>,
    mut wait: Local<f32>,
) {
    let dt = time.delta_secs();
    *wait -= dt;
    let puff = *wait <= 0.0;
    if puff {
        *wait = 0.14;
    }
    for (mut spotter, crawler, hull, place, velocity) in &mut spotters {
        let Some(gone) = spotter.broken.as_mut() else {
            let health = hull.map_or(1.0, |hull| hull.health / HEALTH);
            let pull = 0.05 + 0.2 * crawler.speed.abs() / DASH + 0.5 * (1.0 - health);
            for x in [-0.8, 0.8] {
                let pipe = place.transform_point(Vec3::new(x, 1.28, 1.65));
                particles::failing_engine(&mut particles, pipe, velocity.0, pull.min(0.69), dt);
            }
            continue;
        };
        *gone += dt;
        if puff && *gone < 60.0 {
            let at = place.transform_point(Vec3::new(0.0, 1.2, 0.6));
            commands.burst(move |p| particles::flames(p, at, 0.9));
        }
    }
}
