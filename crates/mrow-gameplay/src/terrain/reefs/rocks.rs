//! Which rocks the Reefs have and where: the cliff's face, stacks and
//! arches, the ribs of the reef in rows off the headland, basalt, a
//! blowhole, and boulders. The gun keeps its view of the wrecks, and the
//! pier the water round it.

use std::f32::consts::TAU;

use bevy::prelude::*;

use super::{
    WATER_LEVEL,
    basalt::{self, Field},
    boulders::{self, Heap},
    crag::{Crag, Grain, Pillar, Rib, Span, Stack, Standing},
    ground::Ground,
    layout::{Layout, from_line},
};
use crate::terrain::{
    SplitMix,
    solids::{
        noise::{between, lerp},
        surface::{self, Shape},
    },
};

/// How far out to sea rocks stand from the shore, in metres.
const OUT: (f32, f32) = (30.0, 235.0);

/// A rock that is built on its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Part {
    Crag(usize),
    Basalt(usize),
    Heap(usize),
}

/// Where the sea spouts out of the rock.
#[derive(Clone, Copy, Debug)]
pub(super) struct Blowhole {
    pub at: Vec2,
    pub top: f32,
}

pub(super) struct Rocks {
    seed: u32,
    pub grain: Grain,
    pub crags: Vec<Crag>,
    pub basalt: Vec<Field>,
    pub heaps: Vec<Heap>,
    pub blowhole: Option<Blowhole>,
}

/// What must stay clear of rocks, and what already stands.
struct Room<'a> {
    ground: &'a Ground,
    layout: &'a Layout,
    taken: Vec<(Vec2, f32)>,
}

impl Room<'_> {
    /// Whether a rock `r` wide may stand at `at`, `apart` from the others.
    fn has(&self, at: Vec2, r: f32, apart: f32) -> bool {
        let Layout { pier, wrecks, .. } = self.layout;
        let gun = pier.end();
        wrecks.iter().all(|(_, ship, _)| {
            from_line(at, gun, *ship) > r + 15.0 && ship.distance(at) > r + 55.0
        }) && from_line(at, pier.root, gun) > r + 27.0
            && (self.taken.iter()).all(|(other, wide)| other.distance(at) > wide + r + apart)
            && at.x.abs() + r < 455.0
            && self.ground.coast(at.x) + 4.0 < at.y - r * 0.4
    }
}

/// A pillar with broken faces.
fn pillar(rng: &mut SplitMix, at: Vec2, r: f32, top: f32) -> Pillar {
    let count = 5 + rng.next() % 3;
    let turn = rng.unit() * TAU;
    let faces = (0..count)
        .map(|k| {
            let angle = turn + (k as f32 + between(rng, -0.25, 0.25)) / count as f32 * TAU;
            (Vec2::from_angle(angle), between(rng, 0.76, 1.08))
        })
        .collect();
    Pillar {
        at,
        r,
        top,
        lean: Vec2::from_angle(rng.unit() * TAU) * rng.unit() * r * 0.18,
        faces,
        taper: between(rng, 0.62, 0.86),
    }
}

fn alone(pillar: Pillar) -> Crag {
    Crag::stack(Stack {
        pillars: vec![pillar],
        spans: Vec::new(),
        shaft: None,
    })
}

