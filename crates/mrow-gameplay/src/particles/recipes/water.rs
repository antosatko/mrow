//! Water thrown up: splashes, wakes, and where a waterfall lands.

use bevy::prelude::*;

use super::{GRAVITY, WHITE, puff};
use crate::particles::{Look, Particle, Particles};

fn drops(at: Vec3, velocity: Vec3, size: (f32, f32), life: f32) -> Particle {
    Particle {
        velocity,
        size,
        life,
        tint: WHITE,
        alpha: 0.85,
        lift: GRAVITY,
        ..Particle::new(Look::Drops, at)
    }
}

/// Foam running out over the water.
fn foam(at: Vec3, size: (f32, f32), life: f32) -> Particle {
    Particle {
        size,
        life,
        tint: WHITE,
        alpha: 0.6,
        axis: Vec3::Y,
        ..Particle::new(Look::Ring, at)
    }
}

/// Something falling into water: a crown, the spout that follows, mist and
/// rings of foam. `size` is 1 for a car, 2 to 3 for a ship's shell.
pub(crate) fn splash(p: &mut Particles, at: Vec3, size: f32) {
    let root = size.sqrt();
    p.add(foam(
        at + Vec3::Y * 0.06,
        (0.2 * size, 2.2 * size),
        0.9 + 0.5 * size,
    ));
    p.add(Particle {
        delay: 0.18,
        alpha: 0.4,
        ..foam(
            at + Vec3::Y * 0.07,
            (0.1 * size, 1.5 * size),
            1.2 + 0.5 * size,
        )
    });
    let count = p.some(at, 5.0 + 7.0 * size);
    for _ in 0..count {
        let out = p.around();
        let up = p.between(3.0, 6.0) * root;
        p.add(drops(
            at + out * 0.3 * size,
            out * p.between(1.5, 3.2) * root + Vec3::Y * up,
            (0.12 * size, p.between(0.5, 0.9) * size),
            up / 6.0 + 0.25,
        ));
        p.add(Particle {
            alpha: p.between(0.6, 0.9),
            drag: 0.8,
            lift: GRAVITY * 0.9,
            look: Look::Spray,
            ..puff(
                at + out * 0.35 * size,
                out * p.between(1.8, 3.4) * root + Vec3::Y * up * 0.85,
                (0.12 * size, p.between(0.45, 0.7) * size),
                up / 7.0 + 0.2,
                WHITE,
            )
        });
    }
    let count = p.some(at, 5.0 + 12.0 * size);
    for index in 0..count {
        let high = (index as f32 + p.unit()) / count as f32;
        p.add(Particle {
            alpha: p.between(0.7, 0.95),
            drag: 0.5,
            lift: GRAVITY * 0.8,
            look: Look::Spray,
            ..puff(
                at + p.ball() * 0.25 * size,
                Vec3::Y * (1.5 + 9.5 * high) * root + p.ball() * (1.3 - high) * root * 1.4,
                (0.14 * size, (0.85 - 0.35 * high) * size),
                (0.6 + 0.7 * high) * (0.6 + 0.4 * root),
                WHITE,
            )
        });
    }
    let count = p.some(at, 2.0 + 2.0 * size);
    for _ in 0..count {
        p.add(Particle {
            alpha: 0.16,
            delay: 0.3 * root,
            drag: 0.6,
            lift: -0.15,
            ..puff(
                at + Vec3::Y * size + p.ball() * size,
                p.ball() * 0.8,
                (0.6 * size, 1.9 * size),
                2.0 + size,
                WHITE,
            )
        });
    }
}

/// What a wheel throws up as it runs through water.
pub(crate) fn wake(p: &mut Particles, at: Vec3, velocity: Vec3, size: f32) {
    let way = velocity * p.between(0.35, 0.65) + p.ball() * 1.8;
    p.add(drops(
        at,
        way + Vec3::Y * p.between(1.5, 3.5),
        (0.1, size * p.between(0.8, 1.5)),
        0.55,
    ));
    p.add(Particle {
        alpha: 0.6,
        lift: GRAVITY * 0.6,
        look: Look::Spray,
        ..puff(
            at,
            way * 0.8 + Vec3::Y * 1.6,
            (0.12, size * 1.6),
            p.between(0.4, 0.8),
            WHITE,
        )
    });
}

