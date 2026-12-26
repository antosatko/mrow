//! What the swamps' ghost leaves in the air.

use bevy::prelude::*;

use super::{Look, Particle, Particles, flash};

/// Shreds of light that a ghost moving at `velocity` trails behind it.
pub(crate) fn wisps(p: &mut Particles, at: Vec3, velocity: Vec3, tint: Vec3, dt: f32) {
    let count = p.some(at, (24.0 + 7.0 * velocity.length()) * dt);
    for _ in 0..count {
        let from = at + p.ball() * Vec3::new(1.0, 0.5, 1.0) - velocity * dt * p.unit();
        p.add(Particle {
            velocity: velocity * 0.15 + p.ball() * 0.5 + Vec3::Y * 0.5,
            size: (0.45, p.between(0.9, 1.6)),
            life: p.between(0.7, 1.5),
            tint,
            glow: 0.06,
            drag: 0.8,
            ..Particle::new(Look::Glow, from)
        });
    }
}

/// Its lamps flare up before it charges along `way`.
pub(crate) fn glare(p: &mut Particles, at: Vec3, way: Vec3, tint: Vec3) {
    let side = way.cross(Vec3::Y).normalize_or(Vec3::X) * 0.6;
    for lamp in [at + side, at - side] {
        p.add(flash(lamp, 2.6, 0.5, tint, 5.0));
    }
    p.flare(at, tint, 20.0, 0.6);
}
