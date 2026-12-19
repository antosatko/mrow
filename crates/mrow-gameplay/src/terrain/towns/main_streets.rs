//! A town's main streets: cheapest paths over the hill join the market, the
//! old villages the town grew over, and the ways out, preferring streets
//! already there so they merge and fork, and a ring closes around the old
//! town. Near the rim each way out runs dead straight, so the road between
//! places that comes in along it fits.

use std::{
    cmp::Reverse,
    collections::{BTreeMap, BinaryHeap, HashSet},
};

use bevy::prelude::*;
use noise::{NoiseFn, Perlin};

use super::{Layout, REACH, geometry::simplify, land::Land, river, stream};

/// Grid spacing of the search, in metres.
const CELL: f32 = 10.0;
const GATES: usize = 5;
/// Least angle between two ways out.
const APART: f32 = 0.8;
const VILLAGES: usize = 3;
/// Share of a new street's cost that following an existing one costs.
const REUSE: f32 = 0.45;
/// How much streets wander off the direct way.
const WANDER: f32 = 1.1;
/// Radius of the ring, as a share of the town's.
const RING: f32 = 0.45;
/// Where the ways out become straight, as a share of the town's radius.
pub(super) const STRAIGHT: f32 = 0.74;
const SMOOTHING: usize = 12;

/// An old village the town grew over.
pub(super) struct Village {
    pub at: Vec2,
    pub radius: f32,
}

pub(super) struct MainStreets {
    pub villages: Vec<Village>,
    /// Unit vectors from the centre along each way out.
    pub gates: Vec<Vec2>,
    pub lines: Vec<Vec<Vec2>>,
}

pub(super) fn main_streets(layout: &Layout, land: &Land) -> Option<MainStreets> {
    let radius = layout.radius;
    let mut rng = stream(layout.seed, 12, Vec2::ZERO);
    let mut villages: Vec<Village> = Vec::new();
    for _ in 0..200 {
        let at = Vec2::from_angle(rng.unit() * std::f32::consts::TAU)
            * radius
            * (0.42 + 0.26 * rng.unit());
        if at.length() > layout.outline.reach(at) * 0.75 {
            continue;
        }
        let water = (layout.river.as_ref()).map_or(f32::INFINITY, |r| r.outside(at));
        if water < 40.0 {
            continue;
        }
        let size = radius * (0.2 + 0.1 * rng.unit());
        if villages.len() < VILLAGES && villages.iter().all(|v| v.at.distance(at) > radius * 0.5) {
            villages.push(Village { at, radius: size });
        }
    }
    let mut router = Router::new(layout, land);
    let mut order: Vec<&Village> = villages.iter().collect();
    order.sort_by(|a, b| a.at.length().total_cmp(&b.at.length()));
    for village in order {
        router.route(Vec2::ZERO, village.at, REUSE);
    }
    let mut ways = layout.outline.open_ways();
    let mut gates: Vec<Vec2> = Vec::new();
    while gates.len() < GATES && !ways.is_empty() {
        let gate = ways[(rng.unit() * ways.len() as f32) as usize % ways.len()];
        ways.retain(|way| way.angle_to(gate).abs() > APART);
        gates.push(gate);
    }
    if gates.len() < 2 {
        return None;
    }
    for gate in &gates {
        router.route(Vec2::ZERO, *gate * radius * STRAIGHT, REUSE);
    }
    let wobble = Perlin::new(layout.seed as u32 ^ 13);
    const STOPS: usize = 14;
    let ring: Vec<Vec2> = (0..STOPS)
        .map(|i| {
            let out = Vec2::from_angle(i as f32 / STOPS as f32 * std::f32::consts::TAU);
            let wave = wobble.get([f64::from(out.x) * 1.1, f64::from(out.y) * 1.1 + 3.0]) as f32;
            let wanted = radius * RING * (1.0 + 0.28 * wave);
            out * wanted.min(layout.outline.reach(out) * 0.7)
        })
        .collect();
    for i in 0..STOPS {
        if rng.unit() < 0.92 {
            router.route(ring[i], ring[(i + 1) % STOPS], 0.7);
        }
    }
    let pins: Vec<usize> = std::iter::once(Vec2::ZERO)
        .chain(gates.iter().map(|gate| *gate * radius * STRAIGHT))
        .map(|at| router.index(at))
        .collect();
    let mut lines = router.lines(&pins);
    // The search works on a grid: step from its points to the exact ones.
    for gate in &gates {
        let start = *gate * radius * STRAIGHT;
        lines.push(vec![
            router.at(router.index(start)),
            start,
            *gate * (REACH + 20.0),
        ]);
    }
    Some(MainStreets {
        villages,
        gates,
        lines,
    })
}

