//! Which towns the lines join. Each town cell leads on to one other by a
//! rule all share, so towns line up in chains, each joined to the next one
//! along its chain. A rough scout tells whether a line could get there at
//! all. Towns their chain leaves alone ask the towns around them for a free
//! end instead. Only the towns nearby are ever looked at.

use std::{cmp::Reverse, collections::BinaryHeap};

use bevy::prelude::*;

use super::{REACH, RailwayMap, land::STEP};
use crate::terrain::{TerrainHeight, TownMap, WATER_LEVEL, roads::mix};

/// Town cells looked through along a chain for the next town.
pub(super) const SKIP: i32 = 2;
/// Lattice points to a step of the scout, and how many steps it may wander
/// from the box around the towns.
const COARSE: i32 = 4;
const WANDER: i32 = 5;
/// Cost of a metre over the sea.
const SEA: f32 = 12.0;
/// The most a way may cost per metre between the towns.
const WORTH: f32 = 3.5;

/// The town cells a town is joined to: back along its line, and on.
pub(super) type Ends = [Option<IVec2>; 2];

impl RailwayMap {
    fn way(&self, diagonal: i32) -> IVec2 {
        let dice = mix(u64::from(self.seed) << 32 | u64::from(diagonal as u32));
        if dice & 1 == 0 { IVec2::X } else { IVec2::Y }
    }

    /// The cell next along the chain, or before. All cells on one diagonal
    /// lead the same way, so each is led to from just one.
    fn step(&self, cell: IVec2, on: bool) -> IVec2 {
        if on {
            cell + self.way(cell.x + cell.y)
        } else {
            cell - self.way(cell.x + cell.y - 1)
        }
    }

    /// The towns before and after that in `cell` on its chain, where a line
    /// can get to them.
    fn chained(&self, cell: IVec2, height: &TerrainHeight) -> Ends {
        self.chains.get_or_init(cell, || {
            if height.town_in_cell(cell).is_none() {
                return [None; 2];
            }
            [false, true].map(|on| {
                let mut next = cell;
                (0..SKIP)
                    .find_map(|_| {
                        next = self.step(next, on);
                        height.town_in_cell(next).map(|_| next)
                    })
                    .filter(|&next| self.scout(cell, next, height).is_some())
            })
        })
    }

    fn alone(&self, cell: IVec2, height: &TerrainHeight) -> bool {
        self.chained(cell, height) == [None; 2] && height.town_in_cell(cell).is_some()
    }

    /// The nearest town with a free end that a town left alone asks.
    fn asks(&self, cell: IVec2, height: &TerrainHeight) -> Option<IVec2> {
        self.asked.get_or_init(cell, || {
            if !self.alone(cell, height) {
                return None;
            }
            around(cell)
                .filter(|&other| {
                    height.town_in_cell(other).is_some()
                        && self.chained(other, height).contains(&None)
                })
                .filter_map(|other| Some((self.scout(cell, other, height)?, other)))
                .min_by_key(|&(cost, other)| (cost, pair(cell, other)))
                .map(|(_, other)| other)
        })
    }

    /// The nearest of the towns that ask the one in `cell`.
    fn takes(&self, cell: IVec2, height: &TerrainHeight) -> Option<IVec2> {
        around(cell)
            .filter(|&other| self.asks(other, height) == Some(cell))
            .filter_map(|other| Some((self.scout(cell, other, height)?, other)))
            .min_by_key(|&(cost, other)| (cost, pair(cell, other)))
            .map(|(_, other)| other)
    }

    /// The end at which a town left alone joins the one it asks: the other
    /// way round from that one's. Each town asks a nearer one than it is
    /// asked by, so this ends.
    fn asking_end(&self, cell: IVec2, height: &TerrainHeight) -> usize {
        match self.asks(cell, height) {
            Some(other) if self.asks(other, height) == Some(cell) => {
                usize::from((cell.x, cell.y) < (other.x, other.y))
            }
            Some(other) => 1 - self.free_end(other, height),
            None => 1,
        }
    }

    /// The end at which a town takes the one that asks it.
    fn free_end(&self, cell: IVec2, height: &TerrainHeight) -> usize {
        match self.chained(cell, height) {
            [None, None] => 1 - self.asking_end(cell, height),
            [None, _] => 0,
            _ => 1,
        }
    }

    /// The town the line on from that of `cell` leads to. Unlike `joined`
    /// it looks at the towns around only where the chain does not go on.
    pub(super) fn next(&self, cell: IVec2, height: &TerrainHeight) -> Option<IVec2> {
        (self.chained(cell, height)[1]).or_else(|| self.joined(cell, height)[1])
    }

    /// Finds what the town of `cell` is joined to, for later use.
    pub(in crate::terrain) fn join(&self, cell: IVec2, height: &TerrainHeight) {
        self.next(cell, height);
    }

