//! Roads between places of interest. Two sites are joined when they are
//! close enough and no third site is nearer to both (a relative
//! neighbourhood graph, so roads branch rather than criss-cross). Each road
//! is routed over the terrain (`route.rs`), given a smooth height profile
//! with bridges over rivers (`profile.rs`) and railings where a car might
//! leave it (`railings.rs`), cached per pair of sites, and
//! indexed per 64 m cell like the water. From these, winding roads climb to
//! the forecast stations (`climb.rs`). Sampling a point gives the nearest
//! road (`sample.rs`); the height field cuts the road into hillsides, with a rocky wall
//! on the uphill side, and raises it on embankments over dips.

mod climb;
mod profile;
mod railings;
mod ramps;
mod route;
mod sample;
mod trunk;
mod way;

pub use railings::Rail;
pub use ramps::{Ramp, TRUCK_WIDTH};
pub use sample::RoadSample;

use std::{
    collections::HashMap,
    sync::{Arc, OnceLock, PoisonError, RwLock},
};

use bevy::prelude::*;

use super::{CHUNK_SIZE, Site, SiteMap, TerrainHeight, smoothstep};

/// Half the width of the driven surface, in metres.
pub const HALF_WIDTH: f32 = 3.5;
/// Flat ground on each side of the surface before a cut or an embankment.
pub(super) const SHOULDER: f32 = 1.5;
/// Longest straight distance between two sites a road joins, in metres.
const MAX_LENGTH: f32 = 1500.0;
/// How far a road may wander from the straight line between its sites.
const ROUTE_MARGIN: f32 = 300.0;
/// How far from its centre line a road shapes the ground.
const INFLUENCE: f32 = 70.0;
/// Side of the square roads are indexed per, in metres.
pub(super) const TILE: f32 = 1024.0;
/// Side of an index cell; the same as a terrain chunk.
const CELL: f32 = CHUNK_SIZE;

/// Percent of raised stretches that get a railing.
const RAILED: u64 = 80;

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
}

/// A road from one site to another.
#[derive(Clone, Debug, Default)]
pub struct Road {
    pub points: Vec<RoadPoint>,
    /// Whether each point wants a railing on its right and left side.
    rails: [Vec<bool>; 2],
    /// Whether it climbs to a forecast station; it starts at the station.
    pub climb: bool,
}

impl Road {
    /// The ramp truck parked on this road, if it has one.
    pub fn ramp(&self) -> Option<Ramp> {
        ramps::ramp(self)
    }

    /// The bridges along this road: each deck's two ends, at surface height.
    pub fn bridges(&self) -> Vec<Bridge> {
        let mut bridges = Vec::new();
        let mut start = None;
        for (index, point) in self.points.iter().enumerate() {
            match (point.bridge, start) {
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
        }
    }
}

/// A bridge deck from `start` to `end` (world points on the road surface).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bridge {
    pub start: Vec3,
    pub end: Vec3,
}

/// Two neighbouring points of a road.
#[derive(Clone, Copy, Debug)]
pub struct RoadSegment(RoadPoint, RoadPoint);

impl RoadSegment {
    /// Distance from `point` to this segment, and the road there.
    fn nearest(&self, point: Vec2) -> (f32, RoadPoint) {
        let (a, b) = (self.0, self.1);
        let along = b.position - a.position;
        let t =
            ((point - a.position).dot(along) / along.length_squared().max(1e-6)).clamp(0.0, 1.0);
        let position = a.position + along * t;
        (
            point.distance(position),
            RoadPoint {
                position,
                height: a.height + (b.height - a.height) * t,
                bridge: a.bridge && b.bridge,
                track: a.track + (b.track - a.track) * t,
            },
        )
    }

    fn bounds(&self) -> (Vec2, Vec2) {
        let margin = Vec2::splat(INFLUENCE);
        (
            self.0.position.min(self.1.position) - margin,
            self.0.position.max(self.1.position) + margin,
        )
    }
}

