//! Towns: whole towns of crooked streets, far bigger than the villages in
//! `sites.rs`. Each square cell of the world may hold one, laid out from the
//! seed and the land under it: an old river city where water bounds it, a
//! market town in open country. This file picks where and runs the steps of
//! the layout; `town.rs` answers what is at a point.

mod buildings;
mod canvas;
mod districts;
mod facades;
mod gardens;
mod geometry;
mod graph;
mod houses;
mod kit;
mod land;
mod landmarks;
mod main_streets;
mod market;
mod outline;
mod palette;
mod parks;
mod paving;
mod river;
mod roofs;
mod shine;
mod streets;
mod streetscape;
mod things;
mod town;
mod trades;

use std::{collections::BTreeSet, sync::Arc};

use avian3d::prelude::*;
use bevy::{light::NotShadowCaster, prelude::*};

use super::{
    DistanceFade, REGION, RiverPoint, SplitMix,
    imposters::Detail,
    once_map::OnceMap,
    sites::{Entrance, PAD_BLEND, Site, SiteKind},
};
use buildings::Layer;
use districts::Districts;
use graph::{EdgeKind, Graph, Node};
use land::Land;
use outline::Outline;
use river::River;

pub(super) use buildings::{TownChunk, town_chunk};
pub use houses::Trade;
pub(super) use kit::{TownKit, TownMaterials};
pub use town::{Town, TownKind};
pub use trades::Sight;

pub(super) fn plugin(app: &mut App) {
    kit::plugin(app);
    app.add_systems(
        Update,
        (shine::raise, shine::turn)
            .chain()
            .run_if(resource_exists::<super::Terrain>),
    );
}

/// How far from the middle of a chunk its buildings' windows and doors are
/// modelled rather than flat.
const DRESSED: f32 = 120.0;

/// Spawns the buildings of the chunk entity `chunk`.
pub(super) fn spawn(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &TownMaterials,
    chunk: Entity,
    town: TownChunk,
) {
    let root = commands
        .spawn((
            Name::new("Town"),
            shine::TownPart,
            Transform::default(),
            Visibility::default(),
            ChildOf(chunk),
        ))
        .id();
    if let Some(collider) = town.collider {
        commands.entity(root).insert((RigidBody::Static, collider));
    }
    for (layer, mesh) in town.meshes {
        let material = match layer {
            Layer::Shell(surface) | Layer::Near(surface) | Layer::Far(surface) => {
                &materials.surfaces[surface as usize]
            }
        };
        let mut part = commands.spawn((
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(material.clone()),
            DistanceFade,
            Transform::default(),
            ChildOf(root),
        ));
        match layer {
            Layer::Near(_) => part.insert(Detail::Model(DRESSED)),
            Layer::Far(_) => part.insert((Detail::Imposter(DRESSED), NotShadowCaster)),
            _ => &mut part,
        };
    }
}

/// Regions along a side of the cell that holds at most one town.
const REGIONS: i32 = 5;
const CELL: f32 = REGIONS as f32 * REGION;
/// Chance that a cell whose land has room for a town gets one.
const CHANCE: f32 = 0.9;
/// Places looked at per cell before it is left without a town: beside its
/// rivers for a river city, then anywhere for a market town.
const RIVER_TRIES: usize = 40;
const TRIES: usize = 80;
/// Distance from the centre to the rim of a town's land.
const REACH: f32 = SiteKind::Town.radius();
/// Towns keep this far inside their cell, so a point only ever looks at its
/// own.
const MARGIN: f32 = REACH + PAD_BLEND + 20.0;
/// No towns this close to the world origin, where a new game starts.
const START_CLEAR: f32 = REACH + 260.0;

/// What a town's layout starts from.
struct Layout {
    seed: u64,
    kind: TownKind,
    /// The river a river city grows across.
    river: Option<Arc<River>>,
    /// Roughly how far from the centre the houses reach.
    radius: f32,
    outline: Outline,
}

/// Random numbers for one step (`salt`) of a layout at one point of it.
fn stream(seed: u64, salt: u64, at: Vec2) -> SplitMix {
    let at = (at * 8.0).round().as_ivec2();
    let mut mixed = SplitMix::from_key(seed ^ salt << 48);
    SplitMix::from_key(mixed.next() ^ ((at.x as u32 as u64) << 32 | at.y as u32 as u64))
}

