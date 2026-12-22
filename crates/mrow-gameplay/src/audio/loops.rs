//! Looping sounds that follow the driving: the player's engine (recorded
//! layers crossfaded by the RPM of a simulated gearbox, louder under
//! throttle), tyre squeal from wheel slip,
//! wind with speed, rain, and the railgun's charge hum; and each enemy car's
//! and train's engine, heard from where it is. Loops pause while physics is paused.

use avian3d::prelude::*;
use bevy::{
    audio::{AudioSink, AudioSinkPlayback, Volume},
    prelude::*,
};
use mrow_core::state::AppState;

use super::{Sfx, SoundBank, master};
use crate::{
    car::{AiCar, Car, CarControls, CarTelemetry, CarTuning, Wheel},
    railways::Carriage,
    settings::PlayerSettings,
    weapons::{GaugeKind, GunGauge},
    weather::Weather,
};

/// Top of each gear as a share of top speed.
const GEARS: [f32; 5] = [0.16, 0.32, 0.5, 0.72, 1.0];
/// How fast pitch and volume follow their targets, per second.
const RESPONSE: f32 = 9.0;
/// Pitch (Hz) each engine layer was recorded at, in `engine-<n>.ogg` order:
/// idle, then low, mid and high revs (`tools/make_sounds.py`). The idle
/// recording's value is where it sounds right, not a measurement.
pub(super) const ENGINE_LAYERS: [f32; 4] = [110.0, 160.2, 230.0, 364.7];
/// Engine pitch (Hz) at idle and at the redline.
const IDLE_HZ: f32 = 110.0;
const REDLINE_HZ: f32 = 470.0;

/// One of the player car's loops.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(super) enum CarLoop {
    /// One recorded layer of the engine, by index into `ENGINE_LAYERS`.
    Engine(usize),
    Skid,
    Wind,
    Charge,
    Rain,
}

impl CarLoop {
    const fn sfx(self) -> Sfx {
        match self {
            Self::Engine(_) => Sfx::Engine,
            Self::Skid => Sfx::Skid,
            Self::Wind => Sfx::Wind,
            Self::Charge => Sfx::RailCharge,
            Self::Rain => Sfx::Rain,
        }
    }
}

/// An enemy car's engine loop, a child of the car.
#[derive(Component)]
pub(super) struct EnemyEngine;

/// A train's diesel, a child of its engine: the idling car engine, slowed
/// down, and how much faster it runs at speed.
#[derive(Component)]
pub(super) struct Diesel;
const DIESEL: (f32, f32) = (0.5, 0.22);

/// A loop's smoothed pitch and volume.
#[derive(Component, Default)]
pub(super) struct LoopLevel {
    speed: f32,
    volume: f32,
}

impl LoopLevel {
    fn approach(&mut self, speed: f32, volume: f32, dt: f32) {
        let k = 1.0 - (-RESPONSE * dt).exp();
        self.speed += (speed - self.speed) * k;
        self.volume += (volume - self.volume) * k;
    }
}

fn first(bank: &SoundBank, sfx: Sfx) -> Option<Handle<AudioSource>> {
    bank.variants(sfx).first().cloned()
}

pub(super) fn start_car_loops(
    mut commands: Commands,
    cars: Query<(), Added<Car>>,
    bank: Option<Res<SoundBank>>,
) {
    let (Some(bank), false) = (bank, cars.is_empty()) else {
        return;
    };
    let layers = bank.variants(Sfx::Engine).iter().cloned().enumerate();
    let layers = layers.map(|(index, handle)| (CarLoop::Engine(index), Some(handle)));
    let others = [CarLoop::Skid, CarLoop::Wind, CarLoop::Charge, CarLoop::Rain]
        .map(|kind| (kind, first(&bank, kind.sfx())));
    for (kind, handle) in layers.chain(others) {
        if let Some(handle) = handle {
            commands.spawn((
                AudioPlayer::new(handle),
                PlaybackSettings::LOOP.with_volume(Volume::Linear(0.0)),
                kind,
                LoopLevel {
                    speed: 1.0,
                    volume: 0.0,
                },
                DespawnOnExit(AppState::InGame),
            ));
        }
    }
}

