//! Blocks and the houses on them: each block's streets are walked and lined
//! with houses whose width, depth, gaps and height follow the district and
//! the kind of town. The block nearest the centre stays open as the market,
//! with a fountain, stalls, and a church by it.

use bevy::prelude::*;

use super::{
    Layout, TownKind,
    districts::{District, Districts, survey},
    geometry::{Corner, OrientedBox, area, centroid, crossing, inset, inside, segment_distance},
    graph::{EdgeKind, Graph},
    stream,
};
use crate::terrain::SplitMix;

/// Width of the paved strip between a street and the houses.
pub(super) const PAVEMENT: f32 = 2.0;
const PARKS: f32 = 0.07;

/// How a building looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Style {
    OldTown,
    Inner,
    Suburb,
    Church,
    Tower,
    Fountain,
    /// A market stall: a counter under a striped canopy.
    Stall,
    /// The low stone wall along a quay's water side.
    Parapet,
}

/// A box with an optional gable roof.
#[derive(Clone, Debug)]
pub(crate) struct Building {
    /// Its corners relative to the town's centre, the street front between
    /// the first two, inside on the `perp()` side of each edge.
    pub corners: [Vec2; 4],
    /// Height of the walls above the highest ground under them.
    pub height: f32,
    /// Rise of the roof per metre of half its span; 0 for a flat one.
    pub pitch: f32,
    pub style: Style,
    /// Whether its ground floor is a shop with an awning over the street.
    pub shop: bool,
}

impl Building {
    fn new(center: Vec2, along: Vec2, size: Vec2, height: f32, pitch: f32, style: Style) -> Self {
        let (u, v) = (along * size.x / 2.0, along.perp() * size.y / 2.0);
        Self {
            corners: [
                center - u - v,
                center + u - v,
                center + u + v,
                center - u + v,
            ],
            height,
            pitch,
            style,
            shop: false,
        }
    }

    pub fn center(&self) -> Vec2 {
        (self.corners[0] + self.corners[2]) / 2.0
    }

    /// Width along the street, then depth.
    pub fn size(&self) -> Vec2 {
        let [a, b, c, _] = self.corners;
        Vec2::new(a.distance(b), b.distance(c))
    }

    pub fn distance(&self, at: Vec2) -> f32 {
        let along = (self.corners[1] - self.corners[0]).normalize_or(Vec2::X);
        let offset = at - self.center();
        let local = Vec2::new(offset.dot(along), offset.dot(along.perp()));
        (local.abs() - self.size() / 2.0).max(Vec2::ZERO).length()
    }

    /// Whether two buildings overlap by more than `slack`; a negative one
    /// keeps them that far apart.
    fn overlaps(&self, other: &Self, slack: f32) -> bool {
        [self, other].iter().all(|side| {
            let axis = (side.corners[1] - side.corners[0]).normalize_or(Vec2::X);
            [axis, axis.perp()].iter().all(|axis| {
                let span = |b: &Self| {
                    let on = b.corners.map(|corner| corner.dot(*axis));
                    (
                        on.iter().copied().fold(f32::INFINITY, f32::min),
                        on.iter().copied().fold(f32::NEG_INFINITY, f32::max),
                    )
                };
                let (a, b) = (span(self), span(other));
                a.1 > b.0 + slack && b.1 > a.0 + slack
            })
        })
    }

    /// Whether two buildings face the same way, give or take a few
    /// degrees, so their walls meet flush.
    fn lines_up(&self, other: &Self) -> bool {
        let axis = |b: &Self| (b.corners[1] - b.corners[0]).normalize_or(Vec2::X);
        axis(self).dot(axis(other)).abs() > 0.99
    }

    fn within(&self, outline: &[Vec2]) -> bool {
        let center = self.center();
        self.corners.iter().all(|corner| {
            let inward = (center - corner).normalize_or_zero() * 0.9;
            inside(outline, corner + inward)
        })
    }
}

/// A block of the town.
pub(super) struct Block {
    /// The ground behind the pavements.
    pub plot: Vec<Vec2>,
    /// Whether that ground is paved rather than garden.
    pub paved: bool,
    pub buildings: Vec<Building>,
    pub trees: Vec<Vec2>,
}

struct Habit {
    width: (f32, f32),
    depth: (f32, f32),
    /// Space between houses, and between house and pavement.
    gap: f32,
    front: f32,
    height: (f32, f32),
    style: Style,
    /// Chance of a pitched roof.
    pitched: f32,
    /// Chance of a shop on the ground floor.
    shops: f32,
}