struct Router {
    side: usize,
    heights: Vec<f32>,
    /// Cost per metre of open ground.
    cost: Vec<f32>,
    street: Vec<bool>,
    beside: Vec<bool>,
    links: HashSet<(usize, usize)>,
}

/// A search cost, ordered for the heap.
#[derive(PartialEq)]
struct Cost(f32);

impl Eq for Cost {}
impl PartialOrd for Cost {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Cost {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0.total_cmp(&other.0)
    }
}

impl Router {
    fn new(layout: &Layout, land: &Land) -> Self {
        let side = 2 * (layout.radius / CELL).ceil() as usize + 1;
        let mut router = Self {
            side,
            heights: Vec::new(),
            cost: Vec::new(),
            street: vec![false; side * side],
            beside: vec![false; side * side],
            links: HashSet::new(),
        };
        let noise = Perlin::new(layout.seed as u32 ^ 11);
        for i in 0..side * side {
            let at = router.at(i);
            let wave = |scale: f64| {
                noise.get([f64::from(at.x) / scale + 0.3, f64::from(at.y) / scale + 0.7]) as f32
            };
            let rough = 0.35 + wave(200.0) + 0.5 * wave(90.0);
            router.heights.push(land.height(at));
            let outside = at.length() > layout.outline.reach(at) - 25.0;
            let mut cost = 1.0 + WANDER * rough.max(0.0);
            // Rivers are crossed, by few and short bridges, not followed.
            let water = (layout.river.as_ref()).map_or(f32::INFINITY, |r| r.outside(at));
            if water < river::WALL + 4.0 {
                cost *= 25.0;
            }
            router.cost.push(if outside { cost * 60.0 } else { cost });
        }
        router
    }

    fn at(&self, index: usize) -> Vec2 {
        let half = (self.side / 2) as f32;
        (Vec2::new((index % self.side) as f32, (index / self.side) as f32) - half) * CELL
    }

    fn index(&self, at: Vec2) -> usize {
        let most = self.side as f32 - 1.0;
        let cell = (at / CELL + (self.side / 2) as f32)
            .round()
            .clamp(Vec2::ZERO, Vec2::splat(most));
        cell.y as usize * self.side + cell.x as usize
    }

