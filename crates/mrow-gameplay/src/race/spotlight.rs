//! The race in a helicopter's searchlight (`RaceKind::Spotlight`): nothing
//! else shows the way. The light goes along a road, and each second out
//! of it is taken off what the player has. Others search the land ahead, and the
//! searchlights of warships in the bay the shore. When there is no time left the ships find the car, and
//! shoot until they hit.

use avian3d::prelude::LinearVelocity;
use bevy::prelude::*;
use mrow_core::state::AppState;

use super::{
    Course, Loss, Race, RaceEntry, RaceKind, RaceNote, RacePart, RacePhase, Verdict,
    course::START_LINE,
};
use crate::{
    audio::{Sfx, SoundCue},
    camera::CameraShake,
    car::{Blow, Car, CarHit},
    enemies::EnemyOrders,
    hunters::{Caller, ESCORTS, Search},
    ships::{self, Salvo, Seeks, Trained},
    terrain::{TerrainHeight, WATER_LEVEL},
    weapons::Caliber,
};

/// Seconds in the dark the player has, and the most for each medal.
pub(super) const DARK: f32 = 18.0;
pub(super) const MEDALS: [f32; 3] = [4.0, 10.0, DARK];
/// How far from the light's middle still counts as in it, in metres.
const LIT: f32 = 11.0;
/// Share of the course's speed it goes at, and its limits in m/s.
const PACE: f32 = 0.86;
const SPEEDS: (f32, f32) = (13.0, 32.0);
/// How fast it picks up speed and slows, in m/s².
const EASES: (f32, f32) = (4.0, 5.5);
/// Seconds it takes to get going, once the car has moved off.
const STARTING: f32 = 5.0;
/// With the car this far behind it begins to slow, by at most this much of
/// its speed once it is so many metres further back.
const LOOKS_BACK: f32 = 7.0;
const LINGERS: f32 = 0.6;
const FAR_BACK: f32 = 38.0;
/// With the car this far ahead it goes faster, by at most this much of its
/// speed once it is so many metres further on.
const LOOKS_ON: f32 = 3.0;
const HURRIES: f32 = 0.35;
const FAR_ON: f32 = 14.0;
/// Where roads meet it slows from this far before the middle, and waits this
/// far past it, on the right road, until the car is this near it.
const SLOWS: f32 = 55.0;
const WAITS: f32 = 26.0;
const NEAR: f32 = 14.0;
/// This near it, the dark takes nothing there.
const FORGIVEN: f32 = 45.0;

/// The ships' shells, the seconds between two salvos, and how long it takes
/// it at most to hit.
const SHELL: Caliber = Caliber {
    reach: 7.0,
    impact: 5.0,
    flight: 3.6,
};
const SALVOS: f32 = 1.7;
const PATIENCE: f32 = 13.0;
/// How far off the course it may lie, how deep the water must be, and how far
/// about it.
const OFFSHORE: (f32, f32) = (190.0, 520.0);
const DRAUGHT: f32 = 3.0;
const SEA_ROOM: f32 = 65.0;
/// Where along the course they lie, as a share of it.
const NEARBY: f32 = 0.3;
/// Seconds from one ship's horn to the next: at least, and so many more.
const HORNS: (f32, f32) = (9.0, 5.0);
/// The other helicopters: how far ahead of the light each searches, and how far
/// to the right of the road.
const OTHERS: [(f32, f32); ESCORTS] = [(70.0, 34.0), (105.0, -38.0), (150.0, 46.0), (25.0, -62.0)];
/// How many ships there are at most, and how far apart.
const FLEET: usize = 3;
const BETWEEN: f32 = 190.0;
/// So near the end counts as there when the shells fall.
const THERE: f32 = 15.0;

/// One of the ships, and the look of it that carries the guns.
#[derive(Component)]
pub(super) struct Cruiser(Entity);

/// What the lights and the guns are up to.
#[derive(Default)]
pub(super) struct Hunt {
    /// Seconds since the time ran out, and until the next salvo.
    out: Option<f32>,
    salvo: f32,
    /// Seconds since the car moved off.
    moving: f32,
    /// How fast the light goes.
    speed: f32,
    /// Seconds until a ship is heard again.
    horn: f32,
    others: [Vec3; ESCORTS],
    calls: usize,
}

