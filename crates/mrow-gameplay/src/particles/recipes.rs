//! Effects written as particles: gunfire, impacts, explosions, fires, and
//! what tyres and water throw up. Sizes are in metres; `size` alone is about
//! 1 for a cannon.

mod ghost;
mod ground;
mod water;

use bevy::prelude::*;

use super::{Look, Particle, Particles};

pub(crate) use ghost::*;
pub(crate) use ground::*;
pub(crate) use water::*;

const GRAVITY: f32 = -9.81;
/// Colours of light and of matter, linear.
const FIRELIGHT: Vec3 = Vec3::new(1.0, 0.52, 0.20);
const ARC: Vec3 = Vec3::new(0.30, 0.62, 1.0);
const GUN_SMOKE: Vec3 = Vec3::new(0.62, 0.60, 0.57);
const SOOT: Vec3 = Vec3::new(0.10, 0.095, 0.09);
const DUST: Vec3 = Vec3::new(0.50, 0.40, 0.28);
const EARTH: Vec3 = Vec3::new(0.12, 0.085, 0.05);
const STONE: Vec3 = Vec3::new(0.48, 0.46, 0.43);
const WOOD: Vec3 = Vec3::new(0.52, 0.38, 0.22);
const WHITE: Vec3 = Vec3::new(0.92, 0.95, 0.97);

/// What a round struck, which decides what flies off it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Surface {
    Ground,
    Wood,
    Stone,
    Water,
    /// Burst in the air.
    Air,
}

/// A puff of smoke, dust or mist that starts at `at` and drifts off.
pub(crate) fn puff(at: Vec3, velocity: Vec3, size: (f32, f32), life: f32, tint: Vec3) -> Particle {
    Particle {
        velocity,
        size,
        life,
        tint,
        drag: 2.0,
        ..Particle::new(Look::Puff, at)
    }
}

fn spark(at: Vec3, velocity: Vec3, life: f32) -> Particle {
    Particle {
        velocity,
        size: (0.022, 0.012),
        life,
        glow: 9.0,
        drag: 0.8,
        lift: GRAVITY,
        ..Particle::new(Look::Spark, at)
    }
}

fn flash(at: Vec3, size: f32, life: f32, tint: Vec3, glow: f32) -> Particle {
    Particle {
        size: (size * 0.75, size),
        life,
        tint,
        glow,
        ..Particle::new(Look::Flash, at)
    }
}

/// A shot: a flare, tongues of burning gas out of the barrel, and the smoke
/// that a big gun leaves hanging before it.
pub(crate) fn muzzle_flash(p: &mut Particles, at: Vec3, forward: Vec3, size: f32) {
    let life = 0.045 + size * 0.025;
    p.add(flash(
        at + forward * size * 0.2,
        size * 1.1,
        life,
        FIRELIGHT,
        7.0,
    ));
    p.flare(
        at + forward * size * 0.5,
        FIRELIGHT,
        7.0 + 11.0 * size,
        life * 2.0,
    );
    // One long tongue ahead and shorter ones about it.
    let tongues = 2 + (size * 2.5) as usize;
    for index in 0..tongues {
        let lean = if index == 0 { 0.03 } else { 0.38 };
        let way = (forward + p.ball() * lean).normalize_or(forward);
        let long = size
            * if index == 0 {
                0.85
            } else {
                p.between(0.35, 0.6)
            };
        p.add(Particle {
            velocity: way * size * 7.0,
            size: (long * 0.34, long * 0.55),
            life: life * p.between(0.9, 1.5),
            glow: 8.0,
            axis: way * long,
            ..Particle::new(Look::Fire, at + way * long * 0.8)
        });
    }
    if size > 1.0 {
        // A muzzle brake throws some of it out to both sides.
        let side = forward.any_orthonormal_vector();
        let side = Vec3::new(-forward.z, 0.0, forward.x)
            .try_normalize()
            .unwrap_or(side);
        for way in [side, -side] {
            let way = (way - forward * 0.35).normalize_or(way);
            p.add(Particle {
                velocity: way * size * 5.0,
                size: (size * 0.14, size * 0.28),
                life: life * 1.1,
                glow: 7.0,
                axis: way * size * 0.45,
                ..Particle::new(Look::Fire, at + way * size * 0.4)
            });
        }
    }
    let sparks = p.some(at, size * 5.0);
    for _ in 0..sparks {
        let way = (forward + p.ball() * 0.35) * p.between(14.0, 38.0) * (0.6 + 0.4 * size);
        let life = p.between(0.08, 0.28);
        p.add(spark(at + forward * 0.2, way, life));
    }
}

