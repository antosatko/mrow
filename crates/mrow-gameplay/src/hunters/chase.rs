//! How the tank of a race comes after the car (`RaceKind::Tank`): along the
//! course while it is far, and straight at the car once near.

use avian3d::prelude::*;
use bevy::prelude::*;

use super::{
    drive::{Crawler, fit_for},
    heading, in_sight,
};
use crate::{
    car::{AiCar, Car},
    race::Race,
    terrain::{Terrain, TerrainChunks},
};

/// How near it wants to be, how much faster
/// than the car it goes for each metre more, its limits (m/s), how quick it is
/// about it, and how far on along the course it steers for.
const CLOSE: f32 = 90.0;
const GAINS: f32 = 0.16;
const CHASE: (f32, f32) = (7.0, 29.0);
const HASTE: f32 = 3.2;
const STEERS: f32 = 26.0;
/// Left this far behind, out of sight, it has found a shorter way to here.
const BEATEN: f32 = 250.0;
const SHORTCUT: f32 = 160.0;

/// How far from it the others may be that it shoots at instead of the player,
/// and how fast at least; wrecks stand still.
const PREY: (f32, f32) = (25.0, 210.0);
const MOVING: f32 = 4.0;
/// How many shells in a row go to them, and the share while it finds the range.
const STRAYS: u32 = 1;
const SPARES: f32 = 0.3;

/// Which of the others its next shell is for: the nearest, when it has no
/// shot at the player, and now and then while it still finds the range.
pub(super) fn prey(
    tank: &mut super::tank::Tank,
    at: Vec3,
    ranging: bool,
    chance: f32,
    spatial: &SpatialQuery,
    others: &Query<(Entity, &Transform, &LinearVelocity), (With<AiCar>, Without<Car>)>,
) -> Option<Entity> {
    let wants = (!tank.clear && tank.strays < STRAYS) || (ranging && chance < SPARES);
    let found = (others.iter())
        .filter(|_| wants)
        .filter(|(_, _, velocity)| velocity.length() > MOVING)
        .map(|(entity, car, _)| (entity, car.translation, car.translation.distance(at)))
        .filter(|(_, _, away)| (PREY.0..PREY.1).contains(away))
        .filter(|(_, to, _)| in_sight(spatial, at + Vec3::Y * 2.5, *to + Vec3::Y * 0.8))
        .min_by(|a, b| a.2.total_cmp(&b.2))
        .map(|(entity, ..)| entity);
    tank.strays = if found.is_some() { tank.strays + 1 } else { 0 };
    found
}

/// How far along the course it is.
fn along(crawler: &Crawler, race: &Race) -> f32 {
    let at = crawler.at.xz();
    race.course().nearest(at, race.along(), 300.0, 320.0).0
}

/// Moves it up behind the player when it was left too far back to be seen.
pub(super) fn cut_across(
    crawler: &mut Crawler,
    race: &Race,
    terrain: &Terrain,
    chunks: &TerrainChunks,
    player: Vec3,
    velocity: &LinearVelocity,
) -> bool {
    crawler.haste = HASTE;
    let gap = race.along() - along(crawler, race);
    let to = race.along() - SHORTCUT;
    if crawler.at.distance(player) < BEATEN || gap < BEATEN * 0.6 || to < 0.0 {
        return false;
    }
    let at = race.course().at(to);
    if !fit_for(terrain, chunks, at.xz()) {
        return false;
    }
    let ground = terrain.height.height(at.x, at.z);
    crawler.move_to(at.with_y(ground), heading(race.course().direction(to)));
    crawler.speed = velocity.length().min(CHASE.1);
    true
}

/// Steers it after the player once they are past, and gives where to.
pub(super) fn pursue(
    crawler: &mut Crawler,
    race: &Race,
    terrain: &Terrain,
    spatial: &SpatialQuery,
    player: Vec3,
    velocity: &LinearVelocity,
) -> Vec2 {
    let along = along(crawler, race);
    let away = crawler.at.distance(player);
    let way = if away < CLOSE * 1.6 {
        player.xz()
    } else {
        race.course().at(along + STEERS).xz()
    };
    let chases = race.along() > along && away > CLOSE * 0.6;
    crawler.wanted = if chases && crawler.steer(terrain, spatial, way) {
        let pace = velocity.length() + (away - CLOSE) * GAINS;
        pace.clamp(CHASE.0, CHASE.1)
    } else {
        0.0
    };
    way
}