/// The roads of one world seed, routed and indexed on demand.
#[derive(Default)]
pub struct RoadMap {
    routed: RwLock<HashMap<(IVec2, IVec2), Option<Arc<Road>>>>,
    roads: RwLock<HashMap<(IVec2, IVec2), Option<Arc<Road>>>>,
    cells: RwLock<HashMap<IVec2, Arc<[RoadSegment]>>>,
    bridges: RwLock<HashMap<IVec2, Arc<[Bridge]>>>,
    ramps: RwLock<HashMap<IVec2, Arc<[Ramp]>>>,
    rails: RwLock<HashMap<IVec2, Arc<[Rail]>>>,
    climbs: RwLock<HashMap<IVec2, Arc<OnceLock<Option<Arc<Road>>>>>>,
}

impl RoadMap {
    /// The road segments that shape the 64 m cell `cell`.
    pub fn segments(&self, cell: IVec2, height: &TerrainHeight) -> Arc<[RoadSegment]> {
        if let Some(found) = self
            .cells
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&cell)
        {
            return found.clone();
        }
        self.index_tile(cell, height);
        self.cells
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&cell)
            .cloned()
            .unwrap_or_else(|| Arc::from([]))
    }

    /// The bridges whose middle is in the 64 m cell `cell`.
    pub fn bridges(&self, cell: IVec2, height: &TerrainHeight) -> Arc<[Bridge]> {
        self.segments(cell, height);
        self.bridges
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&cell)
            .cloned()
            .unwrap_or_else(|| Arc::from([]))
    }

    /// The ramp trucks whose ramp foot is in the 64 m cell `cell`.
    pub fn ramps(&self, cell: IVec2, height: &TerrainHeight) -> Arc<[Ramp]> {
        self.segments(cell, height);
        self.ramps
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&cell)
            .cloned()
            .unwrap_or_else(|| Arc::from([]))
    }

    /// The lengths of railing whose middle is in the 64 m cell `cell`.
    pub fn rails(&self, cell: IVec2, height: &TerrainHeight) -> Arc<[Rail]> {
        self.segments(cell, height);
        self.rails
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&cell)
            .cloned()
            .unwrap_or_else(|| Arc::from([]))
    }

    /// The nearest road to `point` within its reach, if any.
    pub fn sample(&self, point: Vec2, height: &TerrainHeight) -> Option<RoadSample> {
        let cell = (point / CELL).floor().as_ivec2();
        let mut best: Option<RoadSample> = None;
        let (mut below, mut above) = (f32::INFINITY, f32::NEG_INFINITY);
        for segment in self.segments(cell, height).iter() {
            let (distance, road) = segment.nearest(point);
            if !road.bridge && distance < INFLUENCE {
                let out = (distance - HALF_WIDTH - SHOULDER).max(0.0);
                let fade = smoothstep(INFLUENCE * 0.7, INFLUENCE, distance) * 1000.0;
                let (cut, fill) = sample::slopes(road.track);
                below = below.min(road.height + out * cut + fade);
                above = above.max(road.height - out * fill - fade);
            }
            if distance < INFLUENCE && best.is_none_or(|b| distance < b.distance) {
                best = Some(RoadSample {
                    distance,
                    height: road.height,
                    bridge: road.bridge,
                    track: road.track,
                    below,
                    above,
                });
            }
        }
        best.map(|best| RoadSample {
            below,
            above,
            ..best
        })
    }

    /// The roads near `center` (within `radius` of their sites), for the
    /// console and the map export.
    pub fn roads_near(&self, center: Vec2, radius: f32, height: &TerrainHeight) -> Vec<Arc<Road>> {
        let sites = sites_within(height, center, radius + MAX_LENGTH);
        let mut roads = Vec::new();
        for (index, a) in sites.iter().enumerate() {
            for b in &sites[index + 1..] {
                if a.1.center.distance(center) > radius && b.1.center.distance(center) > radius {
                    continue;
                }
                if let Some(road) = self.road(a, b, height) {
                    roads.push(road);
                }
            }
        }
        let (low, high) = (center - radius, center + radius);
        let stations = climb::stations_near(low, high, height);
        roads.extend(stations.filter_map(|(cell, _)| self.climb(cell, height)));
        roads
    }

    /// The road joining two sites, cached; `None` when the pair is not
    /// joined or no route was found. Near each end it follows any road
    /// from that site that was keyed before it, so roads leaving a place
    /// the same way share one trunk and fork (`trunk.rs`).
    fn road(
        &self,
        a: &(IVec2, Site),
        b: &(IVec2, Site),
        height: &TerrainHeight,
    ) -> Option<Arc<Road>> {
        let (a, b) = ordered(a, b);
        let key = (a.0, b.0);
        if let Some(known) = self
            .roads
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&key)
        {
            return known.clone();
        }
        let road = self.own(a, b, height).map(|_| {
            let mut points = self.branch(a, b, height);
            points.reverse();
            points = self.branch_points(b, a, points, height);
            points.reverse();
            // Joins can leave two points in one place: drop the repeat.
            points.dedup_by(|next, kept| kept.position.distance(next.position) < 0.5);
            let rails = railings::wanted(&points, &[&a.1, &b.1], height, RAILED, railings::BEND);
            Arc::new(Road {
                points,
                rails,
                climb: false,
            })
        });
        self.roads
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .entry(key)
            .or_insert(road)
            .clone()
    }

    /// The road from `end` to `other`, starting at `end`, following the
    /// roads from `end` keyed before it near `end`. Only roads leaving the
    /// same site are looked at, so this stays local.
    fn branch(
        &self,
        end: &(IVec2, Site),
        other: &(IVec2, Site),
        height: &TerrainHeight,
    ) -> Vec<RoadPoint> {
        let Some(own) = self.own(end, other, height) else {
            return Vec::new();
        };
        let mut points = own.points.clone();
        // Routed from the first of the pair in key order.
        if ordered(end, other).0.0 != end.0 {
            points.reverse();
        }
        self.branch_points(end, other, points, height)
    }

    /// `points` (from `end` to `other`) following, near `end`, each road
    /// from `end` keyed before `(end, other)`, as those roads run there.
    fn branch_points(
        &self,
        end: &(IVec2, Site),
        other: &(IVec2, Site),
        mut points: Vec<RoadPoint>,
        height: &TerrainHeight,
    ) -> Vec<RoadPoint> {
        let key = flat(key_of(end, other));
        let mut trunks: Vec<_> = sites_within(height, end.1.center, MAX_LENGTH)
            .into_iter()
            .filter(|c| c.0 != end.0 && c.0 != other.0)
            .filter(|c| flat(key_of(end, c)) < key)
            .filter(|c| self.own(end, c, height).is_some())
            .collect();
        trunks.sort_by_key(|c| flat(key_of(end, c)));
        for c in trunks {
            let trunk = self.branch(end, &c, height);
            points = trunk::follow(&points, &trunk);
            points = trunk::share_crossings(&points, &trunk);
        }
        points
    }

    /// The road joining two sites as routed on its own, cached.
    fn own(
        &self,
        a: &(IVec2, Site),
        b: &(IVec2, Site),
        height: &TerrainHeight,
    ) -> Option<Arc<Road>> {
        let (a, b) = ordered(a, b);
        let key = (a.0, b.0);
        if let Some(known) = self
            .routed
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&key)
        {
            return known.clone();
        }
        let road = joined(height, &a.1, &b.1)
            .then(|| route::route(height, &a.1, &b.1))
            .flatten()
            .map(|route| Arc::new(profile::profile(height, &route, &a.1, &b.1)));
        self.routed
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .entry(key)
            .or_insert(road)
            .clone()
    }

    /// The regions whose sites decide the roads of the tile holding `cell`.
    pub(super) fn regions(cell: IVec2) -> Vec<IVec2> {
        let (center, radius) = site_circle(cell);
        regions_within(center, radius).collect()
    }

    /// The pairs of sites whose routes the tile holding `cell` needs: those
    /// that may cross it, and the others from the same sites, whose trunks
    /// they may share.
    pub(super) fn pairs(cell: IVec2, height: &TerrainHeight) -> Vec<(Placed, Placed)> {
        let (low, high) = tile_bounds(cell);
        let sites = sites_near_tile(cell, height);
        let mut pairs: HashMap<(IVec2, IVec2), (Placed, Placed)> = HashMap::default();
        for (index, a) in sites.iter().enumerate() {
            for b in &sites[index + 1..] {
                if !may_cross(&a.1, &b.1, low, high) || !joined(height, &a.1, &b.1) {
                    continue;
                }
                pairs.insert(key_of(a, b), (*a, *b));
                for end in [a, b] {
                    for other in sites_within(height, end.1.center, MAX_LENGTH) {
                        if other.0 != end.0 && joined(height, &end.1, &other.1) {
                            pairs.insert(key_of(end, &other), (*end, other));
                        }
                    }
                }
            }
        }
        // And those a climb into the tile may branch from.
        for (_, station) in climb::stations_near(low, high, height) {
            for (a, b) in climb::pairs(&station, height) {
                pairs.insert(key_of(&a, &b), (a, b));
            }
        }
        pairs.into_values().collect()
    }

    /// Routes the road between two sites on its own, for later use.
    pub(super) fn prepare(&self, pair: &(Placed, Placed), height: &TerrainHeight) {
        self.own(&pair.0, &pair.1, height);
    }

    /// Indexes every road that can reach the tile holding `cell`.
    fn index_tile(&self, cell: IVec2, height: &TerrainHeight) {
        let tile = (cell.as_vec2() * CELL / TILE).floor().as_ivec2();
        let low = tile.as_vec2() * TILE;
        let high = low + Vec2::splat(TILE);
        let per_tile = (TILE / CELL) as i32;
        let first = tile * per_tile;
        let mut lists: Vec<Vec<RoadSegment>> = vec![Vec::new(); (per_tile * per_tile) as usize];
        let mut decks: Vec<Vec<Bridge>> = vec![Vec::new(); (per_tile * per_tile) as usize];
        let mut trucks: Vec<Vec<Ramp>> = vec![Vec::new(); (per_tile * per_tile) as usize];
        let mut near = Vec::new();
        let sites = sites_near_tile(cell, height);
        let slot = |at: Vec2| {
            let local = (at / CELL).floor().as_ivec2() - first;
            (local.cmpge(IVec2::ZERO).all() && local.cmplt(IVec2::splat(per_tile)).all())
                .then(|| (local.y * per_tile + local.x) as usize)
        };
        for (index, a) in sites.iter().enumerate() {
            for b in &sites[index + 1..] {
                if !may_cross(&a.1, &b.1, low, high) {
                    continue;
                }
                let Some(road) = self.road(a, b, height) else {
                    continue;
                };
                // A truck on a shared trunk may come from either road: keep
                // one of any two that would stand in each other's way.
                if let Some(ramp) = ramps::ramp(&road)
                    && let Some(slot) = slot(ramp.foot.xz())
                    && trucks[slot]
                        .iter()
                        .all(|other| other.foot.distance(ramp.foot) > 40.0)
                {
                    trucks[slot].push(ramp);
                }
                for bridge in road.bridges() {
                    // Roads sharing a trunk share its bridges too.
                    if let Some(slot) = slot((bridge.start.xz() + bridge.end.xz()) / 2.0)
                        && !decks[slot].contains(&bridge)
                    {
                        decks[slot].push(bridge);
                    }
                }
                near.push(road);
            }
        }
        let stations = climb::stations_near(low, high, height);
        near.extend(stations.filter_map(|(cell, _)| self.climb(cell, height)));
        for pair in near.iter().flat_map(|road| road.points.windows(2)) {
            let segment = RoadSegment(pair[0], pair[1]);
            let (s_low, s_high) = segment.bounds();
            let s_low = (s_low / CELL).floor().as_ivec2().max(first) - first;
            let s_high = (s_high / CELL).floor().as_ivec2().min(first + per_tile - 1) - first;
            for x in s_low.x..=s_high.x {
                for z in s_low.y..=s_high.y {
                    lists[(z * per_tile + x) as usize].push(segment);
                }
            }
        }
        let mut lengths: Vec<Vec<Rail>> = vec![Vec::new(); (per_tile * per_tile) as usize];
        for rail in railings::lengths(&near, low, high) {
            if let Some(slot) = slot((rail.start.xz() + rail.end.xz()) / 2.0) {
                lengths[slot].push(rail);
            }
        }
        let mut cells = self.cells.write().unwrap_or_else(PoisonError::into_inner);
        let mut bridges = self.bridges.write().unwrap_or_else(PoisonError::into_inner);
        let mut ramps = self.ramps.write().unwrap_or_else(PoisonError::into_inner);
        let mut rails = self.rails.write().unwrap_or_else(PoisonError::into_inner);
        let found = lists.into_iter().zip(decks).zip(trucks).zip(lengths);
        for (index, (((list, deck), truck), length)) in found.enumerate() {
            let index = index as i32;
            let key = first + IVec2::new(index % per_tile, index / per_tile);
            cells.entry(key).or_insert_with(|| Arc::from(list));
            bridges.entry(key).or_insert_with(|| Arc::from(deck));
            ramps.entry(key).or_insert_with(|| Arc::from(truck));
            rails.entry(key).or_insert_with(|| Arc::from(length));
        }
    }
}

