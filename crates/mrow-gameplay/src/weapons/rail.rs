//! The railgun's shot: its beams (fanned by Splitter), Prism's split where
//! the first beam strikes, and Sweep beam's lingering beam that follows the
//! aim for a moment after the shot; behind a full charge it also strikes
//! with the gun's On hit and On blast upgrades as it cuts. Trail upgrades
//! work along every beam:
//! embers, bomblets dropped from the line, and static zapping props near
//! it.

use bevy::prelude::*;

use super::{
    TurretSpec,
    effects::{self, WeaponAssets},
    impact::{self, Strike},
    payload::RoundEffects,
    projectile::{self, Beam, Round, ShotRng, Targets},
};
use crate::camera::CameraShake;
use crate::particles::{self, Burst as _};

/// How far from their centre line the gun's beam and a Prism's thinner
/// beams strike, in metres: a near miss on a car still counts.
const BEAM_WIDTH: f32 = 1.0;
const PRISM_WIDTH: f32 = 0.2;
/// Beams a Prism splits into, how wide they fan, and the share of the
/// shot's power each keeps.
pub(super) const PRISM_BEAMS: usize = 4;
const PRISM_FAN: f32 = 28.0;
const PRISM_POWER: f32 = 0.5;
/// Seconds a Sweep beam lingers, and the share of a full shot's damage it
/// deals per second.
pub(super) const SWEEP_TIME: f32 = 0.8;
const SWEEP_RATE: f32 = 1.5;
/// Bomblets and static zaps along one full shot's beam; a sweeping beam
/// sheds them at this many per second.
const SHOT_DROPS: f32 = 3.0;
const SWEEP_DROPS: f32 = 6.0;
/// Strikes per second a full-charge Sweep beam makes with the gun's On hit
/// and On blast upgrades.
pub(super) const SWEEP_STRIKES: f32 = 5.0;
/// Share of the shot's damage a bomblet and a static zap do.
const BOMBLET_DAMAGE: f32 = 0.35;
const STATIC_DAMAGE: f32 = 0.3;
/// How far from the beam static reaches.
const STATIC_REACH: f32 = 4.5;
/// Ember chance per metre for a sweeping beam, as a multiple of a round's
/// per metre of flight, per second.
const SWEEP_EMBERS: f32 = 4.0;

/// What a railgun shot needs.
pub(super) struct RailShot<'a> {
    pub origin: Vec3,
    pub forward: Vec3,
    pub spec: TurretSpec,
    pub spread: f32,
    pub power: f32,
    pub carried: &'a RoundEffects,
    pub prism: bool,
}

/// Fires the railgun's beams.
pub(super) fn fire(
    commands: &mut Commands,
    targets: &mut Targets,
    assets: &WeaponAssets,
    rng: &mut ShotRng,
    shake: &mut CameraShake,
    shot: RailShot,
) {
    // A Splitter fans the beam out; the first goes straight.
    for index in 0..shot.spec.pellets.max(1) {
        let direction = if index == 0 {
            shot.forward
        } else {
            rng.spread(shot.forward, shot.spread)
        };
        let beam = Beam {
            origin: shot.origin,
            direction,
            spec: shot.spec,
            power: shot.power,
            carried: shot.carried,
            width: BEAM_WIDTH,
            bursts: true,
        };
        let end = projectile::fire_beam(commands, targets, assets, rng, shake, beam);
        commands.burst(move |p| particles::beam(p, shot.origin, end.end, shot.power));
        let damage = shot.spec.damage * shot.power;
        let line = (shot.origin, end.end);
        shed_trail(
            commands,
            targets,
            assets,
            rng,
            line,
            damage,
            shot.carried,
            SHOT_DROPS,
        );
        if !shot.prism {
            continue;
        }
        // The split starts just past where the beam first struck.
        let split = end.first.unwrap_or(end.end) + direction * 0.8;
        for _ in 0..PRISM_BEAMS {
            let fanned = rng.spread(direction, PRISM_FAN);
            let power = shot.power * PRISM_POWER;
            let beam = Beam {
                origin: split,
                direction: fanned,
                power,
                width: PRISM_WIDTH,
                ..beam
            };
            let end = projectile::fire_beam(commands, targets, assets, rng, shake, beam);
            commands.burst(move |p| particles::beam(p, split, end.end, power));
        }
    }
}

