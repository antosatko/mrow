//! The race along the sea road of the Spires against a gunboat on the water
//! below (`RaceKind::Signal`). In the fog it is only its lamps, its engine, its
//! guns and its horn, which it sounds more often the nearer it is to the
//! finish. Other lights on the water could be it, but make no sound.

use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap},
    sync::Arc,
};

use bevy::prelude::*;
use mrow_core::state::AppState;

use super::{Course, Race, RaceEntry, RaceKind, RaceNote, RacePart, RacePhase, course::START_LINE};
use crate::{
    audio::{Sfx, SoundCue},
    ships::{self, Decoy},
    terrain::{Terrain, TerrainHeight, WATER_LEVEL},
};

/// How long it takes, as a multiple of a clean drive's time, and the shares
/// of that the medals allow.
const PATIENT: f32 = 1.22;
const MEDALS: [f32; 3] = [0.84, 0.92, 1.0];
/// Cells of the search for its way, in metres; the water it needs, and how
/// far off the road and out it may go for it.
const CELL: f32 = 12.0;
const DRAUGHT: f32 = 2.2;
const WIDE: f32 = 260.0;
/// Seconds it takes to get under way, and between two blasts of its horn at
/// the start and the finish.
const STARTING: f32 = 7.0;
const HORN: (f32, f32) = (8.0, 2.5);
/// How loud that is, of a horn's usual.
const LOUD: f32 = 2.2;
/// How many other lights there are, how far off its way (m), and how high.
const DECOYS: usize = 9;
const OFF: (f32, f32) = (45.0, 130.0);
const MAST: f32 = 4.5;
/// How far its bow lifts, in radians.
const LIFTS: f32 = 0.05;

#[derive(Component)]
pub(super) struct Gunboat {
    /// Seconds until it sounds its horn.
    horn: f32,
}

pub(super) fn times(par: f32) -> (f32, [f32; 3]) {
    (par * PATIENT, MEDALS.map(|share| par * PATIENT * share))
}

/// The sea road nearest the world's start, and the boat's way beside it.
pub(super) fn course(height: &TerrainHeight) -> Option<Course> {
    const RINGS: i32 = 3;
    let crossing = (-RINGS..RINGS)
        .flat_map(|x| (-RINGS..RINGS).map(move |z| IVec2::new(x, z)))
        .filter_map(|cell| height.biomes.crossing_in_cell(cell))
        .min_by(|a, b| a.center().length().total_cmp(&b.center().length()))?;
    let way: Vec<Vec3> = (crossing.road().into_iter())
        .map(|spot| spot.at.extend(spot.y).xzy())
        .collect();
    let mut course = Course::by_road(&way)?;
    let open = |at: Vec2| {
        height.height(at.x, at.y) < WATER_LEVEL - DRAUGHT && crossing.rock_top(at).is_none()
    };
    let water = |along: f32| {
        let at = course.at(along).xz();
        (0..400)
            .map(|index| at + Vec2::from_angle(index as f32 * 2.4) * 6.0 * (index as f32).sqrt())
            .find(|spot| open(*spot))
    };
    let finish = course.gates.last()?.along;
    // The road begins and ends inland: from the first water to the last.
    let steps = || (0..30).map(|step| step as f32 * 20.0);
    let from = steps().find_map(|on| water(START_LINE + on))?;
    let to = steps().find_map(|back| water(finish - back))?;
    let near = |at: Vec2| {
        let mut points = course.points.iter().step_by(8);
        points.any(|point| point.xz().distance(at) < WIDE)
    };
    course.boat = Some(Arc::new(sail(from, to, |at| open(at) && near(at))?));
    Some(course)
}

/// The shortest way over cells that are `open`, its corners cut.
fn sail(from: Vec2, to: Vec2, open: impl Fn(Vec2) -> bool) -> Option<Vec<Vec2>> {
    let cell = |at: Vec2| (at / CELL).round().as_ivec2();
    let place = |cell: IVec2| cell.as_vec2() * CELL;
    let (start, end) = (cell(from), cell(to));
    let guess = |at: IVec2| (at - end).as_vec2().length();
    let mut known: HashMap<IVec2, bool> = HashMap::new();
    let mut best: HashMap<IVec2, (f32, IVec2)> = HashMap::from([(start, (0.0, start))]);
    let mut queue = BinaryHeap::from([(Reverse((guess(start) * 16.0) as u32), start.x, start.y)]);
    while let Some((_, x, y)) = queue.pop() {
        let here = IVec2::new(x, y);
        if here == end {
            break;
        }
        let (cost, _) = best[&here];
        for dx in -1..=1 {
            for dy in -1..=1 {
                let next = here + IVec2::new(dx, dy);
                if next == here
                    || (next != end && !*known.entry(next).or_insert_with(|| open(place(next))))
                {
                    continue;
                }
                let total = cost + IVec2::new(dx, dy).as_vec2().length();
                if best.get(&next).is_none_or(|(old, _)| total < *old) {
                    best.insert(next, (total, here));
                    let rank = ((total + guess(next)) * 16.0) as u32;
                    queue.push((Reverse(rank), next.x, next.y));
                }
            }
        }
    }
    best.get(&end)?;
    let mut way = vec![to];
    let mut here = end;
    while here != start {
        here = best[&here].1;
        way.push(place(here));
    }
    way.reverse();
    for _ in 0..3 {
        let inner = way.windows(3).map(|w| (w[0] + w[1] * 2.0 + w[2]) / 4.0);
        way = std::iter::once(way[0])
            .chain(inner.collect::<Vec<_>>())
            .chain(way.last().copied())
            .collect();
    }
    Some(way)
}