    /// The towns that of `cell` is joined to.
    pub(super) fn joined(&self, cell: IVec2, height: &TerrainHeight) -> Ends {
        self.joined.get_or_init(cell, || {
            let mut ends = self.chained(cell, height);
            if height.town_in_cell(cell).is_none() || !ends.contains(&None) {
                return ends;
            }
            let asked = self.asks(cell, height);
            if let Some(other) = asked.filter(|&other| self.takes(other, height) == Some(cell)) {
                ends[self.asking_end(cell, height)] = Some(other);
            }
            if let Some(other) = self
                .takes(cell, height)
                .filter(|other| asked != Some(*other))
            {
                ends[self.free_end(cell, height)] = Some(other);
            }
            ends
        })
    }

    /// Town cells whose line on may reach the square
    /// from `low` to `high`, told without looking at any town.
    pub(in crate::terrain) fn starts_near(
        &self,
        low: Vec2,
        high: Vec2,
    ) -> impl Iterator<Item = IVec2> {
        let first = TownMap::cell_of(low - REACH);
        let last = TownMap::cell_of(high + REACH);
        let reaches =
            move |a: IVec2, b: IVec2| a.min(b).cmple(last).all() && a.max(b).cmpge(first).all();
        let (from, to) = (first - SKIP, last + SKIP);
        (from.x..=to.x)
            .flat_map(move |x| (from.y..=to.y).map(move |z| IVec2::new(x, z)))
            .filter(move |&cell| {
                let end = (0..SKIP).fold(cell, |cell, _| self.step(cell, true));
                reaches(cell, end) || reaches(cell - 1, cell + 1)
            })
    }

    /// Roughly what a line between the towns of two cells would cost, or
    /// `None` if it could not get there or would be out of all proportion.
    fn scout(&self, a: IVec2, b: IVec2, height: &TerrainHeight) -> Option<u32> {
        let (a, b) = pair(a, b);
        self.scouted.get_or_init((a, b), || {
            let center = |cell| Some(height.town_in_cell(cell)?.site.center);
            let (from, to) = (center(a.into())?, center(b.into())?);
            self.search(from, to, height)
        })
    }

    fn search(&self, from: Vec2, to: Vec2, height: &TerrainHeight) -> Option<u32> {
        let side = STEP * COARSE as f32;
        let cell_of = |at: Vec2| (at / side).round().as_ivec2();
        let (start, goal) = (cell_of(from), cell_of(to));
        let (low, high) = (start.min(goal) - WANDER, start.max(goal) + WANDER);
        let size = high - low + 1;
        let index = |cell: IVec2| {
            let cell = cell - low;
            (cell.y * size.x + cell.x) as usize
        };
        // Only the lie of the land: its rivers, lakes and places are dear to
        // find, and most of it no line will ever come near.
        let mut land = vec![f32::NAN; (size.x * size.y) as usize];
        let mut ground = |cell: IVec2| {
            let known = &mut land[index(cell)];
            if known.is_nan() {
                *known = height.route_base(cell.as_vec2() * side).0;
            }
            *known
        };
        let most = (from.distance(to) * WORTH) as u32;
        let mut best = vec![u32::MAX; (size.x * size.y) as usize];
        best[index(start)] = 0;
        let mut open = BinaryHeap::from([(Reverse(0), start.x, start.y)]);
        while let Some((Reverse(cost), x, z)) = open.pop() {
            let cell = IVec2::new(x, z);
            if cell == goal {
                return Some(cost);
            }
            if cost > best[index(cell)] || cost > most {
                continue;
            }
            let here = ground(cell);
            for next in around(cell) {
                if next.cmplt(low).any() || next.cmpgt(high).any() {
                    continue;
                }
                let there = ground(next);
                let wet = if there < WATER_LEVEL { SEA } else { 1.0 };
                let length = (next - cell).as_vec2().length() * side;
                let grade = (there.max(WATER_LEVEL) - here.max(WATER_LEVEL)).abs() / length;
                let step = length * (1.0 + (grade / 0.05).powi(2)).min(8.0).max(wet);
                let total = cost + step as u32;
                if total < best[index(next)] {
                    best[index(next)] = total;
                    open.push((Reverse(total), next.x, next.y));
                }
            }
        }
        None
    }
}

fn around(cell: IVec2) -> impl Iterator<Item = IVec2> {
    (-1..=1)
        .flat_map(|x| (-1..=1).map(move |z| IVec2::new(x, z)))
        .filter(|&off| off != IVec2::ZERO)
        .map(move |off| cell + off)
}

/// The two cells in one order, whichever comes first.
fn pair(a: IVec2, b: IVec2) -> ((i32, i32), (i32, i32)) {
    let (a, b) = ((a.x, a.y), (b.x, b.y));
    (a.min(b), a.max(b))
}
