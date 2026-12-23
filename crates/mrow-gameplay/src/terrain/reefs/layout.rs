//! What the Reefs are laid out as, in their frame: the earth pier from the
//! cove out to the harpoon gun, sea stacks and skerries off the cliffs, the
//! lighthouse and the buildings round it on the headland, the paths between,
//! and where the wrecks lie. Also how the pier, the stacks and the
//! lighthouse's level ground raise the land of `ground.rs`.

use std::f32::consts::TAU;

use bevy::prelude::*;

use super::{WATER_LEVEL, ground::Ground, smoothstep};
use crate::terrain::{Fixture, SplitMix};

/// The pier's top over the water, the half width of its top, and the radius
/// of the round head the gun stands on.
const PIER_TOP: f32 = 2.4;
const PIER_HALF: f32 = 3.6;
const PIER_HEAD: f32 = 8.0;
/// Grade of its flanks, down to the sea floor.
const PIER_FLANK: f32 = 1.05;
/// Level ground round the lighthouse: flat within the first, gone at the
/// second.
const PAD: (f32, f32) = (22.0, 32.0);
/// Straight pieces the path is made of.
const BENDS: usize = 14;
/// How far back from the cliff's brow the lighthouse stands.
const LIGHT_BACK: f32 = 27.0;

/// The earth pier: from `root` on the beach along `way`.
pub(crate) struct Pier {
    pub root: Vec2,
    pub way: Vec2,
    pub length: f32,
    pub top: f32,
}

impl Pier {
    pub fn end(&self) -> Vec2 {
        self.root + self.way * self.length
    }

    /// How far `p` is from the pier's top edge, outward, and how far along
    /// it `p` is.
    fn off(&self, p: Vec2) -> (f32, f32) {
        let along = (p - self.root).dot(self.way);
        let across = (p - self.root).perp_dot(self.way).abs();
        if along >= self.length {
            ((p - self.end()).length() - PIER_HEAD, along)
        } else {
            let head = (p - self.end()).length() - PIER_HEAD;
            ((across - PIER_HALF).min(head), along)
        }
    }

    /// Whether `p` is on the pier, with `margin` to spare.
    pub fn takes(&self, p: Vec2, margin: f32) -> bool {
        let (off, along) = self.off(p);
        off < margin && along > -margin
    }
}

/// A rock standing out of the sea.
struct Stack {
    at: Vec2,
    radius: f32,
    top: f32,
    /// A skerry is low and rounded; a stack tall and sheer.
    skerry: bool,
    /// How its top leans: metres up per metre along each axis.
    lean: Vec2,
    grain: f32,
}

/// A wreck that lies off the coast.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Wreck {
    Masaryk,
    Omd,
}

/// A fixture on the Reefs: where, its model's +X way, and which variant.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Stand {
    pub fixture: Fixture,
    pub at: Vec2,
    pub way: Vec2,
    pub variant: u32,
}

pub(super) struct Layout {
    pub pier: Pier,
    stacks: Vec<Stack>,
    /// Where the lighthouse stands, and the way its door looks.
    pub lighthouse: (Vec2, Vec2),
    pub stands: Vec<Stand>,
    /// The path, as lines from point to point.
    paths: Vec<(Vec2, Vec2)>,
    /// Each wreck, where it lies, and the way its bow points.
    pub wrecks: Vec<(Wreck, Vec2, Vec2)>,
}

/// A model's +X way that turns its front (+Z) to `front`.
fn facing(front: Vec2) -> Vec2 {
    Vec2::new(front.y, -front.x)
}

