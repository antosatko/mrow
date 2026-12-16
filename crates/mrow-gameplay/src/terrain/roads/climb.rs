//! Mountain roads: a rough track climbs from the nearest road to each
//! forecast station. The search drives from the station down, one short arc at a
//! time (a hybrid A*), carrying the road's own height with it: it may fall
//! or rise no steeper than its `Limits` and pays for every metre it strays from
//! the ground. So the road has to follow the mountainside, and turns back
//! on itself in hairpins wherever going on would leave it. It ends where it
//! meets a road at that road's height, in a junction. Left alone it winds
//! around the summit; most climbs are kept to one face of the mountain, where
//! they stack up in switchbacks. The track then settles onto the lowest land
//! under its width, so it is dug into the slope and never stands on a bank.

use std::{
    cmp::Ordering,
    collections::{BinaryHeap, HashMap},
    f32::consts::TAU,
    sync::{Arc, PoisonError},
};

use bevy::prelude::*;

use super::{
    INFLUENCE, MAX_LENGTH, Placed, Road, RoadMap, RoadPoint, RoadSegment, TOWN_MARGIN, joined,
    may_cross, railings, sites_within,
};
use crate::terrain::{Site, SummitMap, TerrainHeight, WATER_LEVEL, smoothstep};

/// How far from its station a climb may go, along each axis, in metres.
const REACH: f32 = 800.0;
/// Side of a search cell, and the headings told apart in it.
const CELL: f32 = 8.0;
const HEADINGS: usize = 24;
/// Length of one arc, longer than a cell's diagonal, and the points in it.
const ARC: f32 = 12.0;
const ARC_POINTS: usize = 3;
/// Radius of a hairpin.
const HAIRPIN: f32 = 18.0;
/// How sharply an arc may bend, in radians per metre, either way: straight,
/// two sweeps, and a hairpin.
const BENDS: [f32; 7] = [
    0.0,
    1.0 / 90.0,
    -1.0 / 90.0,
    1.0 / 38.0,
    -1.0 / 38.0,
    1.0 / HAIRPIN,
    -1.0 / HAIRPIN,
];
/// What a search may do to find a way.
#[derive(Clone, Copy)]
struct Limits {
    /// Steepest grade, and the steepest through a hairpin.
    grade: f32,
    hairpin: f32,
    /// Most the way may go below the ground and above it, in metres.
    below: f32,
    above: f32,
}

const GENTLE: Limits = Limits {
    grade: 0.095,
    hairpin: 0.05,
    below: 8.0,
    above: 3.2,
};
/// Where there is no gentle way.
const STEEP: Limits = Limits {
    grade: 0.14,
    hairpin: 0.1,
    below: 10.0,
    above: 5.0,
};
/// On sheer summits, as a last resort.
const SHEER: Limits = Limits {
    grade: 0.2,
    hairpin: 0.15,
    below: 14.0,
    above: 8.0,
};
/// Steepest grade of the finished track, which follows the land closer than
/// the search does.
const TRACK_GRADE: f32 = 0.15;
/// A climb only leads away from its station this near to it, in metres, so
/// it does not curl back beside the yard.
const LEAVE: f32 = 42.0;
/// Bend, in degrees over 40 m, that earns a railing: hairpins only.
const RAILED_BEND: f32 = 55.0;
/// Share of climbs that go up in switchbacks, in percent.
const SWITCHBACKS: u64 = 70;
/// A face of the mountain: this far to either side of its middle (as a
/// cosine), from this far out from the station.
const FACE: f32 = 0.75;
const FACE_FROM: f32 = 65.0;
/// How near a road a junction is made, and how near its height.
const MEET: f32 = 10.0;
const MEET_HEIGHT: f32 = 1.5;
/// Road points (4 m apart) without a junction near a place, and metres
/// without one around a ramp truck.
const END_CLEAR: usize = 22;
const RAMP_CLEAR: f32 = 70.0;
/// Arcs looked at before giving up.
const MAX_ARCS: usize = 6_000_000;

/// A place the search has reached.
struct Node {
    at: Vec2,
    heading: f32,
    bend: f32,
    height: f32,
    cost: f32,
    from: usize,
}

#[derive(PartialEq)]
struct Open(f32, usize);

impl Eq for Open {}

impl Ord for Open {
    fn cmp(&self, other: &Self) -> Ordering {
        other.0.total_cmp(&self.0).then(other.1.cmp(&self.1))
    }
}

