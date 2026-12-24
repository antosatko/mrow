//! Rounds fired for the player by someone else, such as the helicopter the
//! transmitter calls. They fly and hit as the player's own do.

use bevy::prelude::*;

use super::{
    TurretKind,
    effects::WeaponAssets,
    projectile::{self, Round, RoundLook, ShotRng},
};
use crate::{
    audio::{Sfx, SoundCue},
    particles::{self, Burst as _},
};

const GRAVITY: f32 = 9.81;
/// Seconds between two machine gun shots, and their spread in degrees.
const INTERVAL: f32 = 0.1;
const SPREAD: f32 = 1.6;
/// Share of a cannon shell's damage a rocket does, and of its blast.
const ROCKET: (f32, f32) = (0.6, 0.7);

/// The way to shoot from `from` to meet what is at `to` and moves by `drive`
/// a second.
fn lay(from: Vec3, to: Vec3, drive: Vec3, speed: f32, fall: f32) -> Vec3 {
    let time = from.distance(to) / speed;
    let drop = Vec3::Y * 0.5 * GRAVITY * fall * time * time;
    (to + drive * time + drop - from).normalize_or(Vec3::NEG_Y)
}

/// One machine gun shot, and the seconds until the next.
pub(crate) fn shoot(
    commands: &mut Commands,
    assets: &WeaponAssets,
    rng: &mut ShotRng,
    from: Vec3,
    to: Vec3,
    drive: Vec3,
) -> f32 {
    let spec = TurretKind::MachineGun.spec();
    let way = lay(from, to, drive, spec.muzzle_speed, spec.gravity);
    let bright = rng.next() < 0.34;
    let round =
        Round::from_spec(spec, rng.spread(way, SPREAD)).looking(RoundLook::Tracer { bright });
    projectile::launch(commands, assets, round, from);
    commands.burst(move |p| particles::muzzle_flash(p, from, way, 0.5));
    commands.write_message(SoundCue::at(Sfx::MachineGun, from).gain(0.45));
    INTERVAL
}

/// A rocket at what is at `to`.
pub(crate) fn rocket(
    commands: &mut Commands,
    assets: &WeaponAssets,
    from: Vec3,
    to: Vec3,
    drive: Vec3,
) {
    let mut spec = TurretKind::Cannon.spec();
    spec.muzzle_speed *= 0.5;
    spec.damage *= ROCKET.0;
    spec.blast *= ROCKET.1;
    let way = lay(from, to, drive, spec.muzzle_speed, spec.gravity);
    let round = Round::from_spec(spec, way).looking(RoundLook::Shell);
    projectile::launch(commands, assets, round, from);
}
