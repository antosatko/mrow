//! Basalt of the Reefs: fields of six-sided columns left by cooling lava. A
//! causeway steps from the cliff out to sea, a wall of tall columns stands
//! against the cliff before the lighthouse, and stacks of them rise offshore.
//! Each column is a prism of its own, cut to fit its neighbours.

use std::collections::HashMap;

use bevy::prelude::*;

use super::{
    WATER_LEVEL,
    ground::{Ground, LAND},
    smoothstep,
};
use crate::terrain::{
    SplitMix,
    solids::{noise::lerp, surface::Shape},
};

/// Metres from column to column.
const APART: f32 = 1.75;
/// How far each is moved from its place in the honeycomb, as a share.
const UNEVEN: f32 = 0.2;
/// Where columns end under the sea, which is where they are cut off.
const FOOT: f32 = WATER_LEVEL - 7.0;
/// Looks a column may have (`rock.wesl`).
const KINDS: u32 = 7;

#[derive(Clone, Copy, Debug)]
pub(super) enum Field {
    /// From a place on the shore along a way, so long.
    Causeway { from: Vec2, way: Vec2, long: f32 },
    /// Along the cliff between two places.
    Wall { from: f32, to: f32 },
    /// Round a middle, up to a height.
    Stack { at: Vec2, r: f32, top: f32 },
}

impl Field {
    pub fn bounds(&self, ground: &Ground) -> (Vec2, Vec2) {
        match *self {
            Self::Causeway { from, way, long } => {
                let (a, b) = (from - way * long * 0.25, from + way * long);
                (a.min(b) - 26.0, a.max(b) + 26.0)
            }
            Self::Wall { from, to } => {
                let coast = (0..=40).map(|i| ground.coast(from.lerp(to, i as f32 / 40.0)));
                let (low, high) =
                    coast.fold((f32::MAX, f32::MIN), |(a, b), z| (a.min(z), b.max(z)));
                (Vec2::new(from, low - 7.0), Vec2::new(to, high + 7.0))
            }
            Self::Stack { at, r, .. } => (at - r * 1.7, at + r * 1.7),
        }
    }

    /// About how far `at` is from its side at the water.
    pub fn from_side(&self, at: Vec2) -> f32 {
        match *self {
            Self::Causeway { from, way, long } => {
                let t = ((at - from).dot(way) / long).clamp(0.0, 1.0);
                at.distance(from + way * long * t) - Self::half(t)
            }
            Self::Wall { .. } => f32::MAX,
            Self::Stack { at: middle, r, .. } => at.distance(middle) - r,
        }
    }

    /// Half the causeway's width at a share of its length.
    fn half(t: f32) -> f32 {
        lerp(15.0, 5.5, t.max(0.0).powf(0.7))
    }

    /// How high the column at `at` stands, if there is one.
    pub fn height(&self, at: Vec2, lot: f32, ground: &Ground) -> Option<f32> {
        let rough = |scale, layer| ground.n(at, scale, layer);
        let broken = (lot - 0.5) * 1.1 + 0.9 * rough(6.0, 21.0);
        match *self {
            Self::Causeway { from, way, long } => {
                let q = at - from;
                let t = q.dot(way) / long;
                let half = Self::half(t) + 3.0 * rough(9.0, 22.0);
                let off = q.perp_dot(way).abs() / half;
                if off > 1.0 || !(-0.25..1.0).contains(&t) {
                    return None;
                }
                // Steep steps under the cliff, then a long stair into the
                // sea.
                let back = lerp(3.0, 8.5, smoothstep(0.12, -0.12, t));
                let run = if t < 0.12 {
                    back
                } else {
                    lerp(3.0, -0.9, ((t - 0.12) / 0.88).powf(0.85))
                };
                // Now and then one stands proud.
                let proud = if lot > 0.94 { 0.8 } else { 0.0 };
                Some(WATER_LEVEL + run + broken * 0.55 + proud - 1.8 * off.powi(3))
            }
            Self::Wall { from, to } => {
                let inland = ground.coast(at.x) - at.y;
                if !(-4.5..ground.behind(at.x) + 2.5).contains(&inland) || at.x < from || at.x > to
                {
                    return None;
                }
                let end = (at.x - from).min(to - at.x);
                let top = ground.rock_top(at, inland, ground.plateau(at, inland, LAND));
                let full = top + 0.25 + 0.5 * broken - 5.0 * smoothstep(5.0, 0.0, end);
                // The front rows are broken off lower and lower.
                let left = smoothstep(-4.5, 0.6, inland + 1.8 * rough(7.0, 23.0));
                let stump = WATER_LEVEL + 0.8 + 6.0 * lot * lot + broken;
                Some(lerp(stump, full, left * left).min(full))
            }
            Self::Stack { at: middle, r, top } => {
                let q = at - middle;
                let out = q.length() / r + 0.16 * rough(5.0, 24.0);
                if out > 1.45 {
                    return None;
                }
                let whole = top + q.dot(Vec2::new(-0.16, 0.10)) + broken * 0.8;
                let low = WATER_LEVEL + 1.4 + 3.0 * lot + broken;
                let share = smoothstep(1.02, 0.66, out + 0.24 * (lot - 0.5));
                let stood = lerp(low, whole, share);
                Some(stood - 4.5 * smoothstep(1.05, 1.45, out))
            }
        }
    }
}