impl Rocks {
    pub fn new(seed: u32, ground: &Ground, layout: &Layout) -> Self {
        let mut rng = SplitMix::new(seed, IVec2::new(17, -9));
        let rng = &mut rng;
        let grain = Grain::new(seed);
        let mut crags = Crag::cliffs(ground);
        let mut room = Room {
            ground,
            layout,
            taken: Vec::new(),
        };
        // The way from the cove to the headland.
        let toward = (ground.head - ground.cove).signum();

        // Basalt first: the causeway from the cove's side by the headland,
        // and the wall it breaks out of.
        let from = ground.cove + toward * 45.0;
        let way = Vec2::new(toward * between(rng, 0.10, 0.28), 1.0).normalize();
        let from = Vec2::new(from, ground.coast(from) - 3.0);
        let long = between(rng, 58.0, 72.0);
        let mut basalt = vec![Field::Causeway { from, way, long }];
        let near = ground.cove + toward * 52.0;
        let far = ground.head - toward * 6.0;
        if (far - near) * toward > 12.0 {
            basalt.push(Field::Wall {
                from: near.min(far),
                to: near.max(far),
            });
        }
        for step in 0..=5 {
            let at = from + way * long * step as f32 / 5.0;
            room.taken.push((at, 12.0));
        }

        // An arch off the headland's tip, out to a stack of its own.
        let tip = Vec2::new(ground.head, ground.coast(ground.head));
        for turn in [-toward * 0.3, -toward * 0.75, 0.05, toward * 0.4] {
            let out = Vec2::new(turn.sin(), turn.cos());
            let r = between(rng, 7.0, 8.5);
            let reach = between(rng, 25.0, 29.0) + r * 0.4;
            let shore = Vec2::new(tip.x + out.x * 5.0, ground.coast(tip.x + out.x * 5.0) - 6.0);
            let at = shore + out * reach;
            if !room.has(at, r, 4.0) {
                continue;
            }
            let top = WATER_LEVEL + between(rng, 17.0, 21.0);
            let span = Span {
                a: shore.extend(WATER_LEVEL + 9.0).xzy(),
                b: at.extend(WATER_LEVEL + 10.0).xzy(),
                rise: 2.0,
                thick: 3.1,
            };
            crags.push(Crag::stack(Stack {
                pillars: vec![pillar(rng, at, r, top)],
                spans: vec![span],
                shaft: None,
            }));
            room.taken.push((at, r));
            break;
        }

        // The blowhole's shelf, against the cliff on the cove's other side.
        let mut blowhole = None;
        for _ in 0..30 {
            let x = ground.cove - toward * between(rng, 56.0, 84.0);
            let at = Vec2::new(x, ground.coast(x) + between(rng, 2.0, 5.0));
            let caves = ground.caves.iter();
            if !caves.map(|cave| (cave.x - x).abs()).all(|off| off > 15.0) {
                continue;
            }
            let top = WATER_LEVEL + between(rng, 3.4, 4.4);
            let mut shelf = pillar(rng, at, 9.0, top);
            (shelf.lean, shelf.taper) = (Vec2::ZERO, 0.95);
            let shaft = at + Vec2::new(0.0, 2.4);
            crags.push(Crag::stack(Stack {
                pillars: vec![shelf],
                spans: Vec::new(),
                shaft: Some((shaft, 1.15)),
            }));
            room.taken.push((at, 11.0));
            blowhole = Some(Blowhole { at: shaft, top });
            break;
        }

        // Out at sea: a great arch between two stacks, then single stacks,
        // every third of them of basalt, with stumps close about them.
        let sea = |rng: &mut SplitMix, near: f32| {
            let x = (rng.unit() - 0.5) * 840.0;
            let out = lerp(near, OUT.1, rng.unit().powf(1.35));
            Vec2::new(x, ground.coast(x) + out)
        };
        for _ in 0..200 {
            let at = sea(rng, 60.0);
            let along = Vec2::from_angle(between(rng, -0.7, 0.7));
            let half = between(rng, 14.0, 17.0);
            if !room.has(at, half + 12.0, 10.0) {
                continue;
            }
            let (a, b) = (at - along * half, at + along * half);
            let (big, small) = (between(rng, 10.0, 12.0), between(rng, 7.0, 8.5));
            let high = WATER_LEVEL + between(rng, 12.0, 14.5);
            crags.push(Crag::stack(Stack {
                pillars: vec![
                    pillar(rng, a, big, WATER_LEVEL + 29.0),
                    pillar(rng, b, small, WATER_LEVEL + 21.0),
                ],
                spans: vec![Span {
                    a: a.extend(high).xzy(),
                    b: b.extend(high - 1.0).xzy(),
                    rise: 3.0,
                    thick: 3.4,
                }],
                shaft: None,
            }));
            room.taken.push((at, half + 12.0));
            break;
        }
        let count = 9 + rng.next() % 4;
        let mut stood = 0;
        for _ in 0..count * 14 {
            if stood == count {
                break;
            }
            let at = sea(rng, OUT.0);
            let r = between(rng, 5.0, 12.5);
            if !room.has(at, r, 11.0) {
                continue;
            }
            stood += 1;
            let top = WATER_LEVEL + 6.0 + r * between(rng, 1.1, 2.3);
            room.taken.push((at, r));
            if stood % 3 == 1 {
                let top = top.min(WATER_LEVEL + 27.0);
                basalt.push(Field::Stack { at, r, top });
                continue;
            }
            let mut pillars = vec![pillar(rng, at, r, top.min(WATER_LEVEL + 34.0))];
            for _ in 0..1 + rng.next() % 3 {
                let small = r * between(rng, 0.22, 0.45);
                let away = r * 1.1 + small * between(rng, 0.8, 1.7);
                let beside = at + Vec2::from_angle(rng.unit() * TAU) * away;
                let share = between(rng, 0.12, 0.55);
                let top = lerp(WATER_LEVEL + 1.5, top, share);
                if room.has(beside, small, -r * 3.0) {
                    pillars.push(pillar(rng, beside, small, top));
                }
            }
            crags.extend(pillars.into_iter().map(alone));
        }

        // The reefs: ribs of the same tilted beds, end to end in rows that
        // run out from the shore at a slant.
        let strike = Vec2::new(-0.49, 0.87).normalize();
        for _ in 0..5 {
            let mut at = sea(rng, 22.0);
            for _ in 0..4 {
                let rib = Rib {
                    at,
                    along: Vec2::from_angle(between(rng, -0.16, 0.16)).rotate(strike),
                    long: between(rng, 9.0, 19.0),
                    wide: between(rng, 3.4, 6.5),
                    top: WATER_LEVEL + between(rng, 0.9, 2.7),
                };
                if room.has(at, rib.long * 0.75, 1.0) {
                    crags.push(Crag::rib(rib));
                    room.taken.push((at, rib.long * 0.8));
                }
                at += strike * (rib.long * 2.0 + between(rng, 3.0, 9.0))
                    + strike.perp() * between(rng, -6.0, 6.0);
                if at.y > ground.coast(at.x) + OUT.1 + 15.0 {
                    break;
                }
            }
        }

        let taken = |at: Vec2| {
            basalt.iter().any(|field| match field {
                Field::Wall { from, to } => at.x > from - 2.0 && at.x < to + 2.0,
                field => field.from_side(at) < 2.0,
            }) || blowhole.is_some_and(|hole| hole.at.distance(at) < 12.0)
        };
        let heaps = boulders::strew(ground, layout, &taken, rng);
        Self {
            seed,
            grain,
            crags,
            basalt,
            heaps,
            blowhole,
        }
    }

