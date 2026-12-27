//! A road as laid: its points, its bridges, and the segments between points.

use std::ops::Range;

use bevy::prelude::*;

use super::{HALF_WIDTH, INFLUENCE, Ramp, Rest, SHOULDER, ramps};

/// One point of a road's centre line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoadPoint {
    pub position: Vec2,
    /// Height of the driven surface.
    pub height: f32,
    /// Whether this point is on a bridge (the ground below is left alone).
    pub bridge: bool,
    /// How much it is a rough mountain track rather than asphalt, 0 to 1.
    pub track: f32,
    /// How much of a canal runs beside it, 0 to 1 on its right and 0 to -1
    /// on its left.
    pub canal: f32,
    /// How much of a rest site's lay-by lies beside it, in the same way.
    pub rest: f32,
    /// Metres past the nearest tunnel portal, negative outside; `OPEN` or
    /// less where none is near.
    pub tunnel: f32,
    /// How much the surface rises per metre away from the centre line, where
    /// it leans to lie level with rails that climb across it.
    pub tilt: Vec2,
}

/// A road from one site to another.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Road {
    pub points: Vec<RoadPoint>,
    /// Whether each point wants a railing on its right and left side.
    pub(super) rails: [Vec<bool>; 2],
    /// Whether it climbs to a forecast station; it starts at the station.
    pub climb: bool,
    /// The rest site beside this road, if it has one.
    pub rest: Option<Rest>,
    /// The points of a sea road over the Spires (`sea_road.rs`): the bridges
    /// among them are viaducts, which are built with the rock around them.
    pub(super) viaducts: Range<usize>,
}

impl Road {
    /// A bare road along `points`.
    pub(in crate::terrain) fn of(points: Vec<RoadPoint>) -> Self {
        Self {
            points,
            ..default()
        }
    }

    /// The ramp truck parked on this road, if it has one.
    pub fn ramp(&self) -> Option<Ramp> {
        ramps::ramp(self)
    }

    /// The bridges along this road: each deck's two ends, at surface height.
    pub fn bridges(&self) -> Vec<Bridge> {
        let mut bridges = Vec::new();
        let mut start = None;
        for (index, point) in self.points.iter().enumerate() {
            match (point.bridge && !self.viaducts.contains(&index), start) {
                (true, None) => start = Some(index),
                (false, Some(first)) => {
                    bridges.push(self.deck(first, index - 1));
                    start = None;
                }
                _ => {}
            }
        }
        if let Some(first) = start {
            bridges.push(self.deck(first, self.points.len() - 1));
        }
        bridges
    }

    /// A deck from point `first` to point `last`, reaching one point
    /// further each way so it rests on the shaped ground.
    fn deck(&self, first: usize, last: usize) -> Bridge {
        let a = self.points[first.saturating_sub(1)];
        let b = self.points[(last + 1).min(self.points.len() - 1)];
        Bridge {
            start: a.position.extend(a.height).xzy(),
            end: b.position.extend(b.height).xzy(),
            half_width: HALF_WIDTH,
            stone: false,
            goes_on: false,
        }
    }
}

/// A bridge deck from `start` to `end` (world points on the road surface).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bridge {
    pub start: Vec3,
    pub end: Vec3,
    /// Half the width of the road it carries.
    pub half_width: f32,
    /// A town's stone bridge rather than a road's timber one.
    pub stone: bool,
    /// Whether another deck goes on from its end, on the same pier.
    pub goes_on: bool,
}

/// Two neighbouring points of a road.
#[derive(Clone, Copy, Debug)]
pub struct RoadSegment(pub(super) RoadPoint, pub(super) RoadPoint);

impl RoadSegment {
    pub(in crate::terrain) fn between(from: RoadPoint, to: RoadPoint) -> Self {
        Self(from, to)
    }

    pub(in crate::terrain) fn ends(&self) -> [RoadPoint; 2] {
        [self.0, self.1]
    }

    pub(in crate::terrain) fn distance(&self, point: Vec2) -> f32 {
        self.nearest(point).0
    }

    /// Distance from `point` to this segment, and the road there.
    pub(super) fn nearest(&self, point: Vec2) -> (f32, RoadPoint) {
        let (a, b) = (self.0, self.1);
        let along = b.position - a.position;
        let t =
            ((point - a.position).dot(along) / along.length_squared().max(1e-6)).clamp(0.0, 1.0);
        let position = a.position + along * t;
        let tilt = a.tilt.lerp(b.tilt, t);
        let aside = (point - position).clamp_length_max(HALF_WIDTH + SHOULDER);
        (
            point.distance(position),
            RoadPoint {
                position,
                height: a.height + (b.height - a.height) * t + tilt.dot(aside),
                bridge: a.bridge && b.bridge,
                track: a.track + (b.track - a.track) * t,
                canal: a.canal + (b.canal - a.canal) * t,
                rest: a.rest + (b.rest - a.rest) * t,
                tunnel: a.tunnel + (b.tunnel - a.tunnel) * t,
                tilt,
            },
        )
    }

    pub(in crate::terrain) fn bounds(&self) -> (Vec2, Vec2) {
        let margin = Vec2::splat(INFLUENCE);
        (
            self.0.position.min(self.1.position) - margin,
            self.0.position.max(self.1.position) + margin,
        )
    }
}