/// Where a waterfall `wide` across and `high` metres high lands, over `dt`
/// seconds: `out` points away from the rock, as long as 1.
pub(crate) fn waterfall(p: &mut Particles, foot: Vec3, out: Vec3, wide: f32, high: f32, dt: f32) {
    let across = Vec3::new(-out.z, 0.0, out.x);
    let force = (high / 45.0).clamp(0.45, 1.4);
    let spot = |p: &Particles| {
        let along = p.between(-0.5, 0.5) * wide;
        foot + across * along + out * p.between(-0.5, 2.2)
    };
    // Water bursting up from the sea.
    let count = p.some(foot, wide * 3.4 * force * dt);
    for _ in 0..count {
        let at = spot(p);
        let up = p.between(3.5, 8.0) * force;
        let way = out * p.between(0.5, 3.6) + across * p.between(-1.6, 1.6);
        p.add(drops(
            at,
            way + Vec3::Y * up,
            (0.3, p.between(1.0, 2.0) * force),
            up / 6.5 + 0.2,
        ));
        p.add(Particle {
            alpha: p.between(0.6, 0.9),
            drag: 0.6,
            lift: GRAVITY * 0.6,
            look: Look::Spray,
            ..puff(
                at,
                way + Vec3::Y * up * 0.9,
                (0.4, p.between(1.2, 2.3) * force),
                p.between(0.9, 1.5),
                WHITE,
            )
        });
    }
    // The boil at its foot, which hides where the water meets the sea.
    let count = p.some(foot, wide * 4.5 * dt);
    for _ in 0..count {
        let at = spot(p) + Vec3::Y * 0.4;
        p.add(Particle {
            alpha: p.between(0.55, 0.85),
            drag: 1.0,
            ..puff(
                at,
                out * p.between(0.8, 2.6) + across * p.between(-1.0, 1.0) + Vec3::Y * 0.7,
                (0.7, p.between(1.7, 2.8) * force),
                p.between(1.2, 2.2),
                WHITE,
            )
        });
    }
    // Vapour that the falling water's wind blows out and up.
    let count = p.some(foot, wide * 0.8 * force * dt);
    for _ in 0..count {
        let at = spot(p) + Vec3::Y * p.between(0.5, 3.0);
        p.add(Particle {
            alpha: p.between(0.10, 0.22),
            drag: 0.35,
            lift: 0.12,
            spin: p.between(-0.15, 0.15),
            ..puff(
                at,
                out * p.between(1.2, 3.4)
                    + across * p.between(-1.4, 1.4)
                    + Vec3::Y * p.between(0.6, 2.2),
                (1.5, p.between(5.0, 9.0) * force),
                p.between(4.0, 7.5),
                WHITE,
            )
        });
    }
    // Foam carried off over the sea.
    let count = p.some(foot, wide * 0.35 * dt);
    for _ in 0..count {
        let at = spot(p) + out * p.between(0.5, 3.0) + Vec3::Y * 0.08;
        p.add(Particle {
            velocity: out * p.between(0.5, 1.2),
            alpha: 0.45,
            ..foam(at, (0.6, p.between(2.5, 5.0) * force), p.between(2.0, 3.5))
        });
    }
}