fn habit(kind: TownKind, district: District) -> Habit {
    let mut habit = base_habit(district);
    let (lift, shops) = match (kind, district) {
        (_, District::Suburb) => (1.0, 0.0),
        (TownKind::RiverCity, _) => (1.2, 0.5),
        (TownKind::MarketTown, _) => (0.8, 0.6),
    };
    habit.height = (habit.height.0 * lift, habit.height.1 * lift);
    habit.shops = shops;
    if kind == TownKind::MarketTown && district == District::Suburb {
        habit.gap *= 1.3;
    }
    habit
}

fn base_habit(district: District) -> Habit {
    match district {
        District::OldTown => Habit {
            width: (7.0, 13.0),
            depth: (9.0, 13.0),
            gap: 0.0,
            front: 0.0,
            height: (6.5, 12.0),
            style: Style::OldTown,
            pitched: 1.0,
            shops: 0.0,
        },
        District::Inner => Habit {
            width: (13.0, 22.0),
            depth: (12.0, 15.0),
            gap: 0.0,
            front: 0.5,
            height: (12.0, 16.5),
            style: Style::Inner,
            pitched: 0.6,
            shops: 0.0,
        },
        District::Suburb => Habit {
            width: (9.0, 14.0),
            depth: (8.0, 11.0),
            gap: 7.0,
            front: 5.0,
            height: (4.0, 6.5),
            style: Style::Suburb,
            pitched: 1.0,
            shops: 0.0,
        },
    }
}

/// The blocks, and the middle of the market.
pub(super) fn build(layout: &Layout, graph: &Graph, districts: &Districts) -> (Vec<Block>, Vec2) {
    struct Plan {
        middle: Vec2,
        district: District,
        corners: Vec<Corner>,
        block: Block,
        free: bool,
    }
    let mut plans: Vec<Plan> = Vec::new();
    for face in 0..graph.faces.len() {
        let Some(nodes) = &graph.faces[face] else {
            continue;
        };
        let outline = graph.outline(face);
        let size = area(&outline);
        let edges: Vec<EdgeKind> = (0..nodes.len())
            .map(|i| graph.kind(nodes[i], nodes[(i + 1) % nodes.len()]))
            .collect();
        let Some(bounds) = OrientedBox::around(&outline) else {
            continue;
        };
        if size > 120_000.0 || !edges.iter().any(|kind| kind.is_street()) {
            continue;
        }
        let points = bounds.samples(5, &outline);
        let middle = centroid(&outline);
        let points = if points.is_empty() {
            vec![middle]
        } else {
            points
        };
        let Some((district, share)) = survey(districts, &points) else {
            continue;
        };
        if share < 0.5 {
            continue;
        }
        let widths: Vec<(f32, bool)> = edges
            .iter()
            .map(|kind| match kind.width() {
                0.0 => (1.0, false),
                width => (width / 2.0 + PAVEMENT, kind.is_street()),
            })
            .collect();
        let Some(corners) = inset(&outline, &widths) else {
            continue;
        };
        let plot: Vec<Vec2> = corners.iter().map(|corner| corner.at).collect();
        if area(&plot) < 110.0 {
            continue;
        }
        let park = district != District::OldTown
            && size > 2500.0
            && stream(layout.seed, 52, middle).unit() < PARKS;
        plans.push(Plan {
            middle,
            district,
            corners,
            block: Block {
                plot,
                paved: district != District::Suburb && !park,
                buildings: Vec::new(),
                trees: Vec::new(),
            },
            free: !park,
        });
    }
    let mut central: Vec<usize> = (0..plans.len())
        .filter(|&i| plans[i].free && plans[i].middle.length() < layout.radius * 0.35)
        .collect();
    central.sort_by(|&a, &b| {
        let distance = |i: usize| plans[i].middle.length();
        distance(a).total_cmp(&distance(b))
    });
    let mut market = Vec2::ZERO;
    let fitting = |plans: &[Plan], i: usize, low: f32, high: f32| {
        (low..high).contains(&area(&plans[i].block.plot))
    };
    // A market town's whole life is its market place.
    let (smallest, largest, stalls) = match layout.kind {
        TownKind::RiverCity => (700.0, 5000.0, 8),
        TownKind::MarketTown => (1400.0, 9000.0, 28),
    };
    let square = (central.iter())
        .find(|&&i| fitting(&plans, i, smallest, largest))
        .or_else(|| (central.iter()).find(|&&i| fitting(&plans, i, 700.0, 5000.0)));
    if let Some(&square) = square {
        let plan = &mut plans[square];
        plan.free = false;
        market = plan.middle;
        let fountain = Vec2::splat(4.4);
        plan.block.buildings.push(Building::new(
            market,
            Vec2::X,
            fountain,
            1.1,
            0.0,
            Style::Fountain,
        ));
        let mut rng = stream(layout.seed, 54, market);
        market_stalls(&mut plan.block, market, stalls, &mut rng);
        let beside =
            (central.iter()).find(|&&i| plans[i].free && fitting(&plans, i, 750.0, f32::INFINITY));
        if let Some(&beside) = beside {
            plans[beside].free = false;
            church(&mut plans[beside].block);
        }
    }
    let blocks = plans
        .into_iter()
        .map(|mut plan| {
            let mut rng = stream(layout.seed, 53, plan.middle);
            if plan.free {
                line(
                    &mut plan.block,
                    &plan.corners,
                    &habit(layout.kind, plan.district),
                    &mut rng,
                );
            }
            let per_tree = match (plan.free, plan.district) {
                (true, District::Suburb) => 450.0,
                (true, District::Inner) => 700.0,
                (true, District::OldTown) => 1600.0,
                (false, _) if !plan.block.paved => 150.0,
                (false, _) => f32::INFINITY,
            };
            plant(&mut plan.block, per_tree, &mut rng);
            plan.block
        })
        .collect();
    (blocks, market)
}

