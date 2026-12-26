//! Rounds (what they carry, how they look, launching them), what weapons can
//! hit (`Targets`: damage, blasts, props nearby), and the railgun's beam,
//! which is instant and passes through every prop on its line. Props that
//! take enough damage topple (`terrain::topple`) and fly off with the
//! weapon's knockback; every prop a shot hits sends a `WeaponHit`. Rounds
//! fly in `weapons/flight.rs`.

use std::sync::Arc;

use avian3d::prelude::*;
use bevy::{ecs::system::SystemParam, prelude::*};

use super::{
    TurretSpec, WeaponHit,
    effects::{self, Surface, WeaponAssets},
    impact::{self, Strike},
    mortar::Track,
    payload::RoundEffects,
};
use crate::{
    bosses::{BlastArmour, Plated, PlatedDamage},
    camera::CameraShake,
    enemies::{Enemy, EnemyDamage},
    layers::GameLayer,
    ships::ShipPart,
    terrain::{PropKind, PropWear, StandingProp, Terrain, prop_toughness, topple},
};
use mrow_core::state::AppState;

/// A small random source for spread and effects, so shots differ without a
/// dependency.
#[derive(Resource, Debug)]
pub(crate) struct ShotRng(u32);

impl Default for ShotRng {
    fn default() -> Self {
        Self(0x9E37_79B9)
    }
}

impl ShotRng {
    /// Uniform in `0..1`.
    pub fn next(&mut self) -> f32 {
        crate::random::xorshift(&mut self.0)
    }

    /// A random vector in the unit cube centred on zero.
    pub fn jitter(&mut self) -> Vec3 {
        Vec3::new(self.next(), self.next(), self.next()) - 0.5
    }

    /// `direction` turned by up to `degrees` in a random direction, denser
    /// toward the centre.
    pub fn spread(&mut self, direction: Vec3, degrees: f32) -> Vec3 {
        if degrees <= 0.0 {
            return direction;
        }
        let side = direction.any_orthonormal_vector();
        let roll = Quat::from_axis_angle(direction, self.next() * std::f32::consts::TAU);
        let angle = (self.next() * self.next().sqrt() * degrees).to_radians();
        let tilt = Quat::from_axis_angle(roll * side, angle);
        (tilt * direction).normalize_or(direction)
    }
}

/// How a round looks in flight.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum RoundLook {
    /// A streak of light; every few rounds a bright one.
    Tracer {
        bright: bool,
    },
    /// A glowing tank shell.
    Shell,
    Pellet,
    /// A dark finned bomb, slow enough to follow.
    MortarShell,
    /// A small dark bomb from a Cluster or Bomblets upgrade.
    Bomblet,
}

/// A round in flight. Fields are read by `weapons/flight.rs`.
#[derive(Component, Clone, Debug)]
pub(super) struct Round {
    pub velocity: Vec3,
    pub damage: f32,
    pub gravity: f32,
    pub lifetime: f32,
    pub blast: f32,
    pub knockback: f32,
    pub look: RoundLook,
    pub age: f32,
    pub effects: Arc<RoundEffects>,
    /// The crosshair point it was fired at, for guided rounds.
    pub target: Option<Vec3>,
    /// The enemy a mortar shell comes down on.
    pub track: Option<Track>,
    /// Props it can still pass through, and bounces it has left.
    pub pierce: u8,
    pub bounces: u8,
    /// Seconds until its trail drops or zaps something next.
    pub trail: f32,
    /// Bomblets it has dropped.
    pub dropped: u8,
}

impl Round {
    pub fn new(velocity: Vec3, damage: f32, gravity: f32, lifetime: f32) -> Self {
        Self {
            velocity,
            damage,
            gravity,
            lifetime,
            blast: 0.0,
            knockback: 6.0,
            look: RoundLook::Pellet,
            age: 0.0,
            effects: Arc::default(),
            target: None,
            track: None,
            pierce: 0,
            bounces: 0,
            trail: 0.1,
            dropped: 0,
        }
    }

    pub fn from_spec(spec: TurretSpec, direction: Vec3) -> Self {
        Self {
            blast: spec.blast,
            knockback: spec.knockback,
            ..Self::new(
                direction * spec.muzzle_speed,
                spec.damage,
                spec.gravity,
                spec.lifetime,
            )
        }
    }

    /// A shrapnel fragment flying along `velocity`.
    pub fn fragment(velocity: Vec3, damage: f32, effects: &Arc<RoundEffects>) -> Self {
        Self::new(velocity, damage, 1.0, 0.5).carrying(effects)
    }

