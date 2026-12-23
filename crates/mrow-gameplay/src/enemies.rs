//! Enemy cars: they arrive every so often near the player, drive alongside
//! (`enemies/drive.rs`) and fire one of the player's own turret models,
//! nerfed (`weapons::EnemyArmament`), through their `EnemyGunner`
//! (`enemies/gunner.rs`). The longer a drive lasts, the more upgrades each
//! new enemy's gun has fitted. A wrecked enemy pays `Scrap` and now and then
//! leaves one of them to the `Armory`. Player weapons hit enemies through
//! `weapons::Targets`, which sends `EnemyDamage`.

mod drive;
pub(crate) use drive::knock_props;
mod gunner;

use avian3d::prelude::*;
use bevy::prelude::*;

use crate::{
    DriveRules, GameplaySet,
    audio::{Sfx, SoundCue},
    camera::CameraShake,
    car::{AiCar, Car, CarTuning, spawn_ai_car},
    layers::GameLayer,
    mode::with_enemies,
    notifications::GameNotice,
    particles::{self, Burst as _, Particles},
    shops::Scrap,
    terrain::{Terrain, TerrainChunks, WATER_LEVEL},
    utilities::{Utility, UtilitySlots},
    weapons::{
        Armory, EnemyArmament, EnemyGunner, MountedTurret, TurretKind, Upgrade, hostile_build,
    },
};
use mrow_core::state::AppState;

/// Seconds into a drive before the first enemy arrives.
const FIRST_SPAWN: f32 = 10.0;
/// Seconds between arrivals at the start, how much shorter each threat
/// level makes it, and the shortest it gets.
const SPAWN_INTERVAL: f32 = 14.0;
const SPAWN_INTERVAL_STEP: f32 = 1.5;
const SPAWN_INTERVAL_MIN: f32 = 5.0;
/// Enemies alive at once: this many, plus one per threat level, up to the
/// cap.
const ALIVE_BASE: usize = 3;
const ALIVE_CAP: usize = 8;
/// Seconds of driving per threat level; each level is one more upgrade on
/// every new enemy's gun.
const THREAT_STEP: f32 = 60.0;
/// Most upgrades one enemy's gun carries.
const MAX_UPGRADES: usize = 8;
/// How far from the player enemies arrive, and past which they give up.
const SPAWN_DISTANCE: f32 = 90.0;
const LOST_DISTANCE: f32 = 260.0;
/// Height of the body's centre above the highest ground under it when an
/// enemy is placed: the suspension at rest, so it lands without a bounce.
const SPAWN_CLEARANCE: f32 = 1.25;
/// Health of an enemy with no upgrades, and the share each upgrade adds.
const BASE_HEALTH: f32 = 120.0;
const HEALTH_PER_UPGRADE: f32 = 0.15;
/// Chance a wrecked enemy with upgrades leaves one behind, and with a lucky
/// cat on board.
const SALVAGE_CHANCE: f32 = 0.1;
const LUCKY_SALVAGE: f32 = 0.3;
/// Scrap a wreck pays, and what each upgrade on its gun adds; a lucky cat
/// multiplies it.
const BOUNTY: f32 = 10.0;
const BOUNTY_PER_UPGRADE: f32 = 2.0;
const LUCKY_BOUNTY: f32 = 1.5;
/// Seconds a wreck tumbles before it is removed.
const WRECK_LIFETIME: f32 = 6.0;

/// An enemy car still in the fight: an `AiCar` its driver
/// (`enemies/drive.rs`) steers. Weapons read it through `Targets`.
#[derive(Component, Debug)]
pub(crate) struct Enemy {
    pub health: f32,
    /// Which side of the player it rides on (+1 right, -1 left), and how
    /// far out.
    side: f32,
    gap: f32,
    /// Seconds spent stuck, left reversing out, and spent on its roof.
    stuck: f32,
    reversing: f32,
    flipped: f32,
    /// Its turret, and seconds into its trigger pattern.
    kind: TurretKind,
    trigger: f32,
    /// The upgrades fitted to its gun, for salvage.
    upgrades: Vec<Upgrade>,
}