/// The land a town may stand on, as the height field knows it.
pub(super) struct Surroundings<'a> {
    /// The rough shape of the land, cheap to ask for.
    pub broad: &'a dyn Fn(Vec2) -> f32,
    pub raw: &'a dyn Fn(Vec2) -> f32,
    pub near_water: &'a dyn Fn(Vec2, f32) -> bool,
    /// The same for lakes, marsh pools and the sea, not rivers.
    pub near_lake: &'a dyn Fn(Vec2, f32) -> bool,
    /// The reaches of rivers in the square from one point to another, each
    /// from a point to the next downstream.
    pub reaches: &'a dyn Fn(Vec2, Vec2) -> Vec<(RiverPoint, RiverPoint)>,
    /// Whether a forecast station stands within a distance.
    pub station_near: &'a dyn Fn(Vec2, f32) -> bool,
}

/// The towns of one world seed. Each cell's answer is worked out once,
/// by whichever task asks first.
pub struct TownMap {
    seed: u32,
    checked: OnceMap<IVec2, Option<Arc<Town>>>,
}

impl TownMap {
    pub fn new(seed: u32) -> Self {
        Self {
            seed,
            checked: OnceMap::default(),
        }
    }

    pub fn cell_of(world: Vec2) -> IVec2 {
        (world / CELL).floor().as_ivec2()
    }

    /// The cell a region of the site map lies in.
    pub fn cell_of_region(region: IVec2) -> IVec2 {
        region.div_euclid(IVec2::splat(REGIONS))
    }

    /// The town in `cell`, if it has one.
    pub(super) fn in_cell(&self, cell: IVec2, around: &Surroundings) -> Option<Arc<Town>> {
        self.checked.get_or_init(cell, || self.settle(cell, around))
    }

    /// Looks for room in `cell` and lays a town out there: a river city
    /// beside a river through the cell, if one fits, otherwise a market
    /// town in open country.
    fn settle(&self, cell: IVec2, around: &Surroundings) -> Option<Arc<Town>> {
        let mut rng = SplitMix::new(self.seed ^ 0x0070_3125, cell);
        if rng.unit() >= CHANCE {
            return None;
        }
        let low = cell.as_vec2() * CELL + MARGIN;
        let high = low + CELL - 2.0 * MARGIN;
        let usable = |center: Vec2| {
            center.length() >= START_CLEAR && !(around.station_near)(center, REACH + 120.0)
        };
        let sites = River::sites(&(around.reaches)(low, high));
        let river_city = (0..RIVER_TRIES).find_map(|_| {
            let on = *sites.get((rng.unit() * sites.len() as f32) as usize)?;
            let side = if rng.unit() < 0.5 { -1.0 } else { 1.0 };
            let off = on.width + 25.0 + 45.0 * rng.unit();
            let center = on.position + on.side * side * off;
            let seed = rng.next();
            let inside = center.cmpge(low).all() && center.cmplt(high).all();
            if !inside || !usable(center) {
                return None;
            }
            let (near, far) = river::span(center);
            let river = River::new(center, &(around.reaches)(near, far))?;
            if !river.suits((around.raw)(center)) {
                return None;
            }
            let outline = Outline::find(center, around, false)?;
            lay_out(center, seed, outline, Some(Arc::new(river)), around).map(Arc::new)
        });
        if river_city.is_some() {
            return river_city;
        }
        (0..TRIES).find_map(|_| {
            let center = low + Vec2::new(rng.unit(), rng.unit()) * (high - low);
            let seed = rng.next();
            if !usable(center) {
                return None;
            }
            let outline = Outline::find(center, around, true)?;
            lay_out(center, seed, outline, None, around).map(Arc::new)
        })
    }
}

