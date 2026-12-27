//! Fuel pumps that break: a moment later they blow up, hurting everything
//! near, the player's car, enemies and other pumps alike, and leave a fire.

use avian3d::prelude::*;
use bevy::prelude::*;

use super::{
    burn,
    effects::{self, WeaponAssets},
    projectile::{ShotRng, Targets},
};
use crate::{
    audio::{Sfx, SoundCue},
    camera::CameraShake,
    car::{Car, CarHit},
    terrain::{Collapsed, Structure},
};
use mrow_core::state::AppState;

/// Seconds from breaking to blowing up, at least and at most, so a row of
/// pumps goes off one after the other.
const FUSE: (f32, f32) = (0.12, 0.45);
/// How far the blast reaches, and what it does to enemies and props.
const RADIUS: f32 = 10.0;
const DAMAGE: f32 = 260.0;
const KNOCKBACK: f32 = 24.0;
/// The blow to a car right beside it, as `CarHit::impact`, and the speed it
/// is thrown at (m/s).
const IMPACT: f32 = 11.0;
const THROW: f32 = 9.0;
/// Fires left burning round it, and how far off.
const FIRES: usize = 6;
const SPILL: f32 = 3.5;

/// Fuel about to go up.
#[derive(Component, Debug)]
pub(super) struct Fuse(f32);

pub(super) fn light_fuses(
    mut commands: Commands,
    mut collapsed: MessageReader<Collapsed>,
    mut rng: ResMut<ShotRng>,
) {
    for fallen in collapsed.read() {
        if fallen.structure == Structure::FuelPump {
            commands.spawn((
                Name::new("Leaking fuel"),
                Fuse(FUSE.0 + (FUSE.1 - FUSE.0) * rng.next()),
                Transform::from_translation(fallen.at + Vec3::Y * 0.8),
                DespawnOnExit::<AppState>(AppState::InGame),
            ));
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn blow_up_fuel(
    mut commands: Commands,
    time: Res<Time>,
    assets: Res<WeaponAssets>,
    mut rng: ResMut<ShotRng>,
    mut shake: ResMut<CameraShake>,
    mut targets: Targets,
    mut hits: MessageWriter<CarHit>,
    mut fuses: Query<(Entity, &mut Fuse, &Transform), Without<Car>>,
    mut cars: Query<(&Transform, &mut LinearVelocity), With<Car>>,
) {
    for (entity, mut fuse, place) in &mut fuses {
        fuse.0 -= time.delta_secs();
        if fuse.0 > 0.0 {
            continue;
        }
        commands.entity(entity).despawn();
        let at = place.translation;
        targets.blast(&mut commands, at, RADIUS, DAMAGE, KNOCKBACK);
        effects::explosion(&mut commands, &assets, &mut rng, at, Vec3::Y, RADIUS * 0.75);
        commands.write_message(SoundCue::at(Sfx::PumpBlast, at));
        for index in 0..FIRES {
            let angle = std::f32::consts::TAU * (index as f32 + rng.next()) / FIRES as f32;
            let off = Vec2::from_angle(angle) * SPILL * rng.next().sqrt();
            let spot = at + Vec3::new(off.x, 0.0, off.y);
            let ground = targets.terrain.height.floor(spot);
            burn::ignite(&mut commands, spot.with_y(ground));
        }
        shake.add(0.25);
        let Ok((car, mut velocity)) = cars.single_mut() else {
            continue;
        };
        let off = car.translation - at;
        let near = 1.0 - off.length() / RADIUS;
        if near > 0.0 {
            let blow = CarHit::world(IMPACT * (0.35 + 0.65 * near));
            hits.write(blow.blast().toward(-off));
            velocity.0 += (off.normalize_or(Vec3::Y) + Vec3::Y * 0.6) * THROW * near;
            shake.add(0.4);
        }
    }
}