pub(super) fn start_enemy_engines(
    mut commands: Commands,
    cars: Query<Entity, Added<AiCar>>,
    bank: Option<Res<SoundBank>>,
) {
    // Enemies use the mid layer alone, pitched to their revs.
    let Some(handle) = bank.and_then(|bank| bank.variants(Sfx::Engine).get(ENEMY_LAYER).cloned())
    else {
        return;
    };
    for car in &cars {
        commands.spawn((
            AudioPlayer::new(handle.clone()),
            PlaybackSettings::LOOP
                .with_volume(Volume::Linear(0.0))
                .with_spatial(true),
            Transform::IDENTITY,
            EnemyEngine,
            LoopLevel {
                speed: 1.0,
                volume: 0.0,
            },
            ChildOf(car),
        ));
    }
}

pub(super) fn start_diesels(
    mut commands: Commands,
    carriages: Query<(Entity, &Carriage), Added<Carriage>>,
    bank: Option<Res<SoundBank>>,
) {
    let Some(handle) = bank.and_then(|bank| first(&bank, Sfx::Engine)) else {
        return;
    };
    for (entity, _) in carriages.iter().filter(|(_, carriage)| carriage.engine) {
        commands.spawn((
            AudioPlayer::new(handle.clone()),
            PlaybackSettings::LOOP
                .with_volume(Volume::Linear(0.0))
                .with_spatial(true),
            Transform::from_xyz(0.0, 2.0, 0.0),
            Diesel,
            LoopLevel {
                speed: DIESEL.0,
                volume: 0.0,
            },
            ChildOf(entity),
        ));
    }
}

pub(super) fn drive_diesels(
    time: Res<Time>,
    physics: Res<Time<Physics>>,
    settings: Res<PlayerSettings>,
    engines: Query<&LinearVelocity, With<Carriage>>,
    mut loops: Query<(&ChildOf, &mut LoopLevel, &mut AudioSink), With<Diesel>>,
) {
    let master = master(&settings);
    for (parent, mut level, mut sink) in &mut loops {
        let speed = engines.get(parent.parent()).map_or(0.0, |v| v.length());
        let share = (speed / 30.0).min(1.0);
        level.approach(
            DIESEL.0 + DIESEL.1 * share,
            1.0 + 0.8 * share,
            time.delta_secs(),
        );
        apply(&mut sink, &level, master, physics.is_paused());
    }
}

/// Engine pitch from 0 (idle) to 1 (redline) at `share` of top speed in a
/// simple five-speed box: each gear sweeps up and the next drops back.
fn engine_rev(share: f32) -> f32 {
    let mut low = 0.0;
    for (gear, &high) in GEARS.iter().enumerate() {
        if share <= high || gear == GEARS.len() - 1 {
            let within = ((share - low) / (high - low)).clamp(0.0, 1.0);
            // Low gears rev from near idle; high gears stay up in the band.
            let floor = 0.12 * gear as f32;
            return floor + (1.0 - floor) * within;
        }
        low = high;
    }
    1.0
}

/// The layer enemy engines play.
const ENEMY_LAYER: usize = 2;

/// Engine pitch (Hz) at a rev of 0 (idle) to 1 (redline).
fn engine_hz(rev: f32) -> f32 {
    IDLE_HZ * (REDLINE_HZ / IDLE_HZ).powf(rev.clamp(0.0, 1.0))
}

/// A layer's share of the engine at pitch `hz`: equal-power crossfades
/// between neighbouring layers, on a log scale of pitch.
fn layer_weight(layer: usize, hz: f32) -> f32 {
    let at = |i: usize| ENGINE_LAYERS[i].ln();
    let x = hz.ln();
    let last = ENGINE_LAYERS.len() - 1;
    let side = |from: usize, to: usize| {
        let t = ((x - at(from)) / (at(to) - at(from))).clamp(0.0, 1.0);
        (t * std::f32::consts::FRAC_PI_2).cos()
    };
    let below = if layer == 0 || x >= at(layer) {
        1.0
    } else {
        side(layer, layer - 1)
    };
    let above = if layer == last || x <= at(layer) {
        1.0
    } else {
        side(layer, layer + 1)
    };
    below * above
}

