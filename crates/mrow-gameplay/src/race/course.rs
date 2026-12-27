//! A race's course: a line of points with how fast each can be taken, and
//! the gates to pass on the way. `course/search.rs` finds one in a world.

mod search;

use std::sync::Arc;

use bevy::prelude::*;

pub(super) use search::{drivable_way, over_ground, plan};

use crate::terrain::{Line, WATER_LEVEL};

/// Spacing of a course's points, in metres.
pub(super) const STEP: f32 = 4.0;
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
    /// Nobody is told where it goes.
    pub hidden: bool,
    /// Length of a lap, if it goes round.
    lap: Option<f32>,
    /// The railway line it is about, if any, and whether it runs on it: the
    /// gates span both tracks then.
    pub(super) line: Option<Arc<Line>>,
    pub(super) on_rails: bool,
    /// Where along it other roads meet it, for a course that is hidden.
    pub(super) forks: Vec<f32>,
    /// The bow and stern of each ship that lies beside it.
    pub(super) boat: Option<Arc<Vec<Vec2>>>,
    /// Leaving the road for a stretch further on is part of it.
    pub(super) cuts: bool,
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
            hidden: false,
            lap: Some(long),
            line: None,
            on_rails: false,
            boat: None,
            cuts: false,
            forks: Vec::new(),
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
            course.unmark();
        }
        Some(course)
    }

    /// Sets gates this far apart, so that nobody cuts across between them.
    fn mark_every(&mut self, spacing: f32) {
        let Some(finish) = self.gates.last().copied() else {
            return;
        };
        let count = ((finish.along - START_LINE) / spacing).round().max(1.0);
        let each = (finish.along - START_LINE) / count;
        self.gates = (1..count as usize)
            .map(|index| {
                let along = START_LINE + each * index as f32;
                Gate {
                    at: self.at(along),
                    forward: self.direction(along),
                    along,
                    radius: ROAD_GATE,
                }
            })
            .chain([finish])
            .collect();
    }

    /// Sets gates at these places along it, before the finish.
    pub(super) fn mark_at(&mut self, places: impl Iterator<Item = f32>) {
        let Some(finish) = self.gates.last().copied() else {
            return;
        };
        self.gates = places
            .map(|along| Gate {
                at: self.at(along),
                forward: self.direction(along),
                along,
                radius: ROAD_GATE,
            })
            .chain([finish])
            .collect();
    }

    /// Leaves only its end, which nobody has to pass.
    fn unmark(&mut self) {
        self.gates.drain(..self.gates.len().saturating_sub(1));
        for gate in &mut self.gates {
            gate.radius = 0.0;
        }
    }

    fn new(points: Vec<Vec3>, on_road: bool) -> Self {
        let pace = pace(&points, on_road);
        let mut course = Self {
            points,
            pace,
            gates: Vec::new(),
            on_road,
            hidden: false,
            lap: None,
            line: None,
            on_rails: false,
            boat: None,
            cuts: false,
            forks: Vec::new(),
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
