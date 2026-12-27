//! Finding a course in a world: a road long enough, or two places with a
//! drivable way between them, over land that suits the race.

use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap},
};

use bevy::prelude::*;

use super::{
    super::{
        challenges::{Challenge, Land, RaceKind},
        harvest, no_brakes, rails, signal, spotlight, switchback,
    },
    Course, START_LINE, STEP, resample,
};
use crate::terrain::{Biome, SplitMix, TerrainHeight, WATER_LEVEL, woodiness};

/// Places around the world's start tried for a course, and their spacing.
const TRIES: usize = 200;
const SPREAD: f32 = 1700.0;
/// Share of the wanted length a course must reach.
const SHORTEST: f32 = 0.75;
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
/// Share of the line that is woods where a race wants them, at least and at
/// most.
const WOODS: (f32, f32) = (0.2, 0.6);
/// Share of the line that lies in swamp at least where a race wants that, and
/// how much of the land there has to be swamp to count.
const SWAMPY: f32 = 0.7;
const IN_SWAMP: f32 = 0.25;
/// Where such a race may start: cells about the world's start, in metres.
const SWAMP_CELL: f32 = 200.0;
const SWAMP_CELLS: i32 = 25;
/// Rings of cells around the world's start searched for Spires.
const SPIRES_RINGS: i32 = 3;
/// Places tried for a course whose turns where roads meet are at most this
/// sharp, in radians.
const LOOKS: usize = 40;
const SHARPEST: f32 = 1.0;
/// Clearance over the sea for a place to count as dry.
const DRY: f32 = 1.0;