/// One frame of a lingering Sweep beam along `forward`. It does not burst
/// or run hit steps, so it cuts; its Trail upgrades work along it.
#[allow(clippy::too_many_arguments)]
pub(super) fn sweep(
    commands: &mut Commands,
    targets: &mut Targets,
    assets: &WeaponAssets,
    rng: &mut ShotRng,
    shake: &mut CameraShake,
    origin: Vec3,
    forward: Vec3,
    spec: TurretSpec,
    power: f32,
    carried: &RoundEffects,
    full: bool,
    dt: f32,
) {
    let embers = RoundEffects {
        embers: carried.embers * SWEEP_EMBERS * dt,
        ..RoundEffects::default()
    };
    let beam = Beam {
        origin,
        direction: forward,
        spec,
        power: power * SWEEP_RATE * dt,
        carried: &embers,
        width: BEAM_WIDTH,
        bursts: false,
    };
    let end = projectile::fire_beam(commands, targets, assets, rng, shake, beam);
    commands.burst(move |p| particles::beam(p, origin, end.end, 0.15 * power));
    let damage = spec.damage * power;
    let drops = SWEEP_DROPS * dt;
    if full {
        // Strikes land where the beam meets something, else where it ends.
        for _ in 0..roll(rng, SWEEP_STRIKES * dt) {
            let point = end.first.unwrap_or(end.end);
            let strike = Strike {
                point,
                normal: -forward,
                damage,
                knockback: spec.knockback,
            };
            impact::strike(commands, targets, assets, rng, shake, strike, &carried.hit);
            if end.first.is_none() {
                let radius = spec.blast * 0.5;
                targets.blast(commands, point, radius, damage * 0.3, spec.knockback);
                effects::explosion(commands, assets, rng, point, Vec3::Y, radius.max(1.0));
                impact::strike(
                    commands,
                    targets,
                    assets,
                    rng,
                    shake,
                    strike,
                    &carried.blast,
                );
            }
        }
    }
    shed_trail(
        commands,
        targets,
        assets,
        rng,
        (origin, end.end),
        damage,
        carried,
        drops,
    );
}

/// How many of `expected` happen: its whole part, and one more by chance.
fn roll(rng: &mut ShotRng, expected: f32) -> usize {
    let whole = expected.floor();
    whole as usize + usize::from(rng.next() < expected - whole)
}

/// Bomblets dropped from, and static zaps around, the beam's `line`.
#[allow(clippy::too_many_arguments)]
fn shed_trail(
    commands: &mut Commands,
    targets: &mut Targets,
    assets: &WeaponAssets,
    rng: &mut ShotRng,
    line: (Vec3, Vec3),
    damage: f32,
    carried: &RoundEffects,
    expected: f32,
) {
    let (from, to) = line;
    if let Some(bomblets) = &carried.bomblets {
        for _ in 0..roll(rng, expected) {
            let point = from.lerp(to, 0.1 + 0.9 * rng.next());
            let bomb = Round::bomblet(
                rng.jitter() * 3.0,
                damage * BOMBLET_DAMAGE,
                bomblets.radius,
                &bomblets.carried,
            );
            projectile::launch(commands, assets, bomb, point);
        }
    }
    if carried.static_field {
        for _ in 0..roll(rng, expected) {
            let point = from.lerp(to, rng.next());
            if let Some((root, collider, base)) = targets.nearest_prop(point, STATIC_REACH) {
                let struck = base + Vec3::Y * 1.2;
                targets.damage(
                    commands,
                    root,
                    collider,
                    damage * STATIC_DAMAGE,
                    Vec3::Y * 2.0,
                    true,
                );
                commands.burst(move |p| particles::arc(p, point, struck));
            }
        }
    }
}
