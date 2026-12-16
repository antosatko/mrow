//! Fires that incendiary upgrades and cannon bursts (`Kindle`) start. A fire
//! burns on the ground, on a standing tree or on an enemy car: it catches
//! trees in reach, wears down what it is on, sometimes jumps to trees
//! nearby, and then dies out.
//! At most `MAX_FIRES` burn at once.

use avian3d::prelude::*;
use bevy::prelude::*;

use super::{
    effects::{self, WeaponAssets},
    fx,
    projectile::{ShotRng, Targets},
};
use crate::{layers::GameLayer, terrain::PropKind};
use mrow_core::state::AppState;

const MAX_FIRES: usize = 40;
/// Seconds a fire on the ground and a fire on a tree burn.
const GROUND_LIFE: f32 = 5.0;
const TREE_LIFE: f32 = 10.0;
/// Seconds between a fire's damage and spreading checks.
const TICK: f32 = 0.5;
/// Damage a fire does each tick to the tree it is on.
const TREE_BURN: f32 = 3.0;
/// Damage a fire does each tick to the enemy it is on.
const ENEMY_BURN: f32 = 4.0;
/// How far a fire on the ground reaches to catch trees, and how far a
/// burning tree can spread, in metres.
const GROUND_REACH: f32 = 2.5;
const SPREAD_REACH: f32 = 5.5;
/// Chance per tick that a burning tree sets one tree nearby alight.
const SPREAD_CHANCE: f32 = 0.15;

#[derive(Component, Debug)]
pub(super) struct Fire {
    life: f32,
    tick: f32,
    /// Seconds until the next flame and smoke puff.
    puff: f32,
    /// The tree or enemy it burns on (its root and collider), if any.
    host: Option<(Entity, Entity)>,
}

/// A burst that may set the trees and enemies in its radius on fire, each
/// with the same chance.
#[derive(Message, Clone, Copy, Debug)]
pub(super) struct Kindle {
    pub point: Vec3,
    pub radius: f32,
    pub chance: f32,
}

/// A tree or enemy that is on fire, so it is not lit twice.
#[derive(Component, Debug)]
pub(super) struct Burning;

/// Starts a fire on the ground at `point`.
pub(super) fn ignite(commands: &mut Commands, point: Vec3) {
    commands.spawn((
        Name::new("Fire"),
        Fire {
            life: GROUND_LIFE,
            tick: 0.0,
            puff: 0.0,
            host: None,
        },
        Transform::from_translation(point),
        DespawnOnExit::<AppState>(AppState::InGame),
    ));
}

/// Sets a tree or enemy on fire.
fn light(commands: &mut Commands, root: Entity, collider: Entity, base: Vec3) {
    commands.entity(root).try_insert(Burning);
    commands.spawn((
        Name::new("Fire"),
        Fire {
            life: TREE_LIFE,
            tick: TICK,
            puff: 0.0,
            host: Some((root, collider)),
        },
        Transform::from_translation(base),
        DespawnOnExit::<AppState>(AppState::InGame),
    ));
}

/// Standing trees, and enemies if asked for, (root, collider, base) within
/// `radius` of `point` that are not burning yet.
fn fuel_near(
    targets: &Targets,
    burning: &Query<(), With<Burning>>,
    point: Vec3,
    radius: f32,
    with_enemies: bool,
) -> Vec<(Entity, Entity, Vec3)> {
    let filter = SpatialQueryFilter::from_mask(GameLayer::Prop);
    let hits = targets.spatial.shape_intersections(
        &Collider::sphere(radius),
        point,
        Quat::IDENTITY,
        &filter,
    );
    let mut fuel = Vec::new();
    for collider in hits {
        let Some((root, kind)) = targets.prop(collider) else {
            continue;
        };
        if burning.contains(root) || fuel.iter().any(|(seen, _, _)| *seen == root) {
            continue;
        }
        if let Some(position) = targets.enemy(root) {
            if with_enemies {
                fuel.push((root, collider, position));
            }
        } else if !matches!(kind, PropKind::Rock | PropKind::Rail | PropKind::Potatoes)
            && let Ok((_, global, _)) = targets.props.get(root)
        {
            fuel.push((root, collider, global.translation()));
        }
    }
    fuel
}

