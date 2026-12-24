//! The enemies' gunner: points each enemy's turret at the player through
//! its `EnemyGunner` and pulls the trigger in the pattern its turret
//! wants: bursts for the machine gun, held charges for the railgun, single
//! shots for the rest, and only on the hunt with the player in reach.

use avian3d::prelude::*;
use bevy::prelude::*;

use super::{Enemy, Mood};
use crate::{
    car::Car,
    utilities::UtilitySlots,
    weapons::{EnemyGunner, TurretKind},
    weather::Weather,
};

/// Seconds the trigger is held, then let go, in each turret's pattern.
fn pattern(kind: TurretKind) -> (f32, f32) {
    match kind {
        TurretKind::MachineGun => (1.0, 1.8),
        // Released after the hold, which fires the charge.
        TurretKind::Railgun => (1.4, 1.0),
        TurretKind::Scattergun => (0.3, 0.9),
        TurretKind::Cannon | TurretKind::Mortar => (0.2, 0.4),
    }
}

/// How far (m) a gunner makes out the player on a clear day.
const MAKES_OUT: f32 = 150.0;

/// How close the player must be for an enemy to shoot, in metres.
fn reach(kind: TurretKind) -> f32 {
    (kind.range() * 0.5).clamp(30.0, 110.0)
}

pub(super) fn aim_enemies(
    time: Res<Time>,
    weather: Res<Weather>,
    slots: Res<UtilitySlots>,
    players: Query<(&Transform, &LinearVelocity), With<Car>>,
    mut enemies: Query<(&mut Enemy, &Transform, &mut EnemyGunner), Without<Car>>,
) {
    let Ok((player, velocity)) = players.single() else {
        return;
    };
    let dt = time.delta_secs();
    let clear = MAKES_OUT * weather.look().sight() * slots.shown();
    for (mut enemy, transform, mut gunner) in &mut enemies {
        if enemy.mood != Mood::Hunting {
            if gunner.fire || gunner.aim.is_some() {
                *gunner = EnemyGunner::default();
            }
            continue;
        }
        let kind = enemy.kind;
        let distance = transform.translation.distance(player.translation);
        // Half the lead the player's speed calls for, so steering away
        // works; the railgun's beam needs none, and mortar shells land
        // where the player was.
        let lead = match kind {
            TurretKind::Railgun | TurretKind::Mortar => Vec3::ZERO,
            _ => {
                let speed = (kind.spec().muzzle_speed * 0.75).max(1.0);
                velocity.0 * (distance / speed) * 0.5
            }
        };
        let (hold, rest) = pattern(kind);
        enemy.trigger = (enemy.trigger + dt) % (hold + rest);
        let next = EnemyGunner {
            aim: Some(player.translation + lead),
            // Only a mortar shoots over what hides the player.
            fire: distance < reach(kind).min(clear)
                && enemy.trigger < hold
                && (enemy.sees || kind == TurretKind::Mortar),
        };
        if *gunner != next {
            *gunner = next;
        }
    }
}
