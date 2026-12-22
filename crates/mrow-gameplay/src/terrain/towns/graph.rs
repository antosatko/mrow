//! A town's streets as a planar graph: nodes, typed edges, and the faces
//! (blocks) between them, kept in step as streets are cut through faces.
//! Ordered maps keep every walk over it the same for the same seed.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use bevy::prelude::*;

use super::geometry::{area, crossing};

/// What runs along an edge, the least important first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum EdgeKind {
    /// The rim of the town's land; nothing there.
    Rim,
    /// Garden ends against the fields, where a street was left out.
    Hedge,
    Alley,
    Street,
    Collector,
    /// A river city's street along the water, on the rim where water
    /// stops the land.
    Quay,
    /// A main street's way on from the last houses to the rim: built only
    /// where a road between places comes in along it.
    Tail,
    Main,
}

impl EdgeKind {
    /// Width of the driven surface in metres, 0 where there is none.
    pub fn width(self) -> f32 {
        match self {
            Self::Rim | Self::Hedge => 0.0,
            Self::Alley => 5.5,
            Self::Street => 7.5,
            Self::Collector => 9.0,
            Self::Quay => 10.0,
            Self::Tail | Self::Main => 11.0,
        }
    }

    /// Whether it is a street houses stand along.
    pub fn is_street(self) -> bool {
        !matches!(self, Self::Rim | Self::Hedge | Self::Tail)
    }
}

pub(super) struct Node {
    pub at: Vec2,
    pub next: Vec<usize>,
}

type Pair = (usize, usize);

fn key(a: usize, b: usize) -> Pair {
    (a.min(b), a.max(b))
}

#[derive(Default)]
pub(super) struct Graph {
    pub nodes: Vec<Node>,
    pub edges: BTreeMap<Pair, EdgeKind>,
    /// Outlines by node, inside on the `perp()` side; `None` for the
    /// outside.
    pub faces: Vec<Option<Vec<usize>>>,
    /// The face beside each edge, per direction.
    side: HashMap<Pair, usize>,
}

impl Graph {
    pub fn kind(&self, a: usize, b: usize) -> EdgeKind {
        self.edges.get(&key(a, b)).copied().unwrap_or(EdgeKind::Rim)
    }

    pub fn set_kind(&mut self, a: usize, b: usize, kind: EdgeKind) {
        if let Some(edge) = self.edges.get_mut(&key(a, b)) {
            *edge = kind;
        }
    }

    pub fn add_node(&mut self, at: Vec2) -> usize {
        self.nodes.push(Node {
            at,
            next: Vec::new(),
        });
        self.nodes.len() - 1
    }

    /// Joins two nodes; the more important kind wins where they are already.
    pub fn add_edge(&mut self, a: usize, b: usize, kind: EdgeKind) {
        if a == b {
            return;
        }
        match self.edges.get_mut(&key(a, b)) {
            Some(known) => *known = kind.max(*known),
            None => {
                self.edges.insert(key(a, b), kind);
                self.nodes[a].next.push(b);
                self.nodes[b].next.push(a);
            }
        }
    }

    pub fn drop_edge(&mut self, a: usize, b: usize) {
        self.edges.remove(&key(a, b));
        self.nodes[a].next.retain(|n| *n != b);
        self.nodes[b].next.retain(|n| *n != a);
    }

    /// Builds the graph from lines, joining them where they cross.
    pub fn arrange(lines: &[(Vec<Vec2>, EdgeKind)]) -> Self {
        let mut segments: Vec<(Vec2, Vec2, EdgeKind)> = lines
            .iter()
            .flat_map(|(line, kind)| line.windows(2).map(|pair| (pair[0], pair[1], *kind)))
            .collect();
        let mut graph = Self::default();
        // Pulling points together can make new crossings, so go twice.
        for _ in 0..2 {
            graph = Self::default();
            let mut cuts = vec![vec![0.0, 1.0]; segments.len()];
            for i in 0..segments.len() {
                for j in i + 1..segments.len() {
                    let ((a, b, _), (c, d, _)) = (segments[i], segments[j]);
                    let apart = a.max(b).cmplt(c.min(d)).any() || c.max(d).cmplt(a.min(b)).any();
                    if !apart && let Some((t, u)) = crossing(a, b, c, d) {
                        cuts[i].push(t);
                        cuts[j].push(u);
                    }
                }
            }
            for ((a, b, kind), mut cuts) in segments.iter().copied().zip(cuts) {
                cuts.sort_by(f32::total_cmp);
                let mut last = None;
                for t in cuts {
                    let node = graph.node_near(a.lerp(b, t), 3.0);
                    if let Some(last) = last {
                        graph.add_edge(last, node, kind);
                    }
                    last = Some(node);
                }
            }
            segments = graph
                .edges
                .iter()
                .map(|((a, b), kind)| (graph.nodes[*a].at, graph.nodes[*b].at, *kind))
                .collect();
        }
        graph
    }

