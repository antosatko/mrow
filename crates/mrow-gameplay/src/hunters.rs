//! What hunts the player away from the places raiders hold: a tank that keeps
//! to the woods (`hunters/tank.rs`) with a tankette that spots for it
//! (`hunters/spotter.rs`) and lays smoke that its reflector
//! (`hunters/reflector.rs`) sees through, both driven by `hunters/drive.rs` on the tracks of
//! `hunters/tracks.rs`, and a helicopter that the transmitter calls
//! (`hunters/heli.rs`). This file owns when the tank comes, how a gun is laid,
//! and what they pay.

mod chase;
mod drive;
mod heli;
mod reflector;
mod smoke;
mod spotter;
mod tank;
mod tracks;

use std::f32::consts::{PI, TAU};

use avian3d::prelude::*;
use bevy::{gltf::GltfAssetLabel, prelude::*, world_serialization::WorldAssetRoot};
use mrow_core::state::AppState;

use crate::{
    GameplaySet,
    audio::{Drone, Movement, Sfx, SoundCue},
    enemies::EnemyOrders,
    layers::GameLayer,
    mode::{GameMode, with_enemies},
    notifications::GameNotice,
    race::{RaceEntry, RaceKind},
    shops::Scrap,
    weapons::{Armory, ShotRng, Upgrade},
};

pub(crate) use smoke::{Smoke, hides};

/// One of them, and whether it is after the player now, which the music
/// follows (`enemies/ambush.rs`).
#[derive(Component)]
pub(crate) struct Hunter {
    pub fighting: bool,
    /// It is on the player's side.
    pub friend: bool,
    /// Its own music.
    pub music: Movement,
}

impl Hunter {
    /// Whether it is a helicopter.
    pub(crate) fn flies(&self) -> bool {
        self.music == Movement::Heli
    }
}

/// What a helicopter called over the transmitter comes as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Caller {
    Boss,
    Friend,
    /// Unarmed, to light what a race wants lit (`Search`).
    Search,
    /// The same, one of the others there (`Search::others`).
    Escort(u8),
}

/// Where the tank of a race is.
#[derive(Resource, Debug, Default)]
pub(crate) struct Stalker(pub Option<Vec3>);

/// How many helicopters search beside the one with the light to follow.
pub(crate) const ESCORTS: usize = 4;

/// Where the searching helicopters shine, and how those places move.
#[derive(Resource, Debug, Default)]
pub(crate) struct Search {
    pub lit: Option<(Vec3, Vec3)>,
    pub others: [Option<(Vec3, Vec3)>; ESCORTS],
}

/// Whether the race under way has a tank in it.
fn tank_races(mode: Res<GameMode>, entry: Res<RaceEntry>) -> bool {
    mode.is_race() && entry.0.kind == RaceKind::Tank
}

fn light_races(mode: Res<GameMode>, entry: Res<RaceEntry>) -> bool {
    mode.is_race() && entry.0.kind == RaceKind::Spotlight
}

/// The model of a hunter, a child of its body.
#[derive(Component)]
struct Look;

/// Seconds until the tank may come again; not counted while one is here.
#[derive(Resource)]
struct Prowl {
    tank: f32,
}

impl Default for Prowl {
    fn default() -> Self {
        Self { tank: tank::FIRST }
    }
}

pub(crate) struct HuntersPlugin;

impl Plugin for HuntersPlugin {
    fn build(&self, app: &mut App) {
        let running = |time: Res<Time<Physics>>| !time.is_paused();
        app.init_resource::<Prowl>()
            .init_resource::<Search>()
            .init_resource::<Stalker>()
            .add_systems(
                Update,
                (
                    (tank::arrive, tank::think, tank::shoot, tank::hurt),
                    (tank::burn, tracks::lay, smoke::billow),
                    (reflector::mount, reflector::shine),
                )
                    .chain()
                    .in_set(GameplaySet::Simulation)
                    .run_if(running)
                    .run_if(tank_races)
                    .run_if(in_state(AppState::InGame)),
            )
            .add_systems(
                Update,
                (heli::arrive, heli::mark, heli::think, heli::turn)
                    .chain()
                    .in_set(GameplaySet::Simulation)
                    .run_if(running)
                    .run_if(light_races)
                    .run_if(in_state(AppState::InGame)),
            )
            .add_systems(OnEnter(AppState::InGame), |mut prowl: ResMut<Prowl>| {
                *prowl = Prowl::default();
            })
            .add_systems(
                Update,
                (
                    (tank::arrive, tank::think, tank::shoot, tank::hurt),
                    (spotter::arrive, spotter::think, spotter::shoot),
                    (spotter::cover, spotter::hurt, spotter::burn),
                    (tank::burn, tracks::lay, smoke::billow),
                    (reflector::mount, reflector::shine),
                    (heli::arrive, heli::mark, heli::think),
                    (heli::shoot, heli::hurt),
                    heli::turn,
                )
                    .chain()
                    .in_set(GameplaySet::Simulation)
                    .run_if(|time: Res<Time<Physics>>| !time.is_paused())
                    .run_if(with_enemies)
                    .run_if(in_state(AppState::InGame)),
            )
            .add_systems(
                FixedUpdate,
                ((drive::drive, drive::place).chain(), heli::fly)
                    .run_if(in_state(AppState::InGame)),
            );
    }
}

/// Counts down to the next visit, or takes up the console's order for one.
fn due(wait: &mut f32, ordered: &mut bool, orders: bool, dt: f32) -> bool {
    if std::mem::take(ordered) {
        return true;
    }
    if orders {
        *wait -= dt;
    }
    *wait <= 0.0
}

