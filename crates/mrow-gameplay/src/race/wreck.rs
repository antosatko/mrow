//! How a rival taken out of the race goes: its car blows up, tumbles, and
//! stands there black and smoking from then on.

use avian3d::prelude::*;
use bevy::prelude::*;

use super::rivals::Rival;
use crate::{
    audio::{Sfx, SoundCue},
    camera::CameraShake,
    particles::{self, Burst, Particles},
};

/// Width of the blast, in metres, how fast it throws the car up, and how
/// fast that spins, in radians a second.
const BLAST: f32 = 3.4;
const THROW: f32 = 7.0;
const SPIN: f32 = 3.2;
/// The blast is felt this far off.
const FELT: f32 = 60.0;
const SHAKE: f32 = 0.35;
/// How thickly a wreck smokes, of a failing engine's most.
const SMOKE: f32 = 0.7;

/// A car that has burnt out.
#[derive(Component)]
pub(super) struct Burnt;

/// Its paint, glass and all.
#[derive(Component)]
pub(super) struct Charred;

/// Blows up the car of a rival just taken out. One out of the player's reach
/// has none; when its car comes back, it is burnt already.
pub(super) fn blow_up(
    mut commands: Commands,
    mut rivals: Query<&mut Rival>,
    players: Query<&Transform, With<crate::car::Car>>,
    mut cars: Query<
        (&Transform, &mut LinearVelocity, &mut AngularVelocity),
        (Without<Burnt>, Without<crate::car::Car>),
    >,
    mut shake: ResMut<CameraShake>,
) {
    for mut rival in &mut rivals {
        if !rival.out {
            continue;
        }
        let first = !rival.burst;
        if first {
            rival.burst = true;
        }
        let Some(body) = rival.body else {
            continue;
        };
        let Ok((transform, mut velocity, mut turning)) = cars.get_mut(body) else {
            continue;
        };
        commands.entity(body).insert(Burnt);
        if !first {
            continue;
        }
        let at = transform.translation;
        commands.write_message(SoundCue::at(Sfx::Explosion, at));
        commands.burst(move |p| particles::explosion(p, at, Vec3::Y, BLAST));
        velocity.0 += Vec3::Y * THROW;
        // Over its side, one way or the other by where it is.
        let side = if at.x.rem_euclid(2.0) < 1.0 {
            1.0
        } else {
            -1.0
        };
        turning.0 += transform.rotation * Vec3::new(0.4, 0.3, side) * SPIN;
        if let Ok(player) = players.single() {
            let near = 1.0 - player.translation.distance(at) / FELT;
            shake.add(SHAKE * near.max(0.0));
        }
    }
}

/// Blackens burnt cars, whose models may still be loading, and has them
/// smoke.
pub(super) fn smoulder(
    mut commands: Commands,
    time: Res<Time>,
    mut particles: ResMut<Particles>,
    burnt: Query<(Entity, &Transform, &LinearVelocity), With<Burnt>>,
    children: Query<&Children>,
    painted: Query<(), (With<MeshMaterial3d<StandardMaterial>>, Without<Charred>)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut soot: Local<Option<Handle<StandardMaterial>>>,
) {
    for (car, transform, velocity) in &burnt {
        for part in children.iter_descendants(car) {
            if !painted.contains(part) {
                continue;
            }
            let soot = soot.get_or_insert_with(|| {
                materials.add(StandardMaterial {
                    base_color: Color::srgb(0.045, 0.04, 0.037),
                    perceptual_roughness: 0.95,
                    double_sided: true,
                    cull_mode: None,
                    ..default()
                })
            });
            commands
                .entity(part)
                .insert((MeshMaterial3d(soot.clone()), Charred));
        }
        let at = transform.translation + Vec3::Y * 0.4;
        particles::failing_engine(&mut particles, at, velocity.0, SMOKE, time.delta_secs());
    }
}
