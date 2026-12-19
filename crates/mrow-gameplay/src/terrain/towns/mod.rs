//! Towns: whole towns of crooked streets, far bigger than the villages in
//! `sites.rs`. Each square cell of the world may hold one, laid out from the
//! seed and the land under it: an old river city where water bounds it, a
//! market town in open country. This file picks where and runs the steps of
//! the layout; `town.rs` answers what is at a point.

mod buildings;
mod districts;
mod geometry;
mod graph;
mod houses;
mod land;
mod main_streets;
mod outline;
mod river;
mod streets;
mod town;

use std::{
    collections::HashMap,
    sync::{Arc, OnceLock, PoisonError, RwLock},
};

use bevy::prelude::*;

use super::{
    REGION, RiverPoint, SplitMix,
    sites::{Entrance, PAD_BLEND, Site, SiteKind},
};
use districts::Districts;
use graph::{EdgeKind, Graph};
use land::Land;
use outline::Outline;
use river::River;

pub(super) use buildings::{TownChunk, town_chunk};
pub use town::{Town, TownKind};

/// What every town's buildings are drawn with; their colours are in
/// the mesh.
#[derive(Resource)]
pub(super) struct TownMaterial(pub Handle<StandardMaterial>);

pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        Startup,
        |mut commands: Commands, mut materials: ResMut<Assets<StandardMaterial>>| {
            let material = materials.add(StandardMaterial {
                perceptual_roughness: 0.88,
                // Eaves are seen from below.
                cull_mode: None,
                double_sided: true,
                ..default()
            });
            commands.insert_resource(TownMaterial(material));
        },
    );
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

type Answer = Arc<OnceLock<Option<Arc<Town>>>>;

/// The towns of one world seed. Each cell's answer is worked out once,
/// by whichever task asks first.
pub struct TownMap {
    seed: u32,
    checked: RwLock<HashMap<IVec2, Answer>>,
}

impl TownMap {
    pub fn new(seed: u32) -> Self {
        Self {
            seed,
            checked: RwLock::default(),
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
        let known = self
            .checked
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&cell)
            .cloned();
        let answer = known.unwrap_or_else(|| {
            let mut checked = self.checked.write().unwrap_or_else(PoisonError::into_inner);
            checked.entry(cell).or_default().clone()
        });
        answer.get_or_init(|| self.settle(cell, around)).clone()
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
            let off = on.width / 2.0 + 25.0 + 45.0 * rng.unit();
            let center = on.position + on.side * side * off;
            let seed = rng.next();
            let inside = center.cmpge(low).all() && center.cmplt(high).all();
            if !inside || !usable(center) {
                return None;
            }
            let (near, far) = river::span(center);
            let river = River::new(center, &(around.reaches)(near, far))?;
            if !river.suits() {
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
    let rc = layout.river.is_some();
    let Some(land) = Land::new(&layout, |at| (around.raw)(center + at)) else {
        if rc {}
        return None;
    };
    let Some(main) = main_streets::main_streets(&layout, &land) else {
        if rc {}
        return None;
    };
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
    graph.find_faces();
    let districts = Districts::new(&layout, &land, &main.villages, &graph);
    let built = streets::cut_streets(&layout, &mut graph, &districts);
    streets::finish_streets(&layout, &mut graph, &built);
    let mut entrances = ways_out(&layout, &mut graph, &main.gates);
    if entrances.len() < 2 {
        if rc {}
        return None;
    }
    graph.keep_reachable();
    graph.find_faces();
    let (mut blocks, market) = houses::build(&layout, &graph, &districts);
    let bridges = bridges(&layout, &graph);
    blocks.push(houses::parapets(&graph, layout.river.as_deref(), &bridges));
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
    Some(Town::new(
        site,
        kind,
        land,
        layout.outline,
        entrances,
        (layout.river.clone(), bridges),
        &graph,
        blocks,
    ))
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

/// Where the streets cross the river: each bridge's ends and half its width.
fn bridges(layout: &Layout, graph: &Graph) -> Vec<(Vec2, Vec2, f32)> {
    let Some(river) = &layout.river else {
        return Vec::new();
    };
    (graph.edges.iter())
        .filter(|(_, kind)| kind.is_street())
        .filter_map(|(&(a, b), kind)| {
            let (from, to) = river.bridge(graph.nodes[a].at, graph.nodes[b].at)?;
            Some((from, to, kind.width() / 2.0))
        })
        .collect()
}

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
