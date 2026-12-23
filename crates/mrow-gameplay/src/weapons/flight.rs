//! Rounds in flight. Each frame a round falls, curves toward the crosshair
//! if guided, sheds what its Trail sockets give it (embers, bomblets, static
//! zaps), and ray-casts its path against the ground and standing props. It
//! passes through props while it can pierce and bounces off the ground
//! while it can, running its Hit steps each time; where it finally stops it
//! runs them once more, and shells burst and run their Blast steps.

use avian3d::prelude::*;
use bevy::prelude::*;

use super::{
    burn,
    effects::{self, Surface, WeaponAssets},
    fx,
    impact::{self, Strike},
    mortar,
    projectile::{self, Round, RoundLook, ShotRng, Targets, place},
    thunder,
};
use crate::{camera::CameraShake, enemies::Enemy, layers::GameLayer, terrain::WATER_LEVEL};

const GRAVITY: f32 = 9.81;
/// How fast guided rounds turn, in radians per second.
const GUIDE_TURN: f32 = 3.0;
/// Seconds between trail drops and zaps.
const TRAIL_EVERY: f32 = 0.15;
/// Most bomblets one round drops.
pub(super) const MAX_DROPPED: u8 = 4;
/// Share of a round's damage a bomblet does.
const BOMBLET_DAMAGE: f32 = 0.5;
/// How far a static field reaches from the round, and the share of the
/// round's damage it zaps for.
const STATIC_REACH: f32 = 4.5;
const STATIC_DAMAGE: f32 = 0.3;
/// Airburst shells burst this high over the ground, with a wider blast.
const AIRBURST_HEIGHT: f32 = 6.0;
const AIRBURST_SCALE: f32 = 1.6;
/// Speed a bouncing round keeps.
const BOUNCE_KEEP: f32 = 0.65;
/// A proximity fuse goes off this close to a prop, or this close above the
/// ground, once the shell is clear of the barrel.
const FUSE_REACH: f32 = 4.0;
const FUSE_GROUND: f32 = 1.5;
const FUSE_ARMED: f32 = 0.15;
/// How far ahead a proximity fuse looks for an enemy the shell is about to
/// hit head on: it holds off, since a direct hit is better than a near one.
const FUSE_HOLD: f32 = 40.0;
/// How far a falling seeker shell looks for something to home in on, and
/// how fast it turns.
const SEEKER_REACH: f32 = 40.0;
const SEEKER_TURN: f32 = 9.0;
/// Fires a napalm burst spreads around itself.
const NAPALM_FIRES: usize = 10;
/// Shells a Cluster warhead splits into, how fast they fan out sideways,
/// how far around a tracked enemy they come down, and the share of damage and blast each keeps.
pub(super) const SPLIT_SHELLS: usize = 6;
const SPLIT_FAN: f32 = 7.0;
const SPLIT_SCATTER: f32 = 10.0;
const SPLIT_KEEP: f32 = 0.6;
/// Reach of a Quake shell's shockwave, the share of damage it does, and how
/// hard it throws.
const QUAKE_RADIUS: f32 = 16.0;
const QUAKE_DAMAGE: f32 = 0.4;
const QUAKE_THROW: f32 = 30.0;