impl PartialOrd for Open {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// What a search cell holds.
#[derive(Clone, Copy)]
struct Spot {
    ground: f32,
    blocked: bool,
}

/// The road point nearest a cell beside a road.
#[derive(Clone, Copy)]
struct Beside {
    away: f32,
    road: usize,
    point: usize,
    /// Whether a junction may be there.
    free: bool,
}

impl RoadMap {
    /// The road up to the station in summit cell `cell`, if there is a
    /// station and a way up to it. Cached; whoever asks first finds it.
    pub fn climb(&self, cell: IVec2, height: &TerrainHeight) -> Option<Arc<Road>> {
        let station = height.station_in_cell(cell)?;
        let known = self
            .climbs
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&cell)
            .cloned();
        let answer = known.unwrap_or_else(|| {
            let mut climbs = self.climbs.write().unwrap_or_else(PoisonError::into_inner);
            climbs.entry(cell).or_default().clone()
        });
        answer
            .get_or_init(|| {
                let roads: Vec<_> = pairs(&station, height)
                    .iter()
                    .filter_map(|(a, b)| self.road(a, b, height))
                    .collect();
                let points = best(height, &station, &roads)?;
                let rails = railings::wanted(&points, &[&station], height, 0, RAILED_BEND);
                Some(Arc::new(Road {
                    points,
                    rails,
                    climb: true,
                }))
            })
            .clone()
    }
}

/// The stations whose climbs may come within reach of the square from `low`
/// to `high`, with their summit cells, in a fixed order.
pub(super) fn stations_near(
    low: Vec2,
    high: Vec2,
    height: &TerrainHeight,
) -> impl Iterator<Item = (IVec2, Site)> {
    let reach = REACH + INFLUENCE;
    let first = SummitMap::cell_of(low - reach);
    let last = SummitMap::cell_of(high + reach);
    (first.x..=last.x)
        .flat_map(move |x| (first.y..=last.y).map(move |z| IVec2::new(x, z)))
        .filter_map(|cell| Some((cell, height.station_in_cell(cell)?)))
        .filter(move |(_, station)| {
            (station.center + reach).cmpge(low).all() && (station.center - reach).cmple(high).all()
        })
}

/// The pairs of places whose roads a climb to `station` may meet.
pub(super) fn pairs(station: &Site, height: &TerrainHeight) -> Vec<(Placed, Placed)> {
    let (low, high) = (station.center - REACH, station.center + REACH);
    let reach = REACH * 1.42 + MAX_LENGTH + TOWN_MARGIN;
    let sites = sites_within(height, station.center, reach);
    let mut pairs = Vec::new();
    for (index, a) in sites.iter().enumerate() {
        for b in &sites[index + 1..] {
            if may_cross(&a.1, &b.1, low, high) && joined(height, &a.1, &b.1) {
                pairs.push((*a, *b));
            }
        }
    }
    pairs
}

/// The way down from `station` to one of `roads`: in switchbacks or winding
/// around the summit, as the station's seed has it and the mountain allows.
fn best(height: &TerrainHeight, station: &Site, roads: &[Arc<Road>]) -> Option<Vec<RoadPoint>> {
    let search = |face, limits| find(height, station, roads, face, limits);
    let winding = [GENTLE, STEEP, SHEER]
        .into_iter()
        .find_map(|limits| search(None, limits));
    let Some(end) = winding.as_ref().and_then(|road| road.last()) else {
        // Too tight a winding; perhaps one face has more room.
        return (0..8)
            .map(|i| Vec2::from_angle(i as f32 * TAU / 8.0))
            .find_map(|face| search(Some(face), STEEP).or_else(|| search(Some(face), SHEER)));
    };
    let face = (end.position - station.center).normalize_or_zero();
    if station.seed % 100 < SWITCHBACKS {
        search(Some(face), GENTLE)
            .or_else(|| search(Some(face), STEEP))
            .or(winding)
    } else {
        winding
    }
}