/// A site and the region it stands in.
pub(super) type Placed = (IVec2, Site);

/// The corners of the tile holding `cell`.
fn tile_bounds(cell: IVec2) -> (Vec2, Vec2) {
    let low = (cell.as_vec2() * CELL / TILE).floor() * TILE;
    (low, low + Vec2::splat(TILE))
}

/// The circle holding every site with a road that can reach the tile
/// holding `cell`.
fn site_circle(cell: IVec2) -> (Vec2, f32) {
    let (low, high) = tile_bounds(cell);
    let reach = MAX_LENGTH + ROUTE_MARGIN + INFLUENCE;
    ((low + high) / 2.0, TILE * 0.71 + reach)
}

fn sites_near_tile(cell: IVec2, height: &TerrainHeight) -> Vec<Placed> {
    let (center, radius) = site_circle(cell);
    sites_within(height, center, radius)
}

/// Whether a road between `a` and `b` can reach the square from `low` to
/// `high`.
fn may_cross(a: &Site, b: &Site, low: Vec2, high: Vec2) -> bool {
    let margin = Vec2::splat(ROUTE_MARGIN + INFLUENCE);
    let box_low = a.center.min(b.center) - margin;
    let box_high = a.center.max(b.center) + margin;
    box_high.cmpge(low).all() && box_low.cmple(high).all()
}

