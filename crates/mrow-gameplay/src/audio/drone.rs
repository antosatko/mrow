//! Loops heard from a thing in the world for as long as it runs, such as a
//! winch or a steam engine: put a `Drone` on it.

use bevy::prelude::*;

use super::{
    Mix, Sfx, SoundBank,
    clip::{Clip, ClipSound},
    loops::{LoopLevel, looping},
};

/// How many times the distance of full volume it is still played.
const EARSHOT: f32 = 6.0;

#[derive(Component, Clone, Copy, Debug)]
#[require(Transform)]
pub(crate) struct Drone {
    pub sfx: Sfx,
    /// Distance (m) up to which it is at its loudest.
    pub reach: f32,
    pub speed: f32,
    pub level: f32,
}

pub(super) fn start(
    mut commands: Commands,
    drones: Query<(Entity, &Drone), Without<LoopLevel>>,
    bank: Option<Res<SoundBank>>,
    clips: Res<Assets<Clip>>,
    mut sounds: ResMut<Assets<ClipSound>>,
) {
    let Some(bank) = bank else {
        return;
    };
    for (entity, drone) in &drones {
        let Some(clip) = bank.looping(drone.sfx, &clips) else {
            continue;
        };
        let settings = PlaybackSettings::ONCE
            .with_spatial(true)
            .with_spatial_scale(bevy::audio::SpatialScale::new(1.0 / drone.reach));
        (commands.entity(entity)).insert(looping(clip, &mut sounds, 0.0, settings));
    }
}

pub(super) fn drive(
    mix: Mix,
    ears: Query<&GlobalTransform, With<SpatialListener>>,
    mut drones: Query<(
        &Drone,
        &GlobalTransform,
        &mut LoopLevel,
        &mut SpatialAudioSink,
    )>,
) {
    let Some(ear) = ears.iter().next().map(GlobalTransform::translation) else {
        return;
    };
    for (drone, at, mut level, mut sink) in &mut drones {
        let near = at.translation().distance(ear) < drone.reach * EARSHOT;
        let volume = if near { drone.level } else { 0.0 };
        level.follow(&mut *sink, drone.speed, volume, &mix);
    }
}
