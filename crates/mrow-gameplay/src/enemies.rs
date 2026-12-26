//! Enemy cars: raiders who hold places of interest (`enemies/guards.rs`),
//! hunt the player near them (`enemies/drive.rs`, `enemies/route.rs`) in any
//! of the vehicle models, or attack a town (`enemies/siege.rs`), and fire one of the player's own turret models,
//! nerfed (`weapons::EnemyArmament`), through their `EnemyGunner`
//! (`enemies/gunner.rs`). The longer a drive lasts, the more upgrades each
//! new enemy's gun has fitted. A wrecked enemy pays `Scrap` and now and then
//! leaves one of them to the `Armory`. Player weapons hit enemies through
//! `weapons::Targets`, which sends `EnemyDamage`.

mod ambush;
mod drive;
pub(crate) use drive::knock_props;
mod guards;
mod gunner;
mod named;
pub(crate) use named::Fallen;
mod route;
mod siege;
pub use siege::{Front, Siege};

use avian3d::prelude::*;
use bevy::prelude::*;

use crate::{
    GameplaySet,
    audio::{Sfx, SoundCue},
    bosses::{Plated, PlatedDamage},
    camera::CameraShake,
    car::{AiCar, Car, CarMake, spawn_ai_car},
    hunters::Caller,
    layers::GameLayer,
    mode::with_enemies,
    notifications::GameNotice,
    particles::{self, Burst as _, Particles},
    places::StationClock,
    terrain::{Terrain, TerrainChunks, WATER_LEVEL},
    utilities::{Utility, UtilitySlots},
    vehicle::VehicleModel,
    weapons::{
        Armory, EnemyArmament, EnemyGunner, MountedTurret, TurretKind, Upgrade, hostile_build,
    },
};
use mrow_core::state::AppState;

/// Seconds of driving per threat level; each level is one more upgrade on
/// every new enemy's gun.
const THREAT_STEP: f32 = 60.0;
/// Most upgrades one enemy's gun carries.
const MAX_UPGRADES: usize = 8;
/// The most a scout's carries.
const SCOUT_THREAT: usize = 1;
/// How far from the player the console's enemies arrive, and past which any
/// enemy is taken away.
const SPAWN_DISTANCE: f32 = 90.0;
const LOST_DISTANCE: f32 = 340.0;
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
const BOUNTY: f32 = 6.0;
const BOUNTY_PER_UPGRADE: f32 = 1.0;
const LUCKY_BOUNTY: f32 = 1.5;
/// Scrap for the last raider of a place, on top.
const CLEARED_BOUNTY: u32 = 25;
/// Seconds a wreck tumbles before it is removed.
const WRECK_LIFETIME: f32 = 6.0;