struct Column {
    at: Vec2,
    top: f32,
    /// Its look, and how its head tilts.
    lot: u32,
    tilt: Vec2,
}

/// Every column of `field`, by its place in the honeycomb.
fn columns(field: &Field, ground: &Ground, seed: u32) -> HashMap<IVec2, Column> {
    let (low, high) = field.bounds(ground);
    let row = APART * 0.866;
    let first = (low / Vec2::new(APART, row)).floor().as_ivec2() - 1;
    let last = (high / Vec2::new(APART, row)).ceil().as_ivec2() + 1;
    let mut columns = HashMap::new();
    for j in first.y..=last.y {
        for i in first.x..=last.x {
            let place = IVec2::new(i, j);
            let mut rng = SplitMix::new(seed, place);
            let shift = if j & 1 == 0 { 0.0 } else { 0.5 };
            let jitter = Vec2::new(rng.unit() - 0.5, rng.unit() - 0.5) * 2.0 * UNEVEN;
            let at = (Vec2::new(i as f32 + shift, j as f32 * 0.866) + jitter) * APART;
            let lot = rng.unit();
            if let Some(top) = field.height(at, lot, ground)
                && top > FOOT + 1.0
            {
                let tilt = Vec2::new(rng.unit() - 0.5, rng.unit() - 0.5) * 0.09;
                columns.insert(
                    place,
                    Column {
                        at,
                        top,
                        lot: rng.next() as u32 % KINDS,
                        tilt,
                    },
                );
            }
        }
    }
    columns
}

/// The corners of the column at `at` between its neighbours, each with the
/// neighbour across the edge that starts there. Anticlockwise in the frame.
fn cell(at: Vec2, neighbours: &[(Vec2, usize)]) -> Vec<(Vec2, usize)> {
    let r = APART * 0.72;
    // Where nobody is near, a column keeps a round of its own.
    let mut corners: Vec<(Vec2, usize)> = (0..6)
        .map(|k| {
            let way = Vec2::from_angle(k as f32 * std::f32::consts::FRAC_PI_3 + 0.4);
            (way * r, usize::MAX)
        })
        .collect();
    for &(other, id) in neighbours {
        let way = other - at;
        let far = way.length_squared() / 2.0;
        let inside = |p: Vec2| p.dot(way) - far;
        let mut kept = Vec::with_capacity(corners.len() + 1);
        for k in 0..corners.len() {
            let (a, edge) = corners[k];
            let (b, _) = corners[(k + 1) % corners.len()];
            let (da, db) = (inside(a), inside(b));
            if da <= 0.0 {
                kept.push((a, edge));
            }
            if (da <= 0.0) != (db <= 0.0) {
                let cut = a.lerp(b, da / (da - db));
                kept.push((cut, if da <= 0.0 { id } else { edge }));
            }
        }
        corners = kept;
    }
    corners
}

