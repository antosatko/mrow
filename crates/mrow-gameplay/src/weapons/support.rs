//! Rounds fired for the player by someone else, such as the helicopter the
//! transmitter calls. They fly and hit as the player's own do.

use bevy::prelude::*;

use super::{
    effects::WeaponAssets,
    projectile::{self, Round, RoundLook, ShotRng},
};
use crate::{
    audio::{Sfx, SoundCue},
    particles::{self, Burst as _},
};

const GRAVITY: f32 = 9.81;
/// The helicopter's arms, with numbers of their own: what the player's turrets
/// do has no part in them. A whole visit should help in a big fight, not
/// win it.
const GUN: Arm = Arm {
    damage: 6.0,
    speed: 480.0,
    fall: 0.15,
    lifetime: 0.9,
    blast: 0.0,
    knockback: 8.0,
};
/// Seconds between two of its gun's shots, and their spread in degrees.
const INTERVAL: f32 = 0.1;
const SPREAD: f32 = 1.6;
const ROCKET: Arm = Arm {
    damage: 34.0,
    speed: 130.0,
    fall: 1.0,
    lifetime: 2.5,
    blast: 5.0,
    knockback: 14.0,
};

/// What one round does and how it flies: speed in m/s, the share of gravity
/// it falls with, seconds until it is spent, blast in metres, and the speed a
/// prop it knocks over flies off with.
struct Arm {
    damage: f32,
    speed: f32,
    fall: f32,
    lifetime: f32,
    blast: f32,
    knockback: f32,
}

impl Arm {
    fn round(&self, way: Vec3, look: RoundLook) -> Round {
        Round {
            blast: self.blast,
            knockback: self.knockback,
            ..Round::new(way * self.speed, self.damage, self.fall, self.lifetime)
        }
        .looking(look)
    }
}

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
    let way = lay(from, to, drive, GUN.speed, GUN.fall);
    let bright = rng.next() < 0.34;
    let round = GUN.round(rng.spread(way, SPREAD), RoundLook::Tracer { bright });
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
    let way = lay(from, to, drive, ROCKET.speed, ROCKET.fall);
    let round = ROCKET.round(way, RoundLook::Shell);
    projectile::launch(commands, assets, round, from);
}
