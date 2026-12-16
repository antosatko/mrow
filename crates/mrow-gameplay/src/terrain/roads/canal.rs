//! Canals beside roads through farmland: where they run along a road, and
//! how one shapes the ground. The land beside the road is levelled into a
//! bench at the road's height, with the channel dug into it. A canal stops
//! short of hills, bridges and places, and of any road or track that
//! crosses it.

use bevy::prelude::*;

use super::{HALF_WIDTH, RoadPoint, RoadSegment, SHOULDER, railings::right};
use crate::terrain::{
    Site, TerrainHeight,
    farmland::Lining,
    height::{WATER_LEVEL, smoothstep},
    sites::PAD_BLEND,
};

/// Distance of a canal's middle from its road's.
pub(super) const OFFSET: f32 = 10.5;
/// Half the width of its bed, and from its middle to the top of a bank.
const BED: f32 = 0.8;
const BANK: f32 = 3.7;
/// Depth of the bed below the bench, and of the bench and the water below
/// the road.
const DEPTH: f32 = 1.8;
const BENCH: f32 = 0.2;
pub(super) const WATER: f32 = 0.95;
/// Half the width of the water's surface, reaching under the banks.
pub(super) const SURFACE: f32 = 2.7;
/// Share of a canal from which its bed lies below its water.
pub(super) const WET: f32 = 0.35;
/// Road points (4 m apart) a canal keeps from a bridge.
const FROM_BRIDGE: usize = 6;

/// The canal at a point.
#[derive(Clone, Copy, Debug)]
pub struct Canal {
    /// How much of it there is, 0 to 1: it tapers off at its ends.
    pub amount: f32,
    /// Distance from its road's middle, and the road's height.
    distance: f32,
    road: f32,
}

impl Canal {
    /// How far from a road its canal shapes the ground.
    pub const REACH: f32 = OFFSET + 14.0;

    /// The canal that reaches `point` most, from the roads in `segments`.
    /// Each road's segments follow each other there.
    pub(super) fn among(segments: &[RoadSegment], point: Vec2) -> Option<Self> {
        // The nearest point of each road, with the canal on this side of it.
        let mut roads: Vec<Canal> = Vec::new();
        let mut end = Vec2::NAN;
        for segment in segments {
            let (distance, road) = segment.nearest(point);
            let along = segment.1.position - segment.0.position;
            let side = along.perp_dot(point - segment.0.position).signum();
            let canal = Canal {
                amount: (road.canal * side).max(0.0),
                distance,
                road: road.height,
            };
            match roads.last_mut() {
                Some(last) if end == segment.0.position => {
                    if distance < last.distance {
                        *last = canal;
                    }
                }
                _ => roads.push(canal),
            }
            end = segment.1.position;
        }
        // It fades out towards the shoulder of any other road. Roads that
        // share a trunk lie at one distance and leave it whole.
        let open = |canal: &Canal| {
            let closed = |other: &Canal| {
                let apart = smoothstep(0.0, 1.5, (other.distance - canal.distance).abs());
                let edge = HALF_WIDTH + SHOULDER;
                apart * smoothstep(edge + 3.5, edge + 0.5, other.distance)
            };
            roads.iter().map(|o| 1.0 - closed(o)).product::<f32>()
        };
        roads
            .iter()
            .filter(|canal| canal.amount > 0.0 && canal.distance < Self::REACH)
            .map(|canal| Canal {
                amount: canal.amount * open(canal),
                ..*canal
            })
            .max_by(|a, b| a.amount.total_cmp(&b.amount))
            .filter(|canal| canal.amount > 0.0)
    }

    /// `ground` with the bench levelled and the channel dug.
    pub fn shape(&self, ground: f32) -> f32 {
        let edge = HALF_WIDTH + SHOULDER;
        let bench = smoothstep(edge - 0.5, edge + 0.7, self.distance)
            * smoothstep(Self::REACH, OFFSET + BANK + 1.0, self.distance);
        let level = self.road - BENCH;
        ground + (level - ground) * bench * self.amount - DEPTH * self.dug()
    }

    /// How deep in the channel this is, 0 on its bank to 1 on its bed.
    fn dug(&self) -> f32 {
        self.amount * smoothstep(BANK, BED, (self.distance - OFFSET).abs())
    }

    /// How much this is the channel's bank or bed, 0 to 1.
    pub fn bank(&self) -> f32 {
        smoothstep(0.02, 0.3, self.dug())
    }

    /// Height of its water.
    pub fn water(&self) -> f32 {
        self.road - WATER
    }
}

/// Lays canals along the road through `points` where it runs level through
/// farmland that has them, away from the `sites` at its ends.
pub(super) fn lay(points: &mut [RoadPoint], sites: &[&Site], height: &TerrainHeight) {
    let amounts: Vec<f32> = (0..points.len())
        .map(|i| {
            let here = points[i];
            let farmland = height.farmland_at(here.position);
            if farmland < 0.5 {
                return 0.0;
            }
            let (lining, amount, towards) = height.farmland.lining(here.position);
            let around = i.saturating_sub(FROM_BRIDGE)..(i + FROM_BRIDGE + 1).min(points.len());
            let near = &points[around];
            if lining != Lining::Canal || amount <= 0.0 || near.iter().any(|p| p.bridge) {
                return 0.0;
            }
            let across = right(points, i);
            let facing = across.dot(towards);
            let middle = here.position + across * facing.signum() * OFFSET;
            let (first, last) = (near[0], near[near.len() - 1]);
            let grade = (last.height - first.height).abs()
                / first.position.distance(last.position).max(1.0);
            let drop = (height.raw(middle.x, middle.y) - here.height).abs();
            let clear = sites
                .iter()
                .map(|site| site.center.distance(here.position) - site.radius() - PAD_BLEND)
                .fold(f32::INFINITY, f32::min);
            let share = amount
                * smoothstep(0.5, 0.7, farmland)
                * smoothstep(0.15, 0.35, facing.abs())
                * smoothstep(0.05, 0.035, grade)
                * smoothstep(4.0, 2.5, drop)
                * smoothstep(5.0, 25.0, clear)
                * smoothstep(20.0, 35.0, height.water(middle).outside)
                * smoothstep(WATER_LEVEL + 3.0, WATER_LEVEL + 4.5, here.height);
            share * facing.signum()
        })
        .collect();
    for (point, amount) in points.iter_mut().zip(amounts) {
        point.canal = amount;
    }
}
