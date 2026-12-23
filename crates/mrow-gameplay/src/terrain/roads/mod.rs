//! Roads between places of interest. Two sites are joined when they are
//! close enough and no third site is nearer to both (a relative
//! neighbourhood graph, so roads branch rather than criss-cross). Each road
//! is routed over the terrain (`route.rs`), given a smooth height profile
//! with bridges over rivers (`profile.rs`) and railings where a car might
//! leave it (`railings.rs`), cached per pair of sites, and
//! indexed per 64 m cell like the water. A town's other ways out get
//! roads of their own (`links.rs`), and the road over the Spires joins
//! them last (`sea_road.rs`). From these, winding roads climb to
//! the forecast stations (`climb.rs`), and through farmland dirt tracks
//! branch off across country (`track.rs`) between canals and lines of trees
//! (`canal.rs`, `channel.rs`, `roadside.rs`). Some roads have a rest site
//! (`rests.rs`), and the longest, deepest cuts are
//! tunnels (`tunnels.rs`). Sampling a point gives the nearest
//! road (`sample.rs`); the height field cuts the road into hillsides, with a rocky wall
//! on the uphill side, and raises it on embankments over dips.

mod canal;
mod channel;
mod climb;
mod junctions;
mod links;
mod network;
mod poles;
mod profile;
mod railings;
mod ramps;
mod rests;
mod roadside;
mod route;
mod sample;
mod scout;
mod sea_road;
mod strip;
mod track;
mod trunk;
mod tunnels;
mod way;

pub(super) use canal::Canal;
pub(super) use channel::Channel;
use network::*;
pub(super) use network::{Placed, facing};
pub(super) use profile::{resample, rounded};
pub use railings::Rail;
pub(super) use ramps::mix;
pub use ramps::{Ramp, TRUCK_WIDTH};
pub use rests::{LayBy, Rest};
pub(super) use roadside::Roadside;
pub use sample::RoadSample;
pub use tunnels::{Bore, TUNNEL_CROWN, TUNNEL_HALF_WIDTH, TUNNEL_SPRING, Tunnel, vault};
pub(crate) use tunnels::{HEADWALL, LINING};
pub(super) use tunnels::{OPEN, bore, opens};

use std::{
    collections::HashMap,
    ops::Range,
    sync::{Arc, PoisonError, RwLock},
};

use bevy::prelude::*;

use super::{CHUNK_SIZE, Site, TerrainHeight, once_map::OnceMap, smoothstep};

/// Half the width of the driven surface, in metres.
pub const HALF_WIDTH: f32 = 3.5;
/// Flat ground on each side of the surface before a cut or an embankment.
pub(super) const SHOULDER: f32 = 1.5;
/// Longest straight distance between two sites a road joins, in metres.
const MAX_LENGTH: f32 = 1500.0;
/// How far a road may wander from the straight line between its sites.
const ROUTE_MARGIN: f32 = 300.0;
/// The same for a road to a town, which may have to round the town.
const TOWN_MARGIN: f32 = 640.0;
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
#[derive(Clone, Debug, Default)]
pub struct Road {
    pub points: Vec<RoadPoint>,
    /// Whether each point wants a railing on its right and left side.
    rails: [Vec<bool>; 2],
    /// Whether it climbs to a forecast station; it starts at the station.
    pub climb: bool,
    /// The rest site beside this road, if it has one.
    pub rest: Option<Rest>,
    /// The points of a sea road over the Spires (`sea_road.rs`): the bridges
    /// among them are viaducts, which are built with the rock around them.
    viaducts: Range<usize>,
}

