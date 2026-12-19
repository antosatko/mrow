//! A town's lesser streets: the land between main streets is cut in two
//! along the cross field again and again, until each block suits its
//! district. Then streets in open country go, some are closed into dead
//! ends, and the rim is opened to the fields.

use std::collections::HashSet;

use bevy::prelude::*;

use super::{
    Layout, TownKind,
    districts::{District, Districts, survey},
    geometry::{OrientedBox, area, centroid, crossing, inside, perimeter, simplify},
    graph::{EdgeKind, Graph},
    stream,
};
use crate::terrain::SplitMix;

/// Faces looked at before giving up, far more than any town has.
const MOST_FACES: usize = 8000;
/// How often streets carry on across a junction instead of ending in it.
const CROSSROADS: f32 = 0.2;
const DEAD_ENDS: f32 = 0.25;
/// Share of the rim's blocks that back onto the fields without a street.
const OPEN_RIM: f32 = 0.75;
/// Candidate streets tried per cut, and after how many the field is ignored.
const TRIES: usize = 10;
const FIELD_TRIES: usize = 7;

/// Side of a block, in metres, and its length as a multiple of its width:
/// a river city packs its old town tighter, a market town spreads out.
fn block_size(kind: TownKind, district: District) -> (f32, f32) {
    let (side, aspect) = match district {
        District::OldTown => (46.0, 1.3),
        District::Inner => (78.0, 1.5),
        District::Suburb => (76.0, 2.0),
    };
    let scale = match (kind, district) {
        (TownKind::RiverCity, District::Suburb) => 1.0,
        (TownKind::RiverCity, _) => 0.88,
        (TownKind::MarketTown, District::Suburb) => 1.15,
        (TownKind::MarketTown, _) => 1.1,
    };
    (side * scale, aspect)
}

/// Cuts every face that is too big, and gives whether each is built on.
pub(super) fn cut_streets(layout: &Layout, graph: &mut Graph, districts: &Districts) -> Vec<bool> {
    let mut open: Vec<usize> = (0..graph.faces.len()).collect();
    let mut built = vec![false; graph.faces.len()];
    let mut next = 0;
    while next < open.len() && next < MOST_FACES {
        let face = open[next];
        next += 1;
        if graph.faces[face].is_none() {
            continue;
        }
        let outline = graph.outline(face);
        let size = area(&outline);
        let Some(bounds) = OrientedBox::around(&outline) else {
            continue;
        };
        let middle = centroid(&outline);
        let mut points = bounds.samples(if size > 40_000.0 { 9 } else { 5 }, &outline);
        if points.is_empty() {
            points.push(middle);
        }
        let Some((district, share)) = survey(districts, &points) else {
            continue;
        };
        built[face] = share >= 0.5;
        // Seeded by place, so a block does not depend on its neighbours.
        let mut rng = stream(layout.seed, 31, middle);
        let (side, aspect) = block_size(layout.kind, district);
        let varied = (gauss(&mut rng).clamp(-2.0, 2.0) * 0.275).exp();
        let target = side * side * varied * if built[face] { 1.0 } else { 1.5 };
        if size < 1.5 * target {
            continue;
        }
        let cut = Cut {
            districts,
            outline: &outline,
            size,
            bounds: &bounds,
            district,
            target,
            aspect,
        };
        if let Some(new) = cut.make(graph, face, &mut rng) {
            built.resize(graph.faces.len(), false);
            open.extend([face, new]);
        }
    }
    built
}

fn gauss(rng: &mut SplitMix) -> f32 {
    (-2.0 * (1.0 - rng.unit()).ln()).sqrt() * (std::f32::consts::TAU * rng.unit()).cos()
}

/// One face to cut in two.
struct Cut<'a> {
    districts: &'a Districts,
    outline: &'a [Vec2],
    size: f32,
    bounds: &'a OrientedBox,
    district: District,
    target: f32,
    aspect: f32,
}

/// Where a street followed through a face leaves it.
struct Exit {
    /// The way there, without its start.
    line: Vec<Vec2>,
    edge: usize,
    at: Vec2,
    heading: f32,
}

/// Where a street ends on a face's outline.
struct End {
    /// The outline's corner it joins, or it ends on an edge between two.
    corner: Option<usize>,
    edge: usize,
    /// Where it was heading, and where it is joined instead.
    reached: Vec2,
    at: Vec2,
    /// Sine of the sharpest angle it makes there.
    sine: f32,
    bonus: f32,
}