    /// The node within `reach` of `at`, or a new one there.
    fn node_near(&mut self, at: Vec2, reach: f32) -> usize {
        let near = self
            .nodes
            .iter()
            .enumerate()
            .map(|(i, node)| (node.at.distance(at), i))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        match near {
            Some((distance, node)) if distance < reach => node,
            _ => self.add_node(at),
        }
    }

    /// Drops every line that leads nowhere.
    pub fn prune(&mut self) {
        let mut open: Vec<usize> = (0..self.nodes.len()).collect();
        while let Some(node) = open.pop() {
            if let [only] = self.nodes[node].next[..] {
                self.drop_edge(node, only);
                open.push(only);
            }
        }
    }

    /// Drops everything not joined to a node in `roots`.
    pub fn keep_joined(&mut self, roots: impl IntoIterator<Item = usize>) {
        let mut seen: BTreeSet<usize> = roots.into_iter().collect();
        let mut open: Vec<usize> = seen.iter().copied().collect();
        while let Some(node) = open.pop() {
            for &next in &self.nodes[node].next {
                if seen.insert(next) {
                    open.push(next);
                }
            }
        }
        let loose: Vec<Pair> = (self.edges.keys().copied())
            .filter(|(a, _)| !seen.contains(a))
            .collect();
        for (a, b) in loose {
            self.drop_edge(a, b);
        }
    }

    /// Drops the streets that no other street joins to the one nearest the
    /// middle.
    pub fn keep_reachable(&mut self) {
        let start = (self.edges.iter())
            .filter(|(_, kind)| **kind == EdgeKind::Main)
            .map(|((a, _), _)| *a)
            .min_by(|&a, &b| {
                let distance = |i: usize| self.nodes[i].at.length();
                distance(a).total_cmp(&distance(b))
            });
        let mut seen: BTreeSet<usize> = start.into_iter().collect();
        let mut open: Vec<usize> = seen.iter().copied().collect();
        while let Some(node) = open.pop() {
            for &next in &self.nodes[node].next {
                if self.kind(node, next).is_street() && seen.insert(next) {
                    open.push(next);
                }
            }
        }
        let loose: Vec<Pair> = (self.edges.iter())
            .filter(|((a, _), kind)| kind.is_street() && !seen.contains(a))
            .map(|(pair, _)| *pair)
            .collect();
        for (a, b) in loose {
            self.drop_edge(a, b);
        }
    }

    /// Draws each face too small to build on, with streets all round, and
    /// each pair of junctions too close to tell apart into one junction, and
    /// finds the faces afresh. Nodes in `pinned` stay where they are.
    pub fn close_loops(&mut self, pinned: impl Fn(&Self, usize) -> bool) {
        self.find_faces();
        while let Some((nodes, middle)) = self.cramped(&pinned) {
            let junction = self.add_node(middle);
            for &node in &nodes {
                for next in self.nodes[node].next.clone() {
                    let kind = self.kind(node, next);
                    self.drop_edge(node, next);
                    if !nodes.contains(&next) {
                        self.add_edge(junction, next, kind);
                    }
                }
            }
            self.find_faces();
        }
    }

    /// Nodes that ought to be one junction, and where.
    fn cramped(&self, pinned: &impl Fn(&Self, usize) -> bool) -> Option<(Vec<usize>, Vec2)> {
        /// Least area of a block, how far from its middle a node may be
        /// drawn in, and the least length of a street, in metres.
        const LEAST: f32 = 1200.0;
        const DRAWN: f32 = 35.0;
        const SHORTEST: f32 = 14.0;
        let joined = |nodes: Vec<usize>| {
            let fixed: Vec<usize> = (nodes.iter().copied())
                .filter(|&node| pinned(self, node))
                .collect();
            let middle = match fixed[..] {
                [] => nodes.iter().map(|&n| self.nodes[n].at).sum::<Vec2>() / nodes.len() as f32,
                [only] => self.nodes[only].at,
                _ => return None,
            };
            (nodes.iter())
                .all(|&node| self.nodes[node].at.distance(middle) < DRAWN)
                .then_some((nodes, middle))
        };
        let small = (0..self.faces.len()).find_map(|face| {
            let nodes = self.faces[face].clone()?;
            let ways = nodes.iter().zip(nodes.iter().cycle().skip(1));
            let streets = ways.clone().all(|(&a, &b)| self.kind(a, b).is_street());
            (streets && area(&self.outline(face)) < LEAST)
                .then(|| joined(nodes))
                .flatten()
        });
        small.or_else(|| {
            let junction = |node: usize| {
                let ways = &self.nodes[node].next;
                (ways.iter())
                    .filter(|&&next| self.kind(node, next).is_street())
                    .count()
                    > 2
            };
            (self.edges.iter())
                .filter(|(_, kind)| kind.is_street())
                .filter(|&(&(a, b), _)| {
                    let long = self.nodes[a].at.distance(self.nodes[b].at);
                    long < SHORTEST && junction(a) && junction(b)
                })
                .find_map(|(&(a, b), _)| joined(vec![a, b]))
        })
    }