#[allow(clippy::too_many_arguments)]
pub(super) fn fly_rounds(
    mut commands: Commands,
    time: Res<Time>,
    assets: Res<WeaponAssets>,
    mut rng: ResMut<ShotRng>,
    mut shake: ResMut<CameraShake>,
    mut targets: Targets,
    enemies: Query<(&Transform, &LinearVelocity), (With<Enemy>, Without<Round>)>,
    mut rounds: Query<(Entity, &mut Round, &mut Transform), Without<super::hostile::Hostile>>,
) {
    let dt = time.delta_secs();
    let filter = SpatialQueryFilter::from_mask([GameLayer::Ground, GameLayer::Prop]);
    for (entity, mut round, mut transform) in &mut rounds {
        round.age += dt;
        round.velocity.y -= GRAVITY * round.gravity * dt;
        let start = transform.translation;
        // A Cluster warhead splits once the shell starts to fall.
        if let Some(carried) = &round.effects.split
            && round.velocity.y < 0.0
        {
            commands.entity(entity).despawn();
            fx::pop(&mut commands, &assets, &mut rng, start, 2.5);
            for _ in 0..SPLIT_SHELLS {
                let mut shell = round.clone().carrying(carried);
                shell.velocity += rng.jitter() * Vec3::new(2.0, 0.0, 2.0) * SPLIT_FAN;
                if let Some(track) = &mut shell.track {
                    track.offset += rng.jitter() * Vec3::new(1.0, 0.0, 1.0) * SPLIT_SCATTER;
                }
                shell.damage *= SPLIT_KEEP;
                shell.blast *= SPLIT_KEEP;
                projectile::launch(&mut commands, &assets, shell, start);
            }
            continue;
        }
        // Shells fired at a locked enemy follow it; other falling seeker
        // shells pick the nearest prop below to home in on.
        mortar::track(&mut round, start, &enemies, GRAVITY, dt);
        if round.track.is_some() {
            // Its course is set.
        } else if round.effects.seeker && round.velocity.y < 0.0 {
            if let Some((_, _, base)) = targets.nearest_prop(start, SEEKER_REACH) {
                round.target = Some(base + Vec3::Y);
            }
            steer(&mut round, start, SEEKER_TURN, dt);
        } else if round.effects.guided {
            steer(&mut round, start, GUIDE_TURN, dt);
        }
        let travel = round.velocity * dt;
        let end = start + travel;
        shed_trail(
            &mut commands,
            &mut targets,
            &assets,
            &mut rng,
            &mut round,
            start,
            end,
            dt,
        );

        // Airburst shells go off above the ground on the way down; a
        // proximity fuse goes off near anything.
        if let Some(radius) = fuse(&targets, &round, start, end) {
            commands.entity(entity).despawn();
            burst(
                &mut commands,
                &mut targets,
                &assets,
                &mut rng,
                &mut shake,
                &round,
                end,
                Vec3::Y,
                radius,
            );
            continue;
        }

        let hit = Dir3::new(travel).ok().and_then(|direction| {
            targets
                .spatial
                .cast_ray(start, direction, travel.length(), true, &filter)
                .map(|hit| (start + direction * hit.distance, hit))
        });
        let stop = match hit {
            Some((point, hit)) => {
                let strike = Strike {
                    point,
                    normal: hit.normal,
                    damage: round.damage,
                    knockback: round.knockback,
                };
                match targets.prop(hit.entity) {
                    Some((root, kind)) => {
                        let push =
                            round.velocity.normalize_or_zero() * round.knockback + Vec3::Y * 1.5;
                        let wrecks = round.effects.wrecks && targets.enemy(root).is_some();
                        let damage = if wrecks { f32::INFINITY } else { round.damage };
                        targets.damage(&mut commands, root, hit.entity, damage, push, true);
                        if round.pierce > 0 && round.blast <= 0.0 {
                            round.pierce -= 1;
                            let surface = Surface::from(kind);
                            run_hit(
                                &mut commands,
                                &mut targets,
                                &assets,
                                &mut rng,
                                &mut shake,
                                &round,
                                strike,
                                surface,
                            );
                            let through = point + round.velocity.normalize_or_zero() * 0.8;
                            *transform = place(&round, through);
                            continue;
                        }
                        Some((point, hit.normal, Surface::from(kind)))
                    }
                    None if round.bounces > 0 => {
                        round.bounces -= 1;
                        let normal = hit.normal;
                        run_hit(
                            &mut commands,
                            &mut targets,
                            &assets,
                            &mut rng,
                            &mut shake,
                            &round,
                            strike,
                            Surface::Ground,
                        );
                        let velocity = round.velocity;
                        round.velocity =
                            (velocity - 2.0 * velocity.dot(normal) * normal) * BOUNCE_KEEP;
                        *transform = place(&round, point + normal * 0.15);
                        continue;
                    }
                    None => Some((point, hit.normal, targets.ground(hit.entity))),
                }
            }
            None if end.y < WATER_LEVEL => Some((end, Vec3::Y, Surface::Water)),
            None if round.age >= round.lifetime => {
                // Spent: tracers burn out, shells still burst in the air.
                if round.blast <= 0.0 {
                    commands.entity(entity).despawn();
                    continue;
                }
                Some((end, Vec3::Y, Surface::Air))
            }
            None => None,
        };
        let Some((point, normal, surface)) = stop else {
            *transform = place(&round, end);
            continue;
        };
        commands.entity(entity).despawn();
        // Water swallows what the round carries; a spent shell bursts in
        // the air without touching anything.
        if !matches!(surface, Surface::Water | Surface::Air) {
            let strike = Strike {
                point,
                normal,
                damage: round.damage,
                knockback: round.knockback,
            };
            impact::strike(
                &mut commands,
                &mut targets,
                &assets,
                &mut rng,
                &mut shake,
                strike,
                &round.effects.hit,
            );
        }
        if round.blast > 0.0 {
            let radius = round.blast;
            burst(
                &mut commands,
                &mut targets,
                &assets,
                &mut rng,
                &mut shake,
                &round,
                point,
                normal,
                radius,
            );
        } else {
            let size = (round.damage / 6.0).sqrt() * round.effects.size;
            effects::impact(
                &mut commands,
                &assets,
                &mut rng,
                point,
                normal,
                surface,
                size,
            );
        }
    }
}

