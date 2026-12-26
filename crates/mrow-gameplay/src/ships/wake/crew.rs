//! What each wreck is like, and what it does about it. The monitor is their
//! captain: slow, and when she loses the player she sails to where she can
//! see behind the rock they hide by. One gunboat is loyal and keeps between
//! her and the player; the other is reckless, runs at the shore, and leaves
//! mines the sea carries in. They mourn: when one goes down the guns fall
//! silent and the others toll their bells, and none is quite as it was.

use bevy::{gltf::GltfAssetLabel, prelude::*, world_serialization::WorldAssetRoot};
use mrow_core::state::AppState;

use super::{
    Fight, Role, Stage, Woken,
    hunt::{Eyes, Hunt},
    voyage::{Course, half},
    waters::Waters,
};
use crate::{
    audio::{Sfx, SoundCue},
    car::Car,
    reefs::{Coasts, ReefSurf},
    terrain::{Terrain, WATER_LEVEL},
    weapons::{HostileMine, ShotRng},
};

/// Their speeds (m/s): the captain's as she hunts and on her last run, a
/// gunboat's, and one's that runs at the shore.
const PACE: (f32, f32) = (5.0, 4.2);
const BOAT: (f32, f32) = (6.5, 11.0);
/// Seconds without a trace of the player until the captain looks for a better
/// place, and the least between two of those.
const LOST: f32 = 13.0;
const MOVES: f32 = 24.0;
/// How near the player she would like to be: at first, and in the fog or
/// with no one left to guard her (m).
const NEAR: (f32, f32) = (190.0, 125.0);
/// How far ahead of her the loyal one keeps.
const GUARD: f32 = 46.0;
/// Seconds between runs at the shore, in the open and in the fog, how long
/// one lasts at most, and how near the player it comes.
const RUNS: (f32, f32) = (30.0, 22.0);
const RUN: f32 = 20.0;
const CLOSE: f32 = 42.0;
/// Seconds between a ship's strokes of the bell in the fog, and at which
/// they toll for one of their own.
const TOLLS: f32 = 9.5;
const KNELL: [f32; 3] = [2.6, 5.2, 7.8];
/// The mines adrift: most at once, their speed (m/s), and how long they last.
const MINES: usize = 4;
const DRIFT: f32 = 2.4;
const ADRIFT: f32 = 75.0;

impl Role {
    pub(super) fn bell(self) -> Sfx {
        match self {
            Self::Captain => Sfx::BellDeep,
            Self::Loyal => Sfx::BellHigh,
            Self::Reckless => Sfx::BellCracked,
        }
    }
}

/// When a ship next takes orders and tolls, and what it is about.
#[derive(Component, Default)]
pub(super) struct Orders {
    next: f32,
    toll: f32,
    /// Seconds a run at the shore has left.
    run: f32,
    home: Vec2,
}

impl Orders {
    pub(super) fn from(home: Vec2, turn: u32) -> Self {
        Self {
            next: 6.0 + 9.0 * turn as f32,
            toll: 3.0 * turn as f32,
            run: 0.0,
            home,
        }
    }
}

/// A mine on its way in with the sea.
#[derive(Component)]
pub(super) struct Adrift(f32);