/// The smoke of a shot, blown ahead and then left to the air.
pub(crate) fn gun_smoke(p: &mut Particles, at: Vec3, forward: Vec3, size: f32) {
    let count = p.some(at, 4.0 + size * 7.0);
    for index in 0..count {
        let ahead = (index as f32 + p.unit()) / count as f32;
        let thrown = forward * size * (1.5 + 11.0 * ahead) + p.ball() * size * 1.8;
        let from = size * p.between(0.20, 0.34);
        p.add(Particle {
            alpha: p.between(0.30, 0.55),
            drag: 4.5,
            lift: 0.35,
            spin: p.between(-0.5, 0.5),
            ..puff(
                at + forward * size * 0.3 + p.ball() * size * 0.12,
                thrown,
                (from, size * p.between(0.6, 1.1)),
                p.between(0.8, 1.4) * (0.7 + size * 0.8),
                GUN_SMOKE,
            )
        });
    }
}

/// White steam off hot barrels.
pub(crate) fn steam(p: &mut Particles, at: Vec3) {
    p.add(Particle {
        alpha: 0.32,
        drag: 1.0,
        lift: 0.8,
        ..puff(
            at,
            Vec3::Y * 1.2 + p.ball() * 0.4,
            (0.05, 0.45),
            p.between(0.7, 1.3),
            WHITE,
        )
    });
}

/// Electricity crackling at a point.
pub(crate) fn arc_spark(p: &mut Particles, at: Vec3, size: f32) {
    p.add(flash(at, size * 4.0, 0.06, ARC, 7.0));
    let way = p.ball() * size * 3.0;
    bolt(p, at, at + way, size * 0.35);
}

/// The flash of a railgun: cold light and a ring of split air.
pub(crate) fn rail_flash(p: &mut Particles, at: Vec3, forward: Vec3, power: f32) {
    p.add(flash(at, 1.0 + 1.6 * power, 0.14, ARC, 9.0));
    p.flare(at, ARC, 10.0 + 18.0 * power, 0.22);
    p.add(Particle {
        size: (0.15, 0.7 + 1.1 * power),
        life: 0.28,
        tint: Vec3::new(0.7, 0.85, 1.0),
        alpha: 0.5,
        glow: 0.6,
        axis: forward,
        ..Particle::new(Look::Ring, at + forward * 0.4)
    });
    let count = p.some(at, 10.0 * power);
    for _ in 0..count {
        let way = (forward * 0.8 + p.ball()) * p.between(6.0, 18.0);
        p.add(Particle {
            tint: Vec3::new(0.35, 0.8, 3.0),
            ..spark(at, way, p.between(0.1, 0.35))
        });
    }
}

/// A railgun's beam, with the mist it leaves along its way.
pub(crate) fn beam(p: &mut Particles, from: Vec3, to: Vec3, power: f32) {
    let half = (to - from) * 0.5;
    p.add(Particle {
        size: (0.25 + 0.55 * power, 0.35 + 0.7 * power),
        life: 0.35 + 0.35 * power.min(1.5),
        tint: ARC,
        glow: 9.0,
        axis: half,
        ..Particle::new(Look::Beam, from + half)
    });
    let length = half.length() * 2.0;
    let way = half.normalize_or(Vec3::Y);
    // Denser near the gun, where it is looked at.
    let mut far = 1.5;
    while far < length.min(260.0) && power > 0.12 {
        let at = from + way * far + p.ball() * 0.15;
        p.add(Particle {
            alpha: 0.22,
            drag: 1.0,
            delay: 0.04,
            ..puff(
                at,
                p.ball() * 0.7 + Vec3::Y * 0.3,
                (0.10 + 0.1 * power, 0.5 + 0.5 * power),
                p.between(0.8, 1.8),
                Vec3::new(0.75, 0.88, 1.0),
            )
        });
        far += 1.2 + far * 0.10;
    }
}

/// A jagged bolt of lightning.
pub(crate) fn arc(p: &mut Particles, from: Vec3, to: Vec3) {
    bolt(p, from, to, 0.28);
    let side = p.ball() * from.distance(to) * 0.3;
    let start = from.lerp(to, p.between(0.3, 0.6));
    bolt(p, start, start.lerp(to, 0.5) + side, 0.14);
    p.add(flash(to, 1.3, 0.14, ARC, 7.0));
    p.flare(to, ARC, 14.0, 0.2);
}