/// Finds the way down from `station` to one of `roads`, on the side of the
/// mountain that faces `face` if given.
fn find(
    height: &TerrainHeight,
    station: &Site,
    roads: &[Arc<Road>],
    face: Option<Vec2>,
    limits: Limits,
) -> Option<Vec<RoadPoint>> {
    let low = station.center - REACH;
    let side = (2.0 * REACH / CELL) as usize;
    let slot = |at: Vec2| {
        let cell = ((at - low) / CELL).floor().as_ivec2();
        (cell.cmpge(IVec2::ZERO).all() && cell.cmplt(IVec2::splat(side as i32)).all())
            .then(|| cell.y as usize * side + cell.x as usize)
    };
    let middle =
        |slot: usize| low + (Vec2::new((slot % side) as f32, (slot / side) as f32) + 0.5) * CELL;

    let mut beside: HashMap<usize, Beside> = HashMap::new();
    for (index, road) in roads.iter().enumerate() {
        let ramp = road.ramp().map(|ramp| ramp.foot.xz());
        let count = road.points.len();
        for (i, point) in road.points.iter().enumerate() {
            let free = i >= END_CLEAR
                && i + END_CLEAR < count
                && !road.points[i - 5..=i + 5].iter().any(|p| p.bridge)
                && ramp.is_none_or(|foot| foot.distance(point.position) > RAMP_CLEAR);
            for offset in
                (-2..=2).flat_map(|x| (-2..=2).map(move |z| Vec2::new(x as f32, z as f32)))
            {
                let Some(cell) = slot(point.position + offset * CELL) else {
                    continue;
                };
                let away = middle(cell).distance(point.position);
                if away < MEET + CELL * 0.5
                    && beside.get(&cell).is_none_or(|known| away < known.away)
                {
                    beside.insert(
                        cell,
                        Beside {
                            away,
                            road: index,
                            point: i,
                            free,
                        },
                    );
                }
            }
        }
    }
    let goals = beside.iter().filter(|(_, b)| b.free).map(|(cell, _)| *cell);
    let left = distances(side, goals);
    let sites = sites_within(height, station.center, REACH * 1.5);

    let mut spots: Vec<Option<Spot>> = vec![None; side * side];
    let mut spot = |cell: usize| -> Spot {
        *spots[cell].get_or_insert_with(|| {
            let at = middle(cell);
            let ground = height.natural(at.x, at.y);
            let water = height.water(at);
            let pad = sites
                .iter()
                .any(|(_, site)| site.center.distance(at) < site.radius() + 30.0)
                || height.town_near(at).is_some();
            Spot {
                ground,
                blocked: pad
                    || ground < WATER_LEVEL + 2.0
                    || water.outside < 16.0
                    || water.lake < 35.0,
            }
        })
    };

    let door = station.entrances().first().copied()?;
    let mut best = vec![f32::INFINITY; side * side * HEADINGS];
    let mut nodes = vec![Node {
        at: station.center + door.out * (station.radius() + 2.0),
        heading: door.out.to_angle(),
        bend: 0.0,
        height: station.ground,
        cost: 0.0,
        from: usize::MAX,
    }];
    let key = |cell: usize, heading: f32| {
        let bin = (heading.rem_euclid(TAU) / TAU * HEADINGS as f32) as usize % HEADINGS;
        cell * HEADINGS + bin
    };
    let mut open = BinaryHeap::from([Open(0.0, 0)]);
    let mut looked = 0;
    while let Some(Open(_, current)) = open.pop() {
        let Node {
            at,
            heading,
            bend,
            height: level,
            cost,
            ..
        } = nodes[current];
        let cell = slot(at)?;
        if cost > best[key(cell, heading)] + 1e-3 {
            continue;
        }
        if let Some(meeting) = beside.get(&cell)
            && current != 0
        {
            return finish(
                height,
                station,
                &nodes,
                current,
                &roads[meeting.road],
                meeting.point,
            );
        }
        looked += BENDS.len();
        if looked > MAX_ARCS {
            return None;
        }
        for next_bend in BENDS {
            let turned = heading + next_bend * ARC;
            let next = at + Vec2::from_angle(heading + next_bend * ARC * 0.5) * ARC;
            let Some(next_cell) = slot(next) else {
                continue;
            };
            let there = spot(next_cell);
            if there.blocked {
                continue;
            }
            let tight = next_bend.abs() * HAIRPIN > 0.9;
            let rise = ARC * if tight { limits.hairpin } else { limits.grade };
            let next_level = there.ground.clamp(level - rise, level + rise);
            // Standing over the land is worse than being dug into it.
            let stray = match next_level - there.ground {
                above if above > 0.0 => above * limits.below / limits.above,
                below => -below,
            };
            let out = next - station.center;
            let off_face = face.is_some_and(|face| {
                let far = out.length();
                far > FACE_FROM && out.dot(face) < far * FACE
            });
            let far = out.length();
            let curls_back = far < LEAVE && far < at.distance(station.center);
            if stray > limits.below || off_face || curls_back {
                continue;
            }
            // Beside a road the only way on is a junction, across it and at
            // its height.
            if let Some(meeting) = beside.get(&next_cell) {
                let points = &roads[meeting.road].points;
                let point = meeting.point;
                let along = (points[(point + 1).min(points.len() - 1)].position
                    - points[point.saturating_sub(1)].position)
                    .normalize_or_zero();
                let meets = meeting.free
                    && Vec2::from_angle(turned).dot(along).abs() < 0.75
                    && (next_level - points[point].height).abs() < MEET_HEIGHT;
                if !meets {
                    continue;
                }
            }
            let mut step = ARC * (1.0 + 0.3 * (stray / 2.0).powi(2));
            step += ARC * 0.6 * (next_bend * HAIRPIN).powi(2);
            // An S is two bends where a straight would do.
            if next_bend * bend < 0.0 {
                step += 10.0;
            }
            let total = cost + step;
            let next_key = key(next_cell, turned);
            if total < best[next_key] {
                best[next_key] = total;
                open.push(Open(total + left[next_cell], nodes.len()));
                nodes.push(Node {
                    at: next,
                    heading: turned,
                    bend: next_bend,
                    height: next_level,
                    cost: total,
                    from: current,
                });
            }
        }
    }
    None
}

