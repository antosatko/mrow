//! The tank's red reflector on its mantlet, which sees through smoke. Its beam
//! glows in the smoke and so shows the player where to fire blindly.

use bevy::prelude::*;

use super::{
    Smoke,
    smoke::thick,
    tank::{Gun, Tank},
};
use crate::{
    environment::MistBeam,
    particles::{Look, Particle, Particles},
};

/// Where its glass is on the guns, as in `tools/blender_t17.py`, and how far
/// it is turned down from the bore, which points above the target.
const LAMP: Vec3 = Vec3::new(-0.27, 0.5, -0.6);
const DIPPED: f32 = 0.05;
/// How far it reaches (m), and half the angle of its beam.
pub(super) const REACH: f32 = 230.0;
pub(super) const SPREAD: f32 = 0.08;
/// Seconds until it is bright, and how bright it must be to see by.
const WARMS: f32 = 1.4;
const ENOUGH: f32 = 0.7;
const LIGHT: f32 = 9.0e7;
const RED: Vec3 = Vec3::new(1.0, 0.05, 0.03);
/// Places along the first `GLOWS` metres of the beam that are tried for smoke
/// each second, and how brightly and how long one glows there.
const MOTES: f32 = 300.0;
const GLOWS: f32 = 90.0;
const SMOKY: f32 = 1.6;
const LASTS: f32 = 0.5;
/// The share of them that shows in clear air next to the lamp, how brightly,
/// and how far off none does.
const CLEAR: f32 = 0.5;
const HAZY: f32 = 0.25;
const HAZE: f32 = 40.0;

#[derive(Component)]
pub(super) struct Reflector {
    tank: Entity,
    owed: f32,
}

/// Whether one that shines at `lit` shows what is `away` metres off and
/// `off` radians beside its beam.
pub(super) fn shows(lit: f32, away: f32, off: f32) -> bool {
    lit > ENOUGH && away < REACH && off < SPREAD
}

/// Puts one on a tank's guns once its model is there.
pub(super) fn mount(
    mut commands: Commands,
    guns: Query<(Entity, &Gun), Added<Gun>>,
    tanks: Query<(), With<Tank>>,
) {
    for (guns, gun) in &guns {
        if !tanks.contains(gun.tank) {
            continue;
        }
        let red = Color::linear_rgb(RED.x, RED.y, RED.z);
        commands.spawn((
            Name::new("Reflector"),
            Reflector {
                tank: gun.tank,
                owed: 0.0,
            },
            SpotLight {
                color: red,
                intensity: 0.0,
                range: REACH,
                inner_angle: SPREAD * 0.5,
                outer_angle: SPREAD,
                ..default()
            },
            MistBeam {
                tint: LinearRgba::BLACK,
                spread: SPREAD,
                length: REACH,
            },
            Transform::from_translation(LAMP).with_rotation(Quat::from_rotation_x(-DIPPED)),
            ChildOf(guns),
        ));
    }
}

/// Lights it while smoke stands between the tank and what it hunts, and lets
/// the smoke in its beam glow.
pub(super) fn shine(
    time: Res<Time>,
    smoke: Query<&Smoke>,
    mut particles: ResMut<Particles>,
    mut tanks: Query<&mut Tank>,
    mut lamps: Query<(
        &mut Reflector,
        &mut SpotLight,
        &mut MistBeam,
        &GlobalTransform,
    )>,
) {
    let dt = time.delta_secs();
    for (mut lamp, mut light, mut beam, place) in &mut lamps {
        let Ok(mut tank) = tanks.get_mut(lamp.tank) else {
            continue;
        };
        let on = tank.screened && tank.broken.is_none();
        let step = if on { dt } else { -dt } / WARMS;
        tank.lit = (tank.lit + step).clamp(0.0, 1.0);
        let lit = tank.lit * tank.lit;
        light.intensity = LIGHT * lit;
        beam.tint = light.color.to_linear() * lit;
        if lit < 0.02 {
            continue;
        }
        let (from, way) = (place.translation(), place.forward().as_vec3());
        let p = &mut *particles;
        let glow = |p: &mut Particles, at: Vec3, size: f32, glow: f32| {
            p.add(Particle {
                size: (size, size),
                life: LASTS,
                tint: RED,
                glow: glow * lit,
                ..Particle::new(Look::Glow, at)
            });
        };
        lamp.owed += MOTES * dt;
        while lamp.owed >= 1.0 {
            lamp.owed -= 1.0;
            // The glass itself, too.
            if p.unit() < 0.06 {
                glow(p, from + way * 0.05, 0.6, 5.0);
                glow(p, from + way * 0.3, 2.2, 0.45);
            }
            let far = p.unit() * GLOWS;
            let at = from + way * far;
            let share = thick(&smoke, at);
            let clear = CLEAR * (1.0 - far / HAZE).max(0.0);
            if p.unit() < share.max(clear) {
                let wide = 0.25 + far * SPREAD;
                let at = at + p.ball() * wide * 0.3;
                let bright = (SMOKY * share).max(HAZY * clear / CLEAR);
                glow(p, at, wide * 1.3, bright);
            }
        }
    }
}