/// The columns' mesh in the frame: `fine` has worn edges. A vertex's `uv.x`
/// is how open the air before it is, plus the number of its column's look.
pub(super) fn mesh(field: &Field, ground: &Ground, seed: u32, fine: bool) -> Shape {
    let columns = columns(field, ground, seed);
    let mut shape = Shape::default();
    let up = |at: Vec2, y: f32| at.extend(y).xzy();
    let mut places: Vec<_> = columns.keys().copied().collect();
    places.sort_by_key(|place| (place.y, place.x));
    for place in places {
        let column = &columns[&place];
        // Hidden behind the land.
        if column.top < ground.bare(column.at, LAND) - 0.5 {
            continue;
        }
        let near: Vec<_> = (-2..=2)
            .flat_map(|j| (-2..=2).map(move |i| place + IVec2::new(i, j)))
            .filter(|other| *other != place)
            .filter_map(|other| columns.get(&other))
            .collect();
        let sites: Vec<_> = near.iter().enumerate().map(|(i, c)| (c.at, i)).collect();
        let corners = cell(column.at, &sites);
        if corners.len() < 3 {
            continue;
        }
        let kind = column.lot as f32;
        let open = |air: f32| Vec2::new(kind + air.clamp(0.02, 0.98), 0.0);
        let head = |q: Vec2| column.top + q.dot(column.tilt);
        let bevel = if fine { 0.09 } else { 0.0 };
        let inset = |q: Vec2, by: f32| q - q.normalize_or_zero() * by;
        for k in 0..corners.len() {
            let (a, edge) = corners[k];
            let (b, _) = corners[(k + 1) % corners.len()];
            if a.distance_squared(b) < 1e-4 {
                continue;
            }
            let out = Vec2::new(b.y - a.y, a.x - b.x).normalize_or_zero();
            let normal = out.extend(0.0).xzy();
            let next = near.get(edge).map(|other| other.top);
            let low = next.map_or(FOOT, |top| top - 0.2);
            let (ta, tb) = (head(a) - bevel, head(b) - bevel);
            if low < ta.min(tb) {
                // Dark where the neighbour's head meets it.
                let tall = ta.min(tb) - low;
                let dark: f32 = if next.is_some() { 0.25 } else { 0.7 };
                let mut rows = vec![(low, low, dark)];
                if tall > 2.2 {
                    rows.push((low + 1.5, low + 1.5, 0.85));
                }
                rows.push((ta, tb, f32::max(dark, (0.45 + tall * 0.25).min(1.0))));
                for pair in rows.windows(2) {
                    let ((la, lb, below), (ha, hb, above)) = (pair[0], pair[1]);
                    let v = [
                        shape.push(up(column.at + a, la), normal, open(below)),
                        shape.push(up(column.at + b, lb), normal, open(below)),
                        shape.push(up(column.at + b, hb), normal, open(above)),
                        shape.push(up(column.at + a, ha), normal, open(above)),
                    ];
                    shape.indices.extend([v[0], v[2], v[1], v[0], v[3], v[2]]);
                }
            }
            // The worn edge, and this edge's share of the head.
            let (a1, b1) = (inset(a, bevel), inset(b, bevel));
            let flat = Vec3::new(-column.tilt.x, 1.0, -column.tilt.y).normalize();
            if fine {
                let round = (normal + flat).normalize();
                let v = [
                    shape.push(up(column.at + a, ta), normal, open(0.8)),
                    shape.push(up(column.at + b, tb), normal, open(0.8)),
                    shape.push(up(column.at + b1, head(b1)), round, open(1.0)),
                    shape.push(up(column.at + a1, head(a1)), round, open(1.0)),
                ];
                shape.indices.extend([v[0], v[2], v[1], v[0], v[3], v[2]]);
            }
            let v = [
                shape.push(up(column.at, column.top - 0.03), flat, open(1.0)),
                shape.push(up(column.at + a1, head(a1)), flat, open(1.0)),
                shape.push(up(column.at + b1, head(b1)), flat, open(1.0)),
            ];
            shape.indices.extend([v[0], v[2], v[1]]);
        }
    }
    shape
}
