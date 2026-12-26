//! Smoke that a hunter lays to hide behind. It hides what is behind it from
//! everyone, the player's auto aim and the hunters' own eyes, but not from the
//! tank's reflector (`hunters/reflector.rs`).

use bevy::prelude::*;

use crate::particles::{self, Particle, Particles};

/// Seconds a pot burns, how long its last smoke hangs, and puffs a second.
const BURNS: f32 = 11.0;
const HANGS: f32 = 5.0;
const PUFFS: f32 = 13.0;
/// How far round the pot it stands, and seconds until it is thick.
const REACH: f32 = 6.5;
const THICKENS: f32 = 1.5;
const PALE: Vec3 = Vec3::new(0.66, 0.68, 0.67);

/// A burning pot, lying at `at`.
#[derive(Component, Debug)]
pub(crate) struct Smoke {
    at: Vec3,
    age: f32,
    owed: f32,
}

impl Smoke {
    pub(super) fn new(at: Vec3) -> Self {
        Self {
            at,
            age: 0.0,
            owed: 0.0,
        }
    }
}

/// Whether smoke stands between two points.
pub(crate) fn hides(smoke: &Query<&Smoke>, from: Vec3, to: Vec3) -> bool {
    let line = Segment3d::new(from, to);
    smoke.iter().any(|pot| {
        let middle = pot.at + Vec3::Y * 1.5;
        pot.age > THICKENS && line.closest_point(middle).distance(middle) < REACH * 0.8
    })
}

/// How thick the smoke is at a place, 0 to 1.
pub(super) fn thick(smoke: &Query<&Smoke>, at: Vec3) -> f32 {
    let pots = smoke.iter().filter(|pot| pot.age > THICKENS);
    let near = |pot: &Smoke| 1.0 - (pot.at + Vec3::Y * 1.5).distance(at) / REACH;
    pots.map(near).fold(0.0, f32::max).min(0.5) * 2.0
}

/// Lets the smoke rise, and clears away what has burned out.
pub(super) fn billow(
    mut commands: Commands,
    time: Res<Time>,
    mut particles: ResMut<Particles>,
    mut smoke: Query<(Entity, &mut Smoke)>,
) {
    let dt = time.delta_secs();
    for (entity, mut pot) in &mut smoke {
        pot.age += dt;
        if pot.age > BURNS + HANGS * 0.6 {
            commands.entity(entity).despawn();
        }
        if pot.age > BURNS {
            continue;
        }
        // It gushes at first.
        pot.owed += PUFFS * dt * if pot.age < THICKENS { 2.0 } else { 1.0 };
        while pot.owed >= 1.0 {
            pot.owed -= 1.0;
            let p = &mut *particles;
            let out = p.ball() * Vec3::new(1.0, 0.25, 1.0) * REACH;
            let from = pot.at + out * 0.35 + Vec3::Y * 0.6;
            let size = (p.between(0.8, 1.4), p.between(3.2, 5.0));
            let life = p.between(0.75, 1.0) * HANGS;
            let puff = Particle {
                alpha: p.between(0.65, 0.9),
                drag: 0.9,
                lift: 0.12,
                spin: p.between(-0.25, 0.25),
                ..particles::puff(from, out * 0.55, size, life, PALE)
            };
            p.add(puff);
        }
    }
}
