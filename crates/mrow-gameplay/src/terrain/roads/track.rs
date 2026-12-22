//! Dirt tracks off the main roads through farmland. Where a road crosses a
//! line of the farmland's lattice (the edge between two fields, or the crest
//! of a hill), a track follows that line both ways, over the hills and past
//! the next fields, so a car gets off the road and across country on even
//! ground. A track ends after `LENGTH`, at the next road, or where the land
//! gets too rough or wet. Its course and height depend only on the line and
//! the roads near it, so every tile that a track reaches lays it the same.

use std::sync::Arc;

use bevy::prelude::*;

use super::{HALF_WIDTH, Road, RoadPoint, SHOULDER, tunnels};
use crate::terrain::{TerrainHeight, farmland::Edge, height::smoothstep, sites::PAD_BLEND};

/// How far a track runs from its road, in metres.
const LENGTH: f32 = 320.0;
/// Distance from a road over which a track comes to its height.
const APPROACH: f32 = 60.0;
/// How far beyond a tile the roads whose tracks may reach it lie.
pub(super) const REACH: f32 = LENGTH + APPROACH;
/// The shortest track worth laying, in metres.
const SHORTEST: f32 = 70.0;
/// Distance between a track's points.
const STEP: f32 = 8.0;
/// The slowest turn off a road, as the share of the road's direction that
/// runs across the track.
const TURN: f32 = 0.4;
/// How close a track may pass a road it does not join.
const CLEARANCE: f32 = 2.0 * (HALF_WIDTH + SHOULDER) + 4.0;
/// The steepest a track climbs.
const STEEPEST: f32 = 0.36;
/// Share of farmland a track starts from, and runs on down to.
const FARMED: [f32; 2] = [0.35, 0.08];

/// Road points (4 m apart) a track keeps from a bridge.
const FROM_BRIDGE: usize = 8;

/// Where a road crosses a line.
#[derive(Clone, Copy)]
struct Crossing {
    edge: Edge,
    /// How far along the edge, and the road's height there.
    along: f32,
    height: f32,
    /// Whether a track may turn off here; otherwise one only ends here.
    turn: bool,
}

/// The tracks off `roads`, which must hold every road within `REACH` of the
/// square from `low` to `high`, that may reach that square.
pub(super) fn lay(
    roads: &[Arc<Road>],
    height: &TerrainHeight,
    low: Vec2,
    high: Vec2,
) -> Vec<Arc<Road>> {
    let near = |at: Vec2| at.cmpge(low - REACH).all() && at.cmple(high + REACH).all();
    let crossings = crossings(roads, height, near);
    let nearby: Vec<Vec2> = roads
        .iter()
        .flat_map(|road| &road.points)
        .map(|point| point.position)
        .filter(|at| near(*at))
        .collect();
    let mut tracks = Vec::new();
    for from in crossings.iter().filter(|crossing| crossing.turn) {
        let line: Vec<Crossing> = crossings
            .iter()
            .filter(|other| other.edge == from.edge)
            .copied()
            .collect();
        for way in [1.0, -1.0] {
            let points = track(from, way, &line, &nearby, height);
            let length: f32 = points
                .windows(2)
                .map(|pair| pair[0].position.distance(pair[1].position))
                .sum();
            if length < SHORTEST {
                continue;
            }
            tracks.push(Arc::new(Road {
                rails: [vec![false; points.len()], vec![false; points.len()]],
                points,
                climb: false,
                rest: None,
            }));
        }
    }
    tracks
}

/// Every place where `roads` cross a field edge that carries a track.
fn crossings(
    roads: &[Arc<Road>],
    height: &TerrainHeight,
    near: impl Fn(Vec2) -> bool,
) -> Vec<Crossing> {
    let mut crossings: Vec<Crossing> = Vec::new();
    for road in roads {
        let lattice: Vec<Option<Vec2>> = road
            .points
            .iter()
            .map(|point| {
                let at = point.position;
                (near(at) && height.farmland_at(at) > FARMED[0])
                    .then(|| height.farmland.to_lattice(at))
            })
            .collect();
        for (i, pair) in lattice.windows(2).enumerate() {
            let points = &road.points[i..i + 2];
            let (Some(a), Some(b)) = (pair[0], pair[1]) else {
                continue;
            };
            for axis in [0, 1] {
                let Some(edge) = height.farmland.crossed_edge(axis, a, b) else {
                    continue;
                };
                let line = height.farmland.on_edge(edge, 0.0)[1 - axis];
                let t = (line - a[1 - axis]) / (b[1 - axis] - a[1 - axis]);
                let at = points[0].position.lerp(points[1].position, t);
                let around =
                    i.saturating_sub(FROM_BRIDGE)..(i + FROM_BRIDGE).min(road.points.len());
                let built = points[0].track > 0.1
                    || road.points[around]
                        .iter()
                        .any(|p| p.bridge || !p.in_the_open());
                let clear = height
                    .site_near(at)
                    .is_none_or(|site| site.center.distance(at) > site.radius() + PAD_BLEND);
                let crossing = Crossing {
                    edge,
                    along: a[axis] + (b[axis] - a[axis]) * t,
                    height: points[0].height + (points[1].height - points[0].height) * t,
                    turn: !built && clear && (b - a).normalize()[1 - axis].abs() > TURN,
                };
                // Roads that share a trunk cross together.
                let known = crossings
                    .iter()
                    .any(|other| other.edge == edge && (other.along - crossing.along).abs() < 1.0);
                if !known {
                    crossings.push(crossing);
                }
            }
        }
    }
    crossings
}