    /// A bomblet thrown along `velocity` that bursts `radius` wide where it
    /// lands.
    pub fn bomblet(velocity: Vec3, damage: f32, radius: f32, effects: &Arc<RoundEffects>) -> Self {
        Self {
            blast: radius,
            knockback: 8.0,
            ..Self::new(velocity, damage, 1.0, 6.0)
        }
        .looking(RoundLook::Bomblet)
        .carrying(effects)
    }

    /// The round carrying upgrade effects.
    pub fn carrying(self, effects: &Arc<RoundEffects>) -> Self {
        Self {
            pierce: effects.pierce,
            bounces: effects.bounces,
            effects: Arc::clone(effects),
            ..self
        }
    }

    /// The round fired at `target` (followed if it is guided).
    pub fn aimed_at(self, target: Option<Vec3>) -> Self {
        Self { target, ..self }
    }

    pub fn looking(self, look: RoundLook) -> Self {
        Self { look, ..self }
    }

    /// The round at `speed` instead of the muzzle speed.
    pub fn at_speed(self, speed: f32) -> Self {
        Self {
            velocity: self.velocity.normalize_or(Vec3::NEG_Z) * speed,
            ..self
        }
    }
}

/// Thickness and length of a round that is a streak; none for those with a
/// shape of their own.
fn streak(look: RoundLook, speed: f32) -> Option<(f32, f32)> {
    Some(match look {
        // Stretched by speed, like a streak in a long exposure.
        RoundLook::Tracer { bright: true } => (0.06, (speed * 0.008).clamp(0.5, 4.0)),
        RoundLook::Tracer { bright: false } => (0.035, (speed * 0.005).clamp(0.3, 2.5)),
        RoundLook::Shell => (0.14, 1.6),
        RoundLook::Pellet => (0.035, 0.6),
        RoundLook::MortarShell | RoundLook::Bomblet => return None,
    })
}

/// Where and how a round sits at `position`.
pub(super) fn place(round: &Round, position: Vec3) -> Transform {
    let scale = streak(round.look, round.velocity.length())
        .map_or(Vec3::ONE, |(thickness, length)| {
            Vec3::new(thickness, thickness, length * 0.5)
        });
    Transform::from_translation(position)
        .looking_to(round.velocity.normalize_or(Vec3::NEG_Z), Vec3::Y)
        .with_scale(scale * round.effects.size)
}

pub(super) fn launch(
    commands: &mut Commands,
    assets: &WeaponAssets,
    round: Round,
    origin: Vec3,
) -> Entity {
    let streak = |material: &Handle<StandardMaterial>| (assets.sphere.clone(), material.clone());
    let (mesh, material) = match round.look {
        RoundLook::Tracer { bright: true } => streak(&assets.tracer_bright),
        RoundLook::Tracer { bright: false } => streak(&assets.tracer),
        RoundLook::Shell => streak(&assets.shell_glow),
        RoundLook::Pellet => streak(&assets.pellet),
        RoundLook::MortarShell => assets.mortar_shell.clone(),
        RoundLook::Bomblet => assets.bomblet.clone(),
    };
    commands
        .spawn((
            Name::new("Round"),
            place(&round, origin),
            round,
            Mesh3d(mesh),
            MeshMaterial3d(material),
            DespawnOnExit::<AppState>(AppState::InGame),
        ))
        .id()
}

/// What weapons can hit: ray and shape casts, the standing props and enemy
/// drones, and the `WeaponHit` messages hits send. Drones sit on the prop
/// layer and count as props here (with stone's impact effects); damage to
/// them goes out as `EnemyDamage`.
#[derive(SystemParam)]
pub(super) struct Targets<'w, 's> {
    pub spatial: SpatialQuery<'w, 's>,
    pub terrain: Res<'w, Terrain>,
    colliders: Query<'w, 's, &'static ColliderOf>,
    pub props: Query<
        'w,
        's,
        (
            &'static StandingProp,
            &'static GlobalTransform,
            Option<&'static PropWear>,
        ),
    >,
    ships: Query<'w, 's, (), With<ShipPart>>,
    enemies: Query<'w, 's, (&'static Enemy, &'static GlobalTransform)>,
    hits: MessageWriter<'w, WeaponHit>,
    enemy_damage: MessageWriter<'w, EnemyDamage>,
    plated: Query<'w, 's, (&'static Plated, &'static GlobalTransform)>,
    blast_armour: Query<'w, 's, &'static BlastArmour>,
    plated_damage: MessageWriter<'w, PlatedDamage>,
}

impl Targets<'_, '_> {
    /// The standing prop or drone a collider belongs to, if any.
    pub fn prop(&self, collider: Entity) -> Option<(Entity, PropKind)> {
        let body = self.colliders.get(collider).map_or(collider, |of| of.body);
        if let Ok((prop, _, _)) = self.props.get(body) {
            return Some((body, prop.kind));
        }
        (self.enemies.contains(body) || self.plated.contains(body))
            .then_some((body, PropKind::Rock))
    }

