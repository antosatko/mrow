//! What fitted upgrades do where a round lands or bursts: the steps in its
//! Hit and Blast sockets, run in tree order. Also the embers an incendiary
//! trail sheds, and delayed charges that go off a moment after they land.

use std::sync::Arc;

use bevy::prelude::*;

use super::{
    burn,
    effects::{self, WeaponAssets},
    payload::{BURST_DAMAGE, FRAGMENT_DAMAGE, FRAGMENTS, HitEffects, HitStep},
    projectile::{self, Round, ShotRng, Targets},
};
use crate::{
    camera::CameraShake,
    particles::{self, Burst as _},
    terrain::WATER_LEVEL,
};
use mrow_core::state::AppState;

/// Speed shrapnel fragments fly off at, in m/s.
const FRAGMENT_SPEED: f32 = 70.0;
/// Embers start fires only this close above the ground, in metres.
const EMBER_HEIGHT: f32 = 3.0;
/// Bomblets one Cluster step lobs, and the share of the damage each does.
pub(super) const CLUSTER_BOMBLETS: usize = 5;
const CLUSTER_DAMAGE: f32 = 0.5;
/// How far chain lightning jumps, to how many props, and the share of the
/// damage each bolt does.
const CHAIN_REACH: f32 = 12.0;
pub(super) const CHAIN_TARGETS: usize = 3;
const CHAIN_DAMAGE: f32 = 0.6;
/// Share of the damage a Shockwave does, and how hard it throws.
const SHOCKWAVE_DAMAGE: f32 = 0.25;
const SHOCKWAVE_THROW: f32 = 18.0;
/// Seconds before a delayed charge goes off, and its blast radius.
const CHARGE_DELAY: f32 = 1.2;
const CHARGE_RADIUS: f32 = 3.0;

/// Where and how hard something landed.
#[derive(Clone, Copy, Debug)]
pub(super) struct Strike {
    pub point: Vec3,
    /// The surface's normal, pointing back toward where the shot came from.
    pub normal: Vec3,
    pub damage: f32,
    pub knockback: f32,
}

/// A charge planted by Delayed charge, ticking down.
#[derive(Component, Debug)]
pub(super) struct DelayedCharge {
    left: f32,
    strike: Strike,
    steps: Arc<HitEffects>,
}

/// Runs `steps` at `strike`, in order.
pub(super) fn strike(
    commands: &mut Commands,
    targets: &mut Targets,
    assets: &WeaponAssets,
    rng: &mut ShotRng,
    shake: &mut CameraShake,
    strike_at: Strike,
    steps: &HitEffects,
) {
    let normal = strike_at.normal.normalize_or(Vec3::Y);
    for step in &steps.0 {
        match step {
            HitStep::Ignite => burn::ignite(commands, strike_at.point),
            HitStep::Burst { radius, steps } => {
                let damage = strike_at.damage * BURST_DAMAGE;
                targets.blast(
                    commands,
                    strike_at.point,
                    *radius,
                    damage,
                    strike_at.knockback,
                );
                effects::explosion(commands, assets, rng, strike_at.point, normal, radius * 0.7);
                shake.add(0.05);
                if !steps.is_empty() {
                    let burst = Strike {
                        damage,
                        ..strike_at
                    };
                    strike(commands, targets, assets, rng, shake, burst, steps);
                }
            }
            HitStep::Shrapnel(carried) => {
                let origin = strike_at.point + normal * 0.3;
                for _ in 0..FRAGMENTS {
                    let mut direction = (normal + rng.jitter() * 2.2).normalize_or(normal);
                    if direction.dot(normal) < 0.0 {
                        direction = direction.reject_from(normal).normalize_or(normal);
                    }
                    let round = Round::fragment(
                        direction * FRAGMENT_SPEED,
                        strike_at.damage * FRAGMENT_DAMAGE,
                        carried,
                    );
                    projectile::launch(commands, assets, round, origin);
                }
            }
            HitStep::Cluster(bomblets) => {
                let origin = strike_at.point + normal * 0.5;
                for _ in 0..CLUSTER_BOMBLETS {
                    let side = rng.jitter() * Vec3::new(10.0, 0.0, 10.0);
                    let velocity = Vec3::Y * (7.0 + rng.next() * 4.0) + side;
                    let bomb = Round::bomblet(
                        velocity,
                        strike_at.damage * CLUSTER_DAMAGE,
                        bomblets.radius,
                        &bomblets.carried,
                    );
                    projectile::launch(commands, assets, bomb, origin);
                }
            }
            HitStep::Chain(steps) => {
                let from = strike_at.point + normal * 0.3;
                let damage = strike_at.damage * CHAIN_DAMAGE;
                let mut near = targets.props_near(strike_at.point, CHAIN_REACH);
                // The prop just hit is struck already; jump past it.
                near.retain(|(_, _, base)| base.xz().distance(from.xz()) > 1.0);
                near.truncate(CHAIN_TARGETS);
                for (root, collider, base) in near {
                    let point = base + Vec3::Y * 1.2;
                    targets.damage(commands, root, collider, damage, Vec3::Y * 3.0, true);
                    commands.burst(move |p| particles::arc(p, from, point));
                    if !steps.is_empty() {
                        let jump = Strike {
                            point,
                            normal: (from - point).normalize_or(Vec3::Y),
                            damage,
                            knockback: strike_at.knockback,
                        };
                        strike(commands, targets, assets, rng, shake, jump, steps);
                    }
                }
            }
            HitStep::Shockwave { radius } => {
                targets.blast(
                    commands,
                    strike_at.point,
                    *radius,
                    strike_at.damage * SHOCKWAVE_DAMAGE,
                    strike_at.knockback + SHOCKWAVE_THROW,
                );
                let radius = *radius;
                commands.burst(move |p| particles::ring(p, strike_at.point, radius));
                shake.add(0.08);
            }
            HitStep::Delay(steps) => {
                commands.spawn((
                    Name::new("Delayed charge"),
                    DelayedCharge {
                        left: CHARGE_DELAY,
                        strike: strike_at,
                        steps: Arc::clone(steps),
                    },
                    Transform::from_translation(strike_at.point + normal * 0.2)
                        .with_scale(Vec3::splat(0.3)),
                    Mesh3d(assets.sphere.clone()),
                    MeshMaterial3d(assets.shell_glow.clone()),
                    DespawnOnExit::<AppState>(AppState::InGame),
                ));
            }
        }
    }
}