impl Road {
    /// A bare road along `points`.
    pub(super) fn of(points: Vec<RoadPoint>) -> Self {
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
pub struct RoadSegment(RoadPoint, RoadPoint);

impl RoadSegment {
    pub(super) fn between(from: RoadPoint, to: RoadPoint) -> Self {
        Self(from, to)
    }

    pub(super) fn ends(&self) -> [RoadPoint; 2] {
        [self.0, self.1]
    }

    pub(super) fn distance(&self, point: Vec2) -> f32 {
        self.nearest(point).0
    }

    /// Distance from `point` to this segment, and the road there.
    fn nearest(&self, point: Vec2) -> (f32, RoadPoint) {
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

    pub(super) fn bounds(&self) -> (Vec2, Vec2) {
        let margin = Vec2::splat(INFLUENCE);
        (
            self.0.position.min(self.1.position) - margin,
            self.0.position.max(self.1.position) + margin,
        )
    }
}

/// Lays the road from `a` to `b` on its own. One that would stand on a high
/// bank somewhere looks for a way around that spot, and the lower of the
/// ways found is taken.
fn lay(height: &TerrainHeight, a: &Site, b: &Site) -> Option<Road> {
    const TRIES: usize = 3;
    let mut avoid = Vec::new();
    let mut best: Option<(usize, Road)> = None;
    for _ in 0..TRIES {
        let Some(route) = route::route(height, a, b, &avoid) else {
            break;
        };
        let road = profile::profile(height, &route, &[a, b], &[]);
        let banks = profile::banks(&road, height);
        if best.as_ref().is_none_or(|(least, _)| banks.len() < *least) {
            best = Some((banks.len(), road));
        }
        // A few points are no more than a dip.
        if banks.len() < 4 {
            break;
        }
        avoid.extend(banks);
    }
    best.map(|(_, road)| road)
}

/// The roads of one world seed, routed and indexed on demand.
#[derive(Default)]
pub struct RoadMap {
    routed: OnceMap<(IVec2, IVec2), Option<Arc<Road>>>,
    /// The points of each road once it shares trunks.
    merged: OnceMap<(IVec2, IVec2), Option<Arc<[RoadPoint]>>>,
    /// Where those meet at different heights, per square.
    junctions: OnceMap<IVec2, Arc<[junctions::Junction]>>,
    /// The same points level with the roads and railways they meet, before
    /// anything is laid along them.
    courses: OnceMap<(IVec2, IVec2), Option<Arc<[RoadPoint]>>>,
    roads: OnceMap<(IVec2, IVec2), Option<Arc<Road>>>,
    /// The tiles `index_tile` has sorted into the maps below.
    indexed: OnceMap<IVec2, ()>,
    cells: RwLock<HashMap<IVec2, Arc<[RoadSegment]>>>,
    bridges: RwLock<HashMap<IVec2, Arc<[Bridge]>>>,
    tunnels: RwLock<HashMap<IVec2, Arc<[Tunnel]>>>,
    ramps: RwLock<HashMap<IVec2, Arc<[Ramp]>>>,
    rails: RwLock<HashMap<IVec2, Arc<[Rail]>>>,
    rests: RwLock<HashMap<IVec2, Arc<[Rest]>>>,
    roadsides: RwLock<HashMap<IVec2, Arc<Roadside>>>,
    channels: OnceMap<IVec2, Arc<[Channel]>>,
    climbs: OnceMap<IVec2, Option<Arc<Road>>>,
    /// Which way the ways between two places set out (`scout.rs`).
    scouted: OnceMap<(IVec2, IVec2), Option<[Vec2; 2]>>,
    /// The links out of each town and place, by its region.
    links: OnceMap<IVec2, Arc<[links::Link]>>,
    /// The roads over the Spires, by their cell, and the ways on from each of
    /// their two shores.
    sea_roads: OnceMap<IVec2, Arc<Road>>,
    spurs: OnceMap<(IVec2, usize), Option<Arc<sea_road::Spur>>>,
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
        let tile = (cell.as_vec2() * CELL / TILE).floor().as_ivec2();
        self.indexed
            .get_or_init(tile, || self.index_tile(tile, height));
        self.cells
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&cell)
            .cloned()
            .unwrap_or_else(|| Arc::from([]))
    }

    /// What `lists` holds for `cell`, once its tile is indexed.
    fn listed<T>(
        &self,
        lists: &RwLock<HashMap<IVec2, Arc<[T]>>>,
        cell: IVec2,
        height: &TerrainHeight,
    ) -> Arc<[T]> {
        self.segments(cell, height);
        let lists = lists.read().unwrap_or_else(PoisonError::into_inner);
        lists.get(&cell).cloned().unwrap_or_else(|| Arc::from([]))
    }

    /// The bridges whose middle is in the 64 m cell `cell`.
    pub fn bridges(&self, cell: IVec2, height: &TerrainHeight) -> Arc<[Bridge]> {
        self.listed(&self.bridges, cell, height)
    }

    /// The tunnels with their middle or a portal in the 64 m cell `cell`.
    pub fn tunnels(&self, cell: IVec2, height: &TerrainHeight) -> Arc<[Tunnel]> {
        self.listed(&self.tunnels, cell, height)
    }

    /// Where `point` is beside a tunnel, if the road nearest it has one.
    pub fn bore(&self, point: Vec2, height: &TerrainHeight) -> Option<Bore> {
        let cell = (point / CELL).floor().as_ivec2();
        Bore::among(&self.segments(cell, height), point)
    }

    /// Whether a tunnel is under or near the 64 m cell `cell`.
    pub(super) fn bored(&self, cell: IVec2, height: &TerrainHeight) -> bool {
        self.segments(cell, height).iter().any(RoadSegment::bored)
    }

    /// The ramp trucks whose ramp foot is in the 64 m cell `cell`.
    pub fn ramps(&self, cell: IVec2, height: &TerrainHeight) -> Arc<[Ramp]> {
        self.listed(&self.ramps, cell, height)
    }

    /// The lengths of railing whose middle is in the 64 m cell `cell`.
    pub fn rails(&self, cell: IVec2, height: &TerrainHeight) -> Arc<[Rail]> {
        self.listed(&self.rails, cell, height)
    }

    /// The rest sites that reach into the 64 m cell `cell`.
    pub fn rests(&self, cell: IVec2, height: &TerrainHeight) -> Arc<[Rest]> {
        self.listed(&self.rests, cell, height)
    }

    /// What lines the roads in the 64 m cell `cell`.
    pub fn roadside(&self, cell: IVec2, height: &TerrainHeight) -> Arc<Roadside> {
        self.segments(cell, height);
        self.roadsides
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&cell)
            .cloned()
            .unwrap_or_default()
    }