    /// What shots throw up from something that is no prop.
    pub fn ground(&self, collider: Entity) -> Surface {
        if self.ships.contains(collider) {
            Surface::Stone
        } else {
            Surface::Ground
        }
    }

    /// Where an enemy is, if `root` is one.
    pub fn enemy(&self, root: Entity) -> Option<Vec3> {
        self.enemies
            .get(root)
            .ok()
            .map(|(_, global)| global.translation())
    }

    /// Whether an enemy is the first thing on the way along `direction`.
    pub fn enemy_ahead(&self, from: Vec3, direction: Dir3, length: f32) -> bool {
        let filter = SpatialQueryFilter::from_mask([GameLayer::Ground, GameLayer::Prop]);
        self.spatial
            .cast_ray(from, direction, length, true, &filter)
            .and_then(|hit| self.prop(hit.entity))
            .is_some_and(|(root, _)| self.enemy(root).is_some())
    }

    /// Where a prop stands, or a drone flies.
    fn base(&self, root: Entity) -> Option<Vec3> {
        self.props
            .get(root)
            .map(|(_, global, _)| global.translation())
            .ok()
            .or_else(|| self.enemy(root))
            .or_else(|| Some(self.plated.get(root).ok()?.1.translation()))
    }

    /// Standing props (root, collider, base) within `radius` of `point`,
    /// nearest first.
    pub fn props_near(&self, point: Vec3, radius: f32) -> Vec<(Entity, Entity, Vec3)> {
        let mut near = self.props_within(point, radius);
        near.sort_by(|a, b| {
            a.2.distance_squared(point)
                .total_cmp(&b.2.distance_squared(point))
        });
        near
    }

    /// The standing prop nearest `point` within `radius`.
    pub fn nearest_prop(&self, point: Vec3, radius: f32) -> Option<(Entity, Entity, Vec3)> {
        (self.props_within(point, radius).into_iter()).min_by(|a, b| {
            a.2.distance_squared(point)
                .total_cmp(&b.2.distance_squared(point))
        })
    }

    /// Standing props (root, collider, base) within `radius` of `point`.
    fn props_within(&self, point: Vec3, radius: f32) -> Vec<(Entity, Entity, Vec3)> {
        let filter = SpatialQueryFilter::from_mask(GameLayer::Prop);
        let hits = self.spatial.shape_intersections(
            &Collider::sphere(radius),
            point,
            Quat::IDENTITY,
            &filter,
        );
        let mut near: Vec<(Entity, Entity, Vec3)> = Vec::new();
        for collider in hits {
            let Some((root, _)) = self.prop(collider) else {
                continue;
            };
            if near.iter().any(|(seen, _, _)| *seen == root) {
                continue;
            }
            if let Some(base) = self.base(root) {
                near.push((root, collider, base));
            }
        }
        near
    }

    /// Adds damage to a prop, toppling it to fly along `push` once it is
    /// past its toughness. `report` sends a `WeaponHit` for the crosshair.
    pub fn damage(
        &mut self,
        commands: &mut Commands,
        root: Entity,
        collider: Entity,
        damage: f32,
        push: Vec3,
        report: bool,
    ) {
        if let Ok((enemy, _)) = self.enemies.get(root) {
            self.enemy_damage.write(EnemyDamage {
                enemy: root,
                amount: damage,
                push,
            });
            if report {
                self.hits.write(WeaponHit {
                    toppled: damage >= enemy.health,
                });
            }
            return;
        }
        if let Ok((plated, _)) = self.plated.get(root) {
            self.plated_damage.write(PlatedDamage {
                body: root,
                part: collider,
                amount: damage,
            });
            if report {
                self.hits.write(WeaponHit {
                    toppled: damage >= plated.health,
                });
            }
            return;
        }
        let Ok((prop, global, wear)) = self.props.get(root) else {
            return;
        };
        let total = wear.map_or(0.0, |wear| wear.0) + damage;
        let toppled = total >= prop_toughness(*prop);
        if toppled {
            topple(commands, root, collider, global, *prop, push);
        } else {
            commands.entity(root).insert(PropWear(total));
        }
        if report {
            self.hits.write(WeaponHit { toppled });
        }
    }