/// The blast radius a shell's fuse bursts it with at `end`, if a fuse
/// goes off.
fn fuse(targets: &Targets, round: &Round, start: Vec3, end: Vec3) -> Option<f32> {
    if round.blast <= 0.0 {
        return None;
    }
    let ground = targets.terrain.height.floor(end);
    if round.effects.airburst && round.velocity.y < 0.0 && end.y - ground < AIRBURST_HEIGHT {
        return Some(round.blast * AIRBURST_SCALE);
    }
    let near = round.effects.proximity
        && round.age > FUSE_ARMED
        && (end.y - ground < FUSE_GROUND || targets.nearest_prop(end, FUSE_REACH).is_some())
        && !Dir3::new(round.velocity)
            .is_ok_and(|ahead| targets.enemy_ahead(start, ahead, FUSE_HOLD));
    near.then_some(round.blast)
}

/// Turns a guided round toward its target, keeping its speed. Once it has
/// flown past the target it flies on straight.
fn steer(round: &mut Round, position: Vec3, rate: f32, dt: f32) {
    let Some(target) = round.target else {
        return;
    };
    let speed = round.velocity.length();
    let heading = round.velocity.normalize_or_zero();
    let wanted = (target - position).normalize_or_zero();
    if heading.dot(wanted) < 0.0 || position.distance(target) < 2.0 {
        round.target = None;
        return;
    }
    let angle = heading.angle_between(wanted);
    if angle < 1e-4 {
        return;
    }
    let turn = (rate * dt / angle).min(1.0);
    round.velocity = heading.slerp(wanted, turn).normalize_or(heading) * speed;
}

/// Runs a round's Hit steps where it passes through or bounces off
/// something, with a small impact.
#[allow(clippy::too_many_arguments)]
fn run_hit(
    commands: &mut Commands,
    targets: &mut Targets,
    assets: &WeaponAssets,
    rng: &mut ShotRng,
    shake: &mut CameraShake,
    round: &Round,
    strike: Strike,
    surface: Surface,
) {
    let size = (round.damage / 6.0).sqrt() * round.effects.size;
    effects::impact(
        commands,
        assets,
        rng,
        strike.point,
        strike.normal,
        surface,
        size,
    );
    impact::strike(
        commands,
        targets,
        assets,
        rng,
        shake,
        strike,
        &round.effects.hit,
    );
}