/// What every hunter's body is made of: weapons find it as they do raiders'
/// cars, and the player's car runs into it.
fn body(
    music: Movement,
    at: Vec3,
    rotation: Quat,
    shapes: Vec<(Vec3, Quat, Collider)>,
) -> impl Bundle {
    (
        Hunter {
            fighting: false,
            friend: false,
            music,
        },
        Transform::from_translation(at).with_rotation(rotation),
        Visibility::default(),
        RigidBody::Kinematic,
        Collider::compound(shapes),
        CollisionLayers::new(GameLayer::Prop, [GameLayer::Car, GameLayer::Debris]),
        TransformInterpolation,
        DespawnOnExit::<AppState>(AppState::InGame),
    )
}

fn model(server: &AssetServer, path: &'static str) -> impl Bundle {
    let scene = GltfAssetLabel::Scene(0).from_asset(path);
    (
        Look,
        WorldAssetRoot(server.load(scene)),
        Transform::default(),
    )
}

/// A loop heard from the hunter it is put on as a child.
fn drone(sfx: Sfx, reach: f32) -> Drone {
    Drone {
        sfx,
        reach,
        speed: 1.0,
        level: 1.0,
    }
}

/// `angle` as the turn that gets there the short way.
pub(crate) fn short(angle: f32) -> f32 {
    (angle + PI).rem_euclid(TAU) - PI
}

/// The turn about the upright axis that faces along `way`.
fn heading(way: Vec3) -> f32 {
    (-way.x).atan2(-way.z)
}

/// A gun on a mount: where both point now, in the frame they stand on.
#[derive(Clone, Copy, Debug, Default)]
struct Aim {
    turn: f32,
    tilt: f32,
}

impl Aim {
    /// Moves toward pointing along `way`, and says how far it is off.
    fn follow(&mut self, way: Vec3, tilts: (f32, f32), step: f32) -> f32 {
        let turn = short(heading(way) - self.turn);
        let wanted = way.y.atan2(way.xz().length()).clamp(tilts.0, tilts.1);
        let tilt = wanted - self.tilt;
        self.turn = short(self.turn + turn.clamp(-step, step));
        self.tilt += tilt.clamp(-step, step);
        turn.abs().max(tilt.abs())
    }
}

/// Whether nothing solid but trees is between two points.
fn in_sight(spatial: &SpatialQuery, from: Vec3, to: Vec3) -> bool {
    let Ok((way, length)) = Dir3::new_and_length(to - from) else {
        return true;
    };
    let filter = SpatialQueryFilter::from_mask(GameLayer::Ground);
    spatial.cast_ray(from, way, length, true, &filter).is_none()
}

/// The same towards `quarry`, whose own hull, solid ground to a ray, does not
/// hide it.
fn sees(
    spatial: &SpatialQuery,
    bodies: &Query<&ColliderOf>,
    (from, to): (Vec3, Vec3),
    quarry: Option<Entity>,
) -> bool {
    let Ok((way, length)) = Dir3::new_and_length(to - from) else {
        return true;
    };
    let filter = SpatialQueryFilter::from_mask(GameLayer::Ground);
    (spatial.cast_ray(from, way, length, true, &filter)).is_none_or(|hit| {
        let body = bodies.get(hit.entity).map_or(hit.entity, |of| of.body);
        quarry == Some(body)
    })
}

/// What a hit on armour sounds like.
fn clang(cues: &mut MessageWriter<SoundCue>, at: Vec3, amount: f32) {
    let gain = (0.3 + amount * 0.02).min(0.9);
    cues.write(SoundCue::at(Sfx::HitMetal, at).gain(gain));
}

/// What a dead hunter leaves: scrap and an upgrade.
#[derive(bevy::ecs::system::SystemParam)]
struct Spoils<'w> {
    armory: ResMut<'w, Armory>,
    scrap: ResMut<'w, Scrap>,
    notices: MessageWriter<'w, GameNotice>,
}

impl Spoils<'_> {
    fn pay(&mut self, scrap: u32, rng: &mut ShotRng, cues: &mut MessageWriter<SoundCue>) {
        self.salvage(scrap, cues);
        self.find(rng);
    }

    /// Scrap alone, for a small one.
    fn salvage(&mut self, scrap: u32, cues: &mut MessageWriter<SoundCue>) {
        self.scrap.0 += scrap;
        self.notices.write(GameNotice::Salvaged { scrap });
        cues.write(SoundCue::flat(Sfx::Kill));
    }

    fn find(&mut self, rng: &mut ShotRng) {
        let found = Upgrade::drawn((rng.next() * 1.0e6) as u32);
        self.armory.stash.push(found);
        self.notices.write(GameNotice::Found(found));
    }
}

/// Whether the tank comes by itself.
fn roused(orders: &EnemyOrders) -> bool {
    !orders.stay_away
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bevy finds queries that conflict only once a system starts.
    #[test]
    fn queries_do_not_conflict() {
        fn check<M>(system: impl IntoSystem<(), (), M>) {
            IntoSystem::into_system(system).initialize(&mut World::new());
        }
        check(tank::arrive);
        check(tank::think);
        check(drive::drive);
        check(drive::place);
        check(spotter::arrive);
        check(spotter::think);
        check(spotter::shoot);
        check(spotter::cover);
        check(spotter::hurt);
        check(spotter::burn);
        check(smoke::billow);
        check(reflector::mount);
        check(reflector::shine);
        check(tank::shoot);
        check(tank::hurt);
        check(tank::burn);
        check(tracks::lay);
        check(heli::arrive);
        check(heli::mark);
        check(heli::think);
        check(heli::fly);
        check(heli::turn);
        check(heli::shoot);
        check(heli::hurt);
    }
}