/// For each cell of a `side` by `side` grid, about how far it is from the
/// nearest of `goals`, in metres, and never more.
fn distances(side: usize, goals: impl Iterator<Item = usize>) -> Vec<f32> {
    let mut far = vec![f32::INFINITY; side * side];
    for goal in goals {
        far[goal] = 0.0;
    }
    let (straight, slant) = (CELL * 0.92, CELL * 1.3);
    let side = side as i32;
    // One sweep down the grid and one back up.
    for d in [1, -1] {
        for index in 0..side * side {
            let index = if d == 1 {
                index
            } else {
                side * side - 1 - index
            };
            let (x, z) = (index % side, index / side);
            for (dx, dz, cost) in [
                (-d, 0, straight),
                (0, -d, straight),
                (-d, -d, slant),
                (d, -d, slant),
            ] {
                let (nx, nz) = (x + dx, z + dz);
                if (0..side).contains(&nx) && (0..side).contains(&nz) {
                    let through = far[(nz * side + nx) as usize] + cost;
                    far[index as usize] = far[index as usize].min(through);
                }
            }
        }
    }
    far
}

/// The road along the arcs that lead to `last`, from the station's yard to
/// the junction with `road` near its point `point`.
fn finish(
    height: &TerrainHeight,
    station: &Site,
    nodes: &[Node],
    last: usize,
    road: &Road,
    point: usize,
) -> Option<Vec<RoadPoint>> {
    let mut chain = vec![last];
    let mut node = last;
    while nodes[node].from != usize::MAX {
        node = nodes[node].from;
        chain.push(node);
    }
    chain.reverse();
    let door = station.entrances().first().copied()?;
    let mut line = vec![(door.inner, station.ground)];
    straight_on(&mut line, nodes[0].at, station.ground);
    // The last arc is left out: the junction stands in for it.
    for pair in chain[..chain.len() - 1].windows(2) {
        let (a, b) = (&nodes[pair[0]], &nodes[pair[1]]);
        let mut at = a.at;
        let part = ARC / ARC_POINTS as f32;
        for i in 0..ARC_POINTS {
            at += Vec2::from_angle(a.heading + b.bend * part * (i as f32 + 0.5)) * part;
            let t = (i + 1) as f32 / ARC_POINTS as f32;
            line.push((at, a.height + (b.height - a.height) * t));
        }
    }
    // On into the other road, to the point most nearly dead ahead.
    let from = nodes[chain[chain.len() - 2]].at;
    let ahead = Vec2::from_angle(nodes[last].heading);
    let near = point.saturating_sub(4)..(point + 5).min(road.points.len());
    let off = |p: &RoadPoint| ahead.angle_to(p.position - from).abs();
    let meet = road.points[near]
        .iter()
        .min_by(|a, b| off(a).total_cmp(&off(b)))?;
    straight_on(&mut line, meet.position, meet.height);

    let (mut places, _): (Vec<Vec2>, Vec<f32>) = line.into_iter().unzip();
    let count = places.len();
    // The arcs meet at sudden changes of curvature and grade: ease them.
    for _ in 0..3 {
        let old = places.clone();
        for i in 2..count - 2 {
            places[i] = (old[i - 1] + old[i] * 2.0 + old[i + 1]) / 4.0;
        }
    }
    let mut heights = settle(height, &places);
    let mut track = vec![1.0; count];
    // Lie flush with the other road where the two overlap.
    let mut fixed = vec![false; count];
    fixed[..5].fill(true);
    heights[..5].fill(station.ground);
    for (i, place) in places.iter().enumerate() {
        let (away, on_road) = road
            .points
            .windows(2)
            .map(|pair| RoadSegment(pair[0], pair[1]).nearest(*place))
            .min_by(|a, b| a.0.total_cmp(&b.0))?;
        heights[i] += (on_road.height - heights[i]) * smoothstep(18.0, 6.0, away);
        fixed[i] |= away < 6.0;
        // The asphalt runs a little way into the track.
        track[i] = smoothstep(5.0, 14.0, away);
    }
    ease_grade(&places, &mut heights, &fixed);
    // Two legs too close together for the height between them would
    // undercut each other.
    let crowded = (0..count).any(|i| {
        (i + 12..count)
            .any(|j| places[i].distance(places[j]) < 12.0 + 0.9 * (heights[i] - heights[j]).abs())
    });
    let points = places.into_iter().zip(heights).zip(track);
    (!crowded).then(|| {
        points
            .map(|((position, height), track)| RoadPoint {
                position,
                height,
                bridge: false,
                track,
                canal: 0.0,
            })
            .collect()
    })
}