fn bolt(p: &mut Particles, from: Vec3, to: Vec3, wide: f32) {
    let length = from.distance(to);
    let steps = (length / 0.9).clamp(3.0, 10.0) as usize;
    // It goes out all at once.
    let life = p.between(0.13, 0.2);
    let mut last = from;
    for step in 1..=steps {
        let share = step as f32 / steps as f32;
        let bend = if step == steps {
            Vec3::ZERO
        } else {
            p.ball() * (length * 0.13).min(1.4)
        };
        let next = from.lerp(to, share) + bend;
        p.add(Particle {
            size: (wide, wide),
            life,
            tint: ARC,
            glow: 12.0,
            axis: (next - last) * 0.51,
            ..Particle::new(Look::Beam, (last + next) * 0.5)
        });
        last = next;
    }
}

/// Where a round struck; `size` is about 1 for a machine gun's.
pub(crate) fn impact(p: &mut Particles, at: Vec3, normal: Vec3, surface: Surface, size: f32) {
    let off = at + normal * 0.06;
    let (tint, crumbs, sparks) = match surface {
        Surface::Water => return splash(p, at, 0.55 * size),
        Surface::Air => return p.add(flash(at, 0.5 * size, 0.07, FIRELIGHT, 5.0)),
        Surface::Ground => (DUST, EARTH, 0.6),
        Surface::Wood => (WOOD, WOOD * 0.7, 0.4),
        Surface::Stone => (STONE, STONE * 0.6, 6.0),
    };
    p.add(flash(off, 0.30 * size, 0.05, FIRELIGHT, 6.0));
    let count = p.some(at, sparks * size.min(3.0));
    for _ in 0..count {
        let way = (normal * 0.7 + p.ball()) * p.between(3.0, 13.0);
        p.add(Particle {
            floor: at.y,
            ..spark(off, way, p.between(0.15, 0.5))
        });
    }
    // A spout of dust along the normal, and what it leaves hanging.
    let count = p.some(at, 2.5 + size);
    for index in 0..count {
        let fast = (index + 1) as f32 / count as f32;
        let reach = size * (0.25 + 0.55 * fast);
        p.add(Particle {
            alpha: p.between(0.35, 0.6),
            drag: 5.0,
            lift: -0.4,
            ..puff(
                off,
                normal * (1.0 + 6.0 * fast) * size.sqrt() + p.ball() * 0.9,
                (0.05 * size, reach),
                p.between(0.5, 1.0) + 0.25 * size,
                tint,
            )
        });
    }
    p.add(Particle {
        velocity: normal * 3.2 * size.sqrt() + p.ball() * 0.5,
        size: (0.08 * size, 0.55 * size),
        life: 0.4 + 0.1 * size,
        tint: crumbs,
        lift: GRAVITY,
        ..Particle::new(Look::Drops, off)
    });
}

