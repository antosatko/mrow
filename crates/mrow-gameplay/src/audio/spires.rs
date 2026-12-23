//! The Spires as heard: how closely their rock stands about the camera, their
//! waterfalls, and the sea breaking on the rocks beside the road. Their beds
//! of sound are in `audio/ambience.rs`, and their music in `audio/score.rs`.

pub(super) mod below;

use bevy::{audio::SpatialScale, prelude::*};

use super::{
    Mix, Sfx, SoundBank, SoundCue, SoundRng,
    clip::{Clip, ClipSound},
    loops::{LoopLevel, looping},
};
use crate::{
    camera::GameplayCamera,
    spires::Waterfall,
    terrain::{Terrain, WATER_LEVEL, smoothstep},
    weather::Weather,
};

/// Distance (m) from the road within which its walls close in, and beyond
/// which they do not.
const WALLS: (f32, f32) = (14.0, 42.0);
/// Height (m) over the sea up to which they do.
const RIM: (f32, f32) = (40.0, 75.0);
/// How near the pier is heard, wholly and at all (m).
const PIER: (f32, f32) = (25.0, 85.0);
/// Distance (m) up to which a waterfall is at its loudest, and past which it
/// is not played.
const FALL_REACH: f32 = 46.0;
const FALL_LOST: f32 = 420.0;
/// A fall this high (m) is at full loudness.
const FALL_HIGH: f32 = 70.0;

/// What of the Spires is around the camera, each 0 to 1.
#[derive(Resource, Default)]
pub(super) struct Surroundings {
    /// How much this is the Spires at all.
    pub share: f32,
    /// How closely rock stands on both sides.
    pub closed: f32,
    pub pier: f32,
    /// How far the birds have fallen silent.
    pub hush: f32,
}

pub(super) fn look(
    terrain: Res<Terrain>,
    cameras: Query<&GlobalTransform, With<GameplayCamera>>,
    mut around: ResMut<Surroundings>,
) {
    let Ok(camera) = cameras.single() else {
        return;
    };
    let at = camera.translation();
    let Some(crossing) = terrain.height.biomes.crossing_near(at.xz(), 0.0) else {
        *around = default();
        return;
    };
    around.share = crossing.share(at.xz());
    around.closed = crossing.road_near(at.xz(), WALLS.1).map_or(0.0, |road| {
        smoothstep(0.55, 0.1, road.open)
            * smoothstep(WALLS.1, WALLS.0, road.distance)
            * smoothstep(RIM.1, RIM.0, at.y - WATER_LEVEL)
    });
    around.pier = crossing.pier().map_or(0.0, |(root, way)| {
        // Its middle, near enough.
        let away = (root + way * 45.0).distance(at.xz());
        smoothstep(PIER.1, PIER.0, away)
    });
}

/// Gives each waterfall its roar.
pub(super) fn start_falls(
    mut commands: Commands,
    falls: Query<Entity, (With<Waterfall>, Without<LoopLevel>)>,
    bank: Option<Res<SoundBank>>,
    clips: Res<Assets<Clip>>,
    mut sounds: ResMut<Assets<ClipSound>>,
    mut rng: ResMut<SoundRng>,
) {
    let Some(clip) = bank.and_then(|bank| bank.looping(Sfx::Falls, &clips)) else {
        return;
    };
    for fall in &falls {
        let settings = PlaybackSettings::ONCE
            .with_spatial(true)
            .with_spatial_scale(SpatialScale::new(1.0 / FALL_REACH));
        // Each somewhere else in the recording, so that two are never one.
        let from = rng.next();
        commands
            .entity(fall)
            .insert(looping(clip.clone(), &mut sounds, from, settings));
    }
}

pub(super) fn drive_falls(
    mix: Mix,
    ears: Query<&GlobalTransform, With<SpatialListener>>,
    mut falls: Query<(
        &Waterfall,
        &GlobalTransform,
        &mut LoopLevel,
        &mut SpatialAudioSink,
    )>,
) {
    let Some(ear) = ears.iter().next().map(GlobalTransform::translation) else {
        return;
    };
    for (fall, at, mut level, mut sink) in &mut falls {
        let high = (fall.height / FALL_HIGH).clamp(0.3, 1.2);
        let near = at.translation().distance(ear) < FALL_LOST;
        let volume = if near { 0.55 + 0.45 * high } else { 0.0 };
        // Higher ones are deeper.
        level.follow(&mut *sink, 1.12 - 0.16 * high, volume, &mix);
    }
}

/// Waves strike the rocks beside the road, harder in a storm.
pub(super) fn break_waves(
    time: Res<Time<avian3d::prelude::Physics>>,
    terrain: Res<Terrain>,
    weather: Res<Weather>,
    around: Res<Surroundings>,
    cameras: Query<&GlobalTransform, With<GameplayCamera>>,
    mut rng: ResMut<SoundRng>,
    mut cues: MessageWriter<SoundCue>,
    mut wait: Local<f32>,
) {
    *wait -= time.delta_secs();
    let Ok(camera) = cameras.single() else {
        return;
    };
    if *wait > 0.0 || around.share < 0.4 {
        return;
    }
    let storm = weather.look().storm;
    *wait = (1.6 + 4.2 * rng.next()) * (1.0 - 0.45 * storm);
    let Some(point) = afloat(&terrain, &mut rng, camera.translation(), (22.0, 75.0)) else {
        return;
    };
    let gain = 0.3 + 0.35 * rng.next() + 0.3 * storm;
    cues.write(SoundCue::at(Sfx::Breaker, point).gain(gain));
}

/// Somewhere on open water, `away` metres from `at`.
fn afloat(terrain: &Terrain, rng: &mut SoundRng, at: Vec3, away: (f32, f32)) -> Option<Vec3> {
    (0..6).find_map(|_| {
        let way = Vec2::from_angle(rng.next() * std::f32::consts::TAU);
        let point = at.xz() + way * (away.0 + (away.1 - away.0) * rng.next());
        let deep = terrain.height.height(point.x, point.y) < WATER_LEVEL - 1.0;
        deep.then(|| point.extend(WATER_LEVEL).xzy())
    })
}
