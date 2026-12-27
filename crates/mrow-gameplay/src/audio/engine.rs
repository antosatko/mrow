//! Engines, played by `engine/voice.rs` from recorded loops: the player's car,
//! other cars, trains and ships. The cars' are driven by a simulated gearbox.

mod ghost;
mod ships;
mod voice;

use std::{
    num::NonZero,
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
    time::Duration,
};

use avian3d::prelude::*;
use bevy::{
    audio::{AudioSinkPlayback, ChannelCount, Decodable, Sample, SampleRate, Source, SpatialScale},
    platform::collections::HashMap,
    prelude::*,
};
use mrow_core::state::AppState;

use super::{
    Mix, Sfx, SoundBank, SoundCue,
    clip::{Clip, ClipSound, output_rate},
    loops::{LoopLevel, looping},
    tunnel::Echo,
};
use crate::{
    car::{AiCar, Car, CarControls, CarDamage, CarMake, CarTelemetry, CarTuning, EngineCut},
    parts::PartSlot,
    railways::Carriage,
    vehicle::{VehicleBuild, VehicleModel},
};
pub use ghost::GhostMotor;
pub(super) use ghost::{drive_ghosts, start_ghosts};
pub(super) use ships::{drive_ships, start_ships};
use voice::{BUGGY, Character, DIESEL, Demand, GHOST, HATCHBACK, Layer, RALLY, TRUCK, Voice};

/// Top of each gear as a share of top speed. The last is never reached, so
/// the engine does not scream at top speed.
const GEARS: [f32; 5] = [0.16, 0.31, 0.5, 0.74, 1.2];
/// Seconds a gear change takes, and the share of its pull the engine keeps
/// meanwhile: with none it seems to cut out.
const SHIFT: f32 = 0.14;
const SHIFTING: f32 = 0.4;
/// Loudness of the player's engine and of other cars'.
const PLAYER_LEVEL: f32 = 0.67;
const RIVAL_LEVEL: f32 = 0.8;
/// Distance (m) of full volume, and beyond which it is not worked out.
const RIVAL_EARSHOT: (f32, f32) = (16.0, 220.0);
const TRAIN_EARSHOT: (f32, f32) = (34.0, 420.0);
/// A train's speed (m/s) at full song.
const TRAIN_SPEED: f32 = 30.0;
/// A train sounds its horn once on coming this close, and may again after
/// going this far.
const HORN: (f32, f32) = (230.0, 450.0);

/// The recorded loops of every engine, by its file stem.
#[derive(Resource, Default)]
pub(super) struct EngineLoops {
    loading: Vec<(Character, Vec<Handle<Clip>>)>,
    ready: HashMap<&'static str, Vec<Layer>>,
}

impl EngineLoops {
    /// An engine's loops, once all are loaded.
    fn of(&self, character: &Character) -> Option<&[Layer]> {
        self.ready.get(character.stem).map(Vec::as_slice)
    }
}

pub(super) fn load_loops(mut loops: ResMut<EngineLoops>, server: Res<AssetServer>) {
    for character in [HATCHBACK, RALLY, TRUCK, DIESEL, GHOST] {
        let count = character.loops.len();
        let paths: Vec<_> = (0..count)
            .map(|i| format!("audio/{}-{i}.ogg", character.stem))
            .collect();
        // An engine with a loop missing stays silent.
        if paths.iter().all(|path| crate::assets::asset_exists(path)) {
            let files = paths.into_iter().map(|path| server.load(path)).collect();
            loops.loading.push((character, files));
        }
    }
}

/// Makes an engine ready once its loops are loaded, one engine a frame.
pub(super) fn gather_loops(mut loops: ResMut<EngineLoops>, clips: Res<Assets<Clip>>) {
    let loaded = |(_, files): &(_, Vec<_>)| files.iter().all(|file| clips.contains(file));
    let Some(i) = loops.loading.iter().position(loaded) else {
        return;
    };
    let (character, files) = loops.loading.swap_remove(i);
    let layers = files
        .iter()
        .filter_map(|file| clips.get(file))
        .zip(character.loops)
        .map(|(clip, speed)| Layer::new(*speed, clip.rate, clip.floats()))
        .collect();
    loops.ready.insert(character.stem, layers);
}

