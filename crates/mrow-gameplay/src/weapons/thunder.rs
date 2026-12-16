//! Rolling thunder: a line of blasts that rolls on from where a shell
//! burst, along its flight, each running the shell's On blast steps.

use std::sync::Arc;

use bevy::prelude::*;

use super::{
    effects::{self, WeaponAssets},
    impact::{self, Strike},
    payload::RoundEffects,
    projectile::{ShotRng, Targets},
};
use crate::camera::CameraShake;
use mrow_core::state::AppState;

/// Blasts in the line after the shell's own, metres and seconds between
/// them, and the share of the shell's damage and blast each keeps.
pub(super) const BLASTS: usize = 6;
const STEP: f32 = 5.0;
const GAP: f32 = 0.09;
const KEEP: f32 = 0.7;

/// A line of blasts still rolling.
#[derive(Component)]
pub(super) struct RollingThunder {
    /// Where the next blast goes, on the flat; it is set on the ground.
    at: Vec2,
    step: Vec2,
    left: usize,
    timer: f32,
    damage: f32,
    radius: f32,
    knockback: f32,
    effects: Arc<RoundEffects>,
}

/// Starts a line rolling from a burst at `point`, along `velocity`.
pub(super) fn start(
    commands: &mut Commands,
    point: Vec3,
    velocity: Vec3,
    damage: f32,
    radius: f32,
    knockback: f32,
    effects: &Arc<RoundEffects>,
) {
    let along = velocity.xz().normalize_or(Vec2::X);
    commands.spawn((
        Name::new("Rolling thunder"),
        RollingThunder {
            at: point.xz() + along * STEP,
            step: along * STEP,
            left: BLASTS,
            timer: GAP,
            damage: damage * KEEP,
            radius: radius * KEEP,
            knockback,
            effects: Arc::clone(effects),
        },
        DespawnOnExit::<AppState>(AppState::InGame),
    ));
}

pub(super) fn roll_thunder(
    mut commands: Commands,
    time: Res<Time>,
    assets: Res<WeaponAssets>,
    mut rng: ResMut<ShotRng>,
    mut shake: ResMut<CameraShake>,
    mut targets: Targets,
    mut lines: Query<(Entity, &mut RollingThunder)>,
) {
    let dt = time.delta_secs();
    for (entity, mut line) in &mut lines {
        line.timer -= dt;
        if line.timer > 0.0 {
            continue;
        }
        line.timer = GAP;
        let ground = targets.terrain.height.height(line.at.x, line.at.y);
        let point = Vec3::new(line.at.x, ground, line.at.y);
        targets.blast(
            &mut commands,
            point,
            line.radius,
            line.damage,
            line.knockback,
        );
        effects::explosion(
            &mut commands,
            &assets,
            &mut rng,
            point,
            Vec3::Y,
            line.radius,
        );
        shake.add(0.05);
        let strike = Strike {
            point,
            normal: Vec3::Y,
            damage: line.damage,
            knockback: line.knockback,
        };
        let effects = Arc::clone(&line.effects);
        let steps = &effects.blast;
        impact::strike(
            &mut commands,
            &mut targets,
            &assets,
            &mut rng,
            &mut shake,
            strike,
            steps,
        );
        let step = line.step;
        line.at += step;
        line.left -= 1;
        if line.left == 0 {
            commands.entity(entity).despawn();
        }
    }
}
