//! Effects that upgrades and fires add: flames and embers, the falling
//! mortar shell's trail, bomblet pops, lightning arcs, and shockwave rings.
//! Built from `weapons/effects.rs`' pieces and aged by its `age_effects`.

use bevy::prelude::*;

use super::{
    effects::{FxKind, WeaponAssets, puff, smoke, spawn_fx},
    projectile::ShotRng,
};

/// One tongue of flame licking up from a fire at `point`.
pub(super) fn flame(
    commands: &mut Commands,
    assets: &WeaponAssets,
    rng: &mut ShotRng,
    point: Vec3,
    size: f32,
) {
    let offset = rng.jitter() * Vec3::new(1.2, 0.4, 1.2) * size;
    let rise = Vec3::Y * (2.0 + rng.next() * 1.5) + rng.jitter() * 0.6;
    puff(
        commands,
        &assets.fire,
        assets,
        point + offset,
        rise,
        size * (0.6 + rng.next() * 0.5),
        0.45 + rng.next() * 0.25,
    );
}

/// A glowing spark shed by an incendiary round in flight.
pub(super) fn ember(commands: &mut Commands, assets: &WeaponAssets, point: Vec3, drift: Vec3) {
    spawn_fx(
        commands,
        &assets.sphere,
        &assets.fire,
        Transform::from_translation(point).with_scale(Vec3::splat(0.12)),
        FxKind::Puff { velocity: drift },
        0.5,
    );
}

/// The trail a falling mortar shell leaves over one frame's flight from
/// `from` to `to`: a burning streak and smoke hanging in the air.
pub(super) fn shell_trail(
    commands: &mut Commands,
    assets: &WeaponAssets,
    rng: &mut ShotRng,
    from: Vec3,
    to: Vec3,
) {
    let length = from.distance(to);
    let direction = (to - from).normalize_or(Vec3::NEG_Y);
    let streak = Transform::from_translation((from + to) * 0.5)
        .looking_to(direction, Vec3::Y)
        .with_scale(Vec3::new(0.18, 0.18, length * 0.5 + 0.3));
    spawn_fx(
        commands,
        &assets.sphere,
        &assets.fire,
        streak,
        FxKind::Flash,
        0.2,
    );
    let puffs = ((length / 1.5).ceil() as usize).clamp(1, 6);
    for index in 0..puffs {
        let point = from + direction * length * (index as f32 + rng.next()) / puffs as f32;
        smoke(
            commands,
            assets,
            point,
            rng.jitter() * 0.6,
            0.7,
            1.4 + rng.next() * 0.6,
        );
    }
}

/// A bomblet's small burst: a fireball and a little smoke.
pub(super) fn pop(
    commands: &mut Commands,
    assets: &WeaponAssets,
    rng: &mut ShotRng,
    point: Vec3,
    radius: f32,
) {
    spawn_fx(
        commands,
        &assets.sphere,
        &assets.fire,
        Transform::from_translation(point).with_scale(Vec3::splat(radius * 0.7)),
        FxKind::Flash,
        0.25,
    );
    for _ in 0..2 {
        let drift = Vec3::Y * 1.5 + rng.jitter() * 1.5;
        smoke(commands, assets, point, drift, radius * 0.5, 1.6);
    }
}

/// A jagged bolt of lightning from `from` to `to`.
pub(super) fn arc(
    commands: &mut Commands,
    assets: &WeaponAssets,
    rng: &mut ShotRng,
    from: Vec3,
    to: Vec3,
) {
    const SEGMENTS: usize = 4;
    let length = from.distance(to);
    let mut previous = from;
    for index in 1..=SEGMENTS {
        let along = from.lerp(to, index as f32 / SEGMENTS as f32);
        let next = if index == SEGMENTS {
            to
        } else {
            along + rng.jitter() * (length * 0.18).min(2.0)
        };
        let direction = (next - previous).normalize_or(Vec3::Y);
        let segment = Transform::from_translation((previous + next) * 0.5)
            .with_rotation(Quat::from_rotation_arc(Vec3::Y, direction))
            .with_scale(Vec3::new(0.05, previous.distance(next), 0.05));
        spawn_fx(
            commands,
            &assets.cylinder,
            &assets.beam_core,
            segment,
            FxKind::Beam,
            0.18,
        );
        spawn_fx(
            commands,
            &assets.cylinder,
            &assets.beam_glow,
            segment.with_scale(Vec3::new(0.22, previous.distance(next), 0.22)),
            FxKind::Beam,
            0.25,
        );
        previous = next;
    }
    spawn_fx(
        commands,
        &assets.sphere,
        &assets.beam_core,
        Transform::from_translation(to).with_scale(Vec3::splat(0.5)),
        FxKind::Flash,
        0.15,
    );
}

/// A flat ring of dust racing out `radius` wide from `point`.
pub(super) fn ring(commands: &mut Commands, assets: &WeaponAssets, point: Vec3, radius: f32) {
    spawn_fx(
        commands,
        &assets.sphere,
        &assets.dust,
        Transform::from_translation(point + Vec3::Y * 0.3)
            .with_scale(Vec3::new(radius, 0.35, radius)),
        FxKind::Swell,
        0.45,
    );
    spawn_fx(
        commands,
        &assets.sphere,
        &assets.flash,
        Transform::from_translation(point).with_scale(Vec3::splat(radius * 0.25)),
        FxKind::Flash,
        0.12,
    );
}
