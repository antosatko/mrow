//! The race along the sea road of the Spires through a naval battle
//! (`RaceKind::Signal`): warships lie on both sides of it and shell each other
//! across it in the fog, more often than not into the rocks, and drop volleys on
//! the road. Red rings show where
//! shells will land (`weapons/naval.rs`); `race/shelled.rs` has what they do.

use std::sync::Arc;

use avian3d::prelude::LinearVelocity;
use bevy::prelude::*;
use mrow_core::state::AppState;

use super::{Course, Race, RaceEntry, RaceKind, RacePart, RacePhase, course::START_LINE};
use crate::{
    car::Car,
    ships::{self, Salvo, Seeks, Trained},
    terrain::{Terrain, TerrainHeight, WATER_LEVEL},
    weapons::{Caliber, ShotRng},
};

/// How far apart the ships of one side lie along the road, how far off it (m),
/// the water they need and how far about them, and their size.
const APART: f32 = 230.0;
const OFF: (f32, f32) = (75.0, 230.0);
const DRAUGHT: f32 = 2.2;
const SEA_ROOM: f32 = 30.0;
const SCALE: f32 = 1.35;
/// Shells at the road: each covers half of it.
const SHELL: Caliber = Caliber {
    reach: 3.7,
    impact: 5.0,
    flight: 2.5,
};
/// Those the ships throw at each other.
const BROADSIDE: Caliber = Caliber {
    reach: 6.0,
    impact: 5.0,
    flight: 3.2,
};
/// Seconds of peace at the start, and those between two volleys at the road:
/// at least, and at most so many more, at the start and the finish.
const PEACE: f32 = 4.0;
const VOLLEYS: [(f32, f32); 2] = [(3.4, 2.2), (2.1, 1.6)];
/// A volley is up to three shells, one ship each, on alternate sides of the
/// road: how far to the side of its middle, how far apart along it, and how far
/// before and past where the car will be the first may fall.
const LANE: f32 = 2.7;
const THEN: f32 = 21.0;
const ABOUT: (f32, f32) = (-8.0, 34.0);
/// Between two broadsides of ship at ship, in seconds: the share that follow
/// at once, and else at least and at most so many more; and how far they miss.
const AT_ONCE: (f32, f32) = (0.4, 0.3);
const DUELS: (f32, f32) = (1.0, 2.8);
const MISSES: f32 = 32.0;
/// The share that goes wide and into the rocks and the shore: so far ahead of
/// the car, and so far off the road.
const WIDE: f32 = 0.6;
const SCENERY: ((f32, f32), (f32, f32)) = ((25.0, 170.0), (15.0, 75.0));
/// Ships farther than this from the car do not fire at the road.
const RANGE: f32 = 520.0;

/// A ship of the battle: its look, which carries the guns, and its side of the
/// road, -1 or 1.
#[derive(Component)]
pub(super) struct Warship {
    look: Entity,
    side: f32,
}

/// Seconds until the next volley at the road and broadside at another ship.
#[derive(Default)]
pub(super) struct Battle {
    road: f32,
    duel: f32,
}

/// The sea road nearest the world's start, and the bow and stern of each ship
/// beside it.
pub(super) fn course(height: &TerrainHeight) -> Option<Course> {
    const RINGS: i32 = 3;
    let crossing = (-RINGS..RINGS)
        .flat_map(|x| (-RINGS..RINGS).map(move |z| IVec2::new(x, z)))
        .filter_map(|cell| height.biomes.crossing_in_cell(cell))
        .min_by(|a, b| a.center().length().total_cmp(&b.center().length()))?;
    // At either end the land is higher than the road is laid out.
    let on_land = |at: Vec3| at.with_y(at.y.max(height.height(at.x, at.z)));
    let way: Vec<Vec3> = (crossing.road().into_iter())
        .map(|spot| on_land(spot.at.extend(spot.y).xzy()))
        .collect();
    let mut course = Course::by_road(&way)?;
    for point in &mut course.points {
        *point = on_land(*point);
    }
    let open = |at: Vec2| {
        height.height(at.x, at.y) < WATER_LEVEL - DRAUGHT && crossing.rock_top(at).is_none()
    };
    let off = |at: Vec2| {
        (course.points.iter().step_by(4))
            .map(|point| point.xz().distance(at))
            .fold(f32::INFINITY, f32::min)
    };
    let finish = course.gates.last()?.along;
    let count = ((finish - START_LINE) / APART) as usize;
    let mut ships = Vec::new();
    for index in 0..count * 2 {
        let side = if index % 2 == 0 { 1.0 } else { -1.0 };
        let along = START_LINE + APART * (0.7 + 0.5 * index as f32);
        let way = course.direction(along).xz();
        let clear = |at: Vec2| {
            (-1..=1).all(|on| {
                let middle = at + way * on as f32 * SEA_ROOM;
                (0..6).all(|turn| open(middle + Vec2::from_angle(turn as f32 * 1.047) * 13.0))
            }) && off(at) > OFF.0 * 0.8
        };
        // The nearest place that far out with room for it.
        let found = (0..60).find_map(|step| {
            let out = OFF.0 + (OFF.1 - OFF.0) * (step / 5) as f32 / 11.0;
            let on = ((step % 5) as f32 - 2.0) * 24.0;
            let at = course.at(along + on).xz() + way.perp() * side * out;
            clear(at).then_some(at)
        });
        if let Some(at) = found {
            ships.extend([at + way * 32.0, at - way * 32.0]);
        }
    }
    course.boat = Some(Arc::new(ships));
    Some(course)
}