/// Where the ships lie, bow and stern of each: on the sea nearest the first part
/// of the course, the first nearest.
pub(super) fn berth(height: &TerrainHeight, course: &Course) -> Option<Vec<Vec2>> {
    let sea = |at: Vec2| height.river_base(at) < WATER_LEVEL - DRAUGHT;
    let end = course.gates.last()?.along;
    let off = |at: Vec2| {
        (course.points.iter().step_by(6))
            .map(|point| point.xz().distance(at))
            .fold(f32::INFINITY, f32::min)
    };
    let about = course.at(START_LINE + (end - START_LINE) * NEARBY).xz();
    let mut found: Vec<Vec2> = Vec::new();
    for at in (0..900)
        .map(|index| about + Vec2::from_angle(index as f32 * 2.4) * 30.0 * (index as f32).sqrt())
        .filter(|at| (0..8).all(|side| sea(*at + Vec2::from_angle(side as f32 * 0.785) * SEA_ROOM)))
    {
        if found.len() == FLEET {
            break;
        }
        if found.iter().all(|other| other.distance(at) > BETWEEN)
            && (OFFSHORE.0..OFFSHORE.1).contains(&off(at))
        {
            found.push(at);
        }
    }
    let lies = |at: Vec2| {
        let bow = (about - at).perp().normalize_or(Vec2::X) * 55.0;
        [at + bow, at - bow]
    };
    (!found.is_empty()).then(|| found.into_iter().flat_map(lies).collect())
}