fn lay_out(
    center: Vec2,
    seed: u64,
    outline: Outline,
    river: Option<Arc<River>>,
    around: &Surroundings,
) -> Option<Town> {
    let kind = if river.is_some() {
        TownKind::RiverCity
    } else {
        TownKind::MarketTown
    };
    let layout = Layout {
        seed,
        kind,
        river,
        radius: kind.radius() * (1.0 + 0.16 * stream(seed, 1, Vec2::ZERO).unit()),
        outline,
    };
    let land = Land::new(&layout, |at| (around.raw)(center + at))?;
    let main = main_streets::main_streets(&layout, &land)?;
    let mut lines: Vec<(Vec<Vec2>, EdgeKind)> = main
        .lines
        .into_iter()
        .map(|line| (line, EdgeKind::Main))
        .collect();
    lines.push((layout.outline.line(), EdgeKind::Rim));
    if let Some(river) = &layout.river {
        lines.extend((river.quays(&layout.outline).into_iter()).map(|line| (line, EdgeKind::Quay)));
    }
    let mut graph = Graph::arrange(&lines);
    graph.prune();
    quays(&layout, &mut graph);
    // The rim, the water's edge and the straight ways out stay put.
    let pinned = |graph: &Graph, node: usize| {
        let Node { at, next } = &graph.nodes[node];
        let straight = layout.radius * main_streets::STRAIGHT - 1.0;
        (next.iter()).any(|&next| matches!(graph.kind(node, next), EdgeKind::Rim | EdgeKind::Quay))
            || (main.gates.iter())
                .any(|out| at.perp_dot(*out).abs() < 1.0 && at.dot(*out) > straight)
    };
    graph.close_loops(pinned);
    let districts = Districts::new(&layout, &land, &main.villages, &graph);
    let built = streets::cut_streets(&layout, &mut graph, &districts);
    streets::finish_streets(&layout, &mut graph, &built);
    graph.close_loops(pinned);
    let mut entrances = ways_out(&layout, &mut graph, &main.gates);
    if entrances.len() < 2 {
        return None;
    }
    let bridges = bridges(&layout, &mut graph);
    graph.keep_reachable();
    // Only the bridges whose street is still there.
    let bridges: Vec<(Vec2, Vec2, f32)> = (bridges.into_iter())
        .filter(|(start, end, ..)| {
            graph
                .edges
                .contains_key(&(*start.min(end), *start.max(end)))
        })
        .map(|(_, _, a, b, half_width)| (a, b, half_width))
        .collect();
    graph.find_faces();
    let (mut blocks, market) = houses::build(&layout, &graph, &districts);
    blocks.push(market::parapets(&layout, &bridges));
    for entrance in &mut entrances {
        entrance.inner += center;
    }
    let site = Site {
        kind: SiteKind::Town,
        center,
        ground: land.height(Vec2::ZERO),
        yaw: 0.0,
        seed,
        shop: center + market,
    };
    let mut town = Town::new(
        site,
        kind,
        land,
        layout.outline,
        entrances,
        (layout.river.clone(), bridges),
        &graph,
        blocks,
    );
    town.furnish(&graph, market);
    Some(town)
}

impl TownKind {
    /// Roughly how far from the centre its houses reach, at least.
    fn radius(self) -> f32 {
        match self {
            Self::RiverCity => 350.0,
            Self::MarketTown => 300.0,
        }
    }

    /// Height of the rise under the old town, in metres.
    fn hill(self) -> f32 {
        match self {
            Self::RiverCity => 3.0,
            Self::MarketTown => 18.0,
        }
    }
}