/// Weapon damage to an enemy, sent by `weapons::Targets`.
#[derive(Message, Clone, Copy, Debug)]
pub(crate) struct EnemyDamage {
    pub enemy: Entity,
    pub amount: f32,
    pub push: Vec3,
}

/// What the developer console asks of the enemies, carried out once the
/// drive runs again.
#[derive(Resource, Debug, Default)]
pub(crate) struct EnemyOrders {
    /// Enemies to send now, whatever the timer and the cap say.
    pub spawn: usize,
    /// Wreck every enemy.
    pub kill: bool,
    /// No enemies arrive by themselves.
    pub stay_away: bool,
}

/// A wrecked enemy tumbling to a stop.
#[derive(Component, Debug)]
pub(crate) struct EnemyWreck {
    remaining: f32,
}

/// When the next enemy comes and how long the drive has lasted.
#[derive(Resource, Debug)]
struct EnemySpawner {
    elapsed: f32,
    next: f32,
}

impl Default for EnemySpawner {
    fn default() -> Self {
        Self {
            elapsed: 0.0,
            next: FIRST_SPAWN,
        }
    }
}

impl EnemySpawner {
    fn threat(&self) -> usize {
        (self.elapsed / THREAT_STEP) as usize
    }
}

/// A small random source for enemy placement and loadouts.
#[derive(Resource, Debug)]
struct EnemyRng(u32);

impl Default for EnemyRng {
    fn default() -> Self {
        Self(0x2545_F491)
    }
}

impl EnemyRng {
    /// Uniform in `0..1`.
    fn next(&mut self) -> f32 {
        // xorshift32
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        (x >> 8) as f32 / (1u32 << 24) as f32
    }

    /// Uniform in `-1..1`.
    fn signed(&mut self) -> f32 {
        self.next() * 2.0 - 1.0
    }

    /// One of `items`, uniformly.
    fn pick<T: Copy>(&mut self, items: &[T]) -> T {
        let index = (self.next() * items.len() as f32) as usize;
        items[index.min(items.len() - 1)]
    }
}

pub struct EnemiesPlugin;

impl Plugin for EnemiesPlugin {
    fn build(&self, app: &mut App) {
        let running = |time: Res<Time<Physics>>| !time.is_paused();
        app.init_resource::<EnemySpawner>()
            .init_resource::<EnemyRng>()
            .init_resource::<EnemyOrders>()
            .add_message::<EnemyDamage>()
            .add_systems(
                OnEnter(AppState::InGame),
                |mut spawner: ResMut<EnemySpawner>, mut orders: ResMut<EnemyOrders>| {
                    *spawner = EnemySpawner::default();
                    *orders = EnemyOrders::default();
                },
            )
            .add_systems(
                Update,
                (
                    spawn_enemies,
                    drive::drive_enemies,
                    drive::right_enemies,
                    knock_props::<With<AiCar>>,
                    gunner::aim_enemies,
                    wreck_ordered_enemies,
                    damage_enemies,
                    expire_wrecks,
                )
                    .chain()
                    .in_set(GameplaySet::Simulation)
                    .run_if(running)
                    .run_if(with_enemies)
                    .run_if(in_state(AppState::InGame)),
            );
    }
}