/// What the game tells a running engine, read by the audio thread.
#[derive(Default)]
struct Dials {
    rev: AtomicU32,
    load: AtomicU32,
    wear: AtomicU32,
    /// How strongly walls around the listener ring.
    inside: AtomicU32,
    volume: AtomicU32,
}

impl Dials {
    fn set(&self, demand: Demand) {
        for (dial, value) in [
            (&self.rev, demand.rev),
            (&self.load, demand.load),
            (&self.wear, demand.wear),
        ] {
            dial.store(value.to_bits(), Ordering::Relaxed);
        }
    }

    fn read(&self) -> Demand {
        let [rev, load, wear] = [&self.rev, &self.load, &self.wear]
            .map(|dial| f32::from_bits(dial.load(Ordering::Relaxed)));
        Demand { rev, load, wear }
    }
}

/// An engine as something to play. It never ends, so it is played `ONCE`:
/// looping would keep every sample it ever made.
#[derive(Asset, TypePath)]
pub(super) struct EngineSound {
    character: Character,
    layers: Vec<Layer>,
    seed: u32,
    dials: Arc<Dials>,
}

impl Decodable for EngineSound {
    type Decoder = EngineStream;

    fn decoder(&self) -> EngineStream {
        EngineStream {
            voice: Voice::new(self.character, &self.layers, self.seed),
            demand: self.dials.read(),
            echo: Echo::new(),
            inside: 0.0,
            volume: 0.0,
            wanted: 0.0,
            dials: self.dials.clone(),
            left: 0,
        }
    }
}

/// Loudness of a tunnel's echo beside the engine itself.
const ECHO: f32 = 0.7;
/// How far the volume moves toward the dial's each sample, so it never steps.
const FADE: f32 = 0.0017;
/// Samples between looks at the dials.
const READ_EVERY: u32 = 64;

pub(super) struct EngineStream {
    voice: Voice,
    demand: Demand,
    echo: Echo,
    inside: f32,
    volume: f32,
    wanted: f32,
    dials: Arc<Dials>,
    left: u32,
}

impl Iterator for EngineStream {
    type Item = Sample;

    fn next(&mut self) -> Option<Sample> {
        if self.left == 0 {
            self.left = READ_EVERY;
            self.demand = self.dials.read();
            self.inside = f32::from_bits(self.dials.inside.load(Ordering::Relaxed));
            self.wanted = f32::from_bits(self.dials.volume.load(Ordering::Relaxed));
        }
        self.left -= 1;
        let sound = self.voice.sample(self.demand);
        let echo = self.echo.sample(sound * self.inside);
        self.volume += (self.wanted - self.volume) * FADE;
        Some((sound + echo * ECHO) * self.volume)
    }
}

impl Source for EngineStream {
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> ChannelCount {
        NonZero::<u16>::MIN
    }

    fn sample_rate(&self) -> SampleRate {
        output_rate()
    }

    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

/// A running engine: its dials, its gearbox, and its smoothed volume.
#[derive(Component)]
pub(super) struct Engine {
    dials: Arc<Dials>,
    gearbox: Gearbox,
    /// Idle as a share of the redline.
    idle: f32,
    volume: f32,
}

impl Engine {
    fn new(character: Character, layers: &[Layer], seed: u32) -> (Self, EngineSound) {
        let idle = character.idle / character.redline;
        let dials = Arc::new(Dials::default());
        dials.set(Demand {
            rev: idle,
            ..default()
        });
        let engine = Self {
            dials: dials.clone(),
            gearbox: Gearbox {
                gear: 0,
                rev: idle,
                shifting: 0.0,
            },
            idle,
            volume: 0.0,
        };
        let sound = EngineSound {
            character,
            layers: layers.to_vec(),
            seed,
            dials,
        };
        (engine, sound)
    }