/// Fights it.
#[allow(clippy::too_many_arguments)]
pub(super) fn run(
    mut commands: Commands,
    time: Res<Time>,
    entry: Res<RaceEntry>,
    (server, terrain): (Res<AssetServer>, Res<Terrain>),
    race: Res<Race>,
    mut battle: Local<Battle>,
    mut rng: ResMut<ShotRng>,
    mut salvos: MessageWriter<Salvo>,
    cars: Query<(&Transform, &LinearVelocity), With<Car>>,
    ships: Query<(&Warship, &Transform), Without<Car>>,
) {
    if entry.0.kind != RaceKind::Signal {
        return;
    }
    let (Some(berths), Ok((car, velocity))) = (race.course.boat.clone(), cars.single()) else {
        return;
    };
    if ships.is_empty() {
        for berth in berths.chunks_exact(2) {
            let (at, bow) = ((berth[0] + berth[1]) * 0.5, berth[0] - berth[1]);
            let (along, _) = race.course.nearest(at, 0.0, 0.0, f32::MAX);
            let out = at - race.course.at(along).xz();
            let side = out.dot(race.course.direction(along).xz().perp()).signum();
            let place = Transform::from_translation(at.extend(WATER_LEVEL).xzy())
                .looking_to(bow.extend(0.0).xzy(), Vec3::Y)
                .with_scale(Vec3::splat(SCALE));
            let root = commands
                .spawn((
                    Name::new("Warship"),
                    RacePart,
                    DespawnOnExit::<AppState>(AppState::InGame),
                    place,
                    Visibility::default(),
                ))
                .id();
            let look = ships::cruiser(&mut commands, &server, root);
            commands.entity(root).insert(Warship { look, side });
        }
        return;
    }
    let here = car.translation;
    // Guns and lights go to the nearest on the other side, never to the car:
    // the beams would blind the player.
    let foe = |side: f32, at: Vec3| {
        (ships.iter())
            .filter(|(other, _)| other.side != side)
            .map(|(_, place)| place.translation)
            .min_by(|a, b| a.distance(at).total_cmp(&b.distance(at)))
    };
    for (ship, place) in &ships {
        let at = place.translation;
        let Some(target) = foe(ship.side, at) else {
            continue;
        };
        let way = place.rotation.inverse() * (target - at);
        commands
            .entity(ship.look)
            .insert((Trained::toward((-way.x).atan2(-way.z)), Seeks(target)));
    }
    if race.phase != RacePhase::Running {
        *battle = Battle::default();
        return;
    }
    let mut guns: Vec<_> = (ships.iter())
        .map(|(ship, place)| (place.translation.distance(here), ship, place.translation))
        .filter(|(away, ..)| *away < RANGE)
        .collect();
    guns.sort_by(|a, b| a.0.total_cmp(&b.0));
    if guns.is_empty() {
        return;
    }
    let right = |along: f32| {
        let forward = race.course.direction(along);
        Vec3::new(-forward.z, 0.0, forward.x)
    };
    let dt = time.delta_secs();
    battle.duel -= dt;
    battle.road -= dt;
    if battle.duel <= 0.0 {
        battle.duel = if rng.next() < AT_ONCE.0 {
            AT_ONCE.1
        } else {
            DUELS.0 + DUELS.1 * rng.next()
        };
        let (_, ship, at) = guns[(rng.next() * guns.len() as f32) as usize % guns.len()];
        let to = if rng.next() < WIDE {
            // The rocks for choice, else the shore, else the water.
            let spots: Vec<Vec3> = (0..12)
                .map(|_| {
                    let ((near, far), (least, most)) = SCENERY;
                    let along = race.along + near.lerp(far, rng.next());
                    let side = if rng.next() < 0.5 { 1.0 } else { -1.0 };
                    let off = least.lerp(most, rng.next()) * side;
                    let spot = race.course.at(along) + right(along) * off;
                    let rock = (terrain.height.biomes)
                        .crossings(spot.xz(), spot.xz(), 200.0)
                        .iter()
                        .find_map(|(_, crossing)| crossing.rock_top(spot.xz()));
                    spot.with_y(rock.unwrap_or_else(|| terrain.height.height(spot.x, spot.z)))
                })
                .collect();
            spots.into_iter().max_by(|a, b| a.y.total_cmp(&b.y))
        } else {
            foe(ship.side, at).map(|at| at + (rng.jitter() * MISSES).with_y(0.0))
        };
        if let Some(to) = to {
            salvos.write(Salvo {
                ship: ship.look,
                to,
                caliber: BROADSIDE,
                exact: false,
            });
        }
    }
    if battle.road > 0.0 || race.clock < PEACE {
        return;
    }
    let finish = race.course.gates.last().map_or(0.0, |gate| gate.along);
    let share = (race.along - START_LINE) / (finish - START_LINE).max(1.0);
    let [first, last] = VOLLEYS;
    let share = share.clamp(0.0, 1.0);
    battle.road = first.0.lerp(last.0, share) + first.1.lerp(last.1, share) * rng.next();
    // At the road about where the car will be, not at the car.
    let speed = velocity.0.dot(race.course.direction(race.along)).max(8.0);
    let on = race.along + speed * SHELL.flight + ABOUT.0.lerp(ABOUT.1, rng.next());
    let mut side = if rng.next() < 0.5 { 1.0 } else { -1.0 };
    for (index, (_, ship, _)) in guns.iter().take(3).enumerate() {
        let along = on + THEN * index as f32;
        salvos.write(Salvo {
            ship: ship.look,
            to: race.course.at(along) + right(along) * LANE * side,
            caliber: SHELL,
            exact: true,
        });
        side = -side;
    }
}