/// Where an enemy can be placed near `at`: on dry land whose terrain
/// collider is already loaded, with its body centre at rest height above the
/// highest ground under it.
fn spawn_point(
    terrain: &Terrain,
    chunks: &TerrainChunks,
    tuning: &CarTuning,
    at: Vec2,
) -> Option<Vec3> {
    let half = tuning.body_half_size;
    let corners = [
        Vec2::new(-half.x, -half.z),
        Vec2::new(half.x, -half.z),
        Vec2::new(-half.x, half.z),
        Vec2::new(half.x, half.z),
        Vec2::ZERO,
    ];
    let heights = corners.map(|corner| terrain.height.height(at.x + corner.x, at.y + corner.y));
    let low = heights.iter().copied().fold(f32::MAX, f32::min);
    let high = heights.iter().copied().fold(f32::MIN, f32::max);
    // Dry, not too steep, and on terrain that has its collider.
    if low < WATER_LEVEL + 0.5 || high - low > 1.2 || terrain.height.on_site(at, 4.0) {
        return None;
    }
    let point = Vec3::new(at.x, high + SPAWN_CLEARANCE, at.y);
    chunks.ready_around(point, 0).then_some(point)
}

#[allow(clippy::too_many_arguments)]
fn spawn_enemies(
    mut commands: Commands,
    time: Res<Time>,
    rules: Res<DriveRules>,
    mut spawner: ResMut<EnemySpawner>,
    mut orders: ResMut<EnemyOrders>,
    mut rng: ResMut<EnemyRng>,
    terrain: Res<Terrain>,
    chunks: Res<TerrainChunks>,
    tuning: Res<CarTuning>,
    cars: Query<&Transform, With<Car>>,
    enemies: Query<(), With<Enemy>>,
) {
    let Ok(car) = cars.single() else {
        return;
    };
    let ordered = orders.spawn > 0;
    if !orders.stay_away {
        spawner.elapsed += time.delta_secs() * rules.threat.pace();
    }
    if !ordered && (orders.stay_away || spawner.elapsed < spawner.next) {
        return;
    }
    let threat = spawner.threat();
    if !ordered && enemies.iter().count() >= (ALIVE_BASE + threat).min(ALIVE_CAP) {
        spawner.next = spawner.elapsed + 2.0;
        return;
    }
    // Try a few directions; with no good spot, try again shortly.
    let start = (0..12).find_map(|_| {
        let angle = rng.next() * std::f32::consts::TAU;
        let at = car.translation.xz() + Vec2::from_angle(angle) * SPAWN_DISTANCE;
        spawn_point(&terrain, &chunks, &tuning, at)
    });
    let Some(start) = start else {
        spawner.next = spawner.elapsed + 1.0;
        return;
    };
    let interval = (SPAWN_INTERVAL - threat as f32 * SPAWN_INTERVAL_STEP).max(SPAWN_INTERVAL_MIN);
    if ordered {
        orders.spawn -= 1;
    } else {
        spawner.next = spawner.elapsed + interval;
    }

    let kind = rng.pick(&TurretKind::ALL);
    let build = hostile_build(kind, threat.min(MAX_UPGRADES), || rng.pick(&Upgrade::ALL));
    let upgrades: Vec<Upgrade> = build
        .walk()
        .iter()
        .filter_map(|socket| socket.node.fitted.as_ref().map(|fitted| fitted.upgrade))
        .collect();
    let to_car = car.translation - start;
    let yaw = (-to_car.x).atan2(-to_car.z);
    let enemy = Enemy {
        health: BASE_HEALTH * (1.0 + HEALTH_PER_UPGRADE * upgrades.len() as f32),
        side: if rng.next() < 0.5 { -1.0 } else { 1.0 },
        gap: 9.0 + rng.next() * 9.0,
        stuck: 0.0,
        reversing: 0.0,
        flipped: 0.0,
        kind,
        trigger: rng.next() * 2.0,
        upgrades,
    };
    // On the prop layer so every weapon's casts find it; it collides with
    // the ground, the player, other enemies, and wrecks.
    let layers = CollisionLayers::new(
        GameLayer::Prop,
        [
            GameLayer::Ground,
            GameLayer::Car,
            GameLayer::Prop,
            GameLayer::Debris,
        ],
    );
    let body = spawn_ai_car(&mut commands, &tuning, start, yaw, layers);
    commands.entity(body).insert((
        Name::new("Enemy car"),
        enemy,
        EnemyGunner::default(),
        EnemyArmament(MountedTurret { kind, build }),
    ));
}