/// The track from `from` along its edge, `way` (1 or -1) up or down it, past
/// or to the other crossings on that edge (`line`).
fn track(
    from: &Crossing,
    way: f32,
    line: &[Crossing],
    roads: &[Vec2],
    height: &TerrainHeight,
) -> Vec<RoadPoint> {
    let next = line
        .iter()
        .filter(|other| (other.along - from.along) * way > 1.0)
        .min_by(|a, b| (a.along * way).total_cmp(&(b.along * way)))
        .filter(|next| (next.along - from.along) * way <= LENGTH);
    // A track between two roads is laid once, from the lower end.
    if way < 0.0 && next.is_some_and(|next| next.turn) {
        return Vec::new();
    }
    let joins = next.filter(|next| next.turn);
    // Points at fixed places along the edge, with a short asphalt apron
    // where the track meets a road.
    let apron = [0.0, HALF_WIDTH, HALF_WIDTH + 5.0];
    let end = joins.map_or(from.along + way * LENGTH, |next| next.along);
    let mut stops: Vec<f32> = apron.iter().map(|out| from.along + way * out).collect();
    let (first, last) = (from.along + way * 12.0, end - way * 12.0);
    let (low, high) = (first.min(last), first.max(last));
    if (last - first) * way > 0.0 {
        let grid = (low / STEP).ceil() as i32..=(high / STEP).floor() as i32;
        let mut grid: Vec<f32> = grid.map(|i| i as f32 * STEP).collect();
        if way < 0.0 {
            grid.reverse();
        }
        stops.extend(grid);
    }
    if joins.is_some() {
        stops.extend(apron.iter().rev().map(|out| end - way * out));
    }

    let near_road = |along: f32| (along - from.along).abs() < APPROACH / 2.0;
    let near_end = |along: f32| joins.is_some_and(|_| (along - end).abs() < APPROACH / 2.0);
    let mut points: Vec<RoadPoint> = Vec::new();
    for along in stops {
        let at = height
            .farmland
            .from_lattice(height.farmland.on_edge(from.edge, along));
        let mut surface = level(height, at);
        for road in line {
            let toward = smoothstep(APPROACH, 4.0, (road.along - along).abs());
            surface += (road.height - surface) * toward;
        }
        let from_road = (along - from.along).abs().min(if joins.is_some() {
            (along - end).abs()
        } else {
            f32::INFINITY
        });
        let point = RoadPoint {
            position: at,
            height: surface,
            bridge: false,
            track: smoothstep(HALF_WIDTH, HALF_WIDTH + 5.0, from_road),
            canal: 0.0,
            rest: 0.0,
            tunnel: tunnels::OPEN,
            tilt: Vec2::ZERO,
        };
        let steep = points.last().is_some_and(|last| {
            (surface - last.height).abs() > STEEPEST * last.position.distance(at).max(1.0) + 0.1
        });
        let blocked = !near_road(along)
            && !near_end(along)
            && roads
                .iter()
                .any(|road| road.distance_squared(at) < CLEARANCE * CLEARANCE);
        if steep
            || blocked
            || height.farmland_at(at) < FARMED[1]
            || height.near_water(at, 10.0)
            || height.on_site(at, PAD_BLEND)
            || height.town_near(at).is_some()
            || height.railways.near(at, 12.0, height)
        {
            break;
        }
        points.push(point);
    }
    points
}

/// The height a track lies at across country: the land's, evened out.
fn level(height: &TerrainHeight, at: Vec2) -> f32 {
    let around = [Vec2::ZERO, Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y];
    let sum: f32 = around
        .iter()
        .map(|out| at + out * 9.0)
        .map(|at| height.raw(at.x, at.y))
        .sum();
    sum / around.len() as f32
}