fn church(block: &mut Block) {
    let Some(bounds) = OrientedBox::around(&block.plot) else {
        return;
    };
    let along = bounds.along;
    let length = (bounds.size.x * 0.6).min(36.0);
    let width = (length * 0.4).min(bounds.size.y * 0.42);
    let middle = centroid(&block.plot);
    let tower = middle - along * (length / 2.0 + width * 0.3);
    let nave = Vec2::new(length, width);
    let buildings = [
        Building::new(middle, along, nave, 13.0, 1.3, Style::Church),
        Building::new(
            tower,
            along,
            Vec2::splat(width * 0.7),
            32.0,
            2.6,
            Style::Tower,
        ),
    ];
    block
        .buildings
        .extend(buildings.into_iter().filter(|b| b.within(&block.plot)));
}

/// Rows of stalls over the market place, clear of its fountain and edges.
fn market_stalls(block: &mut Block, fountain: Vec2, most: usize, rng: &mut SplitMix) {
    const STALL: Vec2 = Vec2::new(3.4, 2.2);
    const SPACING: Vec2 = Vec2::new(5.0, 8.0);
    let Some(bounds) = OrientedBox::around(&block.plot) else {
        return;
    };
    let (columns, rows) = ((bounds.size / SPACING).floor().as_uvec2()).into();
    let mut placed = 0;
    for row in 1..rows {
        for column in 1..columns {
            let share = Vec2::new(column as f32, row as f32) * SPACING / bounds.size;
            let at = bounds.at(share.x, share.y);
            if placed == most || at.distance(fountain) < 9.0 || rng.unit() > 0.75 {
                continue;
            }
            // Facing one way or the other down the row.
            let along = if rng.unit() < 0.5 {
                bounds.along
            } else {
                -bounds.along
            };
            let stall = Building::new(at, along, STALL, 2.3, 0.35, Style::Stall);
            let room = block.plot.iter().all(|corner| corner.distance(at) > 4.0);
            if room && inset_within(&stall, &block.plot, 3.0) {
                block.buildings.push(stall);
                placed += 1;
            }
        }
    }
}

/// Whether `building` stands at least `margin` inside `outline`.
fn inset_within(building: &Building, outline: &[Vec2], margin: f32) -> bool {
    let center = building.center();
    building.corners.iter().all(|corner| {
        let out = (*corner - center).normalize_or_zero() * margin;
        inside(outline, *corner + out)
    })
}

/// The low walls along the top of the embankments, one piece per stretch
/// of bank so neighbours meet end to end, open where a bridge leaves.
pub(super) fn parapets(layout: &Layout, bridges: &[(Vec2, Vec2, f32)]) -> Block {
    let mut buildings = Vec::new();
    let runs = (layout.river.as_ref()).map_or_else(Vec::new, |r| r.embankments(&layout.outline));
    for run in runs {
        for pair in run.windows(2) {
            let (from, to) = (pair[0], pair[1]);
            let length = from.distance(to);
            if length < 0.5 {
                continue;
            }
            let middle = (from + to) / 2.0;
            let onto_bridge = (bridges.iter())
                .any(|&(a, b, half)| segment_distance(middle, a, b) < half + length / 2.0 + 0.5);
            if onto_bridge {
                continue;
            }
            // A little longer than the stretch, so bends close up.
            let size = Vec2::new(length + 0.5, 0.5);
            let along = (to - from) / length;
            buildings.push(Building::new(middle, along, size, 0.9, 0.0, Style::Parapet));
        }
    }
    Block {
        plot: Vec::new(),
        paved: false,
        buildings,
        trees: Vec::new(),
    }
}

fn plant(block: &mut Block, per_tree: f32, rng: &mut SplitMix) {
    let Some(bounds) = OrientedBox::around(&block.plot) else {
        return;
    };
    let count = (bounds.size.x * bounds.size.y / per_tree).min(200.0) as usize;
    for _ in 0..count {
        let at = bounds.at(rng.unit(), rng.unit());
        if inside(&block.plot, at)
            && block.buildings.iter().all(|b| b.distance(at) > 2.5)
            && block.trees.iter().all(|tree| tree.distance(at) > 5.0)
        {
            block.trees.push(at);
        }
    }
}

