//! Laying out a race's course in the generated world: along the roads to a
//! far place, or across country to a point with a drivable way there. A
//! course is a line of points with how fast each can be taken, and the gates
//! to pass on the way.

use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap},
    sync::Arc,
};

use bevy::prelude::*;

use super::{
    challenges::{Challenge, Land, RaceKind},
    rails,
};
use crate::terrain::{Line, SplitMix, TerrainHeight, WATER_LEVEL};

/// Spacing of a course's points, in metres.
const STEP: f32 = 4.0;
/// Where the start line is along the course; the grid stands behind it.
pub(super) const START_LINE: f32 = 45.0;
/// About how far apart gates on a road stand, and the most of them, so they
/// stand further apart on a long one.
const GATE_SPACING: f32 = 400.0;
const MOST_GATES: f32 = 14.0;
/// How near a car must come to pass a gate on a road, and the finish of a
/// cross-country race.
const ROAD_GATE: f32 = 11.0;
const OPEN_GATE: f32 = 22.0;
/// The same round a loop, and the road past its finish.
const LAP_GATES: (f32, f32) = (3.0, 8.0);
const RUN_OUT: f32 = 60.0;
/// Places around the world's start tried for a course, and their spacing.
const TRIES: usize = 200;
const SPREAD: f32 = 1700.0;
/// Share of the wanted length a course must reach.
const SHORTEST: f32 = 0.75;
/// Sideways acceleration corners are taken at, and braking before them, in
/// m/s², on roads and across country.
const CORNERING: (f32, f32) = (14.0, 5.5);
const BRAKING: f32 = 9.0;
/// Points to each side a bend is measured over: kinks shorter than this are
/// driven straight over on a road.
const BEND: (usize, usize) = (6, 3);
/// Acceleration target times assume.
const PULLING: f32 = 4.5;
/// Fastest anyone should go across country, in m/s.
const ROUGH_SPEED: f32 = 36.0;
/// And over water.
const AFLOAT: f32 = 20.0;
/// Cells of the search for a way across country, in metres, and the
/// steepest slope it takes.
const CELL: f32 = 24.0;
const STEEPEST: f32 = 0.55;
/// How much further than driving on land crossing a river counts as.
const WADING: f32 = 5.0;
/// How far down a race from high up goes at least, in metres, and how high
/// over the sea it ends, so the finish is plainly on land.
const DOWNHILL: f32 = 45.0;
const INLAND: f32 = 6.0;
/// Share of the straight line to the finish that cannot be driven, at least,
/// where a race is to be a search for a way, and the slope that stops a car.
const BLOCKED: f32 = 0.06;
const WALL: f32 = 0.45;
/// Rings of cells around the world's start searched for Spires.
const SPIRES_RINGS: i32 = 3;
/// Clearance over the sea for a place to count as dry.
const DRY: f32 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gate {
    pub at: Vec3,
    /// Level direction the course runs through it.
    pub forward: Vec3,
    /// How far along the course it stands.
    pub along: f32,
    pub radius: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Course {
    /// The line of the course on the ground, `STEP` apart.
    pub points: Vec<Vec3>,
    /// Speed each point can be taken at.
    pace: Vec<f32>,
    /// The gates in order; the last is the finish.
    pub gates: Vec<Gate>,
    /// Along a road, which cars are meant to keep to.
    pub on_road: bool,
    /// Length of a lap, if it goes round.
    lap: Option<f32>,
    /// The railway line it is about, if any, and whether it runs on it: the
    /// gates span both tracks then.
    pub(super) line: Option<Arc<Line>>,
    pub(super) on_rails: bool,
}

impl Course {
    /// `laps` times round the closed line `way`, from its straightest part.
    /// Each lap has points of its own, so what follows the course need not
    /// know that it comes round again.
    fn circuit(way: &[Vec3], laps: u8) -> Self {
        let mut round = way.to_vec();
        round.extend(way.first());
        let long: f32 = (round.windows(2))
            .map(|pair| pair[0].xz().distance(pair[1].xz()))
            .sum();
        // A whole number of points, so the end meets the start.
        let count = (long / STEP).round().max(1.0) as usize;
        let mut lap = resample_by(&round, f32::INFINITY, long / count as f32);
        lap.truncate(count);
        let start = straightest(&lap);
        lap.rotate_left(start);
        let long = lap.len() as f32 * STEP;
        let end = START_LINE + long * f32::from(laps);
        let points: Vec<Vec3> = (lap.iter().cycle().copied())
            .take(((end + RUN_OUT) / STEP) as usize)
            .collect();
        let mut course = Self {
            pace: pace(&points, true),
            points,
            gates: Vec::new(),
            on_road: true,
            lap: Some(long),
            line: None,
            on_rails: false,
        };
        let each = (long / GATE_SPACING)
            .round()
            .clamp(LAP_GATES.0, LAP_GATES.1) as usize;
        course.gates = (1..=each * usize::from(laps))
            .map(|index| {
                let along = START_LINE + long * index as f32 / each as f32;
                Gate {
                    at: course.at(along),
                    forward: course.direction(along),
                    along,
                    radius: ROAD_GATE,
                }
            })
            .collect();
        course
    }

    /// Which lap a car that has yet to pass gate `next` is on, from 1, and
    /// how many there are.
    pub fn lap(&self, next: usize) -> Option<(usize, usize)> {
        let long = self.lap?;
        let count = ((self.gates.last()?.along - START_LINE) / long).round() as usize;
        let each = (self.gates.len() / count.max(1)).max(1);
        Some((((next / each) + 1).min(count), count))
    }

    /// All of a way by road.
    pub(super) fn by_road(way: &[Vec3]) -> Option<Self> {
        let points = resample(way, f32::INFINITY);
        (points.len() > 100).then(|| Self::new(points, true))
    }

    /// Along the bed of a railway line, with gates on the way or with only
    /// its end, which nobody has to pass.
    pub(super) fn by_line(points: Vec<Vec3>, gates: bool) -> Option<Self> {
        let points = resample(&points, f32::INFINITY);
        if points.len() < 100 {
            return None;
        }
        let mut course = Self::new(points, true);
        course.on_rails = true;
        if !gates {
            course.gates.drain(..course.gates.len().saturating_sub(1));
            for gate in &mut course.gates {
                gate.radius = 0.0;
            }
        }
        Some(course)
    }

    fn new(points: Vec<Vec3>, on_road: bool) -> Self {
        let pace = pace(&points, on_road);
        let mut course = Self {
            points,
            pace,
            gates: Vec::new(),
            on_road,
            lap: None,
            line: None,
            on_rails: false,
        };
        let end = course.length();
        let count = if on_road {
            ((end - START_LINE) / GATE_SPACING)
                .round()
                .clamp(1.0, MOST_GATES) as usize
        } else {
            1
        };
        course.gates = (1..=count)
            .map(|index| {
                let along = START_LINE + (end - START_LINE) * index as f32 / count as f32;
                // Room past the finish line to see it from.
                let along = along.min(end - STEP);
                Gate {
                    at: course.at(along),
                    forward: course.direction(along),
                    along,
                    radius: if on_road { ROAD_GATE } else { OPEN_GATE },
                }
            })
            .collect();
        course
    }

    pub fn length(&self) -> f32 {
        self.points.len().saturating_sub(1) as f32 * STEP
    }

    /// The point `along` metres down the course.
    pub fn at(&self, along: f32) -> Vec3 {
        let last = self.points.len() - 1;
        let place = (along / STEP).clamp(0.0, last as f32);
        let index = (place as usize).min(last.saturating_sub(1));
        self.points[index].lerp(self.points[(index + 1).min(last)], place - index as f32)
    }

    /// The level direction of the course there.
    pub fn direction(&self, along: f32) -> Vec3 {
        let ahead = self.at(along + STEP) - self.at(along - STEP);
        ahead.with_y(0.0).normalize_or(Vec3::NEG_Z)
    }

    /// The speed to take the course at there.
    pub fn speed(&self, along: f32) -> f32 {
        let index = (along / STEP).max(0.0) as usize;
        self.pace[index.min(self.pace.len() - 1)]
    }

    /// How far along the course `at` is, looking from `behind` metres before
    /// `near` to `ahead` metres after it, and how far off the course.
    pub fn nearest(&self, at: Vec2, near: f32, behind: f32, ahead: f32) -> (f32, f32) {
        let last = self.points.len() - 1;
        let first = ((near - behind) / STEP).max(0.0) as usize;
        let end = (((near + ahead) / STEP).max(0.0) as usize).min(last);
        (first.min(end)..=end)
            .map(|index| (index as f32 * STEP, self.points[index].xz().distance(at)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap_or((near, 0.0))
    }

    /// Length of a lap, if it goes round.
    pub fn lap_length(&self) -> Option<f32> {
        self.lap
    }

    /// Metres from one place along the course on to another, which may be on
    /// a different lap.
    pub fn gap(&self, from: f32, to: f32) -> f32 {
        match self.lap {
            Some(long) => (to - from + long * 0.5).rem_euclid(long) - long * 0.5,
            None => to - from,
        }
    }

    /// How far right of the course's middle `at` is, beside `along`.
    pub fn side(&self, at: Vec2, along: f32) -> f32 {
        let forward = self.direction(along);
        (at - self.at(along).xz()).dot(Vec2::new(-forward.z, forward.x))
    }

    /// Seconds a clean drive from one place to another takes a car of this
    /// top speed, from a standing start if at the start line.
    pub fn par(&self, from: f32, to: f32, top_speed: f32) -> f32 {
        let mut speed: f32 = if from <= START_LINE {
            2.0
        } else {
            self.speed(from).min(top_speed)
        };
        let mut time = 0.0;
        let mut along = from;
        while along < to {
            let pulled = (speed * speed + 2.0 * PULLING * STEP).sqrt();
            speed = pulled.min(self.speed(along)).min(top_speed * 0.95).max(2.0);
            time += STEP / speed;
            along += STEP;
        }
        time
    }
}

/// How fast each point can be taken: as its bend allows, braking in time for
/// the bends after it.
fn pace(points: &[Vec3], on_road: bool) -> Vec<f32> {
    let (sideways, bend) = if on_road {
        (CORNERING.0, BEND.0)
    } else {
        (CORNERING.1, BEND.1)
    };
    let last = points.len() - 1;
    let mut pace: Vec<f32> = (0..points.len())
        .map(|index| {
            let before = points[index.saturating_sub(bend)];
            let here = points[index];
            let after = points[(index + bend).min(last)];
            let (into, out) = ((here - before).xz(), (after - here).xz());
            let turn = into.angle_to(out).abs();
            let run = (into.length() + out.length()) * 0.5;
            let corner = if turn > 1e-3 && run > 0.1 {
                (sideways * run / turn).sqrt()
            } else {
                f32::INFINITY
            };
            let cap = if on_road {
                f32::INFINITY
            } else {
                // Slow enough to stay on the ground over crests.
                let bump = (here.y - (before.y + after.y) * 0.5).max(0.05);
                let most = if here.y <= WATER_LEVEL {
                    AFLOAT
                } else {
                    ROUGH_SPEED
                };
                (9.81 * run * run / (2.0 * bump)).sqrt().min(most)
            };
            corner.min(cap).max(7.0)
        })
        .collect();
    for index in (0..last).rev() {
        let next = pace[index + 1];
        pace[index] = pace[index].min((next * next + 2.0 * BRAKING * STEP).sqrt());
    }
    pace
}

/// Lays out `challenge` in its world, or `None` if no place near the world's
/// start suits it. Slow: it routes roads that are not known yet. Tells
/// `progress` the share of the search done.
pub(super) fn plan(
    height: &TerrainHeight,
    challenge: &Challenge,
    progress: &dyn Fn(f32),
) -> Option<Course> {
    let wanted = challenge.length + START_LINE;
    let mut rng = SplitMix::new(challenge.seed ^ 0x52AC_E000, IVec2::ZERO);
    let starts: Vec<Vec2> = (0..TRIES)
        .map(|index| {
            if index == 0 {
                return Vec2::ZERO;
            }
            let angle = rng.unit() * std::f32::consts::TAU;
            Vec2::from_angle(angle) * SPREAD * (index as f32).sqrt()
        })
        .collect();
    match challenge.kind {
        RaceKind::Circuit | RaceKind::LastCar => {
            (height.roads.circuit(height)).map(|way| Course::circuit(&way, challenge.laps))
        }
        RaceKind::TimedRun | RaceKind::RoadRace => starts
            .into_iter()
            .find_map(|from| along_road(height, from, wanted, progress)),
        RaceKind::CrossCountry if challenge.land == Land::Spires => across_spires(height),
        RaceKind::CrossCountry => across_country(height, &starts, wanted, challenge.land),
        RaceKind::Train | RaceKind::Chased | RaceKind::Stowaway => {
            rails::course(height, challenge.kind, challenge.length)
        }
    }
}

fn along_road(
    height: &TerrainHeight,
    from: Vec2,
    wanted: f32,
    progress: &dyn Fn(f32),
) -> Option<Course> {
    // Roads wind, so a place this far off in a straight line is long enough.
    let far = wanted * 0.85;
    let way = height.roads.way(
        from,
        false,
        |_, site| {
            let reached = site.center.distance(from);
            progress(reached / far);
            reached > far
        },
        height,
    )?;
    let points = resample(&way, wanted);
    let long_enough = points.len() as f32 * STEP > wanted * SHORTEST;
    long_enough.then(|| Course::new(points, true))
}

/// A way between two dry, fairly flat places the wanted distance apart, from
/// the first of `starts` that has one to suit `land`. Looks at the land
/// without its rivers and roads, which are slow to work out far and wide.
fn across_country(
    height: &TerrainHeight,
    starts: &[Vec2],
    wanted: f32,
    land: Land,
) -> Option<Course> {
    const BEARINGS: usize = 12;
    let ground = |at: Vec2| height.river_base(at);
    let level = |at: Vec2| {
        let here = ground(at);
        let rough = [Vec2::X, Vec2::Y, Vec2::NEG_X, Vec2::NEG_Y]
            .map(|side| (ground(at + side * 8.0) - here).abs())
            .into_iter()
            .fold(0.0, f32::max);
        here > WATER_LEVEL + DRY && rough < 2.0
    };
    // A nearby spot cars can stand on.
    let settle = |around: Vec2| {
        (0..24)
            .map(|index| {
                let reach = 18.0 * index as f32;
                around + Vec2::from_angle(index as f32 * 2.4) * reach
            })
            .find(|at| level(*at))
    };
    starts.iter().find_map(|start| {
        let start = settle(*start)?;
        let mut ends: Vec<(f32, Vec2)> = (0..BEARINGS)
            .filter_map(|bearing| {
                let angle = bearing as f32 / BEARINGS as f32 * std::f32::consts::TAU;
                let end = settle(start + Vec2::from_angle(angle) * wanted)?;
                let look = Look::along(height, start, end);
                let drop = ground(start) - ground(end);
                let (fits, score) = match land {
                    // The harder the straight line, the more there is to
                    // find.
                    Land::Any => (look.sea < 0.2, look.blocked),
                    Land::Broken => (look.sea < 0.25 && look.blocked > BLOCKED, look.blocked),
                    Land::Downhill => (
                        look.sea < 0.05 && drop > DOWNHILL && ground(end) > WATER_LEVEL + INLAND,
                        drop,
                    ),
                    Land::Spires => return None,
                };
                fits.then_some((score, end))
            })
            .collect();
        ends.sort_by(|a, b| b.0.total_cmp(&a.0));
        ends.into_iter().take(3).find_map(|(_, end)| {
            if height.on_site(start, 20.0) || height.on_site(end, 20.0) {
                return None;
            }
            let way = drivable_way(height, start, end)?;
            let line: Vec<Vec3> = way.iter().map(|at| at.extend(0.0).xzy()).collect();
            Some(over_ground(height, &line))
        })
    })
}

/// Straight over the strait of the Spires nearest the world's start, from a
/// little up one shore to a little up the other. Their road winds across;
/// the water does not.
fn across_spires(height: &TerrainHeight) -> Option<Course> {
    let rings = -SPIRES_RINGS..SPIRES_RINGS;
    let spires = rings
        .clone()
        .flat_map(|x| rings.clone().map(move |z| IVec2::new(x, z)))
        .filter_map(|cell| height.biomes.crossing_in_cell(cell))
        .min_by(|a, b| a.center().length().total_cmp(&b.center().length()))?;
    let line = spires.shores().map(|at| at.extend(0.0).xzy());
    Some(over_ground(height, &line))
}

/// The course along `line` over the land and the sea.
fn over_ground(height: &TerrainHeight, line: &[Vec3]) -> Course {
    let mut points = resample(line, f32::INFINITY);
    for point in &mut points {
        point.y = height.height(point.x, point.z).max(WATER_LEVEL);
    }
    Course::new(points, false)
}

/// What lies on the straight line between two places, as shares of it.
struct Look {
    sea: f32,
    /// Too steep to drive, or under water.
    blocked: f32,
}

impl Look {
    fn along(height: &TerrainHeight, start: Vec2, end: Vec2) -> Self {
        const STEP: f32 = 16.0;
        let steps = (start.distance(end) / STEP).ceil().max(1.0);
        let (mut sea, mut blocked) = (0, 0);
        let mut low = height.river_base(start);
        for step in 1..=steps as usize {
            let at = start.lerp(end, step as f32 / steps);
            let high = height.river_base(at);
            let under = high < WATER_LEVEL;
            sea += usize::from(under);
            blocked += usize::from(under || (high - low).abs() > WALL * STEP);
            low = high;
        }
        let share = |count: usize| count as f32 / steps;
        Self {
            sea: share(sea),
            blocked: share(blocked),
        }
    }
}

/// A way over dry land that is not too steep, rounded off.
fn drivable_way(height: &TerrainHeight, start: Vec2, end: Vec2) -> Option<Vec<Vec2>> {
    let cell = |at: Vec2| (at / CELL).round().as_ivec2();
    let place = |cell: IVec2| cell.as_vec2() * CELL;
    let (from, to) = (cell(start), cell(end));
    let mut heights: HashMap<IVec2, f32> = HashMap::new();
    let mut ground = |cell: IVec2| {
        *heights.entry(cell).or_insert_with(|| {
            let at = place(cell);
            height.river_base(at)
        })
    };
    let guess = |cell: IVec2| (cell - to).as_vec2().length() * CELL;
    let reach = guess(from) * 1.6;
    let mut best: HashMap<IVec2, (f32, IVec2)> = HashMap::from([(from, (0.0, from))]);
    let mut open = BinaryHeap::from([(Reverse(guess(from) as u32), from.x, from.y)]);
    while let Some((_, x, y)) = open.pop() {
        let here = IVec2::new(x, y);
        if here == to {
            break;
        }
        let (cost, _) = best[&here];
        let low = ground(here);
        for dx in -1..=1 {
            for dy in -1..=1 {
                let next = here + IVec2::new(dx, dy);
                if next == here || guess(next) > reach {
                    continue;
                }
                let high = ground(next);
                let run = Vec2::new(dx as f32, dy as f32).length() * CELL;
                let slope = (high - low).abs() / run;
                if slope > STEEPEST || high < WATER_LEVEL + DRY * 0.3 {
                    continue;
                }
                // Rivers are crossed where they are narrow.
                let wade = if height.near_water(place(next), 4.0) {
                    WADING
                } else {
                    1.0
                };
                let total = cost + run * (1.0 + 12.0 * slope * slope) * wade;
                if best.get(&next).is_none_or(|(known, _)| total < *known) {
                    best.insert(next, (total, here));
                    open.push((Reverse((total + guess(next)) as u32), next.x, next.y));
                }
            }
        }
    }
    best.get(&to)?;
    let mut way = vec![end];
    let mut here = to;
    while here != from {
        here = best[&here].1;
        way.push(place(here));
    }
    *way.last_mut()? = start;
    way.reverse();
    Some(rounded(&straightened(height, &way)))
}

/// The way with its zigzags left out where driving straight is no harder.
fn straightened(height: &TerrainHeight, way: &[Vec2]) -> Vec<Vec2> {
    const LONGEST: usize = 16;
    let mut points = vec![way[0]];
    let mut at = 0;
    while at + 1 < way.len() {
        let furthest = (at + LONGEST).min(way.len() - 1);
        let next = (at + 2..=furthest)
            .rev()
            .find(|to| {
                let round: Option<f32> = way[at..=*to]
                    .windows(2)
                    .map(|pair| effort(height, pair[0], pair[1]))
                    .sum();
                let straight = effort(height, way[at], way[*to]);
                matches!((straight, round), (Some(straight), Some(round)) if straight < round * 1.05)
            })
            .unwrap_or(at + 1);
        points.push(way[next]);
        at = next;
    }
    points
}

/// What driving straight from `a` to `b` costs, in metres of level ground,
/// or `None` if it cannot be done.
fn effort(height: &TerrainHeight, a: Vec2, b: Vec2) -> Option<f32> {
    let steps = (a.distance(b) / 12.0).ceil().max(1.0);
    let run = a.distance(b) / steps;
    let mut low = height.river_base(a);
    (1..=steps as usize)
        .map(|step| {
            let at = a.lerp(b, step as f32 / steps);
            let high = height.river_base(at);
            let slope = (high - low).abs() / run;
            low = high;
            let wade = if height.near_water(at, 4.0) {
                WADING
            } else {
                1.0
            };
            let passable = slope < STEEPEST && high > WATER_LEVEL + DRY * 0.3;
            passable.then_some(run * (1.0 + 12.0 * slope * slope) * wade)
        })
        .sum()
}

/// The line with its corners cut, keeping both ends.
fn rounded(way: &[Vec2]) -> Vec<Vec2> {
    let mut way = way.to_vec();
    for cut in [25.0, 10.0, 4.0] {
        let mut points = vec![way[0]];
        for pair in way.windows(2) {
            let share = (cut / pair[0].distance(pair[1]).max(0.1)).min(0.25);
            points.push(pair[0].lerp(pair[1], share));
            points.push(pair[1].lerp(pair[0], share));
        }
        points.push(way[way.len() - 1]);
        way = points;
    }
    way
}

/// Where on a loop to start: before its longest straight run.
fn straightest(lap: &[Vec3]) -> usize {
    let count = lap.len();
    let heading = |index: usize| {
        let (here, next) = (lap[index % count], lap[(index + 1) % count]);
        (next - here).xz().normalize_or_zero()
    };
    let run = |from: usize| {
        let first = heading(from);
        (1..count)
            .take_while(|ahead| first.dot(heading(from + ahead)) > 0.985)
            .count()
    };
    (0..count).max_by_key(|from| run(*from)).unwrap_or(0)
}

/// `way` as points `STEP` apart, up to `longest` metres.
fn resample(way: &[Vec3], longest: f32) -> Vec<Vec3> {
    resample_by(way, longest, STEP)
}

fn resample_by(way: &[Vec3], longest: f32, step: f32) -> Vec<Vec3> {
    let mut points = Vec::new();
    let mut travelled = 0.0;
    let mut next = 0.0;
    for pair in way.windows(2) {
        let run = pair[0].xz().distance(pair[1].xz());
        while next <= travelled + run && next <= longest {
            let share = if run > 0.0 {
                (next - travelled) / run
            } else {
                0.0
            };
            points.push(pair[0].lerp(pair[1], share));
            next += step;
        }
        travelled += run;
    }
    points
}
