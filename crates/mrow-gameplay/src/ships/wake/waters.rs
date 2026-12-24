//! Where the wrecks can sail: spots off the pier that are deep enough and
//! clear of rocks, and whether the way to one is.

use std::sync::Arc;

use bevy::prelude::*;

use crate::terrain::{Reef, Terrain, WATER_LEVEL};

/// Water they need under them (m).
pub(super) const DRAUGHT: f32 = 2.6;
/// How far apart the points of a way are that are looked at, and how much of
/// its start is not: a ship is already there.
const STEP: f32 = 9.0;
const START: f32 = 12.0;
/// Most ways tried for one order.
const TRIES: usize = 14;

#[derive(Resource, Default)]
pub(super) struct Waters {
    reef: Option<Arc<Reef>>,
    /// The bounds of each rock, in the coast's frame.
    rocks: Vec<(Vec2, Vec2)>,
    /// Spots worth going to, in the world.
    spots: Vec<Vec2>,
}

impl Waters {
    pub(super) fn chart(terrain: &Terrain, coast: IVec2, gun: Vec2) -> Self {
        let Some(reef) = terrain.height.biomes.reef_in_cell(coast) else {
            return Self::default();
        };
        let rocks = (reef.parts().into_iter())
            .map(|(_, low, high)| (low, high))
            .collect();
        let out = reef.out();
        let mut waters = Self {
            reef: Some(reef),
            rocks,
            spots: Vec::new(),
        };
        for ring in 0..8 {
            for turn in -7..=7 {
                let way = Vec2::from_angle(turn as f32 * 0.19).rotate(out);
                let at = gun + way * (55.0 + 25.0 * ring as f32);
                if waters.free(terrain, at, 16.0) {
                    waters.spots.push(at);
                }
            }
        }
        waters
    }

    /// Whether a ship may be at `at` with `room` to all sides.
    fn free(&self, terrain: &Terrain, at: Vec2, room: f32) -> bool {
        let Some(reef) = &self.reef else {
            return false;
        };
        let local = reef.to_local(at);
        self.rocks
            .iter()
            .all(|(low, high)| local.distance(local.clamp(*low, *high)) > room)
            && terrain.height.height(at.x, at.y) < WATER_LEVEL - DRAUGHT
    }

    fn clear(&self, terrain: &Terrain, from: Vec2, to: Vec2, room: f32) -> bool {
        let long = from.distance(to);
        let way = (to - from).normalize_or_zero();
        let mut along = START;
        while along < long {
            if !self.free(terrain, from + way * along, room) {
                return false;
            }
            along += STEP;
        }
        true
    }

    /// The spot with the least `cost` there is a clear way to; `None` costs
    /// are out of the question.
    pub(super) fn best(
        &self,
        terrain: &Terrain,
        from: Vec2,
        room: f32,
        cost: impl Fn(Vec2) -> Option<f32>,
    ) -> Option<Vec2> {
        let mut spots: Vec<(f32, Vec2)> = (self.spots.iter())
            .filter_map(|spot| Some((cost(*spot)?, *spot)))
            .collect();
        spots.sort_by(|a, b| a.0.total_cmp(&b.0));
        (spots.into_iter().take(TRIES))
            .map(|(_, spot)| spot)
            .find(|spot| self.clear(terrain, from, *spot, room))
    }
}
