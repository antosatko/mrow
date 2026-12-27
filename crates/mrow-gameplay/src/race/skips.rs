//! The race over the sea (`RaceKind::Skips`): off the brow of the Reefs, and
//! from gate to gate between their rocks like a skipping stone
//! (`car/skim.rs`). A car that sinks starts again from the last gate.

use bevy::prelude::*;

use super::{Course, Race, RaceEntry, RaceKind, RacePhase, course::over_ground};
use crate::{
    audio::{Sfx, SoundCue},
    car::{Car, upright},
    terrain::{ReefsMap, SplitMix, TerrainHeight, WATER_LEVEL},
};

/// Rings of cells about the world's start searched for Reefs.
const RINGS: i32 = 2;
/// The run-up to the brow, and the stretch past it that must be clear (m).
const RUN_UP: f32 = 150.0;
const CLEAR: f32 = 150.0;
/// Steepest ground a run-up may have, and how high the brow may be.
const STEEP: f32 = 0.3;
const HIGH: f32 = 32.0;
/// Gates at sea, how far apart, how far the way turns at each (radians), and
/// how near a car must come.
const GATES: usize = 8;
const LEG: (f32, f32) = (170.0, 240.0);
const TURN: f32 = 0.95;
const REACH: f32 = 26.0;
/// The part of the Reefs' frame the way keeps to: to each side, and out.
const WITHIN: (f32, f32) = (640.0, 900.0);
/// Side of the cells the sea is looked over by, how far the way keeps from
/// rocks, and how deep it wants the water.
const CELL: f32 = 10.0;
const ROCKS: f32 = 13.0;
const DEEP: f32 = 1.6;
/// Ways tried from each place to start.
const TRIES: usize = 300;
/// How deep and how long a car sinks before it starts again, and how: over the
/// water, and this fast.
const SUNK: f32 = 0.5;
const DROWNED: f32 = 0.7;
const OVER: f32 = 3.0;
const THROWN: f32 = 30.0;
/// Average speeds (m/s) for gold, silver and bronze.
const SPEEDS: [f32; 3] = [42.0, 34.0, 26.0];

pub(super) fn medals(metres: f32) -> [f32; 3] {
    SPEEDS.map(|speed| metres / speed)
}

/// What of the Reefs' frame is open sea, and how near the rocks are.
struct Sea {
    open: Vec<bool>,
    /// Bounds of the rocks.
    rocks: Vec<(Vec2, Vec2)>,
}

impl Sea {
    const WIDE: usize = (WITHIN.0 * 2.0 / CELL) as usize;
    const LONG: usize = (WITHIN.1 / CELL) as usize;

    fn open(&self, at: Vec2) -> bool {
        let (x, y) = ((at.x + WITHIN.0) / CELL, at.y / CELL);
        x >= 0.0
            && y >= 0.0
            && (x as usize) < Self::WIDE
            && (y as usize) < Self::LONG
            && self.open[x as usize + y as usize * Self::WIDE]
    }

    fn rock(&self, at: Vec2) -> f32 {
        (self.rocks.iter())
            .map(|(low, high)| at.distance(at.clamp(*low, *high)))
            .fold(f32::INFINITY, f32::min)
    }

    fn free(&self, from: Vec2, to: Vec2) -> bool {
        let steps = (from.distance(to) / (CELL * 0.8)).ceil();
        (0..=steps as usize).all(|step| self.open(from.lerp(to, step as f32 / steps)))
    }
}