/// An enemy car still in the fight: an `AiCar` its driver
/// (`enemies/drive.rs`) steers. Weapons read it through `Targets`.
#[derive(Component, Debug)]
pub(crate) struct Enemy {
    pub health: f32,
    /// Where it belongs; the console's have no such place and always hunt.
    home: Option<Home>,
    mood: Mood,
    /// Whether it sees the player, and seconds until it looks again.
    sees: bool,
    look: f32,
    /// Shot at since its mood was last thought over.
    hurt: bool,
    route: route::Route,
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

impl Enemy {
    /// Whether it is after the player.
    pub(crate) fn hunting(&self) -> bool {
        self.mood == Mood::Hunting
    }
}

/// The place a guard belongs to and where it stands there.
#[derive(Clone, Copy, Debug)]
struct Home {
    post: IVec2,
    at: Vec3,
    /// It attacks the place rather than guards it.
    siege: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mood {
    /// Standing at its place.
    Watching,
    Hunting,
    /// On the way back to its place.
    Returning,
}

/// Weapon damage to an enemy, sent by `weapons::Targets`.
#[derive(Message, Clone, Copy, Debug)]
pub(crate) struct EnemyDamage {
    pub enemy: Entity,
    pub amount: f32,
    pub push: Vec3,
}

/// What the developer console and the transmitter ask of the enemies, carried
/// out once the drive runs again.
#[derive(Resource, Debug, Default)]
pub(crate) struct EnemyOrders {
    /// Enemies to send now, that hunt the player anywhere.
    pub spawn: usize,
    /// Do every enemy at most this much damage.
    pub kill: Option<f32>,
    /// Attack the town the player is in.
    pub siege: bool,
    /// The same, but light and poorly armed.
    pub scouts: usize,
    /// Send a helicopter, as this.
    pub called: Option<Caller>,
    /// Send a tank (`hunters.rs`).
    pub tank: bool,
    /// No place gets any more guards, and no hunter comes by itself.
    pub stay_away: bool,
}

/// A wrecked enemy tumbling to a stop.
#[derive(Component, Debug)]
pub(crate) struct EnemyWreck {
    remaining: f32,
}

/// How long the drive has lasted, which decides how well enemies are armed.
#[derive(Resource, Debug, Default)]
pub(crate) struct Danger {
    elapsed: f32,
}

impl Danger {
    pub(crate) fn threat(&self) -> usize {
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
        crate::random::xorshift(&mut self.0)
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
        app.init_resource::<Danger>()
            .init_resource::<guards::Posts>()
            .init_resource::<EnemyRng>()
            .init_resource::<EnemyOrders>()
            .init_resource::<Siege>()
            .add_message::<EnemyDamage>()
            .add_message::<Fallen>()
            .add_systems(
                OnEnter(AppState::InGame),
                |mut danger: ResMut<Danger>,
                 mut posts: ResMut<guards::Posts>,
                 mut orders: ResMut<EnemyOrders>,
                 mut siege: ResMut<Siege>| {
                    *siege = Siege::default();
                    *danger = Danger::default();
                    *posts = guards::Posts::default();
                    *orders = EnemyOrders::default();
                },
            )
            .add_systems(
                Update,
                (
                    (
                        guards::post_guards,
                        siege::lay_siege,
                        send_ordered_enemies,
                        (named::send, named::paint),
                        guards::rouse,
                    )
                        .chain(),
                    drive::drive_enemies,
                    drive::right_enemies,
                    knock_props::<With<AiCar>>,
                    gunner::aim_enemies,
                    wreck_ordered_enemies,
                    damage_enemies,
                    named::fall,
                    expire_wrecks,
                    ambush::play_music,
                )
                    .chain()
                    .in_set(GameplaySet::Simulation)
                    .run_if(running)
                    .run_if(with_enemies)
                    .run_if(in_state(AppState::InGame)),
            );
    }
}

/// Where a `model` can be placed at `at`: on dry land whose terrain
/// collider is already loaded, with its body centre at rest height above the
/// highest ground under it.
fn room_for(
    terrain: &Terrain,
    chunks: &TerrainChunks,
    model: VehicleModel,
    at: Vec2,
) -> Option<Vec3> {
    let half = model.spec().body_half_size;
    let corners = [
        Vec2::new(-half.x, -half.z),
        Vec2::new(half.x, -half.z),
        Vec2::new(-half.x, half.z),
        Vec2::new(half.x, half.z),
        Vec2::ZERO,
    ];
    if !chunks.ready_around(at.extend(0.0).xzy(), 0) {
        return None;
    }
    let heights = corners.map(|corner| terrain.height.height(at.x + corner.x, at.y + corner.y));
    let low = heights.iter().copied().fold(f32::MAX, f32::min);
    let high = heights.iter().copied().fold(f32::MIN, f32::max);
    // Dry and not too steep.
    (low > WATER_LEVEL + 0.5 && high - low < 1.2).then_some(Vec3::new(
        at.x,
        high + SPAWN_CLEARANCE,
        at.y,
    ))
}

/// An enemy to be: its car, where it stands, and where it belongs.
struct Raider {
    model: VehicleModel,
    at: Vec3,
    yaw: f32,
    home: Option<Home>,
}

/// How much of the usual health each model has.
fn toughness(model: VehicleModel) -> f32 {
    match model {
        VehicleModel::Hatchback => 0.8,
        VehicleModel::Rally => 1.0,
        VehicleModel::Truck => 1.7,
        VehicleModel::Buggy => 0.6,
    }
}

fn spawn_raider(
    commands: &mut Commands,
    rng: &mut EnemyRng,
    threat: usize,
    raider: Raider,
) -> Entity {
    let Raider {
        model,
        at,
        yaw,
        home,
    } = raider;
    let kind = rng.pick(&TurretKind::ALL);
    let build = hostile_build(kind, threat.min(MAX_UPGRADES), || {
        // Those found in one place only are not theirs to have.
        Upgrade::drawn((rng.next() * 1.0e6) as u32)
    });
    let upgrades: Vec<Upgrade> = build
        .walk()
        .iter()
        .filter_map(|socket| socket.node.fitted.as_ref().map(|fitted| fitted.upgrade))
        .collect();
    let armour = 1.0 + HEALTH_PER_UPGRADE * upgrades.len() as f32;
    let enemy = Enemy {
        health: BASE_HEALTH * toughness(model) * armour,
        home,
        mood: match home {
            // On its way to where it will stand.
            Some(home) if home.siege => Mood::Returning,
            Some(_) => Mood::Watching,
            None => Mood::Hunting,
        },
        sees: false,
        look: rng.next() * 0.3,
        hurt: false,
        route: route::Route::staggered(rng.next()),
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
    let body = spawn_ai_car(commands, CarMake::stock(model), at, yaw, layers);
    commands.entity(body).insert((
        Name::new("Enemy car"),
        enemy,
        EnemyGunner::default(),
        EnemyArmament(MountedTurret { kind, build }),
    ));
    body
}

/// Sends the enemies asked for, one a frame, from round the
/// player.
fn send_ordered_enemies(
    mut commands: Commands,
    danger: Res<Danger>,
    mut orders: ResMut<EnemyOrders>,
    mut rng: ResMut<EnemyRng>,
    terrain: Res<Terrain>,
    chunks: Res<TerrainChunks>,
    cars: Query<&Transform, With<Car>>,
) {
    let Ok(car) = cars.single() else {
        return;
    };
    let light = orders.scouts > 0;
    if orders.spawn == 0 && !light {
        return;
    }
    let (model, threat) = if light {
        (VehicleModel::Hatchback, danger.threat().min(SCOUT_THREAT))
    } else {
        (rng.pick(&VehicleModel::ALL), danger.threat())
    };
    // With no good spot, it tries again next frame.
    let start = (0..12).find_map(|_| {
        let angle = rng.next() * std::f32::consts::TAU;
        let at = car.translation.xz() + Vec2::from_angle(angle) * SPAWN_DISTANCE;
        room_for(&terrain, &chunks, model, at).filter(|_| !terrain.height.on_site(at, 4.0))
    });
    let Some(at) = start else {
        return;
    };
    if light {
        orders.scouts -= 1;
    } else {
        orders.spawn -= 1;
    }
    let to_car = car.translation - at;
    let raider = Raider {
        model,
        at,
        yaw: (-to_car.x).atan2(-to_car.z),
        home: None,
    };
    spawn_raider(&mut commands, &mut rng, threat, raider);
}

/// Wrecks every enemy, a boss too, when the console asks for it.
fn wreck_ordered_enemies(
    mut orders: ResMut<EnemyOrders>,
    enemies: Query<(Entity, &Enemy)>,
    plated: Query<(Entity, &Plated), Without<StationClock>>,
    mut damage: MessageWriter<EnemyDamage>,
    mut plated_damage: MessageWriter<PlatedDamage>,
) {
    let Some(most) = orders.kill.take() else {
        return;
    };
    damage.write_batch(enemies.iter().map(|(enemy, state)| EnemyDamage {
        enemy,
        amount: state.health.min(most),
        push: Vec3::ZERO,
    }));
    plated_damage.write_batch(plated.iter().map(|(body, hull)| PlatedDamage {
        body,
        part: body,
        amount: hull.health.min(most),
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
    mut ledger: guards::Ledger,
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
        enemy.hurt = true;
        velocity.0 += hit.push * 0.05;
        if enemy.health > 0.0 {
            continue;
        }
        if !enemy.upgrades.is_empty() && rng.next() < chance {
            let upgrade = rng.pick(&enemy.upgrades);
            armory.stash.push(upgrade);
            ledger.notices.write(GameNotice::Found(upgrade));
        }
        let bounty = BOUNTY + BOUNTY_PER_UPGRADE * enemy.upgrades.len() as f32;
        ledger.scrap.0 += (bounty * share) as u32;
        if let Some(home) = &enemy.home {
            ledger.fallen(home);
        }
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
