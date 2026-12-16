//! Turns gameplay messages into sounds: blows to the car and landings,
//! wrecks, hits on enemies, and pickups. Weapons, props, and enemy wrecks
//! write their own `SoundCue`s where they happen.

use avian3d::prelude::*;
use bevy::prelude::*;

use super::{Sfx, SoundCue};
use crate::{
    car::{CarHit, CarTelemetry, CarWrecked},
    enemies::EnemyDamage,
    notifications::GameNotice,
};

/// Seconds in the air before touching down makes a thud.
const LANDING_AIRTIME: f32 = 0.35;

pub(super) fn car_cues(
    time: Res<Time>,
    physics: Res<Time<Physics>>,
    telemetry: Res<CarTelemetry>,
    mut hits: MessageReader<CarHit>,
    mut wrecked: MessageReader<CarWrecked>,
    mut cues: MessageWriter<SoundCue>,
    mut airtime: Local<f32>,
) {
    let blow = hits.read().map(|hit| hit.impact).fold(0.0, f32::max);
    if blow > 0.0 {
        cues.write(SoundCue::flat(Sfx::Crash).gain((0.35 + blow / 10.0).min(1.0)));
    }
    if wrecked.read().count() > 0 {
        cues.write(SoundCue::flat(Sfx::Explosion));
    }
    if physics.is_paused() {
        return;
    }
    if telemetry.grounded_wheels == 0 {
        *airtime += time.delta_secs();
    } else {
        if *airtime > LANDING_AIRTIME {
            cues.write(SoundCue::flat(Sfx::Land).gain((0.4 + *airtime * 0.3).min(1.0)));
        }
        *airtime = 0.0;
    }
}

pub(super) fn enemy_cues(
    mut damage: MessageReader<EnemyDamage>,
    enemies: Query<&GlobalTransform>,
    mut cues: MessageWriter<SoundCue>,
) {
    for hit in damage.read() {
        if let Ok(global) = enemies.get(hit.enemy) {
            let gain = (0.3 + hit.amount * 0.02).min(0.9);
            cues.write(SoundCue::at(Sfx::HitMetal, global.translation()).gain(gain));
        }
    }
}

pub(super) fn notice_cues(
    mut notices: MessageReader<GameNotice>,
    mut cues: MessageWriter<SoundCue>,
) {
    for notice in notices.read() {
        if matches!(notice, GameNotice::Found(_)) {
            cues.write(SoundCue::flat(Sfx::Pickup).gain(0.7));
        }
    }
}
