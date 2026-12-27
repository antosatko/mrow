//! Railways between towns: double-tracked lines from station to station,
//! laid before the roads, which rise or dip to cross them. `network.rs` picks
//! the towns to join, `stops.rs` places a town's station, `route.rs` finds
//! the way between two and `line.rs` gives it its curves and heights. A line
//! is made of road points, so the ground is cut, banked and bored for it as
//! for a road; it is indexed per 64 m cell like them.

mod bed;
mod crossings;
mod land;
mod line;
mod network;
mod route;
mod stops;

use std::{collections::HashMap, sync::Arc};

use bevy::prelude::*;

pub(super) use bed::Bed;
pub(crate) use crossings::Crossing;
pub use line::{Line, SIDE};
pub use stops::{PLATFORM, PLATFORM_TOP, Stop};

use super::{
    CHUNK_SIZE, SiteKind, TerrainHeight, TownMap,
    once_map::OnceMap,
    roads::{Bore, Bridge, RoadPoint, RoadSegment, Tunnel},
};

/// Height of the rails' tops above the bed, the ground's height under them.
pub const RAIL_TOP: f32 = 0.5;
/// How far a line may wander from the box around its two stations.
const MARGIN: f32 = 700.0;
/// The same from the box around its two towns.
const REACH: f32 = MARGIN + SiteKind::Town.radius() + 200.0;
/// Height of the bed over a river's surface.
const OVER_WATER: f32 = 3.2;
/// Side of the squares lines are indexed per, in metres.
const TILE: f32 = 1024.0;
/// Rings of town cells a station is searched for in.
const STOP_RINGS: i32 = 3;
const PER_TILE: i32 = (TILE / CHUNK_SIZE) as i32;

/// What lines there are on one 64 m cell.
#[derive(Default)]
pub struct RailCell {
    /// The parts that shape its ground.
    segments: Vec<RoadSegment>,
    /// The lines with track on it, and the points it starts and ends at.
    pub track: Vec<(Arc<Line>, usize, usize)>,
    /// The bridge decks whose middle is on it, and the tunnels with their
    /// middle or a portal on it.
    pub bridges: Vec<Bridge>,
    pub tunnels: Vec<Tunnel>,
    /// The stations whose ground reaches it.
    pub stops: Vec<Stop>,
}

/// The railways of one world seed, laid and indexed on demand.
pub struct RailwayMap {
    seed: u32,
    lattice: land::Lattice,
    chains: OnceMap<IVec2, network::Ends>,
    asked: OnceMap<IVec2, Option<IVec2>>,
    joined: OnceMap<IVec2, network::Ends>,
    /// What a line between two town cells would cost, keyed in one order.
    scouted: OnceMap<((i32, i32), (i32, i32)), Option<u32>>,
    stops: OnceMap<IVec2, Option<Stop>>,
    /// The way and the line on from the town in each town cell.
    routes: OnceMap<IVec2, Option<Arc<[Vec2]>>>,
    lines: OnceMap<IVec2, Option<Arc<Line>>>,
    tiles: OnceMap<IVec2, Arc<HashMap<IVec2, Arc<RailCell>>>>,
}

impl RailwayMap {
    pub fn new(seed: u32) -> Self {
        Self {
            seed,
            lattice: land::Lattice::default(),
            chains: OnceMap::default(),
            asked: OnceMap::default(),
            joined: OnceMap::default(),
            scouted: OnceMap::default(),
            stops: OnceMap::default(),
            routes: OnceMap::default(),
            lines: OnceMap::default(),
            tiles: OnceMap::default(),
        }
    }

    /// The station of the town in town cell `cell`, if a line reaches it.
    pub(super) fn stop(&self, cell: IVec2, height: &TerrainHeight) -> Option<Stop> {
        if !height.features.railways {
            return None;
        }
        self.stops.get_or_init(cell, || {
            let town = height.town_in_cell(cell)?;
            let joined = self.joined(cell, height);
            let ends = joined.map(|cell| Some(height.town_in_cell(cell?)?.site.center));
            stops::place(&town, ends, &self.lattice, height)
        })
    }

    /// The way on from the town in `cell` to the next, if there is one.
    fn route(&self, cell: IVec2, height: &TerrainHeight) -> Option<Arc<[Vec2]>> {
        let next = self.next(cell, height)?;
        self.routes.get_or_init(cell, || {
            let (from, to) = (self.stop(cell, height)?, self.stop(next, height)?);
            route::route(&self.lattice, &from, &to, height).map(Arc::from)
        })
    }

