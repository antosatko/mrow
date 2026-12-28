//! A laid-out town: its ground, what covers each point of it, its
//! buildings and trees, and the way along its streets.

use std::{cmp::Reverse, collections::BinaryHeap, sync::Arc};

use bevy::prelude::*;

use super::{
    gardens::Strip,
    geometry::{depth, inside, segment_distance},
    graph::{EdgeKind, Graph},
    houses::{Block, Building, PAVEMENT, Trade},
    land::Land,
    outline::Outline,
    river::{River, WALL},
    streetscape::{self, Mark},
    things::Thing,
    trades::{self, Serving, Sight},
};
use crate::terrain::{
    Bridge,
    fixtures::Fixture,
    sites::{Entrance, PAD_BLEND, Site},
    smoothstep,
};

/// Side of the squares that streets, plots, and buildings are indexed by.
const CELL: f32 = 32.0;
/// Furthest from a street or building anything asks about it, in metres.
const REACH: f32 = 12.0;

struct Street {
    from: Vec2,
    to: Vec2,
    half_width: f32,
    /// Whether it is cobbled, 0 or 1, rather than smooth asphalt.
    cobbles: f32,
}

/// What lies in or near one square, as indices.
#[derive(Clone, Default)]
struct Square {
    streets: Vec<u32>,
    plots: Vec<u32>,
    buildings: Vec<u32>,
    lawns: Vec<u32>,
    strips: Vec<u32>,
}

/// What a town grew as, which its place decides (`TownKind::for_outline`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TownKind {
    /// Beside a river or lake: low, dense and tall, with a quay along the
    /// water.
    RiverCity,
    /// In open country: lower houses on a gentle rise around a broad
    /// market place.
    MarketTown,
}

/// How much of the ground at a point is street and pavement, each 0 to 1,
/// and whether the nearest street is cobbled.
pub(in crate::terrain) struct TownCover {
    pub street: f32,
    pub pavement: f32,
    pub cobbles: f32,
    /// Distance from the nearest street's edge in metres, negative on it.
    pub off: f32,
}

/// Everything inside is relative to the town's centre; the methods take and
/// give world points.
pub struct Town {
    pub(in crate::terrain) site: Site,
    pub kind: TownKind,
    land: Land,
    outline: Outline,
    entrances: Vec<Entrance>,
    /// A river city's river.
    river: Option<Arc<River>>,
    /// Where streets cross it: each bridge's ends and half its width.
    bridges: Vec<(Vec2, Vec2, f32)>,
    streets: Vec<Street>,
    /// Paved grounds between streets.
    plots: Vec<Vec<Vec2>>,
    pub(super) buildings: Vec<Building>,
    trees: Vec<(Vec2, Option<u32>)>,
    /// Parks and churchyards, where nothing grows wild.
    lawns: Vec<Vec<Vec2>>,
    strips: Vec<Strip>,
    things: Vec<Thing>,
    marks: Vec<Mark>,
    pub(super) servings: Vec<Serving>,
    squares: Vec<Square>,
    side: i32,
    /// The street net, for finding the way.
    nodes: Vec<(Vec2, Vec<usize>)>,
}