#[allow(clippy::too_many_arguments)]
pub(super) fn burn_fires(
    mut commands: Commands,
    time: Res<Time>,
    assets: Res<WeaponAssets>,
    mut rng: ResMut<ShotRng>,
    mut targets: Targets,
    burning: Query<(), With<Burning>>,
    mut kindles: MessageReader<Kindle>,
    mut fires: Query<(Entity, &mut Fire, &mut Transform)>,
) {
    let dt = time.delta_secs();
    let mut count = fires.iter().count();
    // Too many fires: the ground fires go out first.
    if count > MAX_FIRES {
        let excess = count - MAX_FIRES;
        let ground: Vec<Entity> = fires
            .iter()
            .filter(|(_, fire, _)| fire.host.is_none())
            .map(|(entity, _, _)| entity)
            .take(excess)
            .collect();
        count -= ground.len();
        for entity in ground {
            commands.entity(entity).despawn();
        }
    }
    let mut lit: Vec<Entity> = Vec::new();
    for kindle in kindles.read() {
        for (root, collider, base) in
            fuel_near(&targets, &burning, kindle.point, kindle.radius, true)
        {
            if count >= MAX_FIRES || lit.contains(&root) || rng.next() >= kindle.chance {
                continue;
            }
            light(&mut commands, root, collider, base);
            lit.push(root);
            count += 1;
        }
    }
    for (entity, mut fire, mut transform) in &mut fires {
        fire.life -= dt;
        fire.tick -= dt;
        fire.puff -= dt;
        // A fire follows what it is on; once that falls or is wrecked, the
        // fire burns out where it was.
        let seat = fire.host.and_then(|(root, _)| {
            let prop = targets.props.get(root).ok().map(|(prop, global, _)| {
                let up = match prop.kind {
                    PropKind::Tree => prop.scale * 1.5,
                    _ => 0.8,
                };
                global.translation() + Vec3::Y * up
            });
            prop.or_else(|| targets.enemy(root).map(|position| position + Vec3::Y * 0.6))
        });
        if let Some(seat) = seat {
            transform.translation = seat;
        } else if let Some((root, _)) = fire.host.take() {
            commands.entity(root).try_remove::<Burning>();
            fire.life = fire.life.min(2.0);
        }
        if fire.life <= 0.0 {
            if let Some((root, _)) = fire.host {
                commands.entity(root).try_remove::<Burning>();
            }
            commands.entity(entity).despawn();
            continue;
        }
        let point = transform.translation;
        let strength = (fire.life / 2.0).min(1.0);
        if fire.puff <= 0.0 {
            fire.puff = 0.07;
            let size = if fire.host.is_some() { 1.6 } else { 1.0 } * strength;
            fx::flame(&mut commands, &assets, &mut rng, point, size);
        }
        if fire.tick > 0.0 {
            continue;
        }
        fire.tick = TICK;
        effects::smoke(
            &mut commands,
            &assets,
            point + Vec3::Y,
            Vec3::Y * 2.5 + rng.jitter(),
            1.4 * strength,
            2.5,
        );
        match fire.host {
            Some((root, collider)) => {
                let (damage, push) = if targets.enemy(root).is_some() {
                    (ENEMY_BURN, Vec3::ZERO)
                } else {
                    (TREE_BURN, Vec3::Y)
                };
                targets.damage(&mut commands, root, collider, damage, push, false);
                if count < MAX_FIRES && rng.next() < SPREAD_CHANCE {
                    let near = fuel_near(&targets, &burning, point, SPREAD_REACH, false);
                    if let Some((root, collider, base)) =
                        near.into_iter().find(|(root, _, _)| !lit.contains(root))
                    {
                        light(&mut commands, root, collider, base);
                        lit.push(root);
                        count += 1;
                    }
                }
            }
            None => {
                for (root, collider, base) in
                    fuel_near(&targets, &burning, point, GROUND_REACH, false)
                {
                    if count >= MAX_FIRES || lit.contains(&root) {
                        continue;
                    }
                    light(&mut commands, root, collider, base);
                    lit.push(root);
                    count += 1;
                }
            }
        }
    }
}