    /// The line on from the town in `cell` to the next, if one can be laid.
    pub(super) fn line(&self, cell: IVec2, height: &TerrainHeight) -> Option<Arc<Line>> {
        let next = self.next(cell, height)?;
        self.lines.get_or_init(cell, || {
            let run = self.route(cell, height)?;
            let ends = [self.stop(cell, height)?, self.stop(next, height)?];
            let before = self.joined(cell, height)[0];
            let goes_on = [
                before.is_some_and(|before| self.route(before, height).is_some()),
                self.route(next, height).is_some(),
            ];
            Some(Arc::new(Line::lay(ends, goes_on, &run, height)))
        })
    }

    /// The town cells whose line on may reach the square from `low` to
    /// `high`, by the towns it joins.
    pub(super) fn cells_near(&self, low: Vec2, high: Vec2, height: &TerrainHeight) -> Vec<IVec2> {
        if !height.features.railways {
            return Vec::new();
        }
        self.starts_near(low, high)
            .filter(|&cell| {
                let center = |cell| Some(height.town_in_cell(cell)?.site.center);
                let Some(a) = center(cell) else {
                    return false;
                };
                let Some(b) = self.next(cell, height).and_then(center) else {
                    return false;
                };
                (a.min(b) - REACH).cmple(high).all() && (a.max(b) + REACH).cmpge(low).all()
            })
            .collect()
    }

    /// The lines that may reach the square from `low` to `high`.
    pub fn lines_near(&self, low: Vec2, high: Vec2, height: &TerrainHeight) -> Vec<Arc<Line>> {
        (self.cells_near(low, high, height).into_iter())
            .filter_map(|cell| self.line(cell, height))
            .collect()
    }

    /// The station nearest `from` that has a line, or with `through` one on to
    /// both sides, looked for while `go_on`.
    pub fn nearest_stop(
        &self,
        from: Vec2,
        through: bool,
        height: &TerrainHeight,
        go_on: impl Fn() -> bool,
    ) -> Option<Stop> {
        let home = TownMap::cell_of(from);
        let mut best: Option<Stop> = None;
        for ring in 0..=STOP_RINGS {
            for x in -ring..=ring {
                for z in -ring..=ring {
                    if x.abs().max(z.abs()) != ring {
                        continue;
                    }
                    if !go_on() {
                        return None;
                    }
                    let cell = home + IVec2::new(x, z);
                    let Some(stop) = self.stop(cell, height) else {
                        continue;
                    };
                    let away = |stop: &Stop| stop.middle.xz().distance(from);
                    if best.as_ref().is_none_or(|best| away(&stop) < away(best)) {
                        let on = self.line(cell, height).is_some();
                        let before = || {
                            (self.joined(cell, height)[0])
                                .is_some_and(|before| self.line(before, height).is_some())
                        };
                        if !(if through {
                            on && before()
                        } else {
                            on || before()
                        }) {
                            continue;
                        }
                        best = Some(stop);
                    }
                }
            }
            // One a ring further out can still be nearer than the first.
            if best.is_some() && ring > 0 {
                break;
            }
        }
        best
    }

    /// The lines on the 64 m cell `cell`.
    pub fn on(&self, cell: IVec2, height: &TerrainHeight) -> Option<Arc<RailCell>> {
        if !height.features.railways {
            return None;
        }
        let tile = cell.div_euclid(IVec2::splat(PER_TILE));
        self.tiles
            .get_or_init(tile, || Arc::new(self.index(tile, height)))
            .get(&cell)
            .cloned()
    }