/// A shell bursting: a flash, a fireball that chokes in its own smoke, sparks
/// and burning lumps trailing smoke, a skirt of dust racing out along the
/// ground, and a column that hangs for a while.
pub(crate) fn explosion(p: &mut Particles, at: Vec3, normal: Vec3, radius: f32) {
    let r = radius.max(0.5);
    let root = r.sqrt();
    p.add(flash(at + normal * r * 0.2, r * 2.6, 0.16, FIRELIGHT, 10.0));
    p.flare(
        at + normal * r * 0.6,
        FIRELIGHT,
        12.0 + r * 8.0,
        0.35 + 0.08 * r,
    );
    p.add(Particle {
        velocity: normal * r * 0.5,
        size: (r * 0.9, r * 2.0),
        life: 1.1 + 0.28 * r,
        glow: 9.0,
        drag: 0.8,
        lift: 0.5,
        ..Particle::new(Look::Blast, at + normal * r * 0.4)
    });
    let lobes = p.some(at, 1.5 + 0.4 * r).min(4);
    for _ in 0..lobes {
        let lean = p.around();
        p.add(Particle {
            velocity: (lean + normal * 0.6) * r * 0.9,
            size: (r * 0.4, r * p.between(0.9, 1.3)),
            delay: p.between(0.02, 0.10),
            life: p.between(0.8, 1.2) + 0.2 * r,
            glow: 8.0,
            drag: 1.8,
            lift: 0.8,
            ..Particle::new(Look::Blast, at + (lean * 0.5 + normal * 0.3) * r)
        });
    }
    // The blast pressing the air out over the ground.
    p.add(Particle {
        size: (r * 0.4, r * 2.6),
        life: 0.30,
        tint: Vec3::splat(0.9),
        alpha: 0.35,
        axis: normal,
        ..Particle::new(Look::Ring, at + normal * 0.25)
    });
    let count = p.some(at, 10.0 + r * 7.0);
    for _ in 0..count {
        let way = (normal * 0.8 + p.ball()) * p.between(5.0, 15.0) * (0.7 + 0.35 * root);
        let life = p.between(0.4, 1.3);
        p.add(Particle {
            floor: at.y,
            ..spark(at, way, life)
        });
    }
    let count = p.some(at, 9.0 + r * 1.5);
    for index in 0..count {
        let turn = (index as f32 + p.unit()) / count as f32 * std::f32::consts::TAU;
        let out = Quat::from_axis_angle(normal, turn) * normal.any_orthonormal_vector();
        p.add(Particle {
            alpha: p.between(0.4, 0.7),
            drag: 3.2,
            lift: 0.25,
            ..puff(
                at + out * r * 0.3 + normal * 0.2,
                out * r * p.between(3.5, 6.0) + normal * p.between(0.3, 1.4),
                (r * 0.20, r * p.between(0.6, 1.0)),
                p.between(1.4, 2.6) + 0.2 * r,
                DUST,
            )
        });
    }
    let count = p.some(at, 4.0 + r);
    for _ in 0..count {
        let way = (normal * 1.5 + p.ball()) * (3.0 + 2.6 * root);
        p.add(Particle {
            velocity: way,
            size: (r * 0.12, r * p.between(0.5, 0.9)),
            life: p.between(0.7, 1.2),
            tint: EARTH,
            lift: GRAVITY,
            spin: p.between(-1.0, 1.0),
            ..Particle::new(Look::Drops, at + normal * 0.3)
        });
    }
    // Smoke that outlives the fire.
    let count = p.some(at, 4.0 + r * 0.8);
    for index in 0..count {
        let high = index as f32 / count as f32;
        p.add(Particle {
            alpha: p.between(0.35, 0.6),
            drag: 0.9,
            lift: 0.5,
            delay: 0.25 + 0.5 * high,
            spin: p.between(-0.25, 0.25),
            ..puff(
                at + normal * r * (0.4 + high) + p.ball() * r * 0.4,
                normal * (0.8 + 1.6 * high) * root + p.ball() * 0.6,
                (r * 0.45, r * p.between(1.1, 1.7)),
                p.between(2.8, 4.5) + 0.4 * r,
                SOOT.lerp(GUN_SMOKE, p.unit() * 0.5),
            )
        });
    }
    let count = p.some(at, 1.0 + r * 0.9).min(7);
    for _ in 0..count {
        let way = (normal * 1.3 + p.ball()).normalize_or(normal) * p.between(6.0, 11.0) * root;
        lump(p, at, way, r);
    }
}

/// A burning lump thrown out of an explosion, and the smoke along its arc.
fn lump(p: &mut Particles, at: Vec3, way: Vec3, r: f32) {
    const STEP: f32 = 0.055;
    let steps = p.some(at, 13.0);
    for step in 0..steps {
        let time = step as f32 * STEP;
        let share = step as f32 / steps as f32;
        let place = at + way * time + Vec3::Y * (0.5 * GRAVITY * time * time);
        if place.y < at.y - 0.2 {
            break;
        }
        let wide = r.sqrt() * 0.24 * (1.2 - share);
        p.add(Particle {
            alpha: 0.75 * (1.1 - share),
            delay: time,
            drag: 1.5,
            lift: 0.2,
            ..puff(
                place,
                way * 0.06,
                (wide, wide * 2.8),
                p.between(0.9, 1.7),
                SOOT * 1.6,
            )
        });
        if share < 0.6 {
            p.add(Particle {
                size: (wide * 1.1, wide * 0.6),
                delay: time,
                life: 0.16,
                glow: 7.0,
                ..Particle::new(Look::Fire, place)
            });
        }
    }
}

/// A bomblet's small burst.
pub(crate) fn pop(p: &mut Particles, at: Vec3, radius: f32) {
    p.add(flash(at, radius * 1.3, 0.09, FIRELIGHT, 7.0));
    p.flare(at + Vec3::Y * 0.3, FIRELIGHT, 6.0 + 3.0 * radius, 0.18);
    p.add(Particle {
        velocity: Vec3::Y,
        size: (radius * 0.4, radius * 0.95),
        life: 0.75,
        glow: 8.0,
        ..Particle::new(Look::Blast, at + Vec3::Y * radius * 0.2)
    });
    let count = p.some(at, 3.0);
    for _ in 0..count {
        p.add(Particle {
            alpha: 0.45,
            delay: 0.1,
            ..puff(
                at,
                Vec3::Y + p.ball() * 2.5,
                (radius * 0.2, radius * 0.7),
                p.between(1.0, 1.8),
                DUST,
            )
        });
        p.add(spark(
            at,
            (Vec3::Y * 0.6 + p.ball()) * 9.0,
            p.between(0.2, 0.5),
        ));
    }
}