pub(super) fn course(height: &TerrainHeight, seed: u32) -> Option<Course> {
    let home = ReefsMap::cell_of(Vec2::ZERO);
    let reef = (-RINGS..=RINGS)
        .flat_map(|x| (-RINGS..=RINGS).map(move |z| home + IVec2::new(x, z)))
        .filter_map(|cell| height.biomes.reef_in_cell(cell))
        .min_by(|a, b| a.center().length().total_cmp(&b.center().length()))?;
    let ground = |at: Vec2| {
        let at = reef.to_world(at);
        height.height(at.x, at.y)
    };
    let mut rocks: Vec<(Vec2, Vec2)> = (reef.parts().into_iter())
        .map(|(_, low, high)| (low, high))
        .collect();
    rocks.extend(reef.wrecks().into_iter().map(|(wreck, at, _)| {
        let half = Vec2::splat(wreck.half());
        (at - half, at + half)
    }));
    let mut sea = Sea {
        open: Vec::new(),
        rocks,
    };
    sea.open = (0..Sea::WIDE * Sea::LONG)
        .map(|index| {
            let cell = Vec2::new((index % Sea::WIDE) as f32, (index / Sea::WIDE) as f32);
            let at = (cell + 0.5) * CELL - Vec2::new(WITHIN.0, 0.0);
            ground(at) < WATER_LEVEL - DEEP && sea.rock(at) > ROCKS
        })
        .collect();
    let light = reef.to_local(reef.lighthouse().0.xz());
    let mut rng = SplitMix::new(seed ^ 0x5EA5_7093, IVec2::ZERO);
    let best = (-15..=15)
        .filter_map(|step| {
            let x = step as f32 * 25.0;
            // Out from inland until the land ends.
            let brow = (-10..60)
                .map(|step| step as f32 * 5.0)
                .find(|y| ground(Vec2::new(x, *y)) < WATER_LEVEL)?;
            let from = Vec2::new(x, brow - RUN_UP);
            let level = |back: f32| ground(Vec2::new(x, brow - back));
            let good = (2..(RUN_UP / 6.0) as usize).all(|step| {
                let (here, next) = (level(step as f32 * 6.0), level(step as f32 * 6.0 + 6.0));
                here > WATER_LEVEL + 0.4 && (here - next).abs() < STEEP * 6.0
            });
            let lit = light.distance(Vec2::new(x, light.y.clamp(from.y, brow))) < 32.0;
            let out = Vec2::new(x, brow + CLEAR);
            if !good
                || lit
                || level(12.0) > WATER_LEVEL + HIGH
                || !sea.free(Vec2::new(x, brow + 25.0), out)
            {
                return None;
            }
            (0..TRIES)
                .filter_map(|_| {
                    let mut way = vec![from, out];
                    let mut heading = Vec2::Y;
                    let mut score = 0.0;
                    for _ in 1..GATES {
                        let last = way[way.len() - 1];
                        let next = (0..6).find_map(|_| {
                            let turned =
                                Vec2::from_angle((rng.unit() * 2.0 - 1.0) * TURN).rotate(heading);
                            let next = last + turned * LEG.0.lerp(LEG.1, rng.unit());
                            sea.free(last, next).then_some((turned, next))
                        });
                        let (turned, next) = next?;
                        // Close by the rocks, and with turns in it.
                        score += 40.0 / (40.0 + sea.rock(last.midpoint(next)));
                        score += 0.4 * turned.angle_to(heading).abs();
                        heading = turned;
                        way.push(next);
                    }
                    Some((score, way))
                })
                .max_by(|a, b| a.0.total_cmp(&b.0))
        })
        .max_by(|a, b| a.0.total_cmp(&b.0))?
        .1;
    // Corners cut, so the line can be followed.
    let mut line = best.clone();
    for _ in 0..3 {
        let mut round = vec![line[0]];
        for pair in line.windows(2) {
            round.extend([pair[0].lerp(pair[1], 0.25), pair[0].lerp(pair[1], 0.75)]);
        }
        round.push(line[line.len() - 1]);
        line = round;
    }
    let line: Vec<Vec3> = (line.iter())
        .map(|at| reef.to_world(*at).extend(0.0).xzy())
        .collect();
    let mut course = over_ground(height, &line);
    let mut near = 0.0;
    let gates: Vec<f32> = (best[1..best.len() - 1].iter())
        .map(|at| {
            near = course.nearest(reef.to_world(*at), near, 0.0, 600.0).0;
            near
        })
        .collect();
    course.mark_at(gates.into_iter());
    for gate in &mut course.gates {
        gate.radius = REACH;
    }
    Some(course)
}

pub(super) fn run(
    mut commands: Commands,
    time: Res<Time>,
    entry: Res<RaceEntry>,
    mut race: ResMut<Race>,
    mut sunk: Local<f32>,
    mut cars: Query<super::CarPose, With<Car>>,
) {
    if entry.0.kind != RaceKind::Skips {
        return;
    }
    let Ok((mut transform, mut position, mut rotation, mut linear, mut angular)) =
        cars.single_mut()
    else {
        return;
    };
    let under = race.phase == RacePhase::Running && position.y < WATER_LEVEL - SUNK;
    *sunk = if under {
        *sunk + time.delta_secs()
    } else {
        0.0
    };
    if *sunk < DROWNED {
        return;
    }
    *sunk = 0.0;
    let last = (race.next.checked_sub(1)).and_then(|last| race.course.gates.get(last).copied());
    let (at, yaw, speed) = match (last, race.next_gate()) {
        (Some(last), Some(next)) => {
            let way = (next.at - last.at).with_y(0.0).normalize_or(last.forward);
            race.along = last.along;
            (
                last.at + Vec3::Y * OVER,
                (-way.x).atan2(-way.z),
                way * THROWN,
            )
        }
        _ => {
            let pose = race.player_pose();
            race.along = super::course::START_LINE;
            (pose.position + Vec3::Y, pose.yaw, Vec3::ZERO)
        }
    };
    position.0 = at;
    rotation.0 = upright(yaw);
    transform.translation = position.0;
    transform.rotation = rotation.0;
    linear.0 = speed;
    angular.0 = Vec3::ZERO;
    commands.write_message(SoundCue::flat(Sfx::Checkpoint));
}