/// The place `share` of the way along `way`, and which way it leads there.
fn along(way: &[Vec2], share: f32) -> (Vec2, Vec2) {
    let long: f32 = way.windows(2).map(|w| w[0].distance(w[1])).sum();
    let mut left = long * share.clamp(0.0, 1.0);
    for pair in way.windows(2) {
        let run = pair[0].distance(pair[1]);
        if left <= run && run > 0.0 {
            return (pair[0].lerp(pair[1], left / run), (pair[1] - pair[0]) / run);
        }
        left -= run;
    }
    (way.last().copied().unwrap_or_default(), Vec2::X)
}

/// Sails it.
pub(super) fn run(
    mut commands: Commands,
    time: Res<Time>,
    entry: Res<RaceEntry>,
    server: Res<AssetServer>,
    terrain: Res<Terrain>,
    mut race: ResMut<Race>,
    mut boats: Query<(&mut Gunboat, &mut Transform)>,
) {
    if entry.0.kind != RaceKind::Signal {
        return;
    }
    let Some(way) = race.course.boat.clone() else {
        return;
    };
    let takes = race.targets.map_or(90.0, |targets| targets[2]);
    let clock = race.clock.min(takes);
    // Up to an even speed at first.
    let gone = if clock < STARTING {
        clock * clock / (2.0 * STARTING)
    } else {
        clock - STARTING * 0.5
    };
    let share = gone / (takes - STARTING * 0.5);
    let (at, _) = along(&way, share);
    let (ahead, _) = along(&way, share + 0.012);
    let (_, last) = along(&way, share);
    let bow = (ahead - at).normalize_or(last);
    let Ok((mut boat, mut place)) = boats.single_mut() else {
        let root = commands
            .spawn((
                Name::new("Racing gunboat"),
                Gunboat { horn: 1.0 },
                RacePart,
                DespawnOnExit::<AppState>(AppState::InGame),
                Transform::from_translation(at.extend(WATER_LEVEL).xzy()),
                Visibility::default(),
            ))
            .id();
        ships::man(&mut commands, &server, root);
        for number in 0..DECOYS {
            let (at, way) = along(&way, (number as f32 + 0.8) / DECOYS as f32);
            // The first place on open water, to one side or the other.
            let spot = (0..12).find_map(|index| {
                let side = if (number + index) % 2 == 0 { 1.0 } else { -1.0 };
                let off = OFF
                    .0
                    .lerp(OFF.1, ((number * 5 + index * 3) % 12) as f32 / 11.0);
                let spot = at + way.perp() * side * off;
                (terrain.height.height(spot.x, spot.y) < WATER_LEVEL - 1.0).then_some(spot)
            });
            let Some(spot) = spot else {
                continue;
            };
            commands.spawn((
                Name::new("Decoy light"),
                Decoy(number as f32 * 2.1),
                RacePart,
                DespawnOnExit::<AppState>(AppState::InGame),
                Transform::from_translation(spot.extend(WATER_LEVEL + MAST).xzy()),
                Visibility::default(),
            ));
        }
        return;
    };
    let dt = time.delta_secs();
    let faced = Transform::from_translation(at.extend(WATER_LEVEL).xzy())
        .looking_to(bow.extend(0.0).xzy(), Vec3::Y);
    let lift = LIFTS * (clock / STARTING).min(1.0);
    place.translation = faced.translation;
    let wanted = faced.rotation * Quat::from_rotation_x(lift);
    place.rotation = place.rotation.slerp(wanted, (2.5 * dt).min(1.0));
    if race.phase != RacePhase::Running {
        return;
    }
    boat.horn -= dt;
    if boat.horn <= 0.0 {
        boat.horn = HORN.0 + (HORN.1 - HORN.0) * share;
        let funnel = place.translation + Vec3::Y * 4.0;
        commands.write_message(SoundCue::at(Sfx::ShipHorn, funnel).gain(LOUD));
    }
    let finish = race.course.gates.last().map_or(0.0, |gate| gate.along);
    let own = (race.along - START_LINE) / (finish - START_LINE).max(1.0);
    let gap = (share - own) * (finish - START_LINE);
    race.note = Some(if gap > 0.0 {
        RaceNote::BoatAhead(gap)
    } else {
        RaceNote::BoatBehind(-gap)
    });
}
