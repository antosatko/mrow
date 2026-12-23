//! Waterfalls: the water's way from a rock's lip down its face to the sea,
//! as a ribbon, and the spray where it lands.

use bevy::prelude::*;

use super::{
    course::Course,
    layout::Spring,
    noise::lerp,
    rock::{Grain, Rock},
    surface::Shape,
};
use crate::terrain::{SplitMix, WATER_LEVEL};

/// Metres between the ribbon's rows, and its strips across.
const ROW: f32 = 1.2;
const STRIPS: u32 = 6;
/// Puffs of spray per metre of width.
const PUFFS: f32 = 1.4;

/// A waterfall. In `water` a vertex's texture coordinates are its share of
/// the width and the metres fallen. In `spray` each puff is four vertices at
/// its foot: the coordinates are its corners, -1 to 1, and the normal points
/// the way it drifts, as long as the puff is big.
#[derive(Default)]
pub(crate) struct Fall {
    pub water: Shape,
    pub spray: Shape,
}

pub(super) fn build(rock: &Rock, spring: &Spring, course: &Course, grain: &Grain) -> Option<Fall> {
    // Over the column nearest to who looks.
    let column = (rock.columns.iter())
        .filter(|column| column.top > rock.max.y * 0.45)
        .min_by(|a, b| {
            let away = |at: Vec2| at.distance_squared(spring.toward);
            away(a.at).total_cmp(&away(b.at))
        })?;
    let out_way = (spring.toward - column.at).normalize_or(Vec2::X);
    let side = |y: f32| {
        let mut r = column.r * 1.5 + 6.0;
        while r > 0.0 {
            let at = column.at + out_way * r;
            let over = Rock::over(course, grain, at);
            if rock.solid(at.extend(y).xzy(), over, grain) < 0.0 {
                return Some(r);
            }
            r -= 0.4;
        }
        None
    };
    // The lip: the first level, from above, with rock well out from the
    // middle.
    let mut y = column.top + 2.0;
    while y > WATER_LEVEL && side(y).is_none_or(|r| r < column.r * 0.5) {
        y -= 0.7;
    }
    let lip = y;
    if lip < WATER_LEVEL + 8.0 {
        return None;
    }
    let mut out = side(y)?;
    // It comes over the edge out of a small notch.
    let mut rows = vec![(out - 2.0, lip + 0.8, spring.width * 0.32)];
    let mut fallen = 0.0f32;
    while y > WATER_LEVEL - 0.5 {
        // Water never falls back toward the rock under an overhang.
        let r = side(y).unwrap_or(0.0);
        if r > out + 0.2 {
            fallen = 0.0;
        }
        out = out.max(r) + 0.012 * fallen;
        fallen = (fallen + 0.12).min(1.0);
        let spread = lerp(0.38, 0.62, (lip - y) / (lip - WATER_LEVEL));
        rows.push((out + 0.35, y, spring.width * spread));
        y -= ROW;
    }

    let mut fall = Fall::default();
    let across = out_way.perp();
    let facing = out_way.extend(0.25).xzy().normalize();
    let mut down = 0.0;
    for (i, &(out, y, half)) in rows.iter().enumerate() {
        if i > 0 {
            down += Vec2::new(out - rows[i - 1].0, y - rows[i - 1].1).length();
        }
        for strip in 0..=STRIPS {
            let share = strip as f32 / STRIPS as f32;
            let u = share * 2.0 - 1.0;
            // Rounded, so that it has a side.
            let at = column.at + out_way * (out - u * u * half * 0.22) + across * u * half;
            let normal = (facing + (across * u * 0.4).extend(0.0).xzy()).normalize();
            fall.water
                .push(at.extend(y).xzy(), normal, Vec2::new(share, down));
        }
        if i > 0 {
            for strip in 0..STRIPS {
                let b = i as u32 * (STRIPS + 1) + strip;
                let a = b - STRIPS - 1;
                fall.water.indices.extend([a, b, a + 1, a + 1, b, b + 1]);
            }
        }
    }
    let &(out, _, half) = rows.last()?;
    let mut rng = SplitMix::new(column.top.to_bits(), column.at.as_ivec2());
    for _ in 0..(half * 2.0 * PUFFS).ceil() as u32 {
        let along = (rng.unit() * 2.0 - 1.0) * half;
        let at = column.at + out_way * (out + rng.unit() * 2.0) + across * along;
        let foot = at.extend(WATER_LEVEL + 0.4).xzy();
        let drift = out_way.rotate(Vec2::from_angle((rng.unit() - 0.5) * 2.4));
        let look = drift.extend(0.0).xzy() * lerp(0.7, 1.5, rng.unit());
        let first = fall.spray.positions.len() as u32;
        for corner in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            fall.spray.push(foot, look, corner.into());
        }
        fall.spray
            .indices
            .extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
    }
    Some(fall)
}
