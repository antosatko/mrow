//! Enemy turrets: the player's own turret models and firing, on enemy cars.
//! An `EnemyArmament` on a car becomes a hostile `Turret` (built by
//! `weapons/model.rs`), aimed and fired through the car's `EnemyGunner`.
//! Hostile turrets are nerfed (`nerf`) and fire `Hostile` rounds, which fly
//! here instead of `weapons/flight.rs`: they hit only the ground and the
//! player's car, and pass a small share of their damage on as `CarHit`. The
//! ships' machine guns (`shoot`) and enemies' mines are here too.

use avian3d::prelude::*;
use bevy::prelude::*;
use mrow_core::state::AppState;

use super::{
    GunBuild, MountedTurret, Turret, TurretKind, Upgrade,
    effects::{self, Surface, WeaponAssets},
    firing::BEAM_RANGE,
    projectile::{self, Round, RoundLook, ShotRng, Targets},
    rail::RailShot,
};
use crate::{
    audio::{Sfx, SoundCue},
    car::{Car, CarHit},
    enemies::Enemy,
    layers::GameLayer,
    particles::{self, Burst as _},
    terrain::WATER_LEVEL,
};

/// How fast enemy turrets turn, in radians per second.
pub(super) const TRAVERSE: f32 = 1.4;
/// `CarHit` impact per point of weapon damage: about a hundredth, so a
/// machine gun round costs a third of a durability point.
const DAMAGE_SHARE: f32 = 0.01;
/// Nerfs on an enemy turret's spec: seconds between shots, spread (as a
/// multiple plus degrees), muzzle speed, and recoil.
const INTERVAL: f32 = 3.0;
const SPREAD: f32 = 2.5;
const SPREAD_EXTRA: f32 = 1.5;
const MUZZLE_SPEED: f32 = 0.75;
const RECOIL: f32 = 0.5;
const GRAVITY: f32 = 9.81;

/// Extra nerfs on the heavy guns, whose numbers in the player's hands make
/// up for slow fire: multipliers on seconds between shots, damage, and blast.
fn heavy_nerf(kind: TurretKind) -> (f32, f32, f32) {
    match kind {
        TurretKind::Cannon => (1.25, 0.64, 0.73),
        TurretKind::Railgun => (1.43, 0.5, 1.0),
        TurretKind::Mortar => (1.25, 0.69, 1.0),
        TurretKind::MachineGun | TurretKind::Scattergun => (1.0, 1.0, 1.0),
    }
}

/// The turret an enemy car carries, for `model::spawn_enemy_turrets`.
#[derive(Component, Clone, Debug)]
pub(crate) struct EnemyArmament(pub MountedTurret);

/// What an enemy car's driver asks of its turret, like `WeaponControls`
/// for the player.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct EnemyGunner {
    pub aim: Option<Vec3>,
    pub fire: bool,
}

/// A round fired by an enemy.
#[derive(Component, Debug)]
pub(super) struct Hostile;

/// A build of `kind` with up to `count` upgrades from `pick`, each fitted
/// into the first socket that takes it; picks that fit nowhere are skipped.
pub(crate) fn hostile_build(
    kind: TurretKind,
    count: usize,
    mut pick: impl FnMut() -> Upgrade,
) -> GunBuild {
    let mut build = GunBuild::new(kind);
    let mut fitted = 0;
    for _ in 0..count * 6 {
        if fitted >= count {
            break;
        }
        let upgrade = pick();
        let path = build
            .walk()
            .into_iter()
            .find(|socket| build.accepts(kind, &socket.path, upgrade))
            .map(|socket| socket.path);
        if let Some(path) = path
            && build.fit(kind, &path, upgrade)
        {
            fitted += 1;
        }
    }
    build
}

/// A hostile turret for `mounted`: its upgrades still change the gun, but
/// it fires slower, wider and slower rounds, and its rounds carry none of
/// the upgrades' effects where they land.
pub(super) fn turret(mounted: &MountedTurret) -> Turret {
    let mut turret = Turret::new(mounted);
    turret.hostile = true;
    let (interval, damage, blast) = heavy_nerf(mounted.kind);
    turret.spec.interval *= INTERVAL * interval;
    turret.spec.damage *= damage;
    turret.spec.blast *= blast;
    turret.spec.spread = turret.spec.spread * SPREAD + SPREAD_EXTRA;
    turret.spec.muzzle_speed *= MUZZLE_SPEED;
    turret.spec.recoil *= RECOIL;
    turret.extras.sweep = false;
    turret.effects = Default::default();
    turret
}

/// Something on the player's side up in the air, `radius` big, that enemy
/// rounds can hit, and the weapon damage they have done it.
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct Shootable {
    pub radius: f32,
    pub taken: f32,
}

/// Launches a hostile round.
pub(super) fn launch(commands: &mut Commands, assets: &WeaponAssets, round: Round, origin: Vec3) {
    let entity = projectile::launch(commands, assets, round, origin);
    commands.entity(entity).insert(Hostile);
}