    fn index(&self, tile: IVec2, height: &TerrainHeight) -> HashMap<IVec2, Arc<RailCell>> {
        let (first, last) = (tile * PER_TILE, (tile + 1) * PER_TILE - 1);
        let low = tile.as_vec2() * TILE;
        let mut cells: HashMap<IVec2, RailCell> = HashMap::new();
        let cell_of = |at: Vec2| (at / CHUNK_SIZE).floor().as_ivec2();
        let within = |cell: IVec2| cell.cmpge(first).all() && cell.cmple(last).all();
        for line in self.lines_near(low, low + TILE, height) {
            for (i, pair) in line.points().windows(2).enumerate() {
                let segment = RoadSegment::between(pair[0], pair[1]);
                let (from, to) = segment.bounds();
                let (from, to) = (cell_of(from).max(first), cell_of(to).min(last));
                for x in from.x..=to.x {
                    for z in from.y..=to.y {
                        let cell = cells.entry(IVec2::new(x, z)).or_default();
                        cell.segments.push(segment);
                    }
                }
                let cell = cell_of(pair[0].position.midpoint(pair[1].position));
                if !within(cell) {
                    continue;
                }
                let track = &mut cells.entry(cell).or_default().track;
                match track.last_mut() {
                    Some((on, _, end)) if Arc::ptr_eq(on, &line) && *end == i => *end = i + 1,
                    _ => track.push((line.clone(), i, i + 1)),
                }
            }
            for stop in line.stops {
                let (from, to) = stop.bounds();
                let (from, to) = (cell_of(from).max(first), cell_of(to).min(last));
                for x in from.x..=to.x {
                    for z in from.y..=to.y {
                        let stops = &mut cells.entry(IVec2::new(x, z)).or_default().stops;
                        if !stops.contains(&stop) {
                            stops.push(stop);
                        }
                    }
                }
            }
            for bridge in line.bridges() {
                let cell = cell_of(bridge.start.midpoint(bridge.end).xz());
                if within(cell) {
                    cells.entry(cell).or_default().bridges.push(bridge);
                }
            }
            for tunnel in line.road.tunnels(height) {
                for cell in tunnel.cells().into_iter().filter(|cell| within(*cell)) {
                    let tunnels = &mut cells.entry(cell).or_default().tunnels;
                    tunnels.push(tunnel.clone());
                }
            }
        }
        let cells = cells.into_iter();
        cells.map(|(at, cell)| (at, Arc::new(cell))).collect()
    }

    /// What the railway makes of the ground at `point`.
    pub(super) fn bed(&self, point: Vec2, height: &TerrainHeight) -> Option<Bed> {
        self.at(point, height)?.bed(point)
    }

    fn at(&self, point: Vec2, height: &TerrainHeight) -> Option<Arc<RailCell>> {
        self.on((point / CHUNK_SIZE).floor().as_ivec2(), height)
    }

    pub(super) fn bore(&self, point: Vec2, height: &TerrainHeight) -> Option<Bore> {
        Bore::among(&self.at(point, height)?.segments, point)
    }

    /// Whether track in the open or a station lies within `margin` metres of
    /// `point`; for less than 60 m.
    pub(super) fn near(&self, point: Vec2, margin: f32, height: &TerrainHeight) -> bool {
        self.bed(point, height).is_some_and(|bed| {
            bed.track.is_some_and(|track| track.distance < margin)
                || bed.stop.is_some_and(|stop| stop.covers(point, margin))
        })
    }

    /// Which way the nearest track runs, a unit vector, if there is any in
    /// the open within `margin` metres of `point`; for less than 60 m.
    pub(super) fn heading(&self, point: Vec2, margin: f32, height: &TerrainHeight) -> Option<Vec2> {
        let cell = self.at(point, height)?;
        let (distance, segment) = (cell.segments.iter())
            .map(|segment| (segment.distance(point), segment))
            .min_by(|a, b| a.0.total_cmp(&b.0))?;
        let [from, to] = segment.ends();
        (distance < margin && from.tunnel <= 0.0)
            .then(|| (to.position - from.position).normalize_or_zero())
    }

    /// Whether `point` is in a station's yard, or at its edge.
    pub(super) fn in_yard(&self, point: Vec2, height: &TerrainHeight) -> bool {
        self.bed(point, height)
            .is_some_and(|bed| bed.stop.is_some_and(|stop| stop.covers(point, 6.0)))
    }

    /// The points of the lines that may reach a square, for what keeps clear
    /// of them.
    pub(super) fn points_near(
        &self,
        low: Vec2,
        high: Vec2,
        height: &TerrainHeight,
    ) -> Vec<Vec<RoadPoint>> {
        let lines = self.lines_near(low, high, height);
        lines.iter().map(|line| line.points().to_vec()).collect()
    }
}

impl RailCell {
    /// Whether a tunnel is under or near it.
    pub(super) fn bored(&self) -> bool {
        self.segments.iter().any(RoadSegment::bored)
    }
}