/// Wrecks every enemy when the console asks for it.
fn wreck_ordered_enemies(
    mut orders: ResMut<EnemyOrders>,
    enemies: Query<(Entity, &Enemy)>,
    mut damage: MessageWriter<EnemyDamage>,
) {
    if !orders.kill {
        return;
    }
    orders.kill = false;
    damage.write_batch(enemies.iter().map(|(enemy, state)| EnemyDamage {
        enemy,
        amount: state.health,
        push: Vec3::ZERO,
    }));
}

/// Takes weapon damage off enemies; one out of health is thrown into a
/// tumble, pays its bounty, and may leave one of its upgrades.
#[allow(clippy::too_many_arguments)]
fn damage_enemies(
    mut commands: Commands,
    mut damage: MessageReader<EnemyDamage>,
    mut enemies: Query<(&mut Enemy, &mut LinearVelocity, &Position)>,
    mut rng: ResMut<EnemyRng>,
    mut armory: ResMut<Armory>,
    mut shake: ResMut<CameraShake>,
    mut notices: MessageWriter<GameNotice>,
    mut scrap: ResMut<Scrap>,
    slots: Res<UtilitySlots>,
) {
    let (chance, share) = if slots.working(Utility::LuckyCat) {
        (LUCKY_SALVAGE, LUCKY_BOUNTY)
    } else {
        (SALVAGE_CHANCE, 1.0)
    };
    for hit in damage.read() {
        let Ok((mut enemy, mut velocity, position)) = enemies.get_mut(hit.enemy) else {
            continue;
        };
        if enemy.health <= 0.0 {
            continue;
        }
        enemy.health -= hit.amount;
        velocity.0 += hit.push * 0.05;
        if enemy.health > 0.0 {
            continue;
        }
        if !enemy.upgrades.is_empty() && rng.next() < chance {
            let upgrade = rng.pick(&enemy.upgrades);
            armory.stash.push(upgrade);
            notices.write(GameNotice::Found(upgrade));
        }
        let bounty = BOUNTY + BOUNTY_PER_UPGRADE * enemy.upgrades.len() as f32;
        scrap.0 += (bounty * share) as u32;
        shake.add(0.08);
        commands.write_message(SoundCue::at(Sfx::Explosion, position.0));
        let at = position.0;
        commands.burst(move |p| particles::explosion(p, at, Vec3::Y, 2.6));
        commands.write_message(SoundCue::flat(Sfx::Kill));
        // The wreck is thrown up and over and rolls on undriven.
        let spin = Vec3::new(rng.signed(), rng.signed(), rng.signed()) * 3.0;
        velocity.0 += hit.push * 0.2 + Vec3::Y * 6.0;
        commands
            .entity(hit.enemy)
            .remove::<(Enemy, AiCar, EnemyGunner)>()
            .insert((
                AngularVelocity(spin),
                EnemyWreck {
                    remaining: WRECK_LIFETIME,
                },
            ));
    }
}

fn expire_wrecks(
    mut commands: Commands,
    time: Res<Time>,
    mut particles: ResMut<Particles>,
    mut wrecks: Query<(Entity, &mut EnemyWreck, &Transform, &LinearVelocity)>,
) {
    let dt = time.delta_secs();
    for (entity, mut wreck, place, velocity) in &mut wrecks {
        wreck.remaining -= dt;
        if dt > 0.0 {
            let at = place.translation + Vec3::Y * 0.4;
            particles::failing_engine(&mut particles, at, velocity.0, 1.0, dt);
        }
        if wreck.remaining <= 0.0 {
            commands.entity(entity).despawn();
        }
    }
}