    /// Everything that is built, with its bounds in the frame.
    pub fn parts(&self, ground: &Ground) -> Vec<(Part, Vec2, Vec2)> {
        let crags = (self.crags.iter().enumerate())
            .map(|(i, crag)| (Part::Crag(i), crag.min.xz(), crag.max.xz()));
        let basalt = self.basalt.iter().enumerate().map(|(i, field)| {
            let (low, high) = field.bounds(ground);
            (Part::Basalt(i), low, high)
        });
        let heaps =
            (self.heaps.iter().enumerate()).map(|(i, heap)| (Part::Heap(i), heap.low, heap.high));
        crags.chain(basalt).chain(heaps).collect()
    }

    /// The surface of `part` in the frame.
    pub fn mesh(&self, part: Part, ground: &Ground, fine: bool) -> Shape {
        match part {
            Part::Crag(i) => {
                let crag = &self.crags[i];
                let (small, big) = crag.cells();
                let standing = Standing {
                    crag,
                    ground,
                    grain: &self.grain,
                };
                surface::mesh(&standing, if fine { small } else { big })
            }
            Part::Basalt(i) => {
                let seed = self.seed.wrapping_add(i as u32 * 77);
                basalt::mesh(&self.basalt[i], ground, seed, fine)
            }
            Part::Heap(i) => boulders::mesh(&self.heaps[i], self.seed, fine),
        }
    }

    /// Whether rock stands out of the sea at `at`.
    pub fn stand_at(&self, at: Vec2, ground: &Ground) -> bool {
        self.crags
            .iter()
            .any(|crag| crag.stands_at(at, ground, &self.grain))
            || (self.basalt.iter()).any(|field| {
                let (low, high) = field.bounds(ground);
                at.cmpgt(low).all()
                    && at.cmplt(high).all()
                    && (field.height(at, 0.5, ground)).is_some_and(|top| top > WATER_LEVEL)
            })
    }
}