/// How far it is on from the light to the middle of the nearest place where
/// roads meet, less than nothing past it.
fn fork(course: &Course, light: f32) -> f32 {
    (course.forks.iter())
        .map(|fork| fork - light)
        .min_by(|a, b| a.abs().total_cmp(&b.abs()))
        .unwrap_or(f32::INFINITY)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn run(
    mut commands: Commands,
    time: Res<Time>,
    entry: Res<RaceEntry>,
    server: Res<AssetServer>,
    mut race: ResMut<Race>,
    mut search: ResMut<Search>,
    mut orders: ResMut<EnemyOrders>,
    mut shake: ResMut<CameraShake>,
    mut hunt: Local<Hunt>,
    mut hits: MessageReader<CarHit>,
    (mut salvos, mut cues): (MessageWriter<Salvo>, MessageWriter<SoundCue>),
    mut cars: Query<(&Transform, &mut LinearVelocity), With<Car>>,
    cruisers: Query<(&Cruiser, &Transform), Without<Car>>,
) {
    let struck = (hits.read()).any(|hit| hit.from == Blow::Enemy && hit.impact > 2.0);
    if entry.0.kind != RaceKind::Spotlight {
        return;
    }
    let Ok((car, mut velocity)) = cars.single_mut() else {
        return;
    };
    let dt = time.delta_secs();
    if matches!(race.phase, RacePhase::Grid(_)) {
        race.light = START_LINE - 4.0;
        // One is called at a time.
        orders.called = Some(match hunt.calls % (ESCORTS + 1) {
            0 => Caller::Search,
            number => Caller::Escort(number as u8 - 1),
        });
        *hunt = Hunt {
            calls: hunt.calls + 1,
            others: hunt.others,
            ..default()
        };
        if cruisers.is_empty()
            && let Some(berths) = race.course.boat.as_deref()
        {
            for berth in berths.chunks_exact(2) {
                let (bow, stern) = (berth[0], berth[1]);
                let place =
                    Transform::from_translation(((bow + stern) * 0.5).extend(WATER_LEVEL).xzy())
                        .looking_to((bow - stern).extend(0.0).xzy(), Vec3::Y)
                        .with_scale(Vec3::splat(ships::CRUISER));
                let root = commands
                    .spawn((
                        Name::new("Cruiser"),
                        RacePart,
                        DespawnOnExit::<AppState>(AppState::InGame),
                        place,
                        Visibility::default(),
                    ))
                    .id();
                let look = ships::cruiser(&mut commands, &server, root);
                commands.entity(root).insert(Cruiser(look));
            }
        }
    }
    let clock = race.clock;
    let running = race.phase == RacePhase::Running;
    let to_fork = fork(&race.course, race.light);
    let behind = car
        .translation
        .xz()
        .distance(race.course.at(race.light).xz());
    // Nought far from where roads meet, one there.
    let careful = if to_fork > 0.0 {
        1.0 - (to_fork / SLOWS).min(1.0)
    } else {
        1.0 - ((-to_fork - WAITS) / 30.0).clamp(0.0, 1.0)
    };
    let careful = careful * careful * (3.0 - 2.0 * careful);
    if running {
        if hunt.moving > 0.0 || velocity.length() > 2.0 {
            hunt.moving += dt;
        }
        let free = (race.course.speed(race.light) * PACE).clamp(SPEEDS.0, SPEEDS.1);
        let mut speed = free.lerp(free.min(SPEEDS.0), careful) * (hunt.moving / STARTING).min(1.0);
        let waits = (-WAITS - 6.0..=-WAITS).contains(&to_fork) && behind > NEAR;
        if waits && hunt.out.is_none() {
            speed = 0.0;
        }
        // It never quite leaves the car behind.
        let lost = ((behind - LOOKS_BACK) / FAR_BACK).clamp(0.0, 1.0);
        speed *= if race.along > race.light {
            1.0 + HURRIES * ((behind - LOOKS_ON) / FAR_ON).clamp(0.0, 1.0)
        } else {
            1.0 - LINGERS * lost
        };
        hunt.speed += (speed - hunt.speed).clamp(-EASES.1 * dt, EASES.0 * dt);
        race.light += hunt.speed * dt;
    }
    let speed = hunt.speed;
    let forward = race.course.direction(race.light);
    let spot = race.course.at(race.light);
    let hunted = hunt.out.is_some();
    // It goes on to the end even then, so the way there is still shown.
    search.lit = Some((spot, forward * speed));
    for (index, (cruiser, _)) in cruisers.iter().enumerate() {
        let target = if hunted {
            car.translation
        } else {
            // Along the shore, ahead of the light and behind it.
            let on = 90.0 * (clock * 0.23 + index as f32 * 2.1).sin() + 30.0 * index as f32;
            race.course.at((race.light + on).max(0.0))
        };
        commands.entity(cruiser.0).insert(Seeks(target));
    }
    // The others search ahead, to both sides of the road.
    for number in 0..ESCORTS {
        let (on, off) = OTHERS[number];
        let turn = clock * (0.31 + 0.07 * number as f32) + number as f32 * 1.9;
        let along = race.light + on + 12.0 * (turn * 0.8).cos();
        let forward = race.course.direction(along);
        let right = Vec3::new(-forward.z, 0.0, forward.x);
        let wanted = race.course.at(along) + right * (off + 9.0 * turn.sin());
        let before = hunt.others[number];
        let now = if before.distance(wanted) > 400.0 {
            wanted
        } else {
            before.lerp(wanted, 1.0 - (-2.0 * dt).exp())
        };
        let moved = if dt > 0.0 {
            (now - before) / dt
        } else {
            Vec3::ZERO
        };
        hunt.others[number] = now;
        search.others[number] = Some((now, moved.clamp_length_max(40.0)));
    }
    if !running {
        return;
    }
    // The ships are heard before they are seen, by turns with their horn and
    // the groan of their plates.
    hunt.horn -= dt;
    if hunt.horn <= 0.0 && !cruisers.is_empty() {
        hunt.calls += 1;
        hunt.horn = HORNS.0 + HORNS.1 * (clock * 7.7).sin().abs();
        let count = cruisers.iter().len();
        if let Some((_, place)) = cruisers.iter().nth(hunt.calls % count) {
            let at = place.translation + Vec3::Y * 12.0;
            let sfx = if hunted || hunt.calls % 3 != 0 {
                Sfx::ShipHorn
            } else {
                Sfx::Groan
            };
            cues.write(SoundCue::at(sfx, at));
        }
    }
    let end = race.course.gates.last().map_or(0.0, |gate| gate.along);
    race.trains.clear();
    race.trains.push(spot.xz());
    if let Some(out) = &mut hunt.out {
        *out += dt;
        let out = *out;
        race.note = Some(RaceNote::UnderFire);
        // Not nought, which would end the race.
        race.left = Some(f32::EPSILON);
        if race.verdict.is_some() {
            return;
        }
        if race.along >= end - THERE {
            race.verdict = Some(Verdict::Won(DARK + out));
            return;
        }
        if struck || out > PATIENCE || cruisers.is_empty() {
            velocity.0 += Vec3::Y * 8.0 - forward * 3.0;
            shake.add(1.0);
            race.verdict = Some(Verdict::Lost(Loss::Dark));
            return;
        }
        for (cruiser, place) in &cruisers {
            let way = place.rotation.inverse() * (car.translation - place.translation);
            (commands.entity(cruiser.0)).insert(Trained::toward((-way.x).atan2(-way.z)));
        }
        hunt.salvo -= dt;
        if hunt.salvo <= 0.0 {
            hunt.salvo = SALVOS;
            // They take turns.
            hunt.calls += 1;
            let Some((cruiser, _)) = cruisers.iter().nth(hunt.calls % cruisers.iter().len()) else {
                return;
            };
            let lead = velocity.0.with_y(0.0) * SHELL.flight;
            salvos.write(Salvo {
                ship: cruiser.0,
                to: car.translation + lead,
                caliber: SHELL,
                exact: false,
            });
        }
        return;
    }
    let off = car.translation.xz().distance(spot.xz());
    let left = race.left.unwrap_or(DARK);
    if off > LIT {
        let spared = careful > 0.0 && off < FORGIVEN;
        let left = if spared { left } else { left - dt };
        race.left = Some(left.max(f32::EPSILON));
        race.note = Some(RaceNote::InTheDark(off - LIT));
        if left <= 0.0 {
            hunt.out = Some(0.0);
            hunt.horn = 0.0;
        }
    } else {
        race.note = Some(RaceNote::InTheLight);
    }
    if race.light >= end && race.verdict.is_none() {
        race.verdict = Some(Verdict::Won(DARK - race.left.unwrap_or(DARK)));
    }
}
