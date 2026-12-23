//! The ships among the Spires as heard: water and creaking frames at each
//! one's side, and the horn of the monitor that lies off the pier.

use bevy::{audio::SpatialScale, prelude::*};

use super::{
    Mix, Sfx, SoundBank, SoundCue, SoundRng,
    clip::{Clip, ClipSound},
    loops::{LoopLevel, looping},
};
use crate::ships::{Ship, Trained, Wrecked};

/// Distance (m) up to which a hull is at its loudest, and past which it is
/// not played.
const REACH: f32 = 20.0;
const LOST: f32 = 120.0;
/// How near (m) the car must be for the horn, seconds until it first sounds,
/// and between soundings: at least, and at most this much more.
const HAIL: f32 = 420.0;
const FIRST: f32 = 9.0;
const EVERY: (f32, f32) = (110.0, 80.0);
/// The horn's height over the water.
const FUNNEL: f32 = 6.0;

pub(super) fn start(
    mut commands: Commands,
    ships: Query<Entity, (With<Ship>, Without<LoopLevel>)>,
    bank: Option<Res<SoundBank>>,
    clips: Res<Assets<Clip>>,
    mut sounds: ResMut<Assets<ClipSound>>,
    mut rng: ResMut<SoundRng>,
) {
    if ships.is_empty() {
        return;
    }
    let Some(clip) = bank.and_then(|bank| bank.looping(Sfx::Hull, &clips)) else {
        return;
    };
    for ship in &ships {
        let settings = PlaybackSettings::ONCE
            .with_spatial(true)
            .with_spatial_scale(SpatialScale::new(1.0 / REACH));
        let from = rng.next();
        commands
            .entity(ship)
            .insert(looping(clip.clone(), &mut sounds, from, settings));
    }
}

pub(super) fn drive(
    mix: Mix,
    ears: Query<&GlobalTransform, With<SpatialListener>>,
    mut ships: Query<(
        &Ship,
        &GlobalTransform,
        &mut LoopLevel,
        &mut SpatialAudioSink,
    )>,
) {
    let Some(ear) = ears.iter().next().map(GlobalTransform::translation) else {
        return;
    };
    for (ship, at, mut level, mut sink) in &mut ships {
        // The gunboats are small, and of wood.
        let (pitch, loud) = match ship {
            Ship::Masaryk | Ship::Monitor => (0.94, 1.0),
            Ship::Omd(_) => (1.22, 0.65),
        };
        let near = at.translation().distance(ear) < LOST;
        level.follow(&mut *sink, pitch, if near { loud } else { 0.0 }, &mix);
    }
}

/// A big ship off the pier sounds its horn to who comes near, and again
/// every few minutes.
pub(super) fn hail(
    mix: Mix,
    ears: Query<&GlobalTransform, With<SpatialListener>>,
    ships: Query<(&Ship, &GlobalTransform), (With<Trained>, Without<Wrecked>)>,
    mut rng: ResMut<SoundRng>,
    mut cues: MessageWriter<SoundCue>,
    mut wait: Local<Option<f32>>,
) {
    let Some(ear) = ears.iter().next().map(GlobalTransform::translation) else {
        return;
    };
    let near = (ships.iter())
        .filter(|(ship, _)| ship.big())
        .map(|(_, at)| at.translation())
        .find(|at| at.distance(ear) < HAIL);
    let Some(at) = near else {
        *wait = None;
        return;
    };
    if mix.paused() {
        return;
    }
    let left = wait.get_or_insert(FIRST);
    *left -= mix.dt();
    if *left <= 0.0 {
        *left = EVERY.0 + EVERY.1 * rng.next();
        cues.write(SoundCue::at(Sfx::ShipHorn, at + Vec3::Y * FUNNEL).gain(0.7));
    }
}