/// One machine gun shot at the player from something that is no enemy car,
/// such as a ship's boat, and the seconds until the next.
pub(crate) fn shoot(
    commands: &mut Commands,
    assets: &WeaponAssets,
    rng: &mut ShotRng,
    from: Vec3,
    way: Vec3,
) -> f32 {
    let spec = turret(&MountedTurret::new(TurretKind::MachineGun)).spec;
    let bright = rng.next() < 0.34;
    let round =
        Round::from_spec(spec, rng.spread(way, spec.spread)).looking(RoundLook::Tracer { bright });
    launch(commands, assets, round, from);
    commands.burst(move |p| particles::muzzle_flash(p, from, way, 0.5));
    commands.write_message(SoundCue::at(Sfx::MachineGun, from).gain(0.45));
    spec.interval
}

/// A mine laid by an enemy: live a while after it is laid, it goes off when
/// the player's car or a raider comes near, or when it is shot.
#[derive(Component, Debug, Default)]
pub(crate) struct HostileMine {
    age: f32,
    /// It lies on land; the others float.
    pub ashore: bool,
}

/// Its blast: reach, damage to enemies and props, `CarHit` impact; how near
/// sets it off, its own size, and seconds until it is live.
struct Charge {
    radius: f32,
    damage: f32,
    impact: f32,
    trigger: f32,
    size: f32,
    arming: f32,
}

const AFLOAT: Charge = Charge {
    radius: 11.0,
    damage: 250.0,
    impact: 14.0,
    trigger: 6.0,
    size: 0.6,
    arming: 4.0,
};
const ASHORE: Charge = Charge {
    radius: 5.5,
    damage: 120.0,
    impact: 6.0,
    trigger: 2.6,
    size: 0.5,
    arming: 1.5,
};
/// Seconds until one on land goes dead.
const MINE_LIFE: f32 = 120.0;

/// Lays a mine on the ground at `at`.
pub(crate) fn lay_mine(commands: &mut Commands, assets: &WeaponAssets, at: Vec3) {
    let (body, paint) = assets.mine.clone();
    let (lamp, glow) = assets.mine_lamp.clone();
    commands.spawn((
        Name::new("Hunter's mine"),
        HostileMine {
            age: 0.0,
            ashore: true,
        },
        Transform::from_translation(at + Vec3::Y * 0.1),
        Mesh3d(body),
        MeshMaterial3d(paint),
        DespawnOnExit::<AppState>(AppState::InGame),
        children![(Mesh3d(lamp), MeshMaterial3d(glow))],
    ));
}

#[allow(clippy::too_many_arguments)]
pub(super) fn trigger_mines(
    mut commands: Commands,
    time: Res<Time>,
    assets: Res<WeaponAssets>,
    mut rng: ResMut<ShotRng>,
    mut targets: Targets,
    mut hits: MessageWriter<CarHit>,
    mut mines: Query<(Entity, &mut HostileMine, &GlobalTransform)>,
    near: Query<&Transform, Or<(With<Car>, With<Enemy>)>>,
    rounds: Query<(&Round, &Transform), Without<Hostile>>,
) {
    let dt = time.delta_secs();
    for (entity, mut mine, global) in &mut mines {
        mine.age += dt;
        if mine.ashore && mine.age > MINE_LIFE {
            commands.entity(entity).despawn();
            continue;
        }
        let charge = if mine.ashore { ASHORE } else { AFLOAT };
        let at = global.translation();
        let met = mine.age > charge.arming
            && (near.iter()).any(|other| other.translation.distance(at) < charge.trigger);
        let shot = rounds.iter().any(|(round, place)| {
            let end = place.translation;
            let path = Segment3d::new(end - round.velocity * dt, end);
            path.closest_point(at).distance(at) < charge.size
        });
        if !met && !shot {
            continue;
        }
        commands.entity(entity).despawn();
        targets.blast(&mut commands, at, charge.radius, charge.damage, 20.0);
        burst(
            &mut commands,
            &targets.spatial,
            &assets,
            &mut rng,
            &mut hits,
            (charge.radius, charge.impact),
            at,
            Vec3::Y,
            None,
        );
        if !mine.ashore {
            commands.burst(move |p| particles::splash(p, at, 5.0));
        }
        commands.write_message(SoundCue::at(Sfx::Explosion, at));
    }
}

/// Where a ray first meets the ground or the player's car, and whether it
/// was the car.
fn cast(
    spatial: &SpatialQuery,
    origin: Vec3,
    direction: Dir3,
    length: f32,
) -> Option<(f32, Vec3, bool)> {
    let ground = SpatialQueryFilter::from_mask(GameLayer::Ground);
    let car = SpatialQueryFilter::from_mask(GameLayer::Car);
    let ground = spatial.cast_ray(origin, direction, length, true, &ground);
    let car = spatial.cast_ray(origin, direction, length, true, &car);
    match (ground, car) {
        (Some(g), Some(c)) if c.distance < g.distance => Some((c.distance, c.normal, true)),
        (Some(g), _) => Some((g.distance, g.normal, false)),
        (None, Some(c)) => Some((c.distance, c.normal, true)),
        (None, None) => None,
    }
}