    /// The nearest road to `point` within its reach, if any.
    pub fn sample(&self, point: Vec2, height: &TerrainHeight) -> Option<RoadSample> {
        let cell = (point / CELL).floor().as_ivec2();
        RoadSample::among(&self.segments(cell, height), point)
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
        roads.extend(self.link_roads(low, high, height));
        let over_sea = self.sea_roads(low, high, 0.0, height);
        roads.extend(over_sea);
        roads
    }

    /// The links that may reach the square from `low` to `high`.
    fn link_roads(&self, low: Vec2, high: Vec2, height: &TerrainHeight) -> Vec<Arc<Road>> {
        links::links_near(self, low, high, height)
            .iter()
            .flat_map(|(_, links)| links.iter().map(|link| link.road.clone()))
            .collect()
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
        self.roads
            .get_or_init((a.0, b.0), || self.join_road(a, b, height))
    }

    /// The road joining two sites in key order, sharing trunks (`road`).
    fn join_road(
        &self,
        a: &(IVec2, Site),
        b: &(IVec2, Site),
        height: &TerrainHeight,
    ) -> Option<Arc<Road>> {
        self.course(a, b, height).map(|course| {
            let mut points = course.to_vec();
            tunnels::bore(&mut points, height, |low, high| {
                pairs_near(low, high, height)
                    .iter()
                    .filter_map(|(a, b)| {
                        let (a, b) = ordered(a, b);
                        self.course(a, b, height).map(|course| course.to_vec())
                    })
                    .chain(height.railways.points_near(low, high, height))
                    .collect()
            });
            canal::lay(&mut points, &[&a.1, &b.1], height);
            let rails = railings::wanted(&points, &[&a.1, &b.1], height, RAILED, railings::BEND);
            let mut road = Road {
                points,
                rails,
                ..default()
            };
            let ramp = road.ramp().map(|ramp| ramp.foot.xz());
            road.rest = rests::lay(&mut road.points, &[&a.1, &b.1], ramp, height);
            Arc::new(road)
        })
    }

