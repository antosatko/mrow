//! What tyres, landings and broken cars throw up.

use bevy::prelude::*;

use super::{EARTH, FIRELIGHT, GRAVITY, GUN_SMOKE, SOOT, WHITE, flash, puff, spark, wake};
use crate::{
    particles::{Look, Particle, Particles},
    terrain::Going,
};

const TRACK_DUST: Vec3 = Vec3::new(0.56, 0.46, 0.33);
const RUBBER: Vec3 = Vec3::new(0.78, 0.78, 0.80);
const TURF: Vec3 = Vec3::new(0.10, 0.12, 0.035);

/// A tyre on the ground over `dt` seconds.
pub(crate) struct Tyre {
    pub at: Vec3,
    pub normal: Vec3,
    /// How the car moves, and how fast the tyre slides (m/s).
    pub velocity: Vec3,
    pub slip: f32,
    pub going: Going,
    pub wet: f32,
    pub in_water: bool,
    pub snow: f32,
    pub dt: f32,
}

/// Dust, tyre smoke, clods, or spray, by the ground and how the tyre runs.
pub(crate) fn tyre(p: &mut Particles, tyre: &Tyre) {
    let Tyre {
        at,
        normal,
        velocity,
        slip,
        going,
        wet,
        dt,
        ..
    } = *tyre;
    let speed = velocity.length();
    let slide = ((slip - 1.5) / 7.0).clamp(0.0, 1.4);
    let rush = ((speed - 7.0) / 26.0).clamp(0.0, 1.3);
    let back = -velocity.normalize_or_zero();
    if tyre.in_water {
        let count = p.some(at, ((speed - 1.5) / 6.0).clamp(0.0, 3.0) * 26.0 * dt);
        for _ in 0..count {
            wake(p, at, velocity, 0.35 + 0.35 * rush);
        }
        return;
    }
    // Snow flies like dust, wet or dry.
    let dry = (1.0 - wet).max(tyre.snow);
    let loose = going.loose + 0.30 * going.grassy + 0.15 * going.muddy;
    let dust = loose * dry * (0.8 * rush + 1.1 * slide);
    let count = p.some(at, dust * 34.0 * dt);
    let tint = TRACK_DUST.lerp(WHITE, tyre.snow);
    for _ in 0..count {
        let grown = 0.7 + 1.1 * rush + 0.7 * slide;
        p.add(Particle {
            alpha: p.between(0.16, 0.34) * (0.6 + 0.5 * dust.min(1.0)),
            drag: 1.7,
            lift: 0.12,
            spin: p.between(-0.6, 0.6),
            ..puff(
                at + normal * 0.12 + p.ball() * 0.18,
                velocity * p.between(0.12, 0.34) + normal * p.between(0.5, 1.7) + p.ball() * 0.9,
                (0.16, grown * p.between(0.7, 1.2)),
                p.between(1.1, 2.4) + 0.9 * rush,
                tint,
            )
        });
    }
    // Burnt rubber hangs thicker and whiter.
    let count = p.some(at, going.paved * slide * (1.0 - 0.8 * wet) * 40.0 * dt);
    for _ in 0..count {
        p.add(Particle {
            alpha: p.between(0.14, 0.34) * slide.min(1.0),
            drag: 1.4,
            lift: 0.35,
            spin: p.between(-0.5, 0.5),
            ..puff(
                at + normal * 0.08,
                velocity * 0.22 + normal * 0.5 + p.ball() * 0.8,
                (0.14, p.between(0.8, 1.5)),
                p.between(1.2, 2.6),
                RUBBER,
            )
        });
    }
    // Water off a wet road, which hangs behind a fast car as mist.
    let spray = wet * (1.0 - tyre.snow) * (going.paved + 0.35) * (0.9 * rush + 0.4 * slide);
    let count = p.some(at, spray * 34.0 * dt);
    for index in 0..count {
        p.add(Particle {
            alpha: p.between(0.08, 0.2),
            drag: 1.8,
            lift: -0.3,
            ..puff(
                at + normal * 0.15,
                velocity * p.between(0.3, 0.6) + normal * p.between(0.8, 2.2) + p.ball(),
                (0.12, p.between(0.6, 1.2)),
                p.between(0.5, 1.1),
                WHITE * 0.85,
            )
        });
        if index == 0 {
            wake(p, at, velocity, 0.25);
        }
    }
    // Clods of turf and mud, off a tyre that digs in.
    let dug = (going.grassy + 1.6 * going.muddy + 0.5 * going.loose)
        * (slide + 0.15 * rush * going.muddy);
    let count = p.some(at, dug * 11.0 * dt);
    for _ in 0..count {
        p.add(Particle {
            velocity: velocity * 0.45
                + back * slip * 0.35
                + normal * p.between(1.5, 3.5)
                + p.ball(),
            size: (0.07, p.between(0.25, 0.5)),
            life: p.between(0.45, 0.8),
            tint: EARTH.lerp(TURF, going.grassy * 0.7).lerp(WHITE, tyre.snow),
            lift: GRAVITY,
            ..Particle::new(Look::Drops, at + normal * 0.1)
        });
    }
}