    /// Finds the faces afresh.
    pub fn find_faces(&mut self) {
        // Arriving at a node, a face goes on along the edge just clockwise.
        let mut onward: HashMap<Pair, usize> = HashMap::new();
        for (i, node) in self.nodes.iter().enumerate() {
            let mut around: Vec<(f32, usize)> = node
                .next
                .iter()
                .map(|&n| ((self.nodes[n].at - node.at).to_angle(), n))
                .collect();
            around.sort_by(|a, b| a.0.total_cmp(&b.0));
            for (k, (_, from)) in around.iter().enumerate() {
                onward.insert((*from, i), around[(k + around.len() - 1) % around.len()].1);
            }
        }
        self.faces.clear();
        self.side.clear();
        let directed: Vec<Pair> = (self.edges.keys())
            .flat_map(|&(a, b)| [(a, b), (b, a)])
            .collect();
        for start in directed {
            if self.side.contains_key(&start) {
                continue;
            }
            let mut outline = Vec::new();
            let mut at = start;
            while self.side.insert(at, self.faces.len()).is_none() {
                outline.push(at.0);
                at = (at.1, onward[&at]);
            }
            self.faces.push(Some(outline));
        }
        for face in 0..self.faces.len() {
            if area(&self.outline(face)) <= 1.0 {
                self.faces[face] = None;
            }
        }
    }

    pub fn outline(&self, face: usize) -> Vec<Vec2> {
        self.faces[face]
            .iter()
            .flatten()
            .map(|&node| self.nodes[node].at)
            .collect()
    }

    /// The face on the inner side of the edge from `a` to `b`.
    pub fn face_beside(&self, a: usize, b: usize) -> Option<usize> {
        let face = *self.side.get(&(a, b))?;
        self.faces[face].is_some().then_some(face)
    }

    /// Puts a new node on the edge between `a` and `b`.
    pub fn insert_on(&mut self, a: usize, b: usize, at: Vec2) -> usize {
        let kind = self.kind(a, b);
        let node = self.add_node(at);
        self.drop_edge(a, b);
        self.add_edge(a, node, kind);
        self.add_edge(node, b, kind);
        for (u, v) in [(a, b), (b, a)] {
            let Some(face) = self.side.remove(&(u, v)) else {
                continue;
            };
            self.side.insert((u, node), face);
            self.side.insert((node, v), face);
            if let Some(outline) = &mut self.faces[face] {
                let n = outline.len();
                if let Some(i) = (0..n).find(|&i| outline[i] == u && outline[(i + 1) % n] == v) {
                    outline.insert(i + 1, node);
                }
            }
        }
        node
    }

    /// Cuts `face` in two along a line between two of its nodes, and gives
    /// the new face.
    pub fn split(
        &mut self,
        face: usize,
        (from, to): Pair,
        inner: &[Vec2],
        kind: EdgeKind,
    ) -> Option<usize> {
        let outline = self.faces[face].clone()?;
        let at = |node| outline.iter().position(|n| *n == node);
        let (i, j) = (at(from)?, at(to)?);
        let middle: Vec<usize> = inner.iter().map(|at| self.add_node(*at)).collect();
        let mut last = from;
        for &node in middle.iter().chain([&to]) {
            self.add_edge(last, node, kind);
            last = node;
        }
        let run = |from: usize, to: usize| {
            let n = outline.len();
            let count = (to + n - from) % n;
            (0..=count).map(move |k| (from + k) % n)
        };
        let mut a: Vec<usize> = run(i, j).map(|k| outline[k]).collect();
        a.extend(middle.iter().rev());
        let mut b: Vec<usize> = run(j, i).map(|k| outline[k]).collect();
        b.extend(&middle);
        let new = self.faces.len();
        for (outline, id) in [(&a, face), (&b, new)] {
            for (k, &node) in outline.iter().enumerate() {
                self.side
                    .insert((node, outline[(k + 1) % outline.len()]), id);
            }
        }
        self.faces[face] = Some(a);
        self.faces.push(Some(b));
        Some(new)
    }
}