impl Town {
    pub(super) fn new(
        site: Site,
        kind: TownKind,
        land: Land,
        outline: Outline,
        entrances: Vec<Entrance>,
        (river, bridges): (Option<Arc<River>>, Vec<(Vec2, Vec2, f32)>),
        graph: &Graph,
        blocks: Vec<Block>,
    ) -> Self {
        let reach = site.radius() + PAD_BLEND;
        let side = 2 * (reach / CELL).ceil() as i32;
        let mut town = Self {
            site,
            kind,
            land,
            outline,
            entrances,
            river,
            bridges,
            streets: Vec::new(),
            plots: Vec::new(),
            buildings: Vec::new(),
            trees: Vec::new(),
            lawns: Vec::new(),
            strips: Vec::new(),
            things: Vec::new(),
            marks: Vec::new(),
            servings: Vec::new(),
            squares: vec![Square::default(); (side * side) as usize],
            side,
            nodes: Vec::new(),
        };
        let drivable = |kind: EdgeKind| kind.is_street();
        for (&(a, b), kind) in graph.edges.iter().filter(|(_, kind)| drivable(**kind)) {
            let (from, to) = (graph.nodes[a].at, graph.nodes[b].at);
            // A bridge is its own paving: the street stops at each end of
            // it, and the river and its banks show under it.
            let bridge = (town.river.as_ref()).and_then(|river| river.bridge(from, to));
            let pieces = match bridge {
                Some((start, end)) => vec![(from, start), (end, to)],
                None => vec![(from, to)],
            };
            let half_width = kind.width() / 2.0;
            // Side streets and quays are cobbled; through streets are
            // smooth asphalt.
            let cobbles = match kind {
                EdgeKind::Street | EdgeKind::Alley | EdgeKind::Quay => 1.0,
                _ => 0.0,
            };
            for (from, to) in pieces {
                if from.distance(to) < 0.5 {
                    continue;
                }
                let id = town.streets.len() as u32;
                for square in town.squares_around(&[from, to], half_width + REACH) {
                    square.streets.push(id);
                }
                town.streets.push(Street {
                    from,
                    to,
                    half_width,
                    cobbles,
                });
            }
        }
        for block in blocks {
            let plot = block.paved.then_some(block.plot);
            for plot in plot.into_iter().chain(block.paths) {
                let id = town.plots.len() as u32;
                for square in town.squares_around(&plot, 1.0) {
                    square.plots.push(id);
                }
                town.plots.push(plot);
            }
            for lawn in block.lawns {
                let id = town.lawns.len() as u32;
                for square in town.squares_around(&lawn, 0.0) {
                    square.lawns.push(id);
                }
                town.lawns.push(lawn);
            }
            for strip in block.strips {
                let id = town.strips.len() as u32;
                for square in town.squares_around(&[strip.from, strip.to], strip.half + 1.0) {
                    square.strips.push(id);
                }
                town.strips.push(strip);
            }
            // Nothing stands in the river or on its embankment.
            let dry =
                |at: Vec2| (town.river.as_ref()).is_none_or(|river| river.outside(at) > WALL + 0.8);
            (town.trees).extend(block.trees.into_iter().filter(|(at, _)| dry(*at)));
            (town.things).extend(block.things.into_iter().filter(|thing| dry(thing.at)));
            for building in block.buildings {
                let id = town.buildings.len() as u32;
                for square in town.squares_around(&building.corners, REACH) {
                    square.buildings.push(id);
                }
                town.buildings.push(building);
            }
        }
        town.nodes = (graph.nodes.iter().enumerate())
            .map(|(i, node)| {
                let next = node.next.iter().copied();
                let next = next.filter(|&n| drivable(graph.kind(i, n))).collect();
                (node.at, next)
            })
            .collect();
        town
    }

    /// Finds houses for the shops and puts up what stands in the streets.
    pub(super) fn furnish(&mut self, graph: &Graph, market: Vec2) {
        trades::settle(self, market);
        let (things, marks) = streetscape::furnish(self, graph, market);
        self.things.extend(things);
        self.marks = marks;
    }

    /// The squares that come within `margin` of the box around `points`.
    fn squares_around(
        &mut self,
        points: &[Vec2],
        margin: f32,
    ) -> impl Iterator<Item = &mut Square> {
        let (low, high) = points
            .iter()
            .fold((Vec2::INFINITY, Vec2::NEG_INFINITY), |(low, high), at| {
                (low.min(*at), high.max(*at))
            });
        let side = self.side;
        let cell = |at: Vec2| (at / CELL).floor().as_ivec2() + side / 2;
        let (low, high) = (cell(low - margin), cell(high + margin));
        (self.squares.iter_mut().enumerate())
            .filter(move |(i, _)| {
                let at = IVec2::new(*i as i32 % side, *i as i32 / side);
                at.cmpge(low).all() && at.cmple(high).all()
            })
            .map(|(_, square)| square)
    }

    fn square(&self, local: Vec2) -> Option<&Square> {
        let cell = (local / CELL).floor().as_ivec2() + self.side / 2;
        (cell.cmpge(IVec2::ZERO).all() && cell.cmplt(IVec2::splat(self.side)).all())
            .then(|| &self.squares[(cell.y * self.side + cell.x) as usize])
    }

    /// Whether the town or the blend around it reaches `world`.
    pub fn reaches(&self, world: Vec2) -> bool {
        let local = world - self.site.center;
        local.length_squared() < (self.site.radius() + PAD_BLEND).powi(2)
            && self.beyond(local) < PAD_BLEND
    }

    /// How far past the rim a point is, seen from the centre.
    fn beyond(&self, local: Vec2) -> f32 {
        local.length() - self.outline.reach(local)
    }

    /// `natural`, the height of the land at a point the town reaches, with
    /// the town's own ground laid over it.
    pub fn shape(&self, world: Vec2, natural: f32) -> f32 {
        let local = world - self.site.center;
        let (flat, natural_at) = self.outline.blend(local);
        let mut blend = smoothstep(flat, natural_at, self.beyond(local));
        // The river runs in its own channel, walled by the embankments.
        if let Some(river) = &self.river {
            blend = blend.max(smoothstep(WALL, 0.3, river.outside(local)));
        }
        let ground = self.ground(world);
        ground + (natural - ground) * blend
    }