/// Dust pressed out from under a car that lands, `blow` 0 to 1.
pub(crate) fn landing(p: &mut Particles, at: Vec3, velocity: Vec3, blow: f32, snow: f32) {
    let count = p.some(at, 10.0 + 14.0 * blow);
    for _ in 0..count {
        let out = p.around();
        p.add(Particle {
            alpha: p.between(0.2, 0.45) * (0.5 + 0.5 * blow),
            drag: 2.8,
            ..puff(
                at + out * 0.9,
                out * p.between(2.0, 5.5) * (0.6 + blow) + velocity * 0.3 + Vec3::Y * 0.5,
                (0.2, p.between(0.8, 1.5) * (0.7 + 0.6 * blow)),
                p.between(1.0, 2.0),
                TRACK_DUST.lerp(WHITE, snow),
            )
        });
    }
}

/// Smoke from under the bonnet of a car with `hurt` (0 to 1) of its
/// durability gone past what it hides, over one frame.
pub(crate) fn failing_engine(p: &mut Particles, at: Vec3, velocity: Vec3, hurt: f32, dt: f32) {
    let count = p.some(at, (5.0 + 14.0 * hurt) * dt);
    for _ in 0..count {
        p.add(Particle {
            alpha: p.between(0.2, 0.35) + 0.25 * hurt,
            drag: 1.2,
            lift: 1.1,
            spin: p.between(-0.5, 0.5),
            ..puff(
                at + p.ball() * 0.2,
                velocity * 0.55 + Vec3::Y * 1.4 + p.ball() * 0.4,
                (0.12, 0.6 + 0.6 * hurt),
                p.between(1.2, 2.2),
                GUN_SMOKE.lerp(SOOT, hurt),
            )
        });
        if hurt > 0.7 {
            p.add(Particle {
                velocity: velocity * 0.98 + Vec3::Y * 0.5,
                size: (0.22, 0.26),
                life: p.between(0.3, 0.5),
                glow: 7.0,
                axis: Vec3::Y * 0.45 - velocity * 0.02,
                ..Particle::new(Look::Flame, at + p.ball() * 0.2 + Vec3::Y * 0.3)
            });
        }
    }
}

/// Burning gas out of a rocket's bell of `radius`, over one frame.
pub(crate) fn exhaust(
    p: &mut Particles,
    at: Vec3,
    way: Vec3,
    velocity: Vec3,
    radius: f32,
    dt: f32,
) {
    let count = p.some(at, 70.0 * dt);
    for _ in 0..count {
        let ago = p.unit() * dt;
        let from = at - velocity * ago;
        p.add(Particle {
            alpha: p.between(0.15, 0.32),
            drag: 2.4,
            lift: 0.3,
            delay: 0.05,
            ..puff(
                from + way * radius * 7.0,
                velocity * 0.35 + way * p.between(5.0, 9.0) + p.ball() * 1.2,
                (radius * 0.9, radius * p.between(4.0, 7.0)),
                p.between(0.8, 1.7),
                GUN_SMOKE * 1.3,
            )
        });
        p.add(Particle {
            velocity: velocity + way * 11.0 + p.ball(),
            size: (radius * 1.3, radius * 0.8),
            life: p.between(0.05, 0.12),
            glow: 9.0,
            axis: way * radius * p.between(3.5, 6.0),
            ..Particle::new(Look::Fire, from + way * radius * 4.0)
        });
        p.add(Particle {
            velocity,
            ..flash(at + way * radius, radius * 3.5, 0.05, FIRELIGHT, 4.0)
        });
    }
}

/// Metal grinding or being hit.
pub(crate) fn metal_sparks(p: &mut Particles, at: Vec3, velocity: Vec3, blow: f32) {
    p.add(flash(at, 0.5 + 0.7 * blow, 0.07, FIRELIGHT, 5.0));
    let count = p.some(at, 6.0 + 20.0 * blow);
    for _ in 0..count {
        let way = velocity * 0.5 + (p.ball() + Vec3::Y * 0.5) * p.between(2.0, 9.0);
        p.add(Particle {
            floor: at.y - 0.6,
            ..spark(at, way, p.between(0.2, 0.7))
        });
    }
}