/// Tells the ships where to go.
#[allow(clippy::too_many_arguments)]
pub(super) fn command(
    time: Res<Time>,
    fight: Res<Fight>,
    hunt: Res<Hunt>,
    waters: Res<Waters>,
    terrain: Res<Terrain>,
    coasts: Res<Coasts>,
    eyes: Eyes,
    mines: Query<(), With<Adrift>>,
    mut ships: Query<(&Woken, &mut Course, &mut Orders)>,
    server: Res<AssetServer>,
    mut commands: Commands,
) {
    if !fight.stage.fighting() || fight.mourning > 0.0 {
        return;
    }
    let Some(tower) = fight.coast.and_then(|coast| coasts.light(coast)) else {
        return;
    };
    let dt = time.delta_secs();
    let known = hunt.known;
    let alive = |role: Role| {
        (ships.iter())
            .find(|(ship, ..)| ship.role == role && ship.sunk.is_none())
            .map(|(_, course, _)| course.at)
    };
    let (captain, loyal, reckless) = (
        alive(Role::Captain),
        alive(Role::Loyal),
        alive(Role::Reckless),
    );
    let fog = fight.stage == Stage::Fog;
    let mut busy = mines.iter().count();
    for (ship, mut course, mut orders) in &mut ships {
        if ship.sunk.is_some() {
            continue;
        }
        orders.next -= dt;
        let from = course.at;
        let room = half(ship.role) * 0.55 + 7.0;
        if fight.stage == Stage::LastRun {
            // Home, all who are left, the captain ahead.
            if orders.next > 0.0 && fight.clock > dt * 2.0 {
                continue;
            }
            orders.next = 12.0;
            let lead = captain.unwrap_or(from);
            let goal = waters.best(&terrain, from, room, |spot| {
                let beside = ship.role == Role::Captain || spot.distance(lead) > 38.0;
                let nearer = spot.distance(tower.xz());
                (beside && nearer < from.distance(tower.xz())).then_some(nearer)
            });
            if goal.is_some() {
                let pace = if ship.role == Role::Captain {
                    PACE.1
                } else {
                    BOAT.0
                };
                course.goal = goal.map(|goal| (goal, pace));
            }
            continue;
        }
        match ship.role {
            Role::Captain => {
                let bare = loyal.is_none();
                if hunt.chasing || hunt.cold < LOST && !(fog && orders.next < -MOVES) {
                    continue;
                }
                if orders.next > 0.0 {
                    continue;
                }
                orders.next = MOVES;
                let like = if fog || bare { NEAR.1 } else { NEAR.0 };
                let spot = waters.best(&terrain, from, room, |spot| {
                    let far = spot.distance(known.xz());
                    let moved = spot.distance(from);
                    if far < 70.0 || moved < 25.0 {
                        return None;
                    }
                    let at = spot.extend(WATER_LEVEL + 5.4).xzy();
                    let hidden = !eyes.clear(known + Vec3::Y * 1.6, at);
                    let blind = if hidden { 400.0 } else { 0.0 };
                    Some(blind + (far - like).abs() + 0.35 * moved)
                });
                course.goal = spot.map(|spot| (spot, PACE.0));
            }
            // Without the reckless one the loyal one takes its place, and
            // leaves the captain's side.
            Role::Loyal if reckless.is_some() => {
                let Some(captain) = captain.filter(|_| orders.next <= 0.0) else {
                    continue;
                };
                orders.next = 7.0;
                let way = (known.xz() - captain).normalize_or_zero();
                let post = captain + way * GUARD;
                if post.distance(from) > 16.0 {
                    let spot = waters.best(&terrain, from, room, |spot| {
                        let off = spot.distance(post);
                        (off < 45.0 && spot.distance(captain) > 38.0).then_some(off)
                    });
                    course.goal = spot.map(|spot| (spot, BOAT.0));
                }
            }
            Role::Loyal | Role::Reckless => {
                if orders.run > 0.0 {
                    orders.run -= dt;
                    let there = course.goal.is_none();
                    if there || orders.run <= 0.0 {
                        orders.run = 0.0;
                        orders.next = if fog { RUNS.1 } else { RUNS.0 };
                        if there && busy < MINES {
                            busy += 1;
                            lay_mine(&mut commands, &server, from);
                        }
                    }
                } else if orders.next <= 0.0 {
                    orders.run = RUN;
                    orders.next = RUNS.0;
                    let spot = waters.best(&terrain, from, room, |spot| {
                        let far = spot.distance(known.xz());
                        (far > CLOSE).then_some(far)
                    });
                    course.goal = spot.map(|spot| (spot, BOAT.1));
                } else if course.goal.is_none()
                    && orders.next < RUNS.1 - 6.0
                    && from.distance(orders.home) > 40.0
                {
                    // Back out, to come again from somewhere else.
                    let home = orders.home;
                    let turn = (time.elapsed_secs_wrapped() * 0.21).sin() * 45.0;
                    let spot = waters.best(&terrain, from, room, |spot| {
                        Some((spot.distance(home) - turn.abs()).abs())
                    });
                    course.goal = spot.map(|spot| (spot, BOAT.0));
                }
            }
        }
    }
}

fn lay_mine(commands: &mut Commands, server: &AssetServer, at: Vec2) {
    let scene = GltfAssetLabel::Scene(0).from_asset("ships/mine.glb");
    commands.spawn((
        Name::new("Mine adrift"),
        Adrift(0.0),
        HostileMine::default(),
        WorldAssetRoot(server.load(scene)),
        Transform::from_translation(at.extend(WATER_LEVEL - 0.4).xzy()),
        Visibility::default(),
        DespawnOnExit::<AppState>(AppState::InGame),
    ));
}

/// The sea carries the mines in, toward whoever is on the shore.
pub(super) fn drift(
    time: Res<Time>,
    terrain: Res<Terrain>,
    surf: Res<ReefSurf>,
    cars: Query<&Transform, (With<Car>, Without<Adrift>)>,
    mut mines: Query<(Entity, &mut Adrift, &mut Transform)>,
    mut commands: Commands,
) {
    let Ok(car) = cars.single() else {
        return;
    };
    let dt = time.delta_secs();
    for (entity, mut mine, mut place) in &mut mines {
        mine.0 += dt;
        if mine.0 > ADRIFT {
            commands.entity(entity).despawn();
            continue;
        }
        let at = place.translation.xz();
        let way = (car.translation.xz() - at).normalize_or_zero();
        let next = at + way * DRIFT * dt;
        let ahead = at + way * 1.5;
        let floats = terrain.height.height(ahead.x, ahead.y) < WATER_LEVEL - 0.5;
        let at = if floats { next } else { at };
        place.translation = at.extend(WATER_LEVEL - 0.4 + surf.lift(at)).xzy();
        place.rotation = Quat::from_rotation_y(mine.0 * 0.2)
            * Quat::from_rotation_x(0.14 * (mine.0 * 1.4).sin());
    }
}

/// Their bells: in the fog, where little else tells where they are, and for
/// the dead.
pub(super) fn toll(
    time: Res<Time>,
    fight: Res<Fight>,
    mut ships: Query<(&Woken, &Course, &mut Orders)>,
    mut rng: ResMut<ShotRng>,
    mut cues: MessageWriter<SoundCue>,
) {
    let dt = time.delta_secs();
    let mourned = super::MOURNING - fight.mourning;
    for (ship, course, mut orders) in &mut ships {
        if ship.sunk.is_some() {
            continue;
        }
        let at = course.at.extend(WATER_LEVEL + 4.0).xzy();
        if fight.mourning > 0.0 {
            // Not quite together.
            let mourned = mourned - 0.35 * ship.turn as f32;
            if KNELL
                .iter()
                .any(|stroke| (mourned - dt..mourned).contains(stroke))
            {
                cues.write(SoundCue::at(ship.role.bell(), at));
            }
            orders.toll = TOLLS;
        } else if matches!(fight.stage, Stage::Fog | Stage::LastRun) {
            orders.toll -= dt;
            if orders.toll <= 0.0 {
                orders.toll = TOLLS * (0.85 + 0.3 * rng.next());
                cues.write(SoundCue::at(ship.role.bell(), at).gain(0.8));
            }
        }
    }
}