/// A wave of dust racing out along the ground.
pub(crate) fn ring(p: &mut Particles, at: Vec3, radius: f32) {
    p.add(flash(
        at + Vec3::Y * 0.5,
        radius * 0.5,
        0.12,
        Vec3::ONE,
        3.0,
    ));
    p.add(Particle {
        size: (radius * 0.1, radius * 1.1),
        life: 0.5,
        tint: DUST * 1.5,
        alpha: 0.8,
        axis: Vec3::Y,
        ..Particle::new(Look::Ring, at + Vec3::Y * 0.25)
    });
    let count = p.some(at, 22.0);
    for index in 0..count {
        let turn = (index as f32 + p.unit()) / count as f32 * std::f32::consts::TAU;
        let out = Vec3::new(turn.cos(), 0.0, turn.sin());
        p.add(Particle {
            alpha: 0.5,
            drag: 3.0,
            ..puff(
                at + out * radius * 0.15 + Vec3::Y * 0.3,
                out * radius * 2.9 + Vec3::Y * p.unit(),
                (radius * 0.05, radius * 0.2),
                p.between(0.9, 1.6),
                DUST,
            )
        });
    }
}

/// What a fire of `size` metres sends up in a moment: flames, smoke now and
/// then, and embers.
pub(crate) fn flames(p: &mut Particles, at: Vec3, size: f32) {
    let place = at + p.ball() * Vec3::new(0.45, 0.1, 0.45) * size;
    let high = size * p.between(0.7, 1.15);
    p.add(Particle {
        velocity: Vec3::Y * 0.4,
        size: (high * 0.5, high * 0.55),
        life: p.between(0.5, 0.9),
        glow: 7.0,
        axis: Vec3::Y * high,
        ..Particle::new(Look::Flame, place + Vec3::Y * high * 0.8)
    });
    if p.unit() < 0.35 {
        p.add(Particle {
            alpha: p.between(0.25, 0.5),
            drag: 0.4,
            lift: 0.3,
            spin: p.between(-0.3, 0.3),
            ..puff(
                place + Vec3::Y * size * 1.5,
                Vec3::Y * p.between(1.6, 2.6) + p.ball() * 0.5,
                (size * 0.3, size * p.between(1.0, 1.6)),
                p.between(2.2, 3.8),
                SOOT.lerp(GUN_SMOKE, 0.3),
            )
        });
    }
    if p.unit() < 0.3 {
        ember(p, place + Vec3::Y * size * 0.6, Vec3::Y * 2.5);
    }
    if p.unit() < 0.12 {
        p.flare(at + Vec3::Y * size, FIRELIGHT, 7.0 + 4.0 * size, 0.7);
    }
}

/// A glowing speck that the air carries off.
pub(crate) fn ember(p: &mut Particles, at: Vec3, drift: Vec3) {
    p.add(Particle {
        velocity: drift + p.ball() * 1.2,
        size: (0.03, 0.01),
        lift: 0.6,
        drag: 1.2,
        glow: 7.0,
        ..spark(at, Vec3::ZERO, p.between(0.6, 1.6))
    });
}

/// The burning tail of a falling shell, over one frame's flight.
pub(crate) fn shell_trail(p: &mut Particles, from: Vec3, to: Vec3) {
    let length = from.distance(to);
    let way = (to - from).normalize_or(Vec3::NEG_Y);
    p.add(Particle {
        size: (0.22, 0.1),
        life: 0.09,
        glow: 8.0,
        axis: way * (length * 0.5 + 0.5),
        ..Particle::new(Look::Fire, (from + to) * 0.5)
    });
    let count = (length / 0.8).ceil().clamp(1.0, 8.0);
    for index in 0..count as usize {
        let place = from + way * length * (index as f32 + p.unit()) / count;
        p.add(Particle {
            alpha: 0.4,
            ..puff(
                place,
                p.ball() * 0.5,
                (0.12, 0.7),
                p.between(1.2, 2.2),
                GUN_SMOKE,
            )
        });
    }
}