    /// The points of the road joining two sites in key order, level with
    /// what it meets, cached.
    fn course(
        &self,
        a: &(IVec2, Site),
        b: &(IVec2, Site),
        height: &TerrainHeight,
    ) -> Option<Arc<[RoadPoint]>> {
        self.courses.get_or_init((a.0, b.0), || {
            let mut points = self.merged(a, b, height)?.to_vec();
            self.level(&mut points, height);
            height.railways.level(&mut points, height);
            Some(points.into())
        })
    }

    /// The points of the road joining two sites in key order, sharing
    /// trunks (`road`), cached.
    fn merged(
        &self,
        a: &(IVec2, Site),
        b: &(IVec2, Site),
        height: &TerrainHeight,
    ) -> Option<Arc<[RoadPoint]>> {
        self.merged.get_or_init((a.0, b.0), || {
            self.own(a, b, height)?;
            let mut points = self.branch(a, b, height);
            points.reverse();
            points = self.branch_points(b, a, points, height);
            points.reverse();
            // Joins can leave two points in one place: drop the repeat.
            points.dedup_by(|next, kept| kept.position.distance(next.position) < 0.5);
            Some(points.into())
        })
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
        self.routed.get_or_init((a.0, b.0), || {
            joined(height, &a.1, &b.1)
                .then(|| lay(height, &a.1, &b.1))
                .flatten()
                .map(Arc::new)
        })
    }

    /// The regions whose sites decide the roads of the tile holding `cell`.
    pub(super) fn regions(cell: IVec2) -> Vec<IVec2> {
        let (center, radius) = site_circle(cell, 0.0);
        regions_within(center, radius).collect()
    }

