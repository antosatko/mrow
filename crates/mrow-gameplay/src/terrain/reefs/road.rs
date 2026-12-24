//! The dirt road of the Reefs, off the land to the lighthouse and down the
//! cove onto the pier: where it runs and how it levels and wears the
//! ground.

use bevy::prelude::*;

use super::{layout::from_line, smoothstep};

/// How far from its middle the ground is levelled with it: all the way within
/// the first, not at all from the second.
const BED: (f32, f32) = (2.2, 7.5);
const BED_ON_PIER: (f32, f32) = (2.2, 3.4);
/// How far its two wheel ruts are from its middle, and how deep.
const GAUGE: f32 = 1.15;
const RUT: f32 = 0.22;
/// Metres between the places it is measured at, and places to a piece.
const STEP: f32 = 2.0;
const PIECE: usize = 24;
/// Places on each side that its height is the mean of.
const LEVEL: usize = 4;

/// A place on a road's middle line.
#[derive(Clone, Copy, Debug)]
struct Spot {
    at: Vec2,
    top: f32,
    /// How much it is on the pier, 0 to 1.
    pier: f32,
}

/// Some steps of one road, and their bounds.
struct Piece {
    spots: Vec<Spot>,
    low: Vec2,
    high: Vec2,
}

#[derive(Default)]
pub(super) struct Road {
    pieces: Vec<Piece>,
}

/// How a road wears the ground, each 0 to 1.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Wear {
    /// Down to bare earth.
    pub bare: f32,
    /// By the wheels.
    pub rut: f32,
    /// Between the wheels, where grass holds on.
    pub middle: f32,
}

/// How deep in a wheel rut a place is, `off` metres from the road's middle.
fn rut(off: f32) -> f32 {
    smoothstep(0.95, 0.3, (off - GAUGE).abs())
}

impl Road {
    /// Roads through `lines`, each with the part of it from which it is on
    /// the pier, laid on the ground's `height`.
    pub fn new(lines: &[(Vec<Vec2>, f32)], height: impl Fn(Vec2) -> f32) -> Self {
        let mut pieces = Vec::new();
        for (line, pier) in lines {
            let places = even(line);
            let count = places.len();
            let raw: Vec<_> = places.iter().map(|at| height(*at)).collect();
            let spot = |i: usize| {
                // Even weights at the ends, so that they do not climb.
                let reach = LEVEL.min(i).min(count - 1 - i);
                let near = &raw[i - reach..=i + reach];
                Spot {
                    at: places[i],
                    top: near.iter().sum::<f32>() / near.len() as f32,
                    pier: smoothstep(pier - 6.0, pier + 6.0, i as f32 * STEP),
                }
            };
            for start in (0..count - 1).step_by(PIECE) {
                let end = (start + PIECE).min(count - 1);
                let ats = &places[start..=end];
                pieces.push(Piece {
                    low: ats.iter().copied().fold(Vec2::MAX, Vec2::min),
                    high: ats.iter().copied().fold(Vec2::MIN, Vec2::max),
                    spots: (start..=end).map(spot).collect(),
                });
            }
        }
        Self { pieces }
    }

    /// How far `p` is from the middle of the nearest road, if within `reach`,
    /// and that road there.
    fn near(&self, p: Vec2, reach: f32) -> Option<(f32, Spot)> {
        (self.pieces.iter())
            .filter(|piece| p.cmpgt(piece.low - reach).all() && p.cmplt(piece.high + reach).all())
            .flat_map(|piece| piece.spots.windows(2))
            .map(|pair| {
                let (a, b) = (pair[0], pair[1]);
                let along = b.at - a.at;
                let t = ((p - a.at).dot(along) / along.length_squared().max(1e-6)).clamp(0.0, 1.0);
                let spot = Spot {
                    at: a.at + along * t,
                    top: a.top + (b.top - a.top) * t,
                    pier: a.pier + (b.pier - a.pier) * t,
                };
                (from_line(p, a.at, b.at), spot)
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .filter(|(off, _)| *off < reach)
    }

    /// How far `p` is from the middle of a road, up to `reach`.
    pub fn off(&self, p: Vec2, reach: f32) -> f32 {
        self.near(p, reach).map_or(reach, |(off, _)| off)
    }

    /// How `p` is worn. `noise`, about -1 to 1, frays the edges.
    pub fn wear(&self, p: Vec2, noise: f32) -> Wear {
        let off = self.off(p, 6.0);
        Wear {
            bare: smoothstep(3.4, 1.9, off + 0.9 * noise),
            rut: rut(off),
            middle: smoothstep(0.7, 0.2, off),
        }
    }

    /// `height` at `p`, levelled and rutted where a road runs.
    pub fn carve(&self, p: Vec2, height: f32) -> f32 {
        let Some((off, spot)) = self.near(p, BED.1) else {
            return height;
        };
        let edge = |land: f32, pier: f32| land + (pier - land) * spot.pier;
        let bed = smoothstep(edge(BED.1, BED_ON_PIER.1), edge(BED.0, BED_ON_PIER.0), off);
        height.lerp(spot.top, bed) - RUT * rut(off)
    }
}

/// Places `STEP` apart along `line`.
fn even(line: &[Vec2]) -> Vec<Vec2> {
    let mut places = vec![line[0]];
    let mut left = STEP;
    for pair in line.windows(2) {
        let length = pair[0].distance(pair[1]);
        let mut on = 0.0;
        while length - on >= left {
            on += left;
            places.push(pair[0].lerp(pair[1], on / length));
            left = STEP;
        }
        left -= length - on;
    }
    // At least one step long, however short the line.
    if places.len() < 2 {
        places.push(line[0] + Vec2::Y * STEP);
    }
    places
}