/// Heights for a track through `places`: the lowest land across its width,
/// evened out a little, and dug in further wherever that would be steeper
/// than `TRACK_GRADE`. So the track never stands above the land.
fn settle(height: &TerrainHeight, places: &[Vec2]) -> Vec<f32> {
    let count = places.len();
    let lowest: Vec<f32> = (0..count)
        .map(|i| {
            let along = places[(i + 1).min(count - 1)] - places[i.saturating_sub(1)];
            let across = along.normalize_or_zero().perp();
            [-4.0, -2.0, 0.0, 2.0, 4.0]
                .into_iter()
                .map(|out| places[i] + across * out)
                .map(|at| height.natural(at.x, at.y))
                .fold(f32::INFINITY, f32::min)
        })
        .collect();
    let mut heights: Vec<f32> = (0..count)
        .map(|i| {
            let near = &lowest[i.saturating_sub(2)..(i + 3).min(count)];
            near.iter().sum::<f32>() / near.len() as f32
        })
        .collect();
    for i in 1..count {
        let rise = places[i].distance(places[i - 1]) * TRACK_GRADE;
        heights[i] = heights[i].min(heights[i - 1] + rise);
    }
    for i in (1..count).rev() {
        let rise = places[i].distance(places[i - 1]) * TRACK_GRADE;
        heights[i - 1] = heights[i - 1].min(heights[i] + rise);
    }
    heights
}

/// Spreads out steps steeper than a climb's steepest grade (and a little)
/// over their neighbours, leaving `fixed` points alone.
fn ease_grade(places: &[Vec2], heights: &mut [f32], fixed: &[bool]) {
    for _ in 0..400 {
        let mut eased = true;
        for i in 1..heights.len() {
            let most = places[i].distance(places[i - 1]) * (TRACK_GRADE + 0.01);
            let step = heights[i] - heights[i - 1];
            let excess = step.abs() - most;
            let (here, before) = match (fixed[i], fixed[i - 1]) {
                (true, true) => continue,
                (true, false) => (0.0, 1.0),
                (false, true) => (1.0, 0.0),
                (false, false) => (0.5, 0.5),
            };
            if excess > 1e-3 {
                heights[i] -= excess * step.signum() * here;
                heights[i - 1] += excess * step.signum() * before;
                eased = false;
            }
        }
        if eased {
            break;
        }
    }
}

/// Adds points every 4 m or so straight on to `to` at height `level`.
fn straight_on(line: &mut Vec<(Vec2, f32)>, to: Vec2, level: f32) {
    let (from, before) = line[line.len() - 1];
    let steps = (from.distance(to) / 4.0).round().max(1.0);
    for i in 1..=steps as usize {
        let t = i as f32 / steps;
        line.push((from.lerp(to, t), before + (level - before) * t));
    }
}