impl Cut<'_> {
    fn corner(&self, i: usize) -> Vec2 {
        self.outline[i % self.outline.len()]
    }

    fn make(&self, graph: &mut Graph, face: usize, rng: &mut SplitMix) -> Option<usize> {
        let loose = self.district.looseness();
        let short = (self.target / self.aspect).sqrt();
        let long = short * self.aspect;
        let span = self.bounds.size;
        // Across the side that is longest for the shape the blocks want.
        let across_long = span.x / long >= span.y / short * 0.8;
        let count = if across_long {
            span.x / long
        } else {
            span.y / short
        };
        let count = count.round().max(2.0);
        let mut heading = self.bounds.along.to_angle();
        if across_long {
            heading += std::f32::consts::FRAC_PI_2;
        }
        let nodes = graph.faces[face].clone()?;
        let degrees: Vec<usize> = nodes.iter().map(|n| graph.nodes[*n].next.len()).collect();
        let gap = (short * 0.4).min(26.0);
        let mut best: Option<(f32, End, End, Vec<Vec2>)> = None;
        for attempt in 0..TRIES {
            let half = (count / 2.0).floor() + f32::from(count % 2.0 == 1.0 && rng.unit() < 0.5);
            let stray = 0.04 + 0.22 * loose + 0.015 * attempt as f32;
            let share = (half / count + (2.0 * rng.unit() - 1.0) * stray).clamp(0.15, 0.85);
            let shift = 0.12 * (rng.unit() - 0.5);
            // A crescent misses its own middle: look for ground along the cut.
            let start = [0.5, 0.35, 0.65, 0.2, 0.8, 0.08, 0.92]
                .into_iter()
                .map(|along| {
                    let along = along + shift;
                    if across_long {
                        self.bounds.at(share, along)
                    } else {
                        self.bounds.at(along, share)
                    }
                })
                .find(|at| inside(self.outline, *at));
            let Some(start) = start else {
                continue;
            };
            let field = attempt < FIELD_TRIES;
            let (Some(a), Some(b)) = (
                self.follow(start, heading, field),
                self.follow(start, heading + std::f32::consts::PI, field),
            ) else {
                continue;
            };
            let (end_a, end_b) = (
                self.end(&a, &degrees, gap, rng),
                self.end(&b, &degrees, gap, rng),
            );
            let same = match (end_a.corner, end_b.corner) {
                (Some(i), Some(j)) => i == j,
                (None, None) => end_a.edge == end_b.edge,
                _ => false,
            };
            if same || end_a.at.distance(end_b.at) < 12.0 || end_a.sine.min(end_b.sine) < 0.45 {
                continue;
            }
            let mut line: Vec<Vec2> = a.line.iter().rev().copied().collect();
            line.push(start);
            line.extend(&b.line);
            // Spread each end's shift along the street instead of kinking it.
            for at in &mut line {
                let pull = |end: &End| {
                    (end.at - end.reached) * (1.0 - at.distance(end.reached) / 70.0).max(0.0)
                };
                *at += pull(&end_a) + pull(&end_b);
            }
            let last = line.len() - 1;
            line[0] = end_a.at;
            line[last] = end_b.at;
            let line = simplify(&line, 0.6);
            if !self.clear(&line) {
                continue;
            }
            let part = self.part(&end_a, &end_b, &line);
            let one = area(&part);
            let (low, high) = (one.min(self.size - one), one.max(self.size - one));
            if low < 0.38 * self.target {
                continue;
            }
            let score = 1.2 * low / high
                + 18.8 * one / perimeter(&part).powi(2)
                + 0.9 * (end_a.sine + end_b.sine)
                + end_a.bonus
                + end_b.bonus
                + 0.5 * loose * rng.unit();
            if best.as_ref().is_none_or(|b| score > b.0) {
                best = Some((score, end_a, end_b, line));
            }
        }
        let (_, a, b, line) = best?;
        let mut node = |end: &End| match end.corner {
            Some(corner) => nodes[corner],
            None => graph.insert_on(nodes[end.edge], nodes[(end.edge + 1) % nodes.len()], end.at),
        };
        let ends = (node(&a), node(&b));
        if ends.0 == ends.1 || graph.nodes[ends.0].next.contains(&ends.1) {
            return None;
        }
        let kind = if self.size > 45_000.0 {
            EdgeKind::Collector
        } else if self.district == District::OldTown && self.size < 3.0 * self.target {
            EdgeKind::Alley
        } else {
            EdgeKind::Street
        };
        graph.split(face, ends, &line[1..line.len() - 1], kind)
    }

    /// Follows the cross field from `at`, or with `field` unset a straight
    /// line, until it leaves the face.
    fn follow(&self, mut at: Vec2, mut heading: f32, field: bool) -> Option<Exit> {
        use std::f32::consts::FRAC_PI_2;
        let mut line = Vec::new();
        for step in 0..200 {
            let mut angle = self.districts.angle(at, self.district.looseness());
            angle += ((heading - angle) / FRAC_PI_2).round() * FRAC_PI_2;
            if !field || (step == 0 && (angle - heading).abs() > 0.7) {
                angle = heading;
            }
            let next = at + Vec2::from_angle(angle) * 9.0;
            let hit = (0..self.outline.len())
                .filter_map(|i| {
                    let (t, _) = crossing(at, next, self.corner(i), self.corner(i + 1))?;
                    Some((t, i))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((t, edge)) = hit {
                let at = at.lerp(next, t);
                line.push(at);
                return Some(Exit {
                    line,
                    edge,
                    at,
                    heading: angle,
                });
            }
            line.push(next);
            (at, heading) = (next, angle);
        }
        None
    }

    /// Settles how a street joins the outline: now and then it carries on
    /// from the street opposite, otherwise it makes a T clear of others.
    fn end(&self, exit: &Exit, degrees: &[usize], gap: f32, rng: &mut SplitMix) -> End {
        let cross = match self.district {
            District::OldTown => CROSSROADS * 0.4,
            _ => CROSSROADS,
        };
        let mut corner: Option<(f32, usize)> = None;
        for (i, &degree) in degrees.iter().enumerate() {
            let distance = self.corner(i).distance(exit.at);
            let reach = match degree {
                2 => 9.0,
                3 => gap * (0.6 + 1.2 * cross),
                _ => 0.0,
            };
            if distance < reach
                && corner.is_none_or(|best| distance < best.0)
                && (degree == 2 || distance < 12.0 || rng.unit() < cross)
            {
                corner = Some((distance, i));
            }
        }
        let corner = corner.map(|(_, i)| i);
        let nearest = (0..degrees.len())
            .filter(|&i| degrees[i] > 2 && Some(i) != corner)
            .map(|i| self.corner(i).distance(exit.at))
            .fold(f32::INFINITY, f32::min);
        let mut bonus = if nearest < gap {
            -0.3 - 1.6 * (1.0 - nearest / gap)
        } else {
            0.0
        };
        let along = Vec2::from_angle(exit.heading);
        let sine = |a: usize, b: usize| {
            let side = (self.corner(b) - self.corner(a)).normalize_or_zero();
            side.perp_dot(along).abs()
        };
        let (at, sine) = match corner {
            Some(i) => {
                if degrees[i] == 3 {
                    bonus += 1.2 * cross - 0.5;
                }
                let before = i + self.outline.len() - 1;
                (self.corner(i), sine(before, i).min(sine(i, i + 1)))
            }
            None => (exit.at, sine(exit.edge, exit.edge + 1)),
        };
        End {
            corner,
            edge: exit.edge,
            reached: exit.at,
            at,
            sine,
            bonus,
        }
    }

    /// Whether `line` stays inside the face and off itself.
    fn clear(&self, line: &[Vec2]) -> bool {
        for i in 1..line.len() {
            let (mut a, mut b) = (line[i - 1], line[i]);
            let along = b - a;
            if along.length() < 0.7 {
                return false;
            }
            let nudge = along.normalize() * 0.3;
            if i == 1 {
                a += nudge;
            }
            if i == line.len() - 1 {
                b -= nudge;
            }
            let hits = |c, d| crossing(a, b, c, d).is_some();
            if (0..self.outline.len()).any(|k| hits(self.corner(k), self.corner(k + 1)))
                || (1..i.saturating_sub(1)).any(|k| hits(line[k - 1], line[k]))
            {
                return false;
            }
        }
        inside(self.outline, (line[0] + line[1]) / 2.0)
    }

    /// The outline of the part running from `a` round the face to `b` and
    /// back along `line`.
    fn part(&self, a: &End, b: &End, line: &[Vec2]) -> Vec<Vec2> {
        let n = self.outline.len();
        let first = a.corner.unwrap_or(a.edge) + 1;
        let stop = b.corner.unwrap_or(b.edge + 1) % n;
        let mut part = vec![a.at];
        part.extend(
            (first..first + n)
                .map(|k| k % n)
                .take_while(|k| *k != stop)
                .map(|k| self.outline[k]),
        );
        part.push(b.at);
        part.extend(line[1..line.len() - 1].iter().rev());
        part
    }
}

/// Tidies the streets once every block is cut; finds the faces afresh.
pub(super) fn finish_streets(layout: &Layout, graph: &mut Graph, built: &[bool]) {
    let is_built = |graph: &Graph, a, b| graph.face_beside(a, b).is_some_and(|f| built[f]);
    let edges: Vec<(usize, usize)> = graph.edges.keys().copied().collect();
    for &(a, b) in &edges {
        let lesser = !matches!(
            graph.kind(a, b),
            EdgeKind::Main | EdgeKind::Quay | EdgeKind::Rim
        );
        if lesser && !is_built(graph, a, b) && !is_built(graph, b, a) {
            graph.drop_edge(a, b);
        }
    }
    close_streets(layout, graph, built);
    open_rim(layout, graph, built);
    let main: Vec<usize> = graph
        .edges
        .iter()
        .filter(|(_, kind)| matches!(kind, EdgeKind::Main | EdgeKind::Quay | EdgeKind::Rim))
        .map(|((a, _), _)| *a)
        .collect();
    graph.keep_joined(main);
    graph.find_faces();
}

/// Cuts some lesser streets short of their far end.
fn close_streets(layout: &Layout, graph: &mut Graph, built: &[bool]) {
    const CLOSED: f32 = 34.0;
    let minor =
        |graph: &Graph, a, b| matches!(graph.kind(a, b), EdgeKind::Street | EdgeKind::Alley);
    let mut rng = stream(layout.seed, 41, Vec2::ZERO);
    let mut seen = HashSet::new();
    // Each block joins at most one neighbour, so none grows without end.
    let mut used = HashSet::new();
    let edges: Vec<(usize, usize)> = graph.edges.keys().copied().collect();
    for (a, b) in edges {
        if seen.contains(&(a, b)) || !graph.edges.contains_key(&(a, b)) || !minor(graph, a, b) {
            continue;
        }
        // The whole street between two junctions.
        let mut chain = vec![a, b];
        for _ in 0..2 {
            chain.reverse();
            loop {
                let (last, before) = (chain[chain.len() - 1], chain[chain.len() - 2]);
                let &[x, y] = &graph.nodes[last].next[..] else {
                    break;
                };
                let next = if x == before { y } else { x };
                if chain.contains(&next) || !minor(graph, last, next) {
                    break;
                }
                chain.push(next);
            }
        }
        seen.extend(chain.windows(2).map(|p| (p[0].min(p[1]), p[0].max(p[1]))));
        let (roll, flip) = (rng.unit(), rng.unit() < 0.5);
        let faces = (
            graph.face_beside(chain[0], chain[1]),
            graph.face_beside(chain[1], chain[0]),
        );
        let (Some(left), Some(right)) = faces else {
            continue;
        };
        let ends = [chain[0], chain[chain.len() - 1]];
        let length: f32 = chain
            .windows(2)
            .map(|p| graph.nodes[p[0]].at.distance(graph.nodes[p[1]].at))
            .sum();
        if roll > DEAD_ENDS
            || left == right
            || !built[left]
            || !built[right]
            || used.contains(&left)
            || used.contains(&right)
            || length < 55.0
            || ends.iter().any(|end| graph.nodes[*end].next.len() < 3)
        {
            continue;
        }
        used.extend([left, right]);
        if flip {
            chain.reverse();
        }
        let mut rest = CLOSED.min(length * 0.5);
        while let Some(end) = chain.pop()
            && let Some(&before) = chain.last()
        {
            let (a, b) = (graph.nodes[before].at, graph.nodes[end].at);
            let length = a.distance(b);
            if length > rest + 4.0 {
                let middle = graph.insert_on(before, end, b.lerp(a, rest / length));
                graph.drop_edge(middle, end);
                break;
            }
            graph.drop_edge(before, end);
            rest -= length;
            if rest < 0.5 {
                break;
            }
        }
    }
}

/// Leaves the street out between most blocks on the rim and the fields, so
/// the town does not end at a wall of road. Each keeps a street.
fn open_rim(layout: &Layout, graph: &mut Graph, built: &[bool]) {
    const LARGEST: f32 = 22_000.0;
    for face in 0..graph.faces.len() {
        let Some(nodes) = graph.faces[face].clone().filter(|_| built[face]) else {
            continue;
        };
        let outline = graph.outline(face);
        let sides: Vec<(usize, usize)> = (0..nodes.len())
            .map(|i| (nodes[i], nodes[(i + 1) % nodes.len()]))
            .filter(|(a, b)| graph.edges.contains_key(&(*a.min(b), *a.max(b))))
            .collect();
        let (rim, rest): (Vec<_>, Vec<_>) = sides.into_iter().partition(|&(a, b)| {
            let kind = graph.kind(a, b);
            kind.is_street()
                && !matches!(kind, EdgeKind::Main | EdgeKind::Quay)
                && graph.face_beside(b, a).is_none_or(|beyond| !built[beyond])
        });
        if area(&outline) < LARGEST
            && rest.iter().any(|&(a, b)| graph.kind(a, b).is_street())
            && stream(layout.seed, 42, centroid(&outline)).unit() < OPEN_RIM
        {
            for (a, b) in rim {
                graph.set_kind(a, b, EdgeKind::Hedge);
            }
        }
    }
}