/// A shell's own blast `radius` wide at `point`, and its Blast steps.
#[allow(clippy::too_many_arguments)]
fn burst(
    commands: &mut Commands,
    targets: &mut Targets,
    assets: &WeaponAssets,
    rng: &mut ShotRng,
    shake: &mut CameraShake,
    round: &Round,
    point: Vec3,
    normal: Vec3,
    radius: f32,
) {
    targets.blast(commands, point, radius, round.damage, round.knockback);
    if round.effects.kindle > 0.0 {
        commands.write_message(burn::Kindle {
            point,
            radius,
            chance: round.effects.kindle,
        });
    }
    // A Quake shell throws everything far around.
    if round.effects.quake {
        targets.blast(
            commands,
            point,
            QUAKE_RADIUS,
            round.damage * QUAKE_DAMAGE,
            round.knockback + QUAKE_THROW,
        );
        fx::ring(commands, assets, point, QUAKE_RADIUS);
        shake.add(0.4);
    }
    // Rolling thunder rolls on from the burst.
    if round.effects.thunder && round.look != RoundLook::Bomblet {
        let effects = &round.effects;
        thunder::start(
            commands,
            point,
            round.velocity,
            round.damage,
            radius,
            round.knockback,
            effects,
        );
    }
    // Napalm spreads fires around the burst.
    if round.effects.napalm {
        burn::ignite(commands, point);
        for index in 0..NAPALM_FIRES {
            let angle =
                (index as f32 + rng.next() * 0.5) / NAPALM_FIRES as f32 * std::f32::consts::TAU;
            let spot = point.xz() + Vec2::from_angle(angle) * radius * (0.5 + 0.4 * rng.next());
            let ground = targets.terrain.height.floor(spot.extend(point.y).xzy());
            burn::ignite(commands, Vec3::new(spot.x, ground, spot.y));
        }
    }
    if round.look == RoundLook::Bomblet {
        fx::pop(commands, assets, rng, point, radius);
        shake.add(0.02);
    } else {
        effects::explosion(commands, assets, rng, point, normal, radius);
        shake.add((radius * 0.06).min(0.45));
    }
    let strike = Strike {
        point,
        normal,
        damage: round.damage,
        knockback: round.knockback,
    };
    impact::strike(
        commands,
        targets,
        assets,
        rng,
        shake,
        strike,
        &round.effects.blast,
    );
}

/// What a round leaves along its flight from `from` to `to` this frame.
#[allow(clippy::too_many_arguments)]
fn shed_trail(
    commands: &mut Commands,
    targets: &mut Targets,
    assets: &WeaponAssets,
    rng: &mut ShotRng,
    round: &mut Round,
    from: Vec3,
    to: Vec3,
    dt: f32,
) {
    // Mortar shells streak down trailing fire and smoke.
    if round.look == RoundLook::MortarShell && round.velocity.y < 0.0 {
        fx::shell_trail(commands, assets, rng, from, to);
    }
    if round.effects.embers > 0.0 {
        impact::shed_embers(
            commands,
            targets,
            assets,
            rng,
            from,
            to,
            round.effects.embers,
        );
    }
    round.trail -= dt;
    if round.trail > 0.0 {
        return;
    }
    round.trail = TRAIL_EVERY;
    if let Some(bomblets) = &round.effects.bomblets
        && round.dropped < MAX_DROPPED
    {
        round.dropped += 1;
        let velocity = round.velocity * 0.15 + rng.jitter() * 4.0;
        let bomb = Round::bomblet(
            velocity,
            round.damage * BOMBLET_DAMAGE,
            bomblets.radius,
            &bomblets.carried,
        );
        projectile::launch(commands, assets, bomb, to);
    }
    if round.effects.static_field
        && let Some((root, collider, point)) = targets.nearest_prop(to, STATIC_REACH)
    {
        let push = Vec3::Y * 2.0;
        targets.damage(
            commands,
            root,
            collider,
            round.damage * STATIC_DAMAGE,
            push,
            true,
        );
        fx::arc(commands, assets, rng, to, point);
    }
}

/// Most rounds in flight at once. Past it the oldest are dropped, so a
/// build that multiplies its rounds stays playable.
const MAX_ROUNDS: usize = 700;

pub(super) fn cull_rounds(mut commands: Commands, rounds: Query<(Entity, &Round)>) {
    let count = rounds.iter().len();
    if count <= MAX_ROUNDS {
        return;
    }
    let mut ages: Vec<(Entity, f32)> = rounds
        .iter()
        .map(|(entity, round)| (entity, round.age))
        .collect();
    // Only the oldest need finding, not the whole order.
    let excess = count - MAX_ROUNDS;
    ages.select_nth_unstable_by(excess - 1, |a, b| b.1.total_cmp(&a.1));
    for (entity, _) in ages.into_iter().take(excess) {
        commands.entity(entity).despawn();
    }
}