    /// The pairs of sites whose routes the tile holding `cell` needs: those
    /// that may cross it, and the others from the same sites, whose trunks
    /// they may share.
    pub(super) fn pairs(cell: IVec2, height: &TerrainHeight) -> Vec<(Placed, Placed)> {
        let (low, high) = tile_bounds(cell);
        let reach = track_reach(cell, height);
        let sites = sites_near_tile(cell, reach, height);
        let mut pairs: HashMap<(IVec2, IVec2), (Placed, Placed)> = HashMap::default();
        for (index, a) in sites.iter().enumerate() {
            for b in &sites[index + 1..] {
                if !may_cross(&a.1, &b.1, low - reach, high + reach) || !joined(height, &a.1, &b.1)
                {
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
        // And those the links out of a town there keep clear of.
        for (_, town) in links::towns_near(low - links::REACH, high + links::REACH, height) {
            let (low, high) = (town.center - links::REACH, town.center + links::REACH);
            for (a, b) in pairs_near(low, high, height) {
                pairs.insert(key_of(&a, &b), (a, b));
            }
        }
        pairs.into_values().collect()
    }

    /// Routes the road between two sites on its own, for later use.
    pub(super) fn prepare(&self, pair: &(Placed, Placed), height: &TerrainHeight) {
        self.own(&pair.0, &pair.1, height);
    }

    /// Indexes every road that can reach `tile`. Once per tile only
    /// (`indexed`).
    fn index_tile(&self, tile: IVec2, height: &TerrainHeight) {
        let cell = tile * (TILE / CELL) as i32;
        let low = tile.as_vec2() * TILE;
        let high = low + Vec2::splat(TILE);
        let per_tile = (TILE / CELL) as i32;
        let first = tile * per_tile;
        let mut lists: Vec<Vec<RoadSegment>> = vec![Vec::new(); (per_tile * per_tile) as usize];
        let mut decks: Vec<Vec<Bridge>> = vec![Vec::new(); (per_tile * per_tile) as usize];
        let mut trucks: Vec<Vec<Ramp>> = vec![Vec::new(); (per_tile * per_tile) as usize];
        let mut near: Vec<Arc<Road>> = Vec::new();
        let reach = track_reach(cell, height);
        let sites = sites_near_tile(cell, reach, height);
        let slot = |at: Vec2| {
            let local = (at / CELL).floor().as_ivec2() - first;
            (local.cmpge(IVec2::ZERO).all() && local.cmplt(IVec2::splat(per_tile)).all())
                .then(|| (local.y * per_tile + local.x) as usize)
        };
        for (index, a) in sites.iter().enumerate() {
            for b in &sites[index + 1..] {
                if !may_cross(&a.1, &b.1, low - reach, high + reach) {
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
                near.push(road);
            }
        }
        let stations = climb::stations_near(low, high, height);
        near.extend(stations.filter_map(|(cell, _)| self.climb(cell, height)));
        near.extend(self.link_roads(low - reach, high + reach, height));
        let over_sea = self.sea_roads(low, high, reach, height);
        near.extend(over_sea);
        for bridge in near.iter().flat_map(|road| road.bridges()) {
            // Roads sharing a trunk share its bridges too.
            if let Some(slot) = slot((bridge.start.xz() + bridge.end.xz()) / 2.0)
                && !decks[slot].contains(&bridge)
            {
                decks[slot].push(bridge);
            }
        }
        let mut bores: Vec<Vec<Tunnel>> = vec![Vec::new(); (per_tile * per_tile) as usize];
        for tunnel in near.iter().flat_map(|road| road.tunnels(height)) {
            // Roads sharing a trunk share its tunnels, either way along.
            if (bores.iter().flatten())
                .any(|other| other.middle().distance(tunnel.middle()) <= 20.0)
            {
                continue;
            }
            for cell in tunnel.cells() {
                if let Some(slot) = slot((cell.as_vec2() + 0.5) * CELL) {
                    bores[slot].push(tunnel.clone());
                }
            }
        }
        // Of two that would overlap on a shared trunk, one.
        let mut rests: Vec<Rest> = Vec::new();
        for rest in near.iter().filter_map(|road| road.rest) {
            if rests.iter().all(|o| o.middle.distance(rest.middle) > 120.0) {
                rests.push(rest);
            }
        }
        for trucks in &mut trucks {
            trucks.retain(|ramp| {
                let foot = ramp.foot.xz();
                !rests.iter().any(|r| r.covers(foot, 30.0))
                    && !height.railways.near(foot, 55.0, height)
            });
        }
        if reach > 0.0 {
            let tracks = track::lay(&near, height, low, high);
            near.extend(tracks);
        }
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
        let sides = roadside::along(&near, height, |at| {
            let cell = (at / CELL).floor().as_ivec2() - first;
            let near = cell.clamp(IVec2::ZERO, IVec2::splat(per_tile - 1));
            let index = (near.y * per_tile + near.x) as usize;
            (near.distance_squared(cell) <= 1).then(|| (index, cell == near, &lists[index][..]))
        });
        let mut stops = self.rests.write().unwrap_or_else(PoisonError::into_inner);
        for x in 0..per_tile {
            for z in 0..per_tile {
                let cell = first + IVec2::new(x, z);
                let (c_low, c_high) = (cell.as_vec2() * CELL, (cell + 1).as_vec2() * CELL);
                let reaching = rests.iter().copied().filter(|rest| {
                    let (low, high) = rest.bounds();
                    low.cmplt(c_high).all() && high.cmpgt(c_low).all()
                });
                let reaching: Vec<Rest> = reaching.collect();
                if !reaching.is_empty() {
                    stops.entry(cell).or_insert_with(|| Arc::from(reaching));
                }
            }
        }
        drop(stops);
        let mut cells = self.cells.write().unwrap_or_else(PoisonError::into_inner);
        let mut bridges = self.bridges.write().unwrap_or_else(PoisonError::into_inner);
        let mut tunnels = self.tunnels.write().unwrap_or_else(PoisonError::into_inner);
        let mut ramps = self.ramps.write().unwrap_or_else(PoisonError::into_inner);
        let mut rails = self.rails.write().unwrap_or_else(PoisonError::into_inner);
        let mut roadsides = self
            .roadsides
            .write()
            .unwrap_or_else(PoisonError::into_inner);
        for (index, side) in sides {
            let index = index as i32;
            let key = first + IVec2::new(index % per_tile, index / per_tile);
            roadsides.entry(key).or_insert_with(|| Arc::new(side));
        }
        for (index, bore) in bores.into_iter().enumerate() {
            let index = index as i32;
            let key = first + IVec2::new(index % per_tile, index / per_tile);
            tunnels.entry(key).or_insert_with(|| Arc::from(bore));
        }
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