/// How far `p` is from the segment from `a` to `b`.
fn from_line(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

impl Layout {
    pub fn new(seed: u32, ground: &Ground) -> Self {
        let mut rng = SplitMix::new(seed, IVec2::new(-3, 5));
        // The pier leaves the beach at the cove's middle, leaning away from
        // the headland.
        let lean = (ground.cove - ground.head).signum() * (0.1 + rng.unit() * 0.25);
        let way = Vec2::new(lean.sin(), lean.cos());
        let shore = ground.coast(ground.cove);
        let root = Vec2::new(ground.cove, shore - 6.0);
        let pier = Pier {
            root,
            way,
            length: 6.0 + 60.0 + rng.unit() * 35.0,
            top: WATER_LEVEL + PIER_TOP,
        };
        let end = pier.end();

        let light = Vec2::new(ground.head, ground.coast(ground.head) - LIGHT_BACK);
        let to_cove = Vec2::new(ground.cove - ground.head, 0.0).normalize();
        let door = (to_cove - Vec2::Y * 0.4).normalize();

        // The wrecks lie a short way out, in line with the gun, broadside to it.
        let mut wrecks = Vec::new();
        for (wreck, reach, turn) in [
            (
                Wreck::Masaryk,
                190.0 + rng.unit() * 45.0,
                0.18 + rng.unit() * 0.14,
            ),
            (
                Wreck::Omd,
                120.0 + rng.unit() * 35.0,
                -0.2 - rng.unit() * 0.16,
            ),
        ] {
            let at = end + Vec2::from_angle(turn).rotate(way) * reach;
            let back = (light - at).normalize();
            let side = if rng.unit() < 0.5 { 1.0 } else { -1.0 };
            let bow = Vec2::from_angle(side * (1.35 + rng.unit() * 0.4)).rotate(back);
            wrecks.push((wreck, at, bow));
        }

        let mut stacks: Vec<Stack> = Vec::new();
        let clear = |at: Vec2, radius: f32, stacks: &[Stack]| {
            let sight = wrecks
                .iter()
                .all(|(_, ship, _)| from_line(at, end, *ship) > radius + 18.0);
            let berths = wrecks
                .iter()
                .all(|(_, ship, _)| ship.distance(at) > radius + 75.0);
            let others = stacks
                .iter()
                .all(|s| s.at.distance(at) > s.radius + radius + 12.0);
            sight
                && berths
                && others
                && from_line(at, root, end) > radius + 30.0
                && at.distance(light) > radius + 60.0
        };
        let count = 6 + (rng.next() % 5) as usize;
        for _ in 0..count * 12 {
            if stacks.len() >= count {
                break;
            }
            let x = (rng.unit() - 0.5) * 820.0;
            let z = ground.coast(x) + 30.0 + rng.unit().powf(1.3) * 290.0;
            let radius = 5.0 + rng.unit() * 10.0;
            let at = Vec2::new(x, z);
            if clear(at, radius, &stacks) {
                let top =
                    (WATER_LEVEL + 5.0 + rng.unit() * (6.0 + radius * 1.7)).min(WATER_LEVEL + 32.0);
                let lean = Vec2::from_angle(rng.unit() * TAU) * (0.1 + rng.unit() * 0.4);
                let grain = rng.unit() * 50.0;
                stacks.push(Stack {
                    at,
                    radius,
                    top,
                    skerry: false,
                    lean,
                    grain,
                });
            }
        }
        // What the sea has left of what once joined them to the land: stumps
        // close about the greater ones.
        for i in 0..stacks.len() {
            let (middle, wide, high) = (stacks[i].at, stacks[i].radius, stacks[i].top);
            for _ in 0..1 + rng.next() % 3 {
                let radius = wide * (0.22 + rng.unit() * 0.25);
                let away = wide * 1.15 + radius * (0.9 + rng.unit());
                let at = middle + Vec2::from_angle(rng.unit() * TAU) * away;
                if from_line(at, root, end) < radius + 20.0 {
                    continue;
                }
                let share = 0.15 + rng.unit() * 0.4;
                stacks.push(Stack {
                    at,
                    radius,
                    top: (WATER_LEVEL + 1.5).lerp(high, share),
                    skerry: false,
                    lean: Vec2::from_angle(rng.unit() * TAU) * 0.6,
                    grain: rng.unit() * 50.0,
                });
            }
        }
        let count = stacks.len();
        let skerries = 18 + (rng.next() % 11) as usize;
        for _ in 0..skerries * 10 {
            if stacks.len() >= count + skerries {
                break;
            }
            let x = (rng.unit() - 0.5) * 900.0;
            let z = ground.coast(x) + 8.0 + rng.unit() * 220.0;
            let radius = 2.0 + rng.unit() * 4.5;
            let at = Vec2::new(x, z);
            if clear(at, radius, &stacks) {
                stacks.push(Stack {
                    at,
                    radius,
                    top: WATER_LEVEL + 0.4 + rng.unit() * 2.6,
                    skerry: true,
                    lean: Vec2::ZERO,
                    grain: rng.unit() * 50.0,
                });
            }
        }

        let stands = stands(ground, light, door, rng.next() as u32);
        // One path bends from the door inland, round the cove's steep side,
        // and down its beach to the pier.
        let from = light + door * 5.0;
        let bends = [
            from,
            Vec2::new(light.x.lerp(ground.cove, 0.2), shore - 95.0),
            Vec2::new(ground.cove, shore - 150.0),
            root,
        ];
        let on_path = |i: usize| {
            let t = i as f32 / BENDS as f32;
            let [a, b, c] = [0, 1, 2].map(|k| bends[k].lerp(bends[k + 1], t));
            a.lerp(b, t).lerp(b.lerp(c, t), t)
        };
        let paths = (0..BENDS).map(|i| (on_path(i), on_path(i + 1))).collect();
        Self {
            pier,
            stacks,
            lighthouse: (light, door),
            stands,
            paths,
            wrecks,
        }
    }

    /// `height` at `p` with the pier, the rocks and the level ground of the
    /// lighthouse built in.
    pub fn raise(&self, p: Vec2, height: f32, ground: &Ground) -> f32 {
        let mut height = height;
        // The lighthouse's level ground, only on dry land.
        let from_light = p.distance(self.lighthouse.0);
        if from_light < PAD.1 && height > WATER_LEVEL + 4.0 {
            let level = ground.pad();
            height = level.lerp(height, smoothstep(PAD.0, PAD.1, from_light));
        }
        // The pier: a flat top, rough flanks of dumped rock.
        let (off, along) = self.pier.off(p);
        if along > -12.0 && off < 20.0 {
            let rough = 0.9 * ground.n(p, 1.7, 9.0) * smoothstep(0.3, 1.5, off);
            let crown = 0.12 * (1.0 - (off / PIER_HALF + 1.0).clamp(0.0, 1.0));
            let top = self.pier.top + crown - off.max(0.0) * PIER_FLANK + rough;
            // It runs up out of the beach.
            let top = top - (-along).max(0.0) * 0.25;
            height = height.max(top);
        }
        for stack in &self.stacks {
            let reach = stack.radius * 1.7 + 4.0;
            let q = p - stack.at;
            if q.length_squared() > reach * reach {
                continue;
            }
            height = height.max(stack.height(q, ground));
        }
        height
    }

    /// How worn the ground is at `p`, 0 to 1.
    pub fn trodden(&self, p: Vec2, ground: &Ground) -> f32 {
        let (off, along) = self.pier.off(p);
        let pier = if along > -4.0 {
            smoothstep(0.5, -0.8, off)
        } else {
            0.0
        };
        let path = (self.paths.iter())
            .map(|(a, b)| from_line(p, *a, *b))
            .fold(f32::MAX, f32::min);
        let wobble = 0.5 * ground.n(p, 4.0, 10.0);
        let path = smoothstep(2.3, 1.0, path + wobble);
        let yard = smoothstep(9.0, 6.0, p.distance(self.lighthouse.0));
        pier.max(path * 0.85).max(yard * 0.7)
    }

    /// Whether trees and rocks may stand at `p`.
    pub fn open(&self, p: Vec2) -> bool {
        p.distance(self.lighthouse.0) > PAD.1
            && !self.pier.takes(p, 4.0)
            && (self.paths.iter()).all(|(a, b)| from_line(p, *a, *b) > 4.0)
            && (self.stands.iter()).all(|stand| stand.at.distance(p) > 5.0)
    }
}

impl Stack {
    /// Its height at `q` from its middle.
    fn height(&self, q: Vec2, ground: &Ground) -> f32 {
        let r = self.radius;
        let shift = Vec2::splat(self.grain);
        let wobble =
            0.3 * ground.n(q / r + shift, 0.8, 11.0) + 0.5 / r * ground.n(q + shift, 1.9, 16.0);
        let rr = q.length() / r - wobble;
        let floor = WATER_LEVEL - 7.0;
        if self.skerry {
            let dome = self.top - rr * rr * (self.top - floor) * 0.5;
            return dome + 0.35 * ground.n(q + shift, 1.6, 12.0);
        }
        let craggy = 0.13 * r * ground.n(q + shift, 0.45 * r, 13.0) + 0.7 * ground.n(q, 2.3, 15.0);
        let cap = self.top + q.dot(self.lean) + craggy - 0.16 * r * rr.min(1.2).powi(4);
        let cap = cap.max(WATER_LEVEL + 0.8);
        // A shelf at the water, cut by the waves, then the drop.
        let ledge = WATER_LEVEL + 0.35 + 0.5 * ground.n(q + shift, 2.6, 14.0);
        let face = smoothstep(1.0, 1.0 + 2.8 / r, rr);
        let drop = smoothstep(1.3, 1.6, rr);
        cap.lerp(ledge, face).lerp(floor, drop)
    }
}

/// The buildings round the lighthouse, the wall along the brow before it,
/// and a buoy laid up on the beach.
fn stands(ground: &Ground, light: Vec2, door: Vec2, seed: u32) -> Vec<Stand> {
    let buoy = ground.cove + (ground.head - ground.cove).signum() * 12.0;
    let inland = Vec2::NEG_Y;
    let side = facing(door).perp();
    let mut stands = vec![
        Stand {
            fixture: Fixture::OilStore,
            at: light + side * 11.0 + inland * 8.0,
            way: facing((light - (light + side * 11.0 + inland * 8.0)).normalize()),
            variant: seed,
        },
        Stand {
            fixture: Fixture::SignalMast,
            at: light - side * 12.0 + inland * 4.0,
            way: Vec2::X,
            variant: seed,
        },
        Stand {
            fixture: Fixture::OldBuoy,
            at: Vec2::new(buoy, ground.coast(buoy) - 6.0),
            way: Vec2::from_angle(0.7),
            variant: seed,
        },
    ];
    // The fog horn on the brow before the lighthouse, mouth to the sea.
    let x = ground.head + 9.0;
    stands.push(Stand {
        fixture: Fixture::FogHorn,
        at: Vec2::new(x, ground.coast(x) - 6.5),
        way: facing(Vec2::Y),
        variant: seed,
    });
    // A low wall along the brow, either side of the horn.
    for i in -5..=4 {
        let x = ground.head + i as f32 * 4.1;
        if (x - (ground.head + 9.0)).abs() < 3.5 {
            continue;
        }
        let brow = ground.coast(x) - 3.8;
        let ahead = ground.coast(x + 1.0) - ground.coast(x - 1.0);
        stands.push(Stand {
            fixture: Fixture::SeaWall,
            at: Vec2::new(x, brow),
            way: Vec2::new(2.0, ahead).normalize(),
            variant: seed,
        });
    }
    stands
}