    /// Height of the town's own ground at a point it reaches.
    pub fn ground(&self, world: Vec2) -> f32 {
        self.land.height(world - self.site.center)
    }

    pub(in crate::terrain) fn entrances(&self) -> Vec<Entrance> {
        self.entrances.clone()
    }

    /// Distance from the edge of the nearest street, negative on it; no
    /// more than `REACH` where none is near.
    fn from_street(&self, local: Vec2, square: &Square) -> f32 {
        self.nearest_street(local, square).0
    }

    /// `from_street`, and whether that street is cobbled.
    /// How far `local` is outside the nearest street's edge, and how far
    /// toward cobbles the surface there is: 0 on smooth asphalt, 1 a metre
    /// or more outside every asphalt street, linear between. Asphalt wins
    /// where streets overlap at junctions, so a side street's cobbles stop
    /// at the main street's edge; and as a distance rather than a flag the
    /// edge stays straight between the ground's vertices.
    fn nearest_street(&self, local: Vec2, square: &Square) -> (f32, f32) {
        let mut off = REACH;
        let mut asphalt = REACH;
        for &id in &square.streets {
            let street = &self.streets[id as usize];
            let outside = segment_distance(local, street.from, street.to) - street.half_width;
            off = off.min(outside);
            if street.cobbles < 0.5 {
                asphalt = asphalt.min(outside);
            }
        }
        (off, (0.5 + asphalt).clamp(0.0, 1.0))
    }

    pub(in crate::terrain) fn cover(&self, world: Vec2) -> TownCover {
        let local = world - self.site.center;
        let Some(square) = self.square(local) else {
            return TownCover {
                street: 0.0,
                pavement: 0.0,
                cobbles: 0.0,
                off: REACH,
            };
        };
        let (off, cobbles) = self.nearest_street(local, square);
        // Linear in distance across each edge, so that the ground's
        // vertices, a metre apart, carry straight edges to its shader.
        let strips = (square.strips.iter()).map(|&id| {
            let strip = &self.strips[id as usize];
            strip.half - segment_distance(local, strip.from, strip.to)
        });
        let plot = (square.plots.iter())
            .map(|&id| depth(&self.plots[id as usize], local))
            .chain(strips)
            .fold(-REACH, f32::max);
        TownCover {
            street: (0.5 - off).clamp(0.0, 1.0),
            cobbles,
            off,
            pavement: (0.5 + (PAVEMENT - off).max(plot)).clamp(0.0, 1.0),
        }
    }

    /// How far the grass at a world point is kept short, 0 to 1: in parks,
    /// and in the gardens round houses.
    pub(in crate::terrain) fn mown(&self, world: Vec2) -> f32 {
        let local = world - self.site.center;
        let Some(square) = self.square(local) else {
            return 0.0;
        };
        if (square.lawns.iter()).any(|&id| inside(&self.lawns[id as usize], local)) {
            return 1.0;
        }
        let house = (square.buildings.iter())
            .map(|&id| self.buildings[id as usize].distance(local))
            .fold(REACH, f32::min);
        ((REACH - 1.0 - house) / 2.0).clamp(0.0, 1.0)
    }

    /// What a map shows at a point of the town, if it is not open ground.
    pub(in crate::terrain) fn map_color(&self, world: Vec2) -> Option<[f32; 3]> {
        let local = world - self.site.center;
        let roofed = (self.square(local)?.buildings.iter())
            .any(|&id| self.buildings[id as usize].distance(local) <= 0.0);
        let cover = self.cover(world);
        if roofed {
            Some([0.62, 0.32, 0.24])
        } else if cover.street > 0.5 {
            Some([0.3, 0.29, 0.27])
        } else {
            (cover.pavement > 0.5).then_some([0.66, 0.63, 0.57])
        }
    }

    /// The bridges whose middle is in the square world area from `low` to
    /// `high`.
    pub(in crate::terrain) fn bridges_in(&self, low: Vec2, high: Vec2) -> Vec<Bridge> {
        let center = self.site.center;
        (self.bridges.iter())
            .filter(|(a, b, _)| {
                let middle = (*a + *b) / 2.0 + center;
                middle.cmpge(low).all() && middle.cmplt(high).all()
            })
            .map(|&(a, b, half_width)| {
                let end = |at: Vec2| (at + center).extend(self.ground(at + center)).xzy();
                Bridge {
                    start: end(a),
                    end: end(b),
                    half_width,
                    stone: true,
                    goes_on: false,
                }
            })
            .collect()
    }