/// Carries the streets over the river. Each run of street from dry ground
/// on one bank through the water to dry ground on the other becomes one
/// straight bridge, the most important first, none within `BRIDGE_GAP` of
/// another; the rest of the street in the water is dropped. Gives each
/// bridge's street (its two nodes), its ends, and half its width.
fn bridges(layout: &Layout, graph: &mut Graph) -> Vec<(usize, usize, Vec2, Vec2, f32)> {
    let Some(river) = &layout.river else {
        return Vec::new();
    };
    let at = |graph: &Graph, node: usize| graph.nodes[node].at;
    let dry = |at: Vec2| river.outside(at) > river::WALL;
    let wet: BTreeSet<(usize, usize)> = (graph.edges.iter())
        .filter(|(_, kind)| kind.is_street())
        .map(|(pair, _)| *pair)
        .filter(|&(a, b)| river.bridge(at(graph, a), at(graph, b)).is_some())
        .collect();
    // Runs through the water: their ends, kind, and edges.
    let mut runs: Vec<(usize, usize, EdgeKind, Vec<(usize, usize)>)> = Vec::new();
    let mut used: BTreeSet<(usize, usize)> = BTreeSet::new();
    let pair = |a: usize, b: usize| (a.min(b), a.max(b));
    for &(a, b) in &wet {
        for (start, first) in [(a, b), (b, a)] {
            if used.contains(&(a, b)) || !dry(at(graph, start)) {
                continue;
            }
            let mut edges = vec![(a, b)];
            let (mut previous, mut here) = (start, first);
            let mut kind = graph.kind(a, b);
            // On through the water while the street goes on in one way.
            while !dry(at(graph, here)) {
                let onward: Vec<usize> = (graph.nodes[here].next.iter().copied())
                    .filter(|&next| next != previous && wet.contains(&pair(here, next)))
                    .collect();
                let [next] = onward[..] else {
                    break;
                };
                edges.push(pair(here, next));
                kind = kind.max(graph.kind(here, next));
                (previous, here) = (here, next);
            }
            used.extend(edges.iter().copied());
            if dry(at(graph, here)) {
                runs.push((start, here, kind, edges));
            }
        }
    }
    // Whatever is left in the water leads nowhere.
    for (a, b) in wet.difference(&used) {
        graph.drop_edge(*a, *b);
    }
    runs.sort_by(|x, y| y.2.width().total_cmp(&x.2.width()));
    let mut bridges: Vec<(usize, usize, Vec2, Vec2, f32)> = Vec::new();
    for (start, end, kind, edges) in runs {
        for (a, b) in edges {
            graph.drop_edge(a, b);
        }
        let (from, to) = (at(graph, start), at(graph, end));
        match river.bridge(from, to) {
            // Back to the same bank, clear of the water.
            None => graph.add_edge(start, end, kind),
            // Along one bank, too near the water: no bridge, and no street.
            Some(_) if river.bank(from) * river.bank(to) >= 0.0 => {}
            Some((a, b)) => {
                let middle = (a + b) / 2.0;
                let spaced = (bridges.iter())
                    .all(|(_, _, c, d, _)| middle.distance((*c + *d) / 2.0) > BRIDGE_GAP);
                if spaced && from.distance(to) < BRIDGE_LONGEST {
                    graph.add_edge(start, end, kind);
                    bridges.push((start, end, a, b, kind.width() / 2.0));
                }
            }
        }
    }
    bridges
}

/// Least distance between the middles of two bridges, and the longest
/// street a bridge may replace, in metres.
const BRIDGE_GAP: f32 = 70.0;
const BRIDGE_LONGEST: f32 = 120.0;

/// Turns the rim into a quay where water stops the land, in a river city.
fn quays(layout: &Layout, graph: &mut Graph) {
    if layout.kind != TownKind::RiverCity {
        return;
    }
    let rim: Vec<(usize, usize)> = (graph.edges.iter())
        .filter(|(_, kind)| **kind == EdgeKind::Rim)
        .map(|(pair, _)| *pair)
        .collect();
    for (a, b) in rim {
        let middle = (graph.nodes[a].at + graph.nodes[b].at) / 2.0;
        if layout.outline.quay(middle) > 0.99 {
            graph.set_kind(a, b, EdgeKind::Quay);
        }
    }
}

/// Where roads may come in: at the last junction on each straight way out.
/// Beyond it the way out is only the road's, if one comes. A way out that
/// bends before its last junction is left out.
fn ways_out(layout: &Layout, graph: &mut Graph, gates: &[Vec2]) -> Vec<Entrance> {
    let mut entrances = Vec::new();
    for &out in gates {
        let rim = out * REACH;
        let Some(start) = (0..graph.nodes.len()).min_by(|&a, &b| {
            let distance = |i: usize| graph.nodes[i].at.distance(rim);
            distance(a).total_cmp(&distance(b))
        }) else {
            continue;
        };
        let (mut last, mut node) = (usize::MAX, start);
        let mut tail = Vec::new();
        while node == start || graph.nodes[node].next.len() == 2 {
            let inward = (graph.nodes[node].next.iter().copied())
                .find(|&next| next != last && graph.kind(node, next) == EdgeKind::Main);
            let Some(next) = inward else {
                break;
            };
            tail.push((node, next));
            (last, node) = (node, next);
            if node == start {
                break;
            }
        }
        let inner = graph.nodes[node].at;
        let straight = inner.perp_dot(out).abs() < 1.0
            && inner.dot(out) > layout.radius * main_streets::STRAIGHT - 1.0;
        for (a, b) in tail {
            if straight {
                graph.set_kind(a, b, EdgeKind::Tail);
            } else {
                graph.drop_edge(a, b);
            }
        }
        if straight {
            entrances.push(Entrance { inner, out });
        }
    }
    entrances
}
