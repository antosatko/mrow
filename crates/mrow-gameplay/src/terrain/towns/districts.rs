//! What a town is like at each point: how built-up it is, its kind of
//! district, and the cross field, the pair of directions streets naturally
//! take there, led by the main streets and the slope.

use std::sync::Arc;

use bevy::prelude::*;
use noise::{NoiseFn, Perlin};

use super::{
    Layout, REACH, TownKind,
    geometry::segment_distance,
    graph::{EdgeKind, Graph},
    land::Land,
    main_streets::Village,
    outline::Outline,
    river::{self, River},
};
use crate::terrain::smoothstep;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum District {
    /// Narrow plots wall to wall on crooked streets.
    OldTown,
    /// Taller houses around courtyards.
    Inner,
    /// Houses in gardens.
    Suburb,
}

impl District {
    /// How far its streets stray from the field and from even spacing.
    pub fn looseness(self) -> f32 {
        match self {
            Self::OldTown => 0.8,
            Self::Inner => 0.25,
            Self::Suburb => 0.5,
        }
    }
}

/// Spacing of the field's points, in metres.
const CELL: f32 = 10.0;
/// Rounds of smoothing that spread the field from the main streets.
const ROUNDS: usize = 90;
/// Width of the old town and of the ring of taller houses around it, as
/// shares of the town's radius.
const OLD_TOWN: f32 = 0.43;
const INNER: f32 = 0.1;

pub(super) struct Districts {
    radius: f32,
    /// Whether rows of tall houses line the water, as in a river city.
    waterfront: bool,
    river: Option<Arc<River>>,
    outline: Outline,
    side: usize,
    /// Cosine and sine of four times the streets' angle: the field repeats
    /// every quarter turn.
    field: Vec<Vec2>,
    /// Distance to the nearest main street.
    main: Vec<f32>,
    villages: Vec<(Vec2, f32)>,
    edge: Perlin,
    bends: Perlin,
}

impl Districts {
    pub fn new(layout: &Layout, land: &Land, villages: &[Village], graph: &Graph) -> Self {
        let side = 2 * (REACH / CELL).ceil() as usize + 3;
        let mut districts = Self {
            radius: layout.radius,
            waterfront: layout.kind == TownKind::RiverCity,
            river: layout.river.clone(),
            outline: layout.outline.clone(),
            side,
            field: Vec::new(),
            main: Vec::new(),
            villages: villages.iter().map(|v| (v.at, v.radius)).collect(),
            edge: Perlin::new(layout.seed as u32 ^ 22),
            bends: Perlin::new(layout.seed as u32 ^ 23),
        };
        let streets: Vec<(Vec2, Vec2)> = graph
            .edges
            .iter()
            .filter(|(_, kind)| **kind == EdgeKind::Main)
            .map(|((a, b), _)| (graph.nodes[*a].at, graph.nodes[*b].at))
            .collect();
        // Each point's own pull on the field, and how strong it is.
        let mut pulls = Vec::with_capacity(side * side);
        for i in 0..side * side {
            let at = districts.at(i);
            let (distance, along) = streets
                .iter()
                .map(|&(a, b)| (segment_distance(at, a, b), b - a))
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .unwrap_or((f32::INFINITY, Vec2::X));
            districts.main.push(distance);
            let mut pull = (Vec2::ZERO, 0.0);
            let mut add = |direction: Vec2, weight: f32| {
                pull.0 += Vec2::from_angle(4.0 * direction.to_angle()) * weight;
                pull.1 += weight;
            };
            if distance < CELL * 0.75 {
                add(along, 1.0);
            }
            let out = at.length() / (layout.radius * 0.5);
            add(at, 0.004 + 0.024 * (-out).exp());
            let uphill = land.gradient(at);
            add(uphill, (25.0 * uphill.length_squared()).min(1.0));
            pulls.push(pull);
        }
        districts.field = pulls.iter().map(|(pull, w)| *pull / *w).collect();
        for _ in 0..ROUNDS {
            for z in 1..side - 1 {
                for x in 1..side - 1 {
                    let i = z * side + x;
                    let f = &districts.field;
                    let around = (f[i - 1] + f[i + 1] + f[i - side] + f[i + side]) / 4.0;
                    districts.field[i] = (around + pulls[i].0) / (1.0 + pulls[i].1);
                }
            }
        }
        districts
    }