    /// Damages every prop within `radius` of `point`, more toward the centre,
    /// and throws them outward.
    pub fn blast(
        &mut self,
        commands: &mut Commands,
        point: Vec3,
        radius: f32,
        damage: f32,
        knockback: f32,
    ) {
        let filter = SpatialQueryFilter::from_mask(GameLayer::Prop);
        let hits = self.spatial.shape_intersections(
            &Collider::sphere(radius),
            point,
            Quat::IDENTITY,
            &filter,
        );
        let mut struck = Vec::new();
        for collider in hits {
            let Some((root, _)) = self.prop(collider) else {
                continue;
            };
            // A big hull takes a burst once, however many parts it has.
            let plated = self.plated.contains(root);
            if plated {
                if struck.contains(&root) {
                    continue;
                }
                struck.push(root);
            }
            let base = if plated { Some(point) } else { self.base(root) };
            let Some(base) = base else {
                continue;
            };
            let offset = base - point;
            let falloff = 1.0 - (offset.length() / (radius + 1.0)).min(1.0);
            let push = (offset.normalize_or(Vec3::Y) + Vec3::Y * 0.7) * knockback * (0.5 + falloff);
            let through = self.blast_armour.get(root).map_or(1.0, |armour| armour.0);
            self.damage(
                commands,
                root,
                collider,
                damage * (0.4 + falloff) * through,
                push,
                true,
            );
        }
    }
}

/// An instant railgun beam to fire.
#[derive(Clone, Copy)]
pub(super) struct Beam<'a> {
    pub origin: Vec3,
    pub direction: Vec3,
    pub spec: TurretSpec,
    /// Share of a full shot.
    pub power: f32,
    /// What it carries: hit steps at every prop and the end, blast steps at
    /// the burst, embers along its line.
    pub carried: &'a RoundEffects,
    /// How far from its centre line it strikes, in metres.
    pub width: f32,
    /// Whether it bursts where it meets the ground.
    pub bursts: bool,
}

/// Where a beam ended, and the first prop it struck, if any.
pub(super) struct BeamEnd {
    pub end: Vec3,
    pub first: Option<Vec3>,
}

/// Most props one beam strikes.
const BEAM_HITS: u32 = 96;

/// Fires an instant beam: it damages every prop within its width, stops at the
/// ground, and bursts there.
pub(super) fn fire_beam(
    commands: &mut Commands,
    targets: &mut Targets,
    assets: &WeaponAssets,
    rng: &mut ShotRng,
    shake: &mut CameraShake,
    beam: Beam,
) -> BeamEnd {
    let Beam {
        origin,
        spec,
        power,
        carried,
        ..
    } = beam;
    let Ok(direction) = Dir3::new(beam.direction) else {
        return BeamEnd {
            end: origin,
            first: None,
        };
    };
    let range = super::firing::BEAM_RANGE;
    let props = SpatialQueryFilter::from_mask(GameLayer::Prop);
    let ground = SpatialQueryFilter::from_mask(GameLayer::Ground);
    let ground_hit = targets
        .spatial
        .cast_ray(origin, direction, range, true, &ground);
    let length = ground_hit.map_or(range, |hit| hit.distance);
    let push = direction.as_vec3() * spec.knockback * power.min(1.0) + Vec3::Y * 2.0;
    let hits = targets.spatial.shape_hits(
        &Collider::sphere(beam.width),
        origin,
        Quat::IDENTITY,
        direction,
        BEAM_HITS,
        &ShapeCastConfig::from_max_distance(length),
        &props,
    );
    let damage = spec.damage * power;
    let mut first: Option<(f32, Vec3)> = None;
    for hit in hits {
        if let Some((root, kind)) = targets.prop(hit.entity) {
            let point = origin + direction * hit.distance;
            if first.is_none_or(|(distance, _)| hit.distance < distance) {
                first = Some((hit.distance, point));
            }
            targets.damage(commands, root, hit.entity, damage, push, true);
            if !beam.bursts {
                continue;
            }
            effects::impact(
                commands,
                assets,
                rng,
                point,
                -direction.as_vec3(),
                Surface::from(kind),
                2.0,
            );
            let strike = Strike {
                point,
                normal: -direction.as_vec3(),
                damage,
                knockback: spec.knockback,
            };
            impact::strike(commands, targets, assets, rng, shake, strike, &carried.hit);
        }
    }
    let end = origin + direction * length;
    if carried.embers > 0.0 {
        impact::shed_embers(commands, targets, rng, origin, end, carried.embers);
    }
    if let Some(hit) = ground_hit
        && beam.bursts
    {
        let radius = spec.blast * power;
        targets.blast(
            commands,
            end,
            radius,
            spec.damage * 0.4 * power,
            spec.knockback,
        );
        effects::explosion(commands, assets, rng, end, hit.normal, radius.max(1.0));
        let strike = Strike {
            point: end,
            normal: hit.normal,
            damage,
            knockback: spec.knockback,
        };
        impact::strike(commands, targets, assets, rng, shake, strike, &carried.hit);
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
    BeamEnd {
        end,
        first: first.map(|(_, point)| point),
    }
}