    /// Lays the cheapest street from `from` to `to`; `reuse` is the share of
    /// the full cost that running along an existing one costs.
    fn route(&mut self, from: Vec2, to: Vec2, reuse: f32) {
        // Steps to the neighbours and to a knight's move away, so streets
        // are not held to eight directions.
        const MOVES: [(i32, i32); 16] = [
            (1, 0),
            (0, 1),
            (-1, 0),
            (0, -1),
            (1, 1),
            (-1, 1),
            (-1, -1),
            (1, -1),
            (2, 1),
            (1, 2),
            (-1, 2),
            (-2, 1),
            (-2, -1),
            (-1, -2),
            (1, -2),
            (2, -1),
        ];
        let (start, goal) = (self.index(from), self.index(to));
        let side = self.side as i32;
        let mut best = vec![f32::INFINITY; self.cost.len()];
        let mut came = vec![usize::MAX; self.cost.len()];
        best[start] = 0.0;
        let mut open = BinaryHeap::from([Reverse((Cost(0.0), start))]);
        while let Some(Reverse((Cost(cost), cell))) = open.pop() {
            if cell == goal {
                break;
            }
            if cost > best[cell] {
                continue;
            }
            let (x, z) = (cell as i32 % side, cell as i32 / side);
            for (dx, dz) in MOVES {
                let (nx, nz) = (x + dx, z + dz);
                if nx < 0 || nz < 0 || nx >= side || nz >= side {
                    continue;
                }
                let next = (nz * side + nx) as usize;
                let length = Vec2::new(dx as f32, dz as f32).length() * CELL;
                let grade = (self.heights[next] - self.heights[cell]) / length;
                let mut step = length * self.cost[next] * (1.0 + 60.0 * grade * grade);
                if self.links.contains(&(cell.min(next), cell.max(next))) {
                    step *= reuse;
                } else if self.beside[next] && !self.street[next] {
                    // Join a street or keep well off it.
                    step *= 1.7;
                }
                if cost + step < best[next] {
                    best[next] = cost + step;
                    came[next] = cell;
                    open.push(Reverse((Cost(cost + step), next)));
                }
            }
        }
        if came[goal] == usize::MAX {
            return;
        }
        let mut cell = goal;
        loop {
            self.street[cell] = true;
            let (x, z) = (cell as i32 % side, cell as i32 / side);
            for nz in (z - 4).max(0)..=(z + 4).min(side - 1) {
                for nx in (x - 4).max(0)..=(x + 4).min(side - 1) {
                    self.beside[(nz * side + nx) as usize] = true;
                }
            }
            if cell == start {
                break;
            }
            let last = came[cell];
            self.links.insert((cell.min(last), cell.max(last)));
            cell = last;
        }
    }

    /// The streets as lines between forks. The whole net is relaxed at
    /// once, all but `pins`, so shared stretches stay shared and forks
    /// settle into natural shapes.
    fn lines(&self, pins: &[usize]) -> Vec<Vec<Vec2>> {
        let mut near: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        let mut links: Vec<_> = self.links.iter().copied().collect();
        links.sort_unstable();
        for (a, b) in links {
            near.entry(a).or_default().push(b);
            near.entry(b).or_default().push(a);
        }
        let mut at: BTreeMap<usize, Vec2> =
            near.keys().map(|&cell| (cell, self.at(cell))).collect();
        for _ in 0..SMOOTHING {
            at = at
                .iter()
                .map(|(cell, here)| {
                    let around = &near[cell];
                    if around.len() < 2 || pins.contains(cell) {
                        return (*cell, *here);
                    }
                    let sum: Vec2 = around.iter().map(|next| at[next]).sum();
                    (*cell, (*here + sum / around.len() as f32) / 2.0)
                })
                .collect();
        }
        let mut seen = HashSet::new();
        let mut lines = Vec::new();
        // From every fork and end first; what is left are closed rings.
        for forks in [true, false] {
            for (&start, around) in &near {
                if forks && around.len() == 2 {
                    continue;
                }
                for &first in around {
                    if seen.contains(&(start.min(first), start.max(first))) {
                        continue;
                    }
                    let (mut last, mut cell) = (start, first);
                    let mut line = vec![at[&start]];
                    loop {
                        seen.insert((last.min(cell), last.max(cell)));
                        line.push(at[&cell]);
                        let &[a, b] = &near[&cell][..] else {
                            break;
                        };
                        let next = if a == last { b } else { a };
                        if cell == start || seen.contains(&(cell.min(next), cell.max(next))) {
                            break;
                        }
                        (last, cell) = (cell, next);
                    }
                    lines.push(simplify(&line, 1.0));
                }
            }
        }
        lines
    }
}