    fn at(&self, index: usize) -> Vec2 {
        let half = (self.side / 2) as f32;
        (Vec2::new((index % self.side) as f32, (index / self.side) as f32) - half) * CELL
    }

    /// The four stored points around `at`, and their weights.
    fn around(&self, at: Vec2) -> [(usize, f32); 4] {
        let p = (at / CELL + (self.side / 2) as f32)
            .clamp(Vec2::ZERO, Vec2::splat(self.side as f32 - 1.01));
        let (cell, t) = (p.floor(), p.fract());
        let i = cell.y as usize * self.side + cell.x as usize;
        [
            (i, (1.0 - t.x) * (1.0 - t.y)),
            (i + 1, t.x * (1.0 - t.y)),
            (i + self.side, (1.0 - t.x) * t.y),
            (i + self.side + 1, t.x * t.y),
        ]
    }

    /// The angle of one of the two street directions at `at`, with bends as
    /// strong as `looseness`.
    pub fn angle(&self, at: Vec2, looseness: f32) -> f32 {
        let field: Vec2 = self
            .around(at)
            .iter()
            .map(|(i, w)| self.field[*i] * *w)
            .sum();
        let bend =
            noise(&self.bends, at / 130.0) * 0.9 + noise(&self.bends, at / 45.0 + 50.3) * 0.35;
        field.to_angle() / 4.0 + looseness * bend * 1.3
    }

    /// The district at `at`, `None` in open country.
    pub fn at_point(&self, at: Vec2) -> Option<District> {
        let distance = at.length();
        if distance > self.outline.reach(at) - 30.0 {
            return None;
        }
        // Nothing is built on the river or its embankments.
        let water = (self.river.as_ref()).map_or(f32::INFINITY, |r| r.outside(at));
        if water < river::WALL + 5.0 {
            return None;
        }
        let far = distance / self.radius;
        let ragged = noise(&self.edge, at / (self.radius * 0.4))
            + 0.5 * noise(&self.edge, at / (self.radius * 0.2) + 7.7);
        let mut urban = 1.0 - far + 0.28 * ragged * smoothstep(0.0, 0.6, far);
        for (village, radius) in &self.villages {
            urban = urban.max(0.55 * (1.0 - at.distance(*village) / radius));
        }
        // Houses string out along the roads.
        let main: f32 = self.around(at).iter().map(|(i, w)| self.main[*i] * w).sum();
        urban += 0.15 * (-main / 70.0).exp() * smoothstep(1.4, 0.8, far);
        // And a river city builds right up to its quays.
        let beyond = distance - self.outline.reach(at);
        let riverside = if self.waterfront {
            let shore = self.outline.quay(at) * smoothstep(-110.0, -50.0, beyond);
            shore.max(smoothstep(70.0, 30.0, water))
        } else {
            0.0
        };
        urban = urban.max(0.6 * riverside);
        if urban <= 0.04 {
            return None;
        }
        let far = far * (1.0 + 0.3 * noise(&self.edge, at / 170.0 + 4.1));
        let village =
            (self.villages.iter()).any(|(village, radius)| at.distance(*village) < radius * 0.3);
        Some(if far < OLD_TOWN || village {
            District::OldTown
        } else if far < OLD_TOWN + INNER || riverside > 0.5 {
            District::Inner
        } else {
            District::Suburb
        })
    }
}

fn noise(perlin: &Perlin, at: Vec2) -> f32 {
    perlin.get([f64::from(at.x) + 0.37, f64::from(at.y) + 0.61]) as f32
}

/// The district most of `points` lie in, and the share of them that lies in
/// any.
pub(super) fn survey(districts: &Districts, points: &[Vec2]) -> Option<(District, f32)> {
    let mut counts = [0usize; 3];
    for at in points {
        if let Some(district) = districts.at_point(*at) {
            counts[district as usize] += 1;
        }
    }
    let built: usize = counts.iter().sum();
    let most = [District::OldTown, District::Inner, District::Suburb]
        .into_iter()
        .max_by_key(|district| counts[*district as usize])?;
    (built > 0).then(|| (most, built as f32 / points.len() as f32))
}