/// Lays out `challenge` in its world, or `None` if no place near the world's
/// start suits it. Slow: it routes roads that are not known yet. Tells
/// `progress` the share of the search done.
pub(in crate::race) fn plan(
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
        RaceKind::CrossCountry | RaceKind::Duel | RaceKind::Tank | RaceKind::Hounds => {
            // Swamps are small, and have to be looked for closer together.
            let starts = if challenge.land == Land::Swamp {
                let mut starts: Vec<Vec2> = (-SWAMP_CELLS..=SWAMP_CELLS)
                    .flat_map(|x| (-SWAMP_CELLS..=SWAMP_CELLS).map(move |z| IVec2::new(x, z)))
                    .map(|cell| cell.as_vec2() * SWAMP_CELL)
                    .filter(|at| height.biome_weights(*at)[Biome::SWAMP] > IN_SWAMP)
                    .collect();
                starts.sort_by(|a, b| a.length().total_cmp(&b.length()));
                starts
            } else {
                starts
            };
            across_country(height, &starts, wanted, challenge.land)
        }
        RaceKind::Signal => signal::course(height),
        RaceKind::Downhill => switchback::course(height),
        RaceKind::Harvest => {
            let line = harvest::fields(height)?.map(|at| at.extend(0.0).xzy());
            let mut course = over_ground(height, &line);
            course.unmark();
            course.hidden = true;
            Some(course)
        }
        RaceKind::NoBrakes => {
            let mut course = (starts.into_iter().take(no_brakes::TRIES))
                .filter_map(|from| turning_off(height, from, wanted))
                .filter_map(|course| Some((no_brakes::demands(&course)?, course)))
                .max_by(|a, b| a.0.total_cmp(&b.0))?
                .1;
            course.mark_every(no_brakes::GATES);
            Some(course)
        }
        RaceKind::Spotlight => {
            // Turning back sharply where roads meet, the light would seem to go
            // the wrong way.
            let mut other = None;
            let good = (starts.into_iter().take(LOOKS)).find_map(|from| {
                let mut course = along_road(height, from, wanted, progress)?;
                course.boat = spotlight::berth(height, &course).map(std::sync::Arc::new);
                course.forks = forks(height, &course);
                let clear = (course.forks.iter()).all(|fork| turn(&course, *fork) < SHARPEST);
                if clear && course.boat.is_some() {
                    return Some(course);
                }
                other.get_or_insert(course);
                None
            });
            let mut course = good.or(other)?;
            course.unmark();
            course.hidden = true;
            Some(course)
        }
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

/// By roads that turn off sharply at one place after the other.
fn turning_off(height: &TerrainHeight, from: Vec2, wanted: f32) -> Option<Course> {
    /// How far apart two such places are, at least, and how sharp the turn
    /// from one leg into the next is, as the cosine.
    const LEG: f32 = 320.0;
    const SHARP: (f32, f32) = (-0.45, 0.6);
    let heading = |way: &[Vec3], at: usize| {
        let to = (at + 1).min(way.len() - 1);
        (way[to] - way[to.saturating_sub(12)])
            .xz()
            .normalize_or_zero()
    };
    let mut whole: Vec<Vec3> = Vec::new();
    let mut here = from;
    let mut been: Vec<Vec2> = Vec::new();
    while whole.len() as f32 * STEP < wanted {
        let last = (!whole.is_empty()).then(|| heading(&whole, whole.len() - 1));
        let leg = height.roads.way(
            here,
            false,
            |_, site| {
                let to = site.center - here;
                let turned = last.is_none_or(|last| {
                    let bend = to.normalize_or_zero().dot(last);
                    (SHARP.0..SHARP.1).contains(&bend)
                });
                let new = been.iter().all(|old| old.distance(site.center) > LEG);
                to.length() > LEG && new && turned
            },
            height,
        )?;
        let leg = resample(&leg, wanted);
        if leg.len() < 20 {
            return None;
        }
        // Not back the way it came.
        if last.is_some_and(|last| heading(&leg, 12).dot(last) < -0.5) {
            return None;
        }
        been.push(here);
        here = leg.last()?.xz();
        whole.extend(leg);
    }
    let points = resample(&whole, wanted);
    Some(Course::new(points, true))
}

/// How much `course` turns about this place, in radians.
fn turn(course: &Course, along: f32) -> f32 {
    let way = |along: f32| course.direction(along).xz();
    way(along - 26.0).angle_to(way(along + 26.0)).abs()
}

/// Where along `course` other roads meet it: a ring about the place crosses
/// more than the two arms of its own road.
fn forks(height: &TerrainHeight, course: &Course) -> Vec<f32> {
    const EACH: f32 = 12.0;
    const RING: f32 = 30.0;
    const SIDES: usize = 40;
    let arms = |along: f32| {
        let at = course.at(along).xz();
        let paved: Vec<bool> = (0..SIDES)
            .map(|side| {
                let way = Vec2::from_angle(side as f32 / SIDES as f32 * std::f32::consts::TAU);
                let road = height.road(at + way * RING);
                road.is_some_and(|road| road.distance < 5.0)
            })
            .collect();
        (0..SIDES)
            .filter(|side| paved[*side] && !paved[(side + 1) % SIDES])
            .count()
    };
    let last = course.gates.last().map_or(0.0, |gate| gate.along);
    let mut forks: Vec<(f32, f32)> = Vec::new();
    for step in (START_LINE / EACH) as usize..(last / EACH) as usize {
        let along = step as f32 * EACH;
        if arms(along) < 3 {
            continue;
        }
        match forks.last_mut() {
            Some((_, to)) if along - *to < 3.0 * EACH => *to = along,
            _ => forks.push((along, along)),
        }
    }
    (forks.into_iter())
        .map(|(from, to)| (from + to) * 0.5)
        .collect()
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
                    Land::Swamp => {
                        let share = Look::share(start, end, |at| {
                            height.biome_weights(at)[Biome::SWAMP] > IN_SWAMP
                        });
                        (look.sea < 0.1 && share > SWAMPY, share)
                    }
                    Land::Wooded => {
                        let wood = Look::share(start, end, |at| woodiness(height, at) > 0.5);
                        let fits = look.sea < 0.05 && (WOODS.0..WOODS.1).contains(&wood);
                        (fits, wood)
                    }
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
    /// Share of the line from `start` to `end` that is `so`.
    fn share(start: Vec2, end: Vec2, so: impl Fn(Vec2) -> bool) -> f32 {
        const STEPS: usize = 40;
        let count = (0..=STEPS)
            .filter(|step| so(start.lerp(end, *step as f32 / STEPS as f32)))
            .count();
        count as f32 / (STEPS + 1) as f32
    }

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