/// Ticks delayed charges down, blinking faster as they near zero, then
/// bursts them and runs the steps in their Hit socket.
pub(super) fn detonate_charges(
    mut commands: Commands,
    time: Res<Time>,
    assets: Res<WeaponAssets>,
    mut rng: ResMut<ShotRng>,
    mut shake: ResMut<CameraShake>,
    mut targets: Targets,
    mut charges: Query<(Entity, &mut DelayedCharge, &mut Transform)>,
) {
    let dt = time.delta_secs();
    for (entity, mut charge, mut transform) in &mut charges {
        charge.left -= dt;
        if charge.left > 0.0 {
            let rate = 4.0 + 20.0 * (1.0 - charge.left / CHARGE_DELAY);
            let blink = 0.25 + 0.15 * (charge.left * rate).sin().abs();
            transform.scale = Vec3::splat(blink);
            continue;
        }
        commands.entity(entity).despawn();
        let at = charge.strike;
        targets.blast(
            &mut commands,
            at.point,
            CHARGE_RADIUS,
            at.damage,
            at.knockback,
        );
        effects::explosion(
            &mut commands,
            &assets,
            &mut rng,
            at.point,
            at.normal,
            CHARGE_RADIUS * 0.7,
        );
        shake.add(0.06);
        strike(
            &mut commands,
            &mut targets,
            &assets,
            &mut rng,
            &mut shake,
            at,
            &charge.steps,
        );
    }
}

/// Sparks along a stretch of an incendiary round's flight from `from` to
/// `to`; an ember that falls near the ground starts a fire there.
pub(super) fn shed_embers(
    commands: &mut Commands,
    targets: &Targets,
    rng: &mut ShotRng,
    from: Vec3,
    to: Vec3,
    per_metre: f32,
) {
    let length = from.distance(to);
    // Now and then a spark, to show the round is burning.
    if rng.next() < 0.35 {
        let point = from.lerp(to, rng.next());
        commands.burst(move |p| particles::ember(p, point, Vec3::NEG_Y));
    }
    if rng.next() >= per_metre * length {
        return;
    }
    let point = from.lerp(to, rng.next());
    let ground = targets.terrain.height.floor(point);
    if ground > WATER_LEVEL && point.y - ground < EMBER_HEIGHT {
        burn::ignite(commands, Vec3::new(point.x, ground, point.z));
    }
}
