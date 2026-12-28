//! The races down from a forecast station that do not go by engine: through
//! the air on wings, touching the ground only so often (`RaceKind::Glide`),
//! and rolling, with nothing but a winch to help (`RaceKind::Coast`).

use avian3d::prelude::LinearVelocity;
use bevy::prelude::*;

use super::{
    Course, Loss, Race, RaceEntry, RaceKind, RaceNote, RacePhase, Verdict,
    course::{drivable_way, over_ground},
    switchback::stations,
};
use crate::{
    audio::{Sfx, SoundCue},
    car::{Car, CarTelemetry, EngineCut},
    terrain::{Terrain, TerrainHeight, WATER_LEVEL, woodiness},
};

/// Stations about the world's start that are tried, the ways down from each,
/// and how far from its fence the course begins.
const STATIONS: usize = 6;
const WAYS: usize = 24;
const OUTSIDE: f32 = 12.0;
/// How many of them are looked at closely for rolling.
const ROLLED: usize = 10;
/// How far down the course goes at least, on wings and on wheels (m).
const DOWN: (f32, f32) = (60.0, 85.0);
/// Slope of its first metres, at least and at most, and of its end.
const AWAY: (f32, f32) = (0.06, 0.5);
const LEVEL: f32 = 0.2;
/// The push at the start, in m/s.
const PUSH: f32 = 9.0;
/// How often the ground may be touched.
pub(super) const TOUCHES: u32 = 3;
/// Seconds in the air, and metres over the ground at the highest, after which
/// coming down counts. Less is hopping from bump to bump, which is free and how
/// the car gets up again. Seconds on the ground without a hop that count as once
/// more, and seconds to take off at the start.
const FLOWN: f32 = 2.2;
const HIGH: f32 = 5.0;
const HOP: f32 = 0.25;
const ROLLS: f32 = 6.0;
const TAKES_OFF: f32 = 12.0;
/// Average speeds (m/s) for gold, silver and bronze, on wings and on wheels.
const WINGS: [f32; 3] = [50.0, 42.0, 33.0];
const WHEELS: [f32; 3] = [29.0, 22.0, 13.5];

pub(super) fn medals(kind: RaceKind, metres: f32) -> [f32; 3] {
    let speeds = if kind == RaceKind::Glide {
        WINGS
    } else {
        WHEELS
    };
    speeds.map(|speed| metres / speed)
}

/// The way down that suits `kind` best.
pub(super) fn course(height: &TerrainHeight, kind: RaceKind, wanted: f32) -> Option<Course> {
    let glides = kind == RaceKind::Glide;
    let least = if glides { DOWN.0 } else { DOWN.1 };
    let ground = |at: Vec2| height.height(at.x, at.y);
    let mut ways: Vec<(f32, Vec2, Vec2)> = Vec::new();
    for (cell, center) in stations(height).into_iter().take(STATIONS) {
        let Some(site) = height.station_in_cell(cell) else {
            continue;
        };
        for way in 0..WAYS {
            let way = Vec2::from_angle(way as f32 / WAYS as f32 * std::f32::consts::TAU);
            let from = center + way * (site.radius() + OUTSIDE);
            let end = from + way * wanted;
            let (top, bottom) = (ground(from), ground(end));
            let slope = (top - ground(from + way * 60.0)) / 60.0;
            let level = [Vec2::X, Vec2::Y]
                .iter()
                .all(|side| (ground(end + side * 10.0) - bottom).abs() < LEVEL * 10.0);
            if top - bottom < least
                || !(AWAY.0..AWAY.1).contains(&slope)
                || bottom < WATER_LEVEL + 2.0
                || !level
                || height.on_site(end, 25.0)
            {
                continue;
            }
            // How far the land rises over the straight line down.
            let over = (1..20)
                .map(|step| {
                    let share = step as f32 / 20.0;
                    ground(from.lerp(end, share)) - top.lerp(bottom, share)
                })
                .fold(0.0, f32::max);
            ways.push((top - bottom - over * 1.5, from, end));
        }
    }
    ways.sort_by(|a, b| b.0.total_cmp(&a.0));
    if glides {
        let (_, from, end) = ways.first()?;
        let line = [*from, *end].map(|at| at.extend(0.0).xzy());
        return Some(over_ground(height, &line));
    }
    // Of the deepest ones, that with the fewest trees to run into.
    let rolls = ways.into_iter().take(ROLLED).filter_map(|(_, from, end)| {
        let way = drivable_way(height, from, end)?;
        let line: Vec<Vec3> = way.iter().map(|at| at.extend(0.0).xzy()).collect();
        let course = over_ground(height, &line);
        let trees: f32 = way.iter().map(|at| woodiness(height, *at)).sum();
        let trees = trees / way.len().max(1) as f32;
        (course.length() < wanted * 1.6).then_some((trees, course))
    });
    let best = rolls.min_by(|a, b| a.0.total_cmp(&b.0));
    best.map(|(_, course)| course)
}

/// What the car has done since the start.
#[derive(Default)]
pub(super) struct Flight {
    pushed: bool,
    off: bool,
    up: f32,
    high: f32,
    down: f32,
    touches: u32,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn run(
    mut commands: Commands,
    time: Res<Time>,
    entry: Res<RaceEntry>,
    telemetry: Res<CarTelemetry>,
    terrain: Res<Terrain>,
    mut race: ResMut<Race>,
    mut cut: ResMut<EngineCut>,
    mut flight: Local<Flight>,
    mut cars: Query<(&Transform, &mut LinearVelocity), With<Car>>,
) {
    let kind = entry.0.kind;
    if !matches!(kind, RaceKind::Glide | RaceKind::Coast) {
        return;
    }
    cut.set_if_neq(EngineCut(kind == RaceKind::Coast));
    if race.phase != RacePhase::Running {
        if race.waiting() {
            *flight = default();
        }
        return;
    }
    let Ok((car, mut velocity)) = cars.single_mut() else {
        return;
    };
    if !std::mem::replace(&mut flight.pushed, true) {
        velocity.0 += car.forward() * PUSH;
    }
    if kind == RaceKind::Coast {
        return;
    }
    let dt = time.delta_secs();
    let mut touched = false;
    if telemetry.grounded_wheels == 0 {
        flight.up += dt;
        let at = car.translation;
        let ground = terrain.height.height(at.x, at.z).max(WATER_LEVEL);
        flight.high = flight.high.max(at.y - ground);
        if flight.up > FLOWN && flight.high > HIGH {
            flight.off = true;
        }
        if flight.up > HOP {
            flight.down = 0.0;
        }
    } else {
        touched = flight.up > FLOWN && flight.high > HIGH;
        (flight.up, flight.high) = (0.0, 0.0);
        flight.down += dt;
        let longest = if flight.off { ROLLS } else { TAKES_OFF };
        if flight.down > longest {
            flight.off = true;
            flight.down = 0.0;
            touched = true;
        }
    }
    if touched {
        flight.touches += 1;
        commands.write_message(SoundCue::flat(Sfx::Countdown));
    }
    race.note = Some(RaceNote::Landings(TOUCHES.saturating_sub(flight.touches)));
    if flight.touches > TOUCHES && race.verdict.is_none() {
        race.verdict = Some(Verdict::Lost(Loss::Landed));
    }
}