    /// Whether streets, squares, or buildings come within `margin` of a
    /// point, where nothing else may stand.
    pub fn occupied(&self, world: Vec2, margin: f32) -> bool {
        let local = world - self.site.center;
        self.square(local).is_some_and(|square| {
            self.from_street(local, square) < PAVEMENT.max(margin)
                || (square.plots.iter()).any(|&id| inside(&self.plots[id as usize], local))
                || (square.lawns.iter()).any(|&id| inside(&self.lawns[id as usize], local))
                || (square.buildings.iter())
                    .any(|&id| self.buildings[id as usize].distance(local) < margin)
        })
    }

    /// The planted trees in the square world area from `low` to `high`,
    /// and the look those of a row share.
    pub(in crate::terrain) fn trees_in(&self, low: Vec2, high: Vec2) -> Vec<(Vec2, Option<u32>)> {
        let center = self.site.center;
        (self.trees.iter())
            .map(|(tree, look)| (*tree + center, *look))
            .filter(|(at, _)| at.cmpge(low).all() && at.cmplt(high).all())
            .collect()
    }

    /// What stands about in the square world area from `low` to `high`, at
    /// world points.
    pub(in crate::terrain) fn things_in(
        &self,
        low: Vec2,
        high: Vec2,
    ) -> impl Iterator<Item = Thing> {
        let center = self.site.center;
        (self.things.iter())
            .map(move |thing| Thing {
                at: thing.at + center,
                ..*thing
            })
            .filter(move |thing| thing.at.cmpge(low).all() && thing.at.cmplt(high).all())
    }

    /// The paint on the streets in the square area from `low` to `high`
    /// around the town's centre, and the garden paths that start there.
    pub(super) fn paving_in(&self, low: Vec2, high: Vec2) -> (Vec<Mark>, Vec<Strip>) {
        let within = |at: Vec2| at.cmpge(low).all() && at.cmplt(high).all();
        let marks = self.marks.iter().filter(|mark| within(mark.at));
        let strips = self.strips.iter().filter(|strip| within(strip.from));
        (marks.copied().collect(), strips.copied().collect())
    }

    /// The shop serving a car at a world point, and which of the town's it
    /// is.
    pub fn serving(&self, world: Vec2) -> Option<(usize, Trade)> {
        let local = world - self.site.center;
        (self.servings.iter())
            .position(|serving| serving.reaches(local))
            .map(|i| (i, self.servings[i].trade))
    }

    pub fn radius(&self) -> f32 {
        self.site.radius()
    }

    pub fn center(&self) -> Vec2 {
        self.site.center
    }

    /// Where to stand in the world to see `sight`, and which way to look:
    /// in a shop's bay, or on the street nearest a park or the market.
    pub fn viewpoint(&self, sight: Sight) -> Option<(Vec2, Vec2)> {
        let center = self.site.center;
        let look = |target: Vec2| {
            let at = (self.nodes.iter())
                .filter(|(_, next)| !next.is_empty())
                .map(|(at, _)| *at)
                .min_by(|a, b| a.distance(target).total_cmp(&b.distance(target)))?;
            Some((at + center, (target - at).normalize_or(Vec2::X)))
        };
        match sight {
            Sight::Trade(trade) => (self.servings.iter())
                .find(|serving| serving.trade == trade)
                .map(|serving| (serving.bay + center, serving.along)),
            Sight::Square => look(self.site.shop - center),
            Sight::Park => (self.things.iter())
                .find(|thing| matches!(thing.fixture, Fixture::Bandstand | Fixture::Statue))
                .and_then(|thing| look(thing.at)),
        }
    }

    /// How far a point is off the nearest street, `REACH` at most.
    pub(super) fn off_street(&self, local: Vec2) -> f32 {
        self.square(local)
            .map_or(REACH, |square| self.from_street(local, square))
    }

    pub(super) fn built_within(&self, local: Vec2, distance: f32) -> bool {
        self.square(local).is_some_and(|square| {
            (square.buildings.iter())
                .any(|&id| self.buildings[id as usize].distance(local) < distance)
        })
    }

    /// The ends of the asphalt street whose edge is within `reach`, if it is
    /// the nearest street.
    pub(super) fn wide_street(&self, local: Vec2, reach: f32) -> Option<(Vec2, Vec2)> {
        let square = self.square(local)?;
        let off =
            |street: &Street| segment_distance(local, street.from, street.to) - street.half_width;
        (square.streets.iter())
            .map(|&id| &self.streets[id as usize])
            .min_by(|a, b| off(a).total_cmp(&off(b)))
            .filter(|street| street.cobbles < 0.5 && off(street) < reach)
            .map(|street| (street.from, street.to))
    }