/// A wave bursting on a rock at `foot`: `out` points away from the rock, as
/// long as 1; `size` is about 1 for a good wave, 2 for a great one.
pub(crate) fn breaker(p: &mut Particles, foot: Vec3, out: Vec3, size: f32) {
    let across = Vec3::new(-out.z, 0.0, out.x);
    let root = size.sqrt();
    let wide = 2.2 + 2.4 * size;
    // The sheet that shoots up the face, highest in its middle.
    let count = p.some(foot, 7.0 + 13.0 * size);
    for _ in 0..count {
        let along = p.between(-1.0, 1.0);
        let middle = 1.0 - along * along;
        let up = (2.5 + 7.5 * p.unit() * (0.35 + 0.65 * middle)) * root;
        let way = across * (along * 1.8 + p.between(-0.6, 0.6)) + out * p.between(-0.4, 2.4);
        let at = foot + across * along * wide * 0.5 + out * p.between(-0.5, 0.6);
        p.add(Particle {
            alpha: p.between(0.65, 0.95),
            delay: p.unit() * 0.22,
            drag: 0.45,
            lift: GRAVITY * 0.85,
            look: Look::Spray,
            ..puff(
                at,
                way + Vec3::Y * up,
                (0.35 * root, p.between(0.9, 1.7) * root),
                up / 7.5 + p.between(0.35, 0.6),
                WHITE,
            )
        });
    }
    // Drops flung farther, falling back into the sea.
    let count = p.some(foot, 4.0 + 7.0 * size);
    for _ in 0..count {
        let along = p.between(-1.0, 1.0);
        let up = p.between(4.0, 10.5) * root;
        p.add(Particle {
            delay: p.unit() * 0.25,
            ..drops(
                foot + across * along * wide * 0.5,
                across * along * 2.6 + out * p.between(0.3, 4.2) + Vec3::Y * up,
                (0.3, p.between(0.9, 1.9) * root),
                up / 6.0 + 0.3,
            )
        });
    }
    // The boil at the foot, and vapour that hangs after a great wave.
    let count = p.some(foot, 3.0 + 3.0 * size);
    for _ in 0..count {
        let at = foot + across * p.between(-0.6, 0.6) * wide + out * p.between(-0.2, 1.6);
        p.add(Particle {
            alpha: p.between(0.45, 0.75),
            drag: 1.2,
            ..puff(
                at + Vec3::Y * 0.3,
                out * p.between(0.6, 2.4) + Vec3::Y * p.between(0.6, 1.6),
                (0.6 * root, p.between(1.4, 2.4) * root),
                p.between(1.0, 1.9),
                WHITE,
            )
        });
    }
    let count = p.some(foot, 1.6 * size);
    for _ in 0..count {
        p.add(Particle {
            alpha: p.between(0.08, 0.17),
            delay: 0.25,
            drag: 0.4,
            lift: 0.05,
            spin: p.between(-0.2, 0.2),
            ..puff(
                foot + across * p.between(-0.5, 0.5) * wide + Vec3::Y * p.between(1.0, 3.5) * root,
                out * p.between(0.6, 1.8) + Vec3::Y * p.between(0.8, 1.8),
                (1.2 * root, p.between(3.2, 5.2) * root),
                p.between(2.5, 4.2),
                WHITE,
            )
        });
    }
}

/// Water driven out of a blowhole at `mouth`, over `dt` seconds: `force`
/// falls from 1 to 0 as it spends itself.
pub(crate) fn spout(p: &mut Particles, mouth: Vec3, force: f32, dt: f32) {
    let count = p.some(mouth, 70.0 * force * dt);
    for _ in 0..count {
        let up = p.between(9.0, 17.5) * force.sqrt();
        let spread = p.ball() * Vec3::new(1.3, 0.0, 1.3);
        p.add(Particle {
            alpha: p.between(0.7, 0.95),
            drag: 0.35,
            lift: GRAVITY * 0.9,
            look: Look::Spray,
            ..puff(
                mouth + spread * 0.35,
                spread + Vec3::Y * up,
                (0.45, p.between(1.1, 2.1)),
                up / 6.5 + 0.3,
                WHITE,
            )
        });
    }
    let count = p.some(mouth, 26.0 * force * dt);
    for _ in 0..count {
        let way = p.around() * p.between(0.6, 3.4) + Vec3::Y * p.between(8.0, 15.0) * force.sqrt();
        p.add(drops(mouth, way, (0.3, p.between(1.0, 2.0)), 2.1));
    }
    let count = p.some(mouth, 7.0 * force * dt);
    for _ in 0..count {
        p.add(Particle {
            alpha: p.between(0.10, 0.2),
            drag: 0.5,
            spin: p.between(-0.2, 0.2),
            ..puff(
                mouth + Vec3::Y * p.between(2.0, 9.0),
                p.ball() * 1.2 + Vec3::Y * 1.6,
                (1.2, p.between(3.5, 6.0)),
                p.between(2.5, 4.5),
                WHITE,
            )
        });
    }
}
