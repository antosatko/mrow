//! Turns what happens to the car and around it into sounds: blows, landings,
//! bumps, water, hits on enemies, and notices. Weapons, props, races and
//! shops write their own `SoundCue`s where they happen.

use bevy::prelude::*;

use super::{Mix, Sfx, SoundCue};
use crate::{
    car::{Car, CarHit, CarSkipped, CarTelemetry, CarWrecked, Wheel},
    enemies::EnemyDamage,
    notifications::GameNotice,
};

/// Seconds in the air before touching down makes a thud.
const LANDING_AIRTIME: f32 = 0.3;
/// How fast (m/s) a spring has to be pushed in to be heard, and seconds
/// between bumps.
const BUMP_SPEED: f32 = 0.9;
const BUMP_PAUSE: f32 = 0.09;
/// Driving into water faster than this (m/s) splashes.
const SPLASH_SPEED: f32 = 4.0;
/// Seconds between ticks for hits on enemies.
const MARKER_PAUSE: f32 = 0.05;

pub(super) fn blows(
    mix: Mix,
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
        cues.write(SoundCue::flat(Sfx::Crash));
    }
    if mix.paused() {
        return;
    }
    if telemetry.grounded_wheels == 0 {
        *airtime += mix.dt();
    } else {
        if *airtime > LANDING_AIRTIME {
            cues.write(SoundCue::flat(Sfx::Land).gain((0.35 + *airtime * 0.35).min(1.0)));
        }
        *airtime = 0.0;
    }
}

/// Thumps as the springs take up bumps.
pub(super) fn suspension(
    mix: Mix,
    cars: Query<(), With<Car>>,
    wheels: Query<(&Wheel, &ChildOf)>,
    mut cues: MessageWriter<SoundCue>,
    mut before: Local<[f32; 4]>,
    mut pause: Local<f32>,
) {
    let dt = mix.dt();
    if mix.paused() || dt <= 0.0 {
        return;
    }
    *pause -= dt;
    let mut hardest: f32 = 0.0;
    for (wheel, parent) in &wheels {
        if !cars.contains(parent.parent()) {
            continue;
        }
        if let Some(before) = before.get_mut(wheel.index) {
            if wheel.grounded {
                // Frames shorter than a physics step would overstate it.
                hardest = hardest.max((*before - wheel.length) / dt.max(1.0 / 60.0));
            }
            *before = wheel.length;
        }
    }
    if hardest > BUMP_SPEED && *pause <= 0.0 {
        *pause = BUMP_PAUSE;
        let gain = (0.2 + (hardest - BUMP_SPEED) * 0.28).min(1.0);
        cues.write(SoundCue::flat(Sfx::Bump).gain(gain));
    }
}

pub(super) fn water(
    telemetry: Res<CarTelemetry>,
    cars: Query<(), With<Car>>,
    wheels: Query<(&Wheel, &ChildOf)>,
    mut skipped: MessageReader<CarSkipped>,
    mut cues: MessageWriter<SoundCue>,
    mut was_in: Local<bool>,
) {
    for skip in skipped.read() {
        cues.write(SoundCue::at(Sfx::Splash, skip.at));
    }
    let mut own = wheels
        .iter()
        .filter(|(_, parent)| cars.contains(parent.parent()));
    let is_in = own.any(|(wheel, _)| wheel.grounded && wheel.in_water);
    let speed = telemetry.speed.abs();
    if is_in && !*was_in && speed > SPLASH_SPEED {
        cues.write(SoundCue::flat(Sfx::Splash).gain((0.25 + speed * 0.03).min(1.0)));
    }
    // In the air it is neither in nor out.
    if is_in || telemetry.grounded_wheels > 0 {
        *was_in = is_in;
    }
}

pub(super) fn enemies(
    time: Res<Time>,
    mut damage: MessageReader<EnemyDamage>,
    enemies: Query<&GlobalTransform>,
    mut cues: MessageWriter<SoundCue>,
    mut pause: Local<f32>,
) {
    *pause -= time.delta_secs();
    for hit in damage.read() {
        if let Ok(global) = enemies.get(hit.enemy) {
            let gain = (0.3 + hit.amount * 0.02).min(0.9);
            cues.write(SoundCue::at(Sfx::HitMetal, global.translation()).gain(gain));
            if *pause <= 0.0 {
                *pause = MARKER_PAUSE;
                cues.write(SoundCue::flat(Sfx::HitMarker).gain(gain.max(0.5)));
            }
        }
    }
}

pub(super) fn notices(mut notices: MessageReader<GameNotice>, mut cues: MessageWriter<SoundCue>) {
    for notice in notices.read() {
        let sfx = match notice {
            GameNotice::Found(_) => Sfx::Pickup,
            GameNotice::Cleared { .. } => Sfx::Praise,
            GameNotice::Salvaged { .. } => Sfx::Praise,
            GameNotice::Dark => Sfx::Groan,
            GameNotice::Rested => Sfx::Praise,
            GameNotice::Alarm => Sfx::TrainWhistle,
            GameNotice::Piece { .. } | GameNotice::Transmitter => Sfx::Pickup,
            GameNotice::Answered => Sfx::ShipHorn,
            GameNotice::FriendCalled => Sfx::PowerUp,
            GameNotice::Repaired => Sfx::Repair,
            GameNotice::Praise { .. } => Sfx::Praise,
            _ => continue,
        };
        cues.write(SoundCue::flat(sfx));
    }
}
