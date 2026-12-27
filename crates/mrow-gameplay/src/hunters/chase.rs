//! How the tank of a race comes after the car (`RaceKind::Tank`): along the
//! course while it is far, and straight at the car once near.

use avian3d::prelude::*;
use bevy::prelude::*;

use super::{
    drive::{Crawler, fit_for},
    heading,
};
use crate::{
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
