//! What stands in the streets: lamps, bus shelters, benches, planters and the
//! like on the pavements, bollards at crossings, tables before cafés, cars
//! parked along the kerbs; and where zebra crossings and centre lines go.

use bevy::prelude::*;

use super::{
    Town,
    gardens::CARS,
    graph::{EdgeKind, Graph},
    houses::{Front, Style},
    stream,
    things::{Placer, Thing},
};
use crate::terrain::{SplitMix, fixtures::Fixture};

/// Least distance between two crossings.
const CROSSINGS_APART: f32 = 34.0;

/// White paint on a street: a rectangle from its middle, the half of its
/// size along `along` and across.
#[derive(Clone, Copy, Debug)]
pub(super) struct Mark {
    pub at: Vec2,
    pub along: Vec2,
    pub half: Vec2,
    pub paint: Paint,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Paint {
    White,
    /// A shop's bay, in its trade's colour.
    Bay(super::houses::Trade),
}

/// A zebra crossing: its middle, the way the street runs, and half the
/// street's width.
struct Crossing {
    at: Vec2,
    along: Vec2,
    half: f32,
}

/// Furnishes the streets of `town`. Gives what stands there and what is
/// painted on them.
pub(super) fn furnish(town: &Town, graph: &Graph, market: Vec2) -> (Vec<Thing>, Vec<Mark>) {
    let mut placer = Placer::new(town);
    let mut rng = stream(town.site.seed, 60, market);
    let crossings = crossings(town, graph);
    let mut marks = Vec::new();
    for serving in &town.servings {
        placer.keep_free(serving.bay, 6.0);
        bay_marks(serving, &mut marks);
    }
    for crossing in &crossings {
        placer.keep_free(crossing.at, crossing.half * 0.6);
        zebra(crossing, &mut marks);
        // Bollards at the kerbs, either side of the way over.
        let across = crossing.along.perp();
        for side in [-1.0, 1.0] {
            for end in [-1.0, 1.0] {
                let at = crossing.at
                    + across * side * (crossing.half + 0.45)
                    + crossing.along * end * 2.1;
                if placer.on_pavement(at, 0.2, 0.3) {
                    placer.stand(Thing::new(Fixture::Bollard, at, across, 0), 0.4);
                }
            }
        }
    }
    centre_lines(town, graph, &crossings, &mut marks);
    let streets: Vec<(Vec2, Vec2, EdgeKind)> = (graph.edges.iter())
        .filter(|(_, kind)| kind.is_street())
        .map(|(&(a, b), &kind)| (graph.nodes[a].at, graph.nodes[b].at, kind))
        .filter(|(a, b, _)| a.distance(*b) > 5.0)
        .filter(|(a, b, _)| !town.bridged(*a, *b))
        .collect();
    big_pieces(&mut placer, &streets, &mut rng);
    cafes(&mut placer, &mut rng);
    lamps(&mut placer, &streets);
    small_pieces(&mut placer, &streets, &mut rng);
    market_place(&mut placer, market);
    cars(&mut placer, graph, &streets, &mut rng);
    (placer.things, marks)
}

/// Where the arms of a junction of wide streets are crossed.
fn crossings(town: &Town, graph: &Graph) -> Vec<Crossing> {
    let wide = |kind: EdgeKind| matches!(kind, EdgeKind::Main | EdgeKind::Collector);
    let mut found: Vec<Crossing> = Vec::new();
    for (i, node) in graph.nodes.iter().enumerate() {
        let streets = (node.next.iter()).filter(|&&next| graph.kind(i, next).is_street());
        if streets.count() < 3 {
            continue;
        }
        for &next in &node.next {
            let kind = graph.kind(i, next);
            let to = graph.nodes[next].at;
            if !wide(kind) || town.bridged(node.at, to) {
                continue;
            }
            let along = (to - node.at).normalize_or(Vec2::X);
            // Just past the corner, where only this street is left.
            let half = kind.width() / 2.0;
            let start = (node.next.iter())
                .filter(|&&other| other != next)
                .map(|&other| {
                    let way = (graph.nodes[other].at - node.at).normalize_or_zero();
                    let sine = way.perp_dot(along).abs().max(0.3);
                    if way.dot(along) < -0.9 {
                        0.0
                    } else {
                        (graph.kind(i, other).width() / 2.0) / sine + 2.6
                    }
                })
                .fold(0.0, f32::max);
            let at = node.at + along * start;
            let kerbs = [-1.0, 1.0]
                .iter()
                .all(|side| town.off_street(at + along.perp() * side * (half + 0.8)) > 0.4);
            let spaced = found
                .iter()
                .all(|other| other.at.distance(at) > CROSSINGS_APART);
            if start > 0.0 && node.at.distance(to) > start + 2.0 && kerbs && spaced {
                found.push(Crossing { at, along, half });
            }
        }
    }
    found
}

fn zebra(crossing: &Crossing, marks: &mut Vec<Mark>) {
    const STRIPE: f32 = 0.5;
    let across = crossing.along.perp();
    let count = ((crossing.half * 2.0 - 0.6) / (2.0 * STRIPE))
        .floor()
        .max(1.0);
    for i in 0..count as usize {
        let off = (i as f32 - (count - 1.0) / 2.0) * 2.0 * STRIPE;
        marks.push(Mark {
            at: crossing.at + across * off,
            along: crossing.along,
            half: Vec2::new(1.5, STRIPE / 2.0),
            paint: Paint::White,
        });
    }
    // Where to stop for it.
    for way in [-1.0, 1.0] {
        marks.push(Mark {
            at: crossing.at + crossing.along * way * 2.6 + across * way * crossing.half * 0.5,
            along: crossing.along,
            half: Vec2::new(0.15, crossing.half * 0.5 - 0.35),
            paint: Paint::White,
        });
    }
}

fn centre_lines(town: &Town, graph: &Graph, crossings: &[Crossing], marks: &mut Vec<Mark>) {
    const DASH: f32 = 3.0;
    const EVERY: f32 = 7.0;
    for (&(a, b), kind) in &graph.edges {
        if !matches!(kind, EdgeKind::Main | EdgeKind::Collector) {
            continue;
        }
        let ends = [a, b].map(|node| {
            let at = graph.nodes[node].at;
            // Junctions stay clear.
            let ways = (graph.nodes[node].next.iter())
                .filter(|&&next| graph.kind(node, next).is_street())
                .count();
            (at, if ways > 2 { 8.0 } else { 0.0 })
        });
        let [(from, before), (to, after)] = ends;
        if town.bridged(from, to) {
            continue;
        }
        let along = (to - from).normalize_or(Vec2::X);
        let length = from.distance(to) - before - after;
        let count = (length / EVERY).round() as usize;
        for i in 0..count {
            let t = before + length * (i as f32 + 0.5) / count as f32;
            let at = from + along * t;
            if crossings
                .iter()
                .all(|crossing| crossing.at.distance(at) > 5.5)
            {
                marks.push(Mark {
                    at,
                    along,
                    half: Vec2::new(DASH / 2.0, 0.07),
                    paint: Paint::White,
                });
            }
        }
    }
}

/// A box on the street in front of a shop, crossed with bars.
fn bay_marks(serving: &super::trades::Serving, marks: &mut Vec<Mark>) {
    let half = super::trades::BAY / 2.0;
    let (along, across) = (serving.along, serving.along.perp());
    let paint = Paint::Bay(serving.trade);
    let mut line = |at: Vec2, along: Vec2, half: Vec2| {
        marks.push(Mark {
            at: serving.bay + at,
            along,
            half,
            paint,
        });
    };
    for side in [-1.0, 1.0] {
        line(
            across * side * half.y,
            along,
            Vec2::new(half.x + 0.08, 0.08),
        );
        line(along * side * half.x, across, Vec2::new(half.y, 0.08));
    }
    let slant = (along + across).normalize_or(Vec2::X);
    for i in -2..=2 {
        line(
            along * (i as f32 * half.x * 0.36),
            slant,
            Vec2::new(half.y * 1.1, 0.13),
        );
    }
}

type Streets = [(Vec2, Vec2, EdgeKind)];

/// Points every `step` along both kerbs of a street, `back` behind them: the
/// point, the way along, and the way to the houses.
fn kerbs(
    &(a, b, kind): &(Vec2, Vec2, EdgeKind),
    back: f32,
    step: f32,
) -> impl Iterator<Item = (Vec2, Vec2, Vec2)> {
    let along = (b - a).normalize_or(Vec2::X);
    let length = a.distance(b);
    let count = (length / step).ceil() as usize;
    (0..count).flat_map(move |i| {
        let side = if i % 2 == 0 { 1.0 } else { -1.0 };
        let t = length * (i as f32 + 0.5) / count as f32;
        [side, -side].map(|side| {
            let out = along.perp() * side;
            (
                a + along * t + out * (kind.width() / 2.0 + back),
                along,
                out,
            )
        })
    })
}

fn big_pieces(placer: &mut Placer, streets: &Streets, rng: &mut SplitMix) {
    for street in streets {
        let wide = matches!(street.2, EdgeKind::Main | EdgeKind::Collector);
        for (at, along, out) in kerbs(street, 1.0, 6.0) {
            let level = |reach: f32| {
                [-reach, 0.0, reach].iter().all(|t| {
                    placer.on_pavement(at + along * *t, 0.75, 0.75)
                        && placer.town.off_street(at + along * *t) < 1.4
                })
            };
            if wide
                && level(2.6)
                && placer.room(at, 3.0)
                && placer.apart(Fixture::BusShelter, at, 230.0)
            {
                placer.stand(Thing::facing(Fixture::BusShelter, at, -out, 0), 2.8);
            } else if level(1.2) && placer.room(at, 1.6) {
                let pick = rng.unit();
                if wide && pick < 0.3 && placer.apart(Fixture::PhoneBox, at, 190.0) {
                    placer.stand(Thing::facing(Fixture::PhoneBox, at, -out, 0), 0.9);
                } else if pick < 0.6 && placer.apart(Fixture::BikeRack, at, 130.0) {
                    placer.stand(Thing::new(Fixture::BikeRack, at, along, 0), 1.6);
                }
            }
        }
    }
}

/// Lamps every so often, on alternate sides, two-armed on the main streets.
fn lamps(placer: &mut Placer, streets: &Streets) {
    let mut order: Vec<&(Vec2, Vec2, EdgeKind)> = streets.iter().collect();
    order.sort_by_key(|street| std::cmp::Reverse(street.2));
    for street in order {
        let (apart, variant) = match street.2 {
            EdgeKind::Main => (17.0, 1),
            EdgeKind::Quay | EdgeKind::Collector => (18.0, 0),
            _ => (24.0, 0),
        };
        for (at, along, _) in kerbs(street, 0.45, 5.0) {
            if placer.on_pavement(at, 0.4, 0.5)
                && placer.room(at, 0.8)
                && placer.apart(Fixture::StreetLamp, at, apart)
            {
                // Arms along the street, out of the way of roofs of trucks.
                placer.stand(Thing::new(Fixture::StreetLamp, at, along, variant), 0.5);
            }
        }
    }
}

fn small_pieces(placer: &mut Placer, streets: &Streets, rng: &mut SplitMix) {
    for street in streets {
        let central = !matches!(street.2, EdgeKind::Alley);
        for (at, along, out) in kerbs(street, 0.65, 3.5) {
            if !placer.on_pavement(at, 0.5, 0.6) || !placer.room(at, 0.9) {
                continue;
            }
            let quay = street.2 == EdgeKind::Quay;
            let near_lamp = !placer.apart(Fixture::StreetLamp, at, 5.0);
            let choices = [
                (Fixture::Signpost, 150.0, street.2 == EdgeKind::Main, 0.4),
                (Fixture::PostBox, 140.0, central, 0.4),
                (Fixture::LitterBin, 48.0, near_lamp, 0.7),
                (
                    Fixture::TownBench,
                    if quay { 14.0 } else { 46.0 },
                    central,
                    1.1,
                ),
                (Fixture::Planter, 24.0, central, 0.8),
            ];
            let choice = (choices.into_iter())
                .find(|(fixture, apart, suits, _)| *suits && placer.apart(*fixture, at, *apart));
            if let Some((fixture, _, _, radius)) = choice
                && rng.unit() < 0.75
                && placer.room(at, radius)
            {
                let toward = if quay { -out } else { out };
                let thing = Thing::facing(fixture, at, toward, rng.next() as u32);
                let _ = along;
                placer.stand(thing, radius);
            }
        }
    }
}

/// Tables under parasols before some of the shops.
fn cafes(placer: &mut Placer, rng: &mut SplitMix) {
    for house in &placer.town.buildings {
        if house.front != Front::Shop || rng.unit() > 0.24 {
            continue;
        }
        let along = (house.corners[1] - house.corners[0]).normalize_or(Vec2::X);
        let front = house.corners[0].midpoint(house.corners[1]) - along.perp() * 1.15;
        let look = rng.next() as u32;
        for side in [-1.0, 1.0] {
            let at = front + along * side * (house.size().x * 0.27).max(1.9);
            if placer.on_pavement(at, 0.4, 0.6) && placer.room(at, 1.0) {
                placer.stand(Thing::new(Fixture::CafeTable, at, along, look), 1.2);
            }
        }
    }
}

/// Bollards, benches and trimmed trees round the edge of the market place.
fn market_place(placer: &mut Placer, market: Vec2) {
    let Some(plot) = placer.town.plot_at(market) else {
        return;
    };
    let stalls: Vec<Vec2> = (placer.town.buildings.iter())
        .filter(|building| building.style == Style::Stall)
        .map(|stall| stall.center())
        .collect();
    let n = plot.len();
    for i in 0..n {
        let (a, b) = (plot[i], plot[(i + 1) % n]);
        let along = (b - a).normalize_or(Vec2::X);
        let count = (a.distance(b) / 3.4) as usize;
        for k in 0..count {
            let at = a + (b - a) * ((k as f32 + 0.5) / count as f32) + along.perp() * 0.6;
            let (fixture, variant, radius) = match k % 6 {
                0 => (Fixture::Topiary, 0, 0.5),
                3 => (Fixture::TownBench, 0, 1.0),
                _ => (Fixture::Bollard, 0, 0.2),
            };
            if (stalls.iter()).all(|stall| stall.distance(at) > 3.0)
                && placer.on_pavement(at, 0.4, 0.8)
                && placer.room(at, radius)
            {
                placer.stand(Thing::facing(fixture, at, along.perp(), variant), radius);
            }
        }
    }
}

/// Cars along the kerbs of the wide streets, clear of junctions.
fn cars(placer: &mut Placer, graph: &Graph, streets: &Streets, rng: &mut SplitMix) {
    let junctions: Vec<Vec2> = (graph.nodes.iter().enumerate())
        .filter(|(i, node)| {
            let ways = (node.next.iter()).filter(|&&next| graph.kind(*i, next).is_street());
            ways.count() > 2
        })
        .map(|(_, node)| node.at)
        .collect();
    for street in streets {
        let both = match street.2 {
            EdgeKind::Main => true,
            EdgeKind::Collector => false,
            _ => continue,
        };
        for (at, along, out) in kerbs(street, -1.05, 6.5) {
            let right = out.dot(along.perp()) > 0.0;
            if (!both && !right)
                || rng.unit() > 0.3
                || !placer.room(at, 3.4)
                || !placer.apart(Fixture::BusShelter, at, 9.0)
                || junctions.iter().any(|node| node.distance(at) < 14.0)
            {
                continue;
            }
            // Facing the way the traffic on its side goes.
            let nose = if right { -along } else { along };
            let car = Thing::facing(Fixture::ParkedCar, at, nose, rng.next() as u32 % CARS);
            placer.stand(car, 2.4);
        }
    }
}