fn regions_within(center: Vec2, radius: f32) -> impl Iterator<Item = IVec2> {
    let low = SiteMap::region_of(center - radius);
    let high = SiteMap::region_of(center + radius);
    (low.x..=high.x).flat_map(move |x| (low.y..=high.y).map(move |z| IVec2::new(x, z)))
}

/// The sites standing within `radius` of `center`, with their regions, in
/// a fixed order.
fn sites_within(height: &TerrainHeight, center: Vec2, radius: f32) -> Vec<Placed> {
    regions_within(center, radius)
        .filter_map(|region| Some((region, height.site_in_region(region)?)))
        .filter(|(_, site)| site.center.distance(center) <= radius)
        .collect()
}

/// The pair in key order.
fn ordered<'a>(
    a: &'a (IVec2, Site),
    b: &'a (IVec2, Site),
) -> (&'a (IVec2, Site), &'a (IVec2, Site)) {
    if (a.0.x, a.0.y) < (b.0.x, b.0.y) {
        (a, b)
    } else {
        (b, a)
    }
}

/// The cache key of the road between two sites.
fn key_of(a: &(IVec2, Site), b: &(IVec2, Site)) -> (IVec2, IVec2) {
    let (a, b) = ordered(a, b);
    (a.0, b.0)
}

/// A key as a tuple, for ordering.
fn flat((a, b): (IVec2, IVec2)) -> (i32, i32, i32, i32) {
    (a.x, a.y, b.x, b.y)
}

/// Whether a road joins `a` and `b`: they are close enough, and no third
/// site is nearer to both of them than they are to each other.
fn joined(height: &TerrainHeight, a: &Site, b: &Site) -> bool {
    let gap = a.center.distance(b.center);
    if gap > MAX_LENGTH {
        return false;
    }
    let middle = (a.center + b.center) / 2.0;
    !sites_within(height, middle, gap).iter().any(|(_, c)| {
        c.center != a.center
            && c.center != b.center
            && c.center.distance(a.center).max(c.center.distance(b.center)) < gap
    })
}