    /// Whether the street between two nodes goes over the river.
    pub(super) fn bridged(&self, from: Vec2, to: Vec2) -> bool {
        (self.river.as_ref()).is_some_and(|river| river.bridge(from, to).is_some())
    }

    /// The paved ground around a point.
    pub(super) fn plot_at(&self, local: Vec2) -> Option<&[Vec2]> {
        (self.plots.iter())
            .find(|plot| inside(plot, local))
            .map(Vec::as_slice)
    }

    /// The buildings whose middle is in the square world area from `low` to
    /// `high`.
    pub(super) fn buildings_in(&self, low: Vec2, high: Vec2) -> impl Iterator<Item = &Building> {
        let (low, high) = (low - self.site.center, high - self.site.center);
        self.buildings.iter().filter(move |building| {
            let at = building.center();
            at.cmpge(low).all() && at.cmplt(high).all()
        })
    }

    /// Whether another building stands against wall `side` of `building`.
    pub(super) fn walled(&self, building: &Building, side: usize) -> bool {
        let (a, b) = (building.corners[side], building.corners[(side + 1) % 4]);
        let at = (a + b) / 2.0 - (b - a).normalize_or_zero().perp();
        self.square(at).is_some_and(|square| {
            (square.buildings.iter()).any(|&id| self.buildings[id as usize].distance(at) < 0.4)
        })
    }

    /// The two ends, in the world, of one of its longer stretches of street,
    /// picked by `share` (`0..1`).
    pub fn stretch(&self, share: f32) -> Option<(Vec2, Vec2)> {
        let long: Vec<(Vec2, Vec2)> = (self.nodes.iter().enumerate())
            .flat_map(|(a, (from, next))| {
                (next.iter())
                    .filter(move |b| a < **b)
                    .map(|b| (*from, self.nodes[*b].0))
            })
            .filter(|(from, to)| from.distance(*to) > 18.0)
            .collect();
        let index = (share * long.len() as f32) as usize;
        let (from, to) = long.get(index)?;
        Some((from + self.site.center, to + self.site.center))
    }

    /// The way along the streets between the junctions nearest two points,
    /// on the ground, or nothing if no streets join them.
    pub fn way(&self, from: Vec2, to: Vec2) -> Vec<Vec3> {
        let nearest = |world: Vec2| {
            let local = world - self.site.center;
            (0..self.nodes.len())
                .filter(|&i| !self.nodes[i].1.is_empty())
                .min_by(|&a, &b| {
                    let distance = |i: usize| self.nodes[i].0.distance_squared(local);
                    distance(a).total_cmp(&distance(b))
                })
        };
        let (Some(start), Some(goal)) = (nearest(from), nearest(to)) else {
            return Vec::new();
        };
        // Costs in whole centimetres, which order in the heap.
        let mut best = vec![u32::MAX; self.nodes.len()];
        let mut came = vec![usize::MAX; self.nodes.len()];
        best[start] = 0;
        let mut open = BinaryHeap::from([Reverse((0, start))]);
        while let Some(Reverse((cost, node))) = open.pop() {
            if node == goal {
                break;
            }
            if cost > best[node] {
                continue;
            }
            for &next in &self.nodes[node].1 {
                let length = self.nodes[node].0.distance(self.nodes[next].0);
                let total = cost + (length * 100.0) as u32;
                if total < best[next] {
                    (best[next], came[next]) = (total, node);
                    open.push(Reverse((total, next)));
                }
            }
        }
        if best[goal] == u32::MAX {
            return Vec::new();
        }
        let mut turns = vec![goal];
        while let Some(&last) = turns.last()
            && last != start
        {
            turns.push(came[last]);
        }
        turns.reverse();
        // As close as a road's points, so the guide follows every hump.
        const STEP: f32 = 4.0;
        let mut points = vec![self.nodes[start].0];
        for pair in turns.windows(2) {
            let (a, b) = (self.nodes[pair[0]].0, self.nodes[pair[1]].0);
            let steps = (a.distance(b) / STEP).ceil().max(1.0) as usize;
            points.extend((1..=steps).map(|i| a.lerp(b, i as f32 / steps as f32)));
        }
        (points.into_iter())
            .map(|local| {
                let at = local + self.site.center;
                at.extend(self.ground(at)).xzy()
            })
            .collect()
    }
}