/// Applies a loop's level to its sink, pausing it with physics.
fn apply(sink: &mut AudioSink, level: &LoopLevel, master: f32, paused: bool) {
    if paused {
        if !sink.is_paused() {
            sink.pause();
        }
        return;
    }
    if sink.is_paused() {
        sink.play();
    }
    sink.set_speed(level.speed);
    sink.set_volume(Volume::Linear(level.volume * master));
}

#[allow(clippy::too_many_arguments)]
pub(super) fn drive_car_loops(
    time: Res<Time>,
    physics: Res<Time<Physics>>,
    telemetry: Res<CarTelemetry>,
    controls: Res<CarControls>,
    tuning: Res<CarTuning>,
    gauge: Res<GunGauge>,
    settings: Res<PlayerSettings>,
    weather: Res<Weather>,
    cars: Query<(), With<Car>>,
    wheels: Query<(&Wheel, &ChildOf)>,
    mut loops: Query<(&CarLoop, &mut LoopLevel, &mut AudioSink)>,
) {
    let dt = time.delta_secs();
    let paused = physics.is_paused();
    let master = master(&settings);
    let share = (telemetry.speed.abs() / tuning.top_speed).clamp(0.0, 1.2);
    let throttle = controls.throttle.abs();
    let airborne = telemetry.grounded_wheels == 0;
    let slip = wheels
        .iter()
        .filter(|(wheel, parent)| wheel.grounded && cars.contains(parent.parent()))
        .map(|(wheel, _)| wheel)
        .map(|wheel| wheel.slip)
        .fold(0.0, f32::max);
    let charge = gauge
        .0
        .iter()
        .filter(|gauge| gauge.kind == GaugeKind::Charge)
        .map(|gauge| gauge.fill)
        .fold(0.0, f32::max);

    for (kind, mut level, mut sink) in &mut loops {
        let (speed, volume) = match kind {
            CarLoop::Engine(layer) => {
                // Off the ground the engine revs free.
                let free = if airborne { throttle } else { 0.0 };
                let rev = engine_rev(share).max(free * 0.9).max(throttle * 0.2);
                let hz = engine_hz(rev);
                let Some(&pitch) = ENGINE_LAYERS.get(*layer) else {
                    continue;
                };
                (
                    (hz / pitch).clamp(0.5, 2.5),
                    layer_weight(*layer, hz) * (0.4 + 0.4 * throttle),
                )
            }
            CarLoop::Skid => {
                let loud = ((slip - 2.5) / 6.0).clamp(0.0, 1.0);
                (0.9 + 0.2 * share.min(1.0), 0.55 * loud)
            }
            CarLoop::Wind => (0.8 + 0.5 * share, 0.5 * share * share),
            CarLoop::Rain => (1.0, 0.6 * weather.look().rain),
            CarLoop::Charge => (0.7 + 1.3 * charge, if charge > 0.0 { 0.45 } else { 0.0 }),
        };
        level.approach(speed, volume, dt);
        apply(&mut sink, &level, master, paused);
    }
}

pub(super) fn drive_enemy_engines(
    mut commands: Commands,
    time: Res<Time>,
    physics: Res<Time<Physics>>,
    tuning: Res<CarTuning>,
    settings: Res<PlayerSettings>,
    cars: Query<(&LinearVelocity, &AiCar)>,
    mut loops: Query<(Entity, &ChildOf, &mut LoopLevel, &mut AudioSink), With<EnemyEngine>>,
) {
    let dt = time.delta_secs();
    let paused = physics.is_paused();
    let master = master(&settings);
    for (entity, parent, mut level, mut sink) in &mut loops {
        // A wrecked enemy loses its `AiCar`, and its engine dies.
        let Ok((velocity, ai)) = cars.get(parent.parent()) else {
            commands.entity(entity).despawn();
            continue;
        };
        let share = (velocity.length() / tuning.top_speed).clamp(0.0, 1.2);
        let rev = engine_rev(share).max(ai.controls.throttle.abs() * 0.2);
        level.approach(engine_hz(rev) / ENGINE_LAYERS[ENEMY_LAYER], 0.6, dt);
        apply(&mut sink, &level, master, paused);
    }
}