    /// `gain` is what of the mix is its share: `Mix::loops`, or
    /// `Mix::engine` for the player's.
    fn apply(
        &mut self,
        sink: &mut impl AudioSinkPlayback,
        volume: f32,
        near: bool,
        gain: f32,
        mix: &Mix,
    ) {
        let inside = mix.ring().to_bits();
        self.dials.inside.store(inside, Ordering::Relaxed);
        let ease = 1.0 - (-6.0 * mix.dt()).exp();
        self.volume += (volume - self.volume) * ease;
        if mix.paused() || !near {
            sink.pause();
            return;
        }
        sink.play();
        let volume = (self.volume * gain).to_bits();
        self.dials.volume.store(volume, Ordering::Relaxed);
    }
}

/// A five-speed box that changes by itself.
struct Gearbox {
    gear: usize,
    /// Share of the redline.
    rev: f32,
    /// Seconds left of a gear change.
    shifting: f32,
}

/// What the car asks of its engine this frame.
#[derive(Clone, Copy)]
struct Effort {
    /// Share of top speed.
    speed: f32,
    throttle: f32,
    /// The wheels carry nothing, so the engine revs free.
    free: bool,
}

impl Gearbox {
    /// Moves on by `dt`: what the engine does now, and whether it just
    /// changed up or down.
    fn step(&mut self, effort: Effort, idle: f32, dt: f32) -> (Demand, bool) {
        let Effort {
            speed,
            throttle,
            free,
        } = effort;
        let mut changed = false;
        self.shifting = (self.shifting - dt).max(0.0);
        if self.shifting == 0.0 && !free {
            let up = self.gear + 1 < GEARS.len() && speed > GEARS[self.gear] * 0.97;
            // Pulling drops a gear sooner than coasting.
            let hold = if throttle > 0.1 { 0.74 } else { 0.55 };
            let down = self.gear > 0 && speed < GEARS[self.gear - 1] * hold;
            if up || down {
                self.gear = if up { self.gear + 1 } else { self.gear - 1 };
                self.shifting = SHIFT;
                changed = true;
            }
        }
        let geared = speed / GEARS[self.gear];
        let target = if free {
            idle + (0.9 - idle) * throttle
        } else {
            // The clutch slips to get away.
            geared.max(idle + 0.26 * throttle)
        };
        let target = target.clamp(idle, 1.03);
        let quick = if target > self.rev { 9.0 } else { 6.5 };
        self.rev += (target - self.rev) * (1.0 - (-quick * dt).exp());
        let load = if self.shifting > 0.0 {
            throttle * SHIFTING
        } else {
            throttle
        };
        (
            Demand {
                rev: self.rev,
                load,
                wear: 0.0,
            },
            changed,
        )
    }
}

/// The player's engine, and the car it sounds like.
#[derive(Component)]
pub(super) struct PlayerEngine(VehicleModel);

/// The car whose engine sounds like the one fitted.
fn voice_of(build: &VehicleBuild) -> VehicleModel {
    let engine = build.custom.map(|car| car.part(PartSlot::Engine).key);
    match engine {
        Some("tuned" | "turbine") => VehicleModel::Rally,
        Some("v8") => VehicleModel::Buggy,
        Some("diesel") => VehicleModel::Truck,
        _ => build.model,
    }
}

pub(super) fn start_player(
    mut commands: Commands,
    cars: Query<(), With<Car>>,
    running: Query<(Entity, &PlayerEngine)>,
    build: Res<VehicleBuild>,
    loops: Res<EngineLoops>,
    mut sounds: ResMut<Assets<EngineSound>>,
) {
    let voice = voice_of(&build);
    if cars.is_empty() || running.iter().any(|(_, engine)| engine.0 == voice) {
        return;
    }
    // The car, or its engine, was swapped for another.
    for (old, _) in &running {
        commands.entity(old).despawn();
    }
    let character = match voice {
        VehicleModel::Hatchback => HATCHBACK,
        VehicleModel::Rally => RALLY,
        VehicleModel::Truck => TRUCK,
        VehicleModel::Buggy => BUGGY,
    };
    let Some(layers) = loops.of(&character) else {
        return;
    };
    let (engine, sound) = Engine::new(character, layers, 1);
    commands.spawn((
        AudioPlayer(sounds.add(sound)),
        PlaybackSettings::ONCE,
        PlayerEngine(voice),
        engine,
        DespawnOnExit(AppState::InGame),
    ));
}

/// An engine heard from where it is, as a child of what it drives.
fn mounted(engine: Engine, sound: Handle<EngineSound>, reach: f32, parent: Entity) -> impl Bundle {
    (
        AudioPlayer(sound),
        PlaybackSettings::ONCE
            .with_spatial(true)
            .with_spatial_scale(SpatialScale::new(1.0 / reach)),
        Transform::from_xyz(0.0, 0.5, 0.0),
        engine,
        ChildOf(parent),
    )
}

#[derive(Component)]
pub(super) struct RivalEngine;

/// Marks a car, train or ship that has been given its engine sound.
#[derive(Component)]
pub(super) struct HasEngine;

pub(super) fn start_rivals(
    mut commands: Commands,
    cars: Query<Entity, (With<AiCar>, Without<HasEngine>)>,
    loops: Res<EngineLoops>,
    mut sounds: ResMut<Assets<EngineSound>>,
) {
    for car in &cars {
        let seed = car.index_u32();
        // Told apart by ear: every other one is a rally car.
        let character = if seed.is_multiple_of(2) {
            RALLY
        } else {
            HATCHBACK
        };
        let Some(layers) = loops.of(&character) else {
            continue;
        };
        let (engine, sound) = Engine::new(character, layers, seed);
        let sound = sounds.add(sound);
        commands.entity(car).insert(HasEngine);
        commands.spawn((mounted(engine, sound, RIVAL_EARSHOT.0, car), RivalEngine));
    }
}

/// A train's diesel, and whether it has sounded its horn at the listener.
#[derive(Component, Default)]
pub(super) struct Diesel {
    honked: bool,
}

/// The rumble of a train on its rails, a child of its engine like `Diesel`.
#[derive(Component)]
pub(super) struct RailRumble;

pub(super) fn start_trains(
    mut commands: Commands,
    carriages: Query<(Entity, &Carriage), Without<HasEngine>>,
    bank: Option<Res<SoundBank>>,
    clips: Res<Assets<Clip>>,
    mut loops_playing: ResMut<Assets<ClipSound>>,
    loops: Res<EngineLoops>,
    mut sounds: ResMut<Assets<EngineSound>>,
) {
    let Some(layers) = loops.of(&DIESEL) else {
        return;
    };
    for (entity, _) in carriages.iter().filter(|(_, carriage)| carriage.engine) {
        let (engine, sound) = Engine::new(DIESEL, layers, entity.index_u32());
        let sound = sounds.add(sound);
        commands.entity(entity).insert(HasEngine);
        commands.spawn((
            mounted(engine, sound, TRAIN_EARSHOT.0, entity),
            Diesel::default(),
        ));
        if let Some(rails) = bank
            .as_ref()
            .and_then(|bank| bank.looping(Sfx::Rails, &clips))
        {
            let settings = PlaybackSettings::ONCE
                .with_spatial(true)
                .with_spatial_scale(SpatialScale::new(1.0 / TRAIN_EARSHOT.0));
            commands.spawn((
                looping(rails, &mut loops_playing, 0.0, settings),
                Transform::IDENTITY,
                RailRumble,
                ChildOf(entity),
            ));
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn drive_player(
    mix: Mix,
    telemetry: Res<CarTelemetry>,
    controls: Res<CarControls>,
    tuning: Res<CarTuning>,
    damage: Res<CarDamage>,
    cut: Res<EngineCut>,
    mut engines: Query<(&mut Engine, &mut AudioSink), With<PlayerEngine>>,
    mut cues: MessageWriter<SoundCue>,
) {
    for (mut engine, mut sink) in &mut engines {
        let dt = if mix.paused() { 0.0 } else { mix.dt() };
        let wrecked = damage.wrecked() || cut.0;
        let throttle = if wrecked {
            0.0
        } else {
            controls.throttle.abs().min(1.0)
        };
        let effort = Effort {
            speed: telemetry.rolling.abs() / tuning.top_speed.max(1.0),
            throttle,
            free: telemetry.grounded_wheels == 0,
        };
        let idle = engine.idle;
        let (demand, changed) = engine.gearbox.step(effort, idle, dt);
        // Misses beats once half worn out.
        let wear = ((0.5 - damage.fraction()) * 1.6).clamp(0.0, 0.8);
        engine.dials.set(Demand { wear, ..demand });
        if changed && !wrecked {
            cues.write(SoundCue::flat(Sfx::Shift).gain(0.3 + 0.4 * throttle));
        }
        let volume = if wrecked { 0.0 } else { PLAYER_LEVEL };
        engine.apply(&mut *sink, volume, true, mix.engine(), &mix);
    }
}

/// Metres from the listener to a sound's place.
fn away(ears: &Query<&GlobalTransform, With<SpatialListener>>, place: &GlobalTransform) -> f32 {
    ears.iter().next().map_or(f32::MAX, |ear| {
        ear.translation().distance(place.translation())
    })
}

pub(super) fn drive_rivals(
    mut commands: Commands,
    mix: Mix,
    ears: Query<&GlobalTransform, With<SpatialListener>>,
    cars: Query<(&LinearVelocity, &AiCar, &CarMake)>,
    mut engines: Query<
        (
            Entity,
            &ChildOf,
            &GlobalTransform,
            &mut Engine,
            &mut SpatialAudioSink,
        ),
        With<RivalEngine>,
    >,
) {
    for (entity, parent, place, mut engine, mut sink) in &mut engines {
        // A wrecked enemy loses its `AiCar`, and its engine dies.
        let Ok((velocity, ai, make)) = cars.get(parent.parent()) else {
            commands.entity(entity).despawn();
            continue;
        };
        let effort = Effort {
            speed: velocity.length() / make.tuning.top_speed.max(1.0),
            throttle: ai.controls.throttle.abs().min(1.0),
            free: false,
        };
        let dt = if mix.paused() { 0.0 } else { mix.dt() };
        let idle = engine.idle;
        let (demand, _) = engine.gearbox.step(effort, idle, dt);
        engine.dials.set(demand);
        let near = away(&ears, place) < RIVAL_EARSHOT.1;
        engine.apply(&mut *sink, RIVAL_LEVEL, near, mix.loops(), &mix);
    }
}

pub(super) fn drive_trains(
    mix: Mix,
    ears: Query<&GlobalTransform, With<SpatialListener>>,
    trains: Query<&LinearVelocity, With<Carriage>>,
    mut engines: Query<(
        &ChildOf,
        &GlobalTransform,
        &mut Diesel,
        &mut Engine,
        &mut SpatialAudioSink,
    )>,
    mut rumbles: Query<
        (
            &ChildOf,
            &GlobalTransform,
            &mut LoopLevel,
            &mut SpatialAudioSink,
        ),
        (With<RailRumble>, Without<Diesel>),
    >,
    mut cues: MessageWriter<SoundCue>,
) {
    let speed = |parent: &ChildOf| trains.get(parent.parent()).map_or(0.0, |v| v.length());
    for (parent, place, mut diesel, mut engine, mut sink) in &mut engines {
        let speed = speed(parent);
        let share = (speed / TRAIN_SPEED).min(1.0);
        engine.dials.set(Demand {
            rev: engine.idle + (0.95 - engine.idle) * share,
            load: (share * 1.4).min(0.85),
            wear: 0.0,
        });
        let away = away(&ears, place);
        engine.apply(&mut *sink, 1.0, away < TRAIN_EARSHOT.1, mix.loops(), &mix);
        if diesel.honked {
            diesel.honked = away < HORN.1;
        } else if away < HORN.0 && speed > 6.0 && !mix.paused() {
            diesel.honked = true;
            cues.write(SoundCue::at(Sfx::Horn, place.translation()));
        }
    }
    for (parent, place, mut level, mut sink) in &mut rumbles {
        let share = (speed(parent) / TRAIN_SPEED).min(1.2);
        let near = away(&ears, place) < TRAIN_EARSHOT.1;
        let volume = if near { share.sqrt() * 0.9 } else { 0.0 };
        level.follow(&mut *sink, 0.5 + 0.55 * share, volume, &mix);
    }
}