/// A burst at `point`, hurting the player's car if it is in reach.
#[allow(clippy::too_many_arguments)]
pub(super) fn burst(
    commands: &mut Commands,
    spatial: &SpatialQuery,
    assets: &WeaponAssets,
    rng: &mut ShotRng,
    hits: &mut MessageWriter<CarHit>,
    (radius, impact): (f32, f32),
    point: Vec3,
    normal: Vec3,
    from: Option<Vec3>,
) {
    effects::explosion(commands, assets, rng, point, normal, radius);
    let filter = SpatialQueryFilter::from_mask(GameLayer::Car);
    let near =
        spatial.shape_intersections(&Collider::sphere(radius), point, Quat::IDENTITY, &filter);
    if !near.is_empty() {
        let blow = CarHit::enemy(impact).blast();
        hits.write(match from {
            Some(way) => blow.toward(way),
            None => blow,
        });
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn fly_hostile_rounds(
    mut commands: Commands,
    time: Res<Time>,
    assets: Res<WeaponAssets>,
    mut rng: ResMut<ShotRng>,
    spatial: SpatialQuery,
    mut hits: MessageWriter<CarHit>,
    mut rounds: Query<(Entity, &mut Round, &mut Transform), With<Hostile>>,
    mut flyers: Query<(&GlobalTransform, &mut Shootable)>,
) {
    let dt = time.delta_secs();
    for (entity, mut round, mut transform) in &mut rounds {
        round.age += dt;
        let start = transform.translation;
        if round.age >= round.lifetime {
            commands.entity(entity).despawn();
            if round.blast > 0.0 {
                burst(
                    &mut commands,
                    &spatial,
                    &assets,
                    &mut rng,
                    &mut hits,
                    (round.blast, round.damage * DAMAGE_SHARE * 0.7),
                    start,
                    Vec3::Y,
                    Some(-round.velocity),
                );
            }
            continue;
        }
        round.velocity.y -= GRAVITY * round.gravity * dt;
        let travel = round.velocity * dt;
        let Ok(direction) = Dir3::new(travel) else {
            continue;
        };
        let struck = flyers.iter_mut().find(|(place, flyer)| {
            let to = place.translation() - start;
            let along = to.dot(*direction).clamp(0.0, travel.length());
            to.distance(direction * along) < flyer.radius
        });
        if let Some((place, mut flyer)) = struck {
            flyer.taken += round.damage;
            commands.entity(entity).despawn();
            let at = place.translation() - direction * flyer.radius * 0.6;
            let back = -*direction;
            effects::impact(
                &mut commands,
                &assets,
                &mut rng,
                at,
                back,
                Surface::Stone,
                0.8,
            );
            continue;
        }
        let Some((distance, normal, on_car)) = cast(&spatial, start, direction, travel.length())
        else {
            *transform = projectile::place(&round, start + travel);
            continue;
        };
        commands.entity(entity).despawn();
        let point = start + direction * distance;
        if on_car && round.blast <= 0.0 {
            hits.write(CarHit::enemy(round.damage * DAMAGE_SHARE).toward(-*direction));
        }
        if round.blast > 0.0 {
            burst(
                &mut commands,
                &spatial,
                &assets,
                &mut rng,
                &mut hits,
                (round.blast, round.damage * DAMAGE_SHARE * 0.7),
                point,
                normal,
                Some(-*direction),
            );
        } else {
            let surface = if on_car {
                Surface::Stone
            } else if point.y < WATER_LEVEL + 0.05 {
                Surface::Water
            } else {
                Surface::Ground
            };
            effects::impact(
                &mut commands,
                &assets,
                &mut rng,
                point,
                normal,
                surface,
                0.6,
            );
        }
    }
}

/// An enemy railgun shot: beams that stop at the ground or the player's car.
pub(super) fn rail(
    commands: &mut Commands,
    spatial: &SpatialQuery,
    assets: &WeaponAssets,
    rng: &mut ShotRng,
    hits: &mut MessageWriter<CarHit>,
    shot: RailShot,
) {
    for index in 0..shot.spec.pellets.max(1) {
        let direction = if index == 0 {
            shot.forward
        } else {
            rng.spread(shot.forward, shot.spread)
        };
        let Ok(direction) = Dir3::new(direction) else {
            continue;
        };
        let (end, normal, on_car) = match cast(spatial, shot.origin, direction, BEAM_RANGE) {
            Some((distance, normal, on_car)) => {
                (shot.origin + direction * distance, normal, on_car)
            }
            None => (shot.origin + direction * BEAM_RANGE, Vec3::Y, false),
        };
        if on_car {
            let blow = CarHit::enemy(shot.spec.damage * shot.power * DAMAGE_SHARE);
            hits.write(blow.toward(-*direction));
        }
        commands.burst(move |p| particles::beam(p, shot.origin, end, shot.power));
        effects::impact(
            commands,
            assets,
            rng,
            end,
            normal,
            Surface::Ground,
            shot.power,
        );
    }
}
