//! Occasional praise: watches for things done well (big air, long drifts,
//! top speed, distance milestones, ploughing through a forest or a town) and sends a
//! `GameNotice::Praise`, worded for the player's pronouns. A cooldown keeps
//! it occasional. Nothing in the menus mentions praise: the player finds it
//! by playing.

use avian3d::prelude::*;
use bevy::prelude::*;

use crate::{
    GameplaySet,
    car::{AiWheel, Car, CarDamage, CarTelemetry, CarTuning, Wheel},
    notifications::{Feat, GameNotice, PRAISE_LINES},
    settings::{PlayerSettings, Pronouns},
    terrain::{Debris, Fragment, Terrain},
};
use mrow_core::state::AppState;

/// Seconds between praises, except distance milestones.
const COOLDOWN: f32 = 40.0;
/// Seconds airborne that count as big air.
const AIR_TIME: f32 = 1.0;
/// Rear-wheel slide (m/s) and duration (s) that count as a drift.
const DRIFT_SLIP: f32 = 3.5;
const DRIFT_TIME: f32 = 1.8;
/// Share of top speed to hold, and for how long, for a speed praise.
const SPEED_SHARE: f32 = 0.92;
const SPEED_TIME: f32 = 1.0;
/// Metres between distance milestones.
const MILESTONE: f32 = 5_000.0;
/// Props knocked within `PLOUGH_WINDOW` seconds and `PLOUGH_NEAR` metres for a plough praise.
const PLOUGH_COUNT: usize = 4;
const PLOUGH_WINDOW: f32 = 8.0;
const PLOUGH_NEAR: f32 = 12.0;

pub(crate) struct PraisePlugin;

impl Plugin for PraisePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PraiseState>()
            .add_systems(OnEnter(AppState::InGame), reset_praise)
            .add_systems(
                Update,
                watch_feats
                    .in_set(GameplaySet::Simulation)
                    .run_if(in_state(AppState::InGame)),
            );
    }
}

#[derive(Resource, Debug, Default)]
struct PraiseState {
    cooldown: f32,
    airtime: f32,
    drift: f32,
    fast: f32,
    /// Speed praise waits until the car has slowed down again.
    speed_armed: bool,
    /// Last distance milestone reached; `None` until the first frame, so a
    /// loaded save does not praise the distance it already had.
    milestone: Option<u32>,
    knocks: Vec<f32>,
    /// Picks the next wording.
    counter: u32,
}

fn reset_praise(mut state: ResMut<PraiseState>) {
    *state = PraiseState {
        speed_armed: true,
        // A little grace before the first praise.
        cooldown: 15.0,
        ..default()
    };
}

#[allow(clippy::too_many_arguments)]
fn watch_feats(
    time: Res<Time>,
    physics: Res<Time<Physics>>,
    settings: Res<PlayerSettings>,
    telemetry: Res<CarTelemetry>,
    tuning: Res<CarTuning>,
    damage: Res<CarDamage>,
    terrain: Res<Terrain>,
    cars: Query<(&Position, &Rotation), With<Car>>,
    wheels: Query<&Wheel, Without<AiWheel>>,
    knocked: Query<&GlobalTransform, (Added<Debris>, Without<Fragment>)>,
    mut state: ResMut<PraiseState>,
    mut notices: MessageWriter<GameNotice>,
) {
    if physics.is_paused() || damage.wrecked() {
        return;
    }
    let Ok((position, rotation)) = cars.single() else {
        return;
    };
    let dt = time.delta_secs();
    let now = time.elapsed_secs();
    state.cooldown = (state.cooldown - dt).max(0.0);
    let mut feat = None;

    // Big air: long enough off the ground, then landing upright.
    let grounded = telemetry.grounded_wheels;
    let upright = (rotation.0 * Vec3::Y).y > 0.7;
    if grounded == 0 {
        state.airtime += dt;
    } else {
        if grounded >= 3 && upright && state.airtime >= AIR_TIME {
            feat = Some(Feat::Air);
        }
        state.airtime = 0.0;
    }

    // Drift: both rear wheels sliding at speed, praised when it ends.
    let rear_slip: Vec<f32> = wheels
        .iter()
        .filter(|wheel| !wheel.front && wheel.grounded)
        .map(|wheel| wheel.slip)
        .collect();
    let drifting = rear_slip.len() == 2
        && rear_slip.iter().all(|slip| *slip > DRIFT_SLIP)
        && telemetry.speed > 10.0;
    if drifting {
        state.drift += dt;
    } else {
        if state.drift >= DRIFT_TIME && upright {
            feat = feat.or(Some(Feat::Drift));
        }
        state.drift = 0.0;
    }

    // Speed: held near top speed, then re-armed once the car slows.
    if telemetry.speed >= tuning.top_speed * SPEED_SHARE {
        state.fast += dt;
        if state.speed_armed && state.fast >= SPEED_TIME {
            state.speed_armed = false;
            feat = feat.or(Some(Feat::Speed));
        }
    } else {
        state.fast = 0.0;
        if telemetry.speed < tuning.top_speed * 0.6 {
            state.speed_armed = true;
        }
    }

    // Plough: several props knocked in quick succession, by the car: what a
    // tank runs down farther off is not the player's doing.
    let near = |place: &&GlobalTransform| place.translation().distance(position.0) < PLOUGH_NEAR;
    for _ in knocked.iter().filter(near) {
        state.knocks.push(now);
    }
    state.knocks.retain(|at| now - at <= PLOUGH_WINDOW);
    if state.knocks.len() >= PLOUGH_COUNT {
        state.knocks.clear();
        let town = terrain.height.town_near(position.0.xz());
        feat = feat.or(Some(match town {
            Some(_) => Feat::Rampage,
            None => Feat::Plough,
        }));
    }

    // Distance milestones are praised whatever the cooldown.
    let milestone = (telemetry.odometer / MILESTONE) as u32;
    let previous = *state.milestone.get_or_insert(milestone);
    let mut distance = 0;
    if milestone > previous {
        state.milestone = Some(milestone);
        distance = (milestone as f32 * MILESTONE / 1000.0) as u32;
        feat = Some(Feat::Distance);
    } else if state.cooldown > 0.0 {
        return;
    }

    let Some(feat) = feat else {
        return;
    };
    state.cooldown = COOLDOWN;
    state.counter = state.counter.wrapping_add(1);
    // Vary the wording.
    let line = ((state.counter as f32 * 1.618 + now).fract() * f32::from(PRAISE_LINES)) as u8;
    notices.write(GameNotice::Praise {
        feat,
        line: line.min(PRAISE_LINES - 1),
        pronouns: settings.pronouns.unwrap_or(Pronouns::They),
        distance,
    });
}
