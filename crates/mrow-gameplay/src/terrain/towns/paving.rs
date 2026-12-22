//! What lies flat on a town's ground: the paint on its streets and the
//! slabs of garden paths, draped over the slope.

use bevy::prelude::*;

use super::{
    canvas::{Finish, Surface},
    facades::Facades,
    gardens::Strip,
    houses::Trade,
    palette::tint,
    streetscape::{Mark, Paint},
};

/// Longest side of a piece, so that it follows the ground.
const PIECE: f32 = 1.0;
const PAINT_LIFT: f32 = 0.025;
const SLAB_LIFT: f32 = 0.05;

pub(super) fn trade_colour(trade: Trade) -> Vec3 {
    tint(match trade {
        Trade::Gunsmith => [0.78, 0.18, 0.14],
        Trade::Outfitter => [0.20, 0.42, 0.78],
        Trade::Garage => [0.25, 0.62, 0.32],
    })
}

impl Facades<'_> {
    pub fn mark(&mut self, mark: &Mark, offset: Vec2, ground: &dyn Fn(Vec2) -> f32) {
        let colour = match mark.paint {
            Paint::White => Vec3::splat(0.72),
            Paint::Bay(trade) => trade_colour(trade),
        };
        let finish = (Surface::Paint, colour);
        self.drape(
            finish,
            (mark.at, mark.along),
            mark.half,
            PAINT_LIFT,
            offset,
            ground,
        );
    }

    pub fn strip(&mut self, strip: &Strip, offset: Vec2, ground: &dyn Fn(Vec2) -> f32) {
        let along = (strip.to - strip.from).normalize_or(Vec2::X);
        let half = Vec2::new(strip.from.distance(strip.to) / 2.0, strip.half);
        let finish = (Surface::Ashlar, tint([0.72, 0.68, 0.61]));
        let middle = strip.from.midpoint(strip.to);
        self.drape(finish, (middle, along), half, SLAB_LIFT, offset, ground);
    }

    /// A rectangle laid over the ground, `lift` above it.
    fn drape(
        &mut self,
        finish: Finish,
        (middle, along): (Vec2, Vec2),
        half: Vec2,
        lift: f32,
        offset: Vec2,
        ground: &dyn Fn(Vec2) -> f32,
    ) {
        let across = along.perp();
        let count = (half * 2.0 / PIECE).ceil().max(Vec2::ONE);
        let at = |i: usize, j: usize| {
            let share = Vec2::new(i as f32, j as f32) / count * 2.0 - 1.0;
            let at = middle + along * (share.x * half.x) + across * (share.y * half.y);
            (at + offset).extend(ground(at) + lift).xzy()
        };
        for i in 0..count.x as usize {
            for j in 0..count.y as usize {
                let corners = [at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j)];
                self.near.face(finish, &corners, along.extend(0.0).xzy());
            }
        }
    }
}