/// A run of a block's outline along a street, between two corners.
struct Side {
    points: Vec<Vec2>,
    length: f32,
}

impl Side {
    fn at(&self, mut along: f32) -> Vec2 {
        for pair in self.points.windows(2) {
            let length = pair[0].distance(pair[1]);
            if along <= length {
                return pair[0].lerp(pair[1], along / length.max(1e-6));
            }
            along -= length;
        }
        self.points[self.points.len() - 1]
    }
}

/// The sides of a block that face a street, the longest first.
fn sides(corners: &[Corner]) -> Vec<Side> {
    let n = corners.len();
    let turns: Vec<usize> = (0..n)
        .filter(|&i| {
            let (a, b, c) = (corners[(i + n - 1) % n], corners[i], corners[(i + 1) % n]);
            let (into, out) = (b.at - a.at, c.at - b.at);
            a.street != b.street || into.normalize_or_zero().dot(out.normalize_or_zero()) < 0.85
        })
        .collect();
    let turns = if turns.is_empty() { vec![0] } else { turns };
    let mut sides: Vec<Side> = turns
        .iter()
        .enumerate()
        .filter(|(_, start)| corners[**start].street)
        .map(|(k, &start)| {
            let end = turns[(k + 1) % turns.len()];
            let count = (end + n - start - 1) % n + 1;
            let points: Vec<Vec2> = (0..=count).map(|i| corners[(start + i) % n].at).collect();
            let length = points
                .windows(2)
                .map(|pair| pair[0].distance(pair[1]))
                .sum();
            Side { points, length }
        })
        .collect();
    sides.sort_by(|a, b| b.length.total_cmp(&a.length));
    sides
}

/// Lines the streets around a block with houses.
fn line(block: &mut Block, corners: &[Corner], habit: &Habit, rng: &mut SplitMix) {
    const DEEPEST: f32 = 80.0;
    let within = |(low, high): (f32, f32), rng: &mut SplitMix| low + (high - low) * rng.unit();
    let plot = &block.plot;
    let storeys = within(habit.height, rng);
    for side in sides(corners) {
        let mut along = 0.0;
        while along < side.length - 5.0 {
            let mut width = within(habit.width, rng);
            let rest = side.length - along;
            if rest < width * 1.5 {
                width = rest.min(habit.width.1 * 1.3);
            }
            if width < habit.width.0 * 0.6 {
                break;
            }
            let (a, b) = (side.at(along), side.at(along + width));
            let length = a.distance(b);
            let street = (b - a).normalize_or(Vec2::X);
            let (inward, middle) = (street.perp(), (a + b) / 2.0);
            // How deep the block is behind this house.
            let room = (0..plot.len())
                .filter_map(|i| {
                    let (near, far) = (middle + inward, middle + inward * DEEPEST);
                    let (t, _) = crossing(near, far, plot[i], plot[(i + 1) % plot.len()])?;
                    Some(1.0 + t * (DEEPEST - 1.0))
                })
                .fold(DEEPEST, f32::min);
            let front = (habit.front * (0.8 + 0.4 * rng.unit())).min(room * 0.2);
            let shallow = room < 2.0 * habit.depth.0 + 2.0 * front;
            let most = if shallow {
                room - 2.0 * front - 0.5
            } else {
                room / 2.0 - front
            };
            let depth = within(habit.depth, rng).min(most);
            let mut stands = false;
            if depth > 4.5 && length > 4.0 {
                let height = if habit.gap > 0.0 {
                    within(habit.height, rng)
                } else {
                    storeys * (0.82 + 0.36 * rng.unit())
                };
                let pitch = if rng.unit() < habit.pitched {
                    0.85
                } else {
                    0.0
                };
                let mut house = Building::new(
                    middle + inward * (front + depth / 2.0),
                    street,
                    Vec2::new(length, depth),
                    height,
                    pitch,
                    habit.style,
                );
                house.shop = rng.unit() < habit.shops;
                // Terraced houses may join up, but only in line: turned
                // to each other at a bend, their walls and roofs would cut
                // through one another.
                let slack = |other: &Building| match habit.gap > 0.0 {
                    true => -2.0,
                    false if house.lines_up(other) => 0.8,
                    false => -0.3,
                };
                stands = house.within(plot)
                    && !block
                        .buildings
                        .iter()
                        .any(|other| house.overlaps(other, slack(other)));
                if stands {
                    block.buildings.push(house);
                }
            }
            along += if stands {
                width + habit.gap * (0.7 + 0.7 * rng.unit())
            } else {
                2.5
            };
        }
    }
}
