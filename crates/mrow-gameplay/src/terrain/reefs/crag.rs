//! The rock of the Reefs as solids: the cliff's face, sea stacks, arches,
//! and the tilted ribs of the reefs themselves. All are cut from one bed of
//! stone that dips toward the sea, so the same layers run through them.

use bevy::prelude::*;

use super::{
    WATER_LEVEL,
    ground::{BROW, FACED, Ground, LAND},
    smoothstep,
};
use crate::terrain::solids::{
    noise::{Field, lerp, smooth_max, smooth_min},
    surface::Solid,
};

/// Rock starts this far under the sea.
const FOOT: f32 = WATER_LEVEL - 9.0;
/// The same by the cliff, where the sea is shallow.
const CLIFF_FOOT: f32 = WATER_LEVEL - 4.6;
/// The most weathering moves a face, in metres.
const WORN: f32 = 6.0;
/// Upright to the beds of stone, before it is made of length 1.
const DIP: Vec3 = Vec3::new(0.30, 1.0, 0.17);
/// Thickness of a bed.
const BED: f32 = 2.7;

/// Upright to the beds, in the frame.
pub(super) fn dip() -> Vec3 {
    DIP.normalize()
}

pub(super) struct Grain {
    coarse: Field,
    joints: Field,
    fine: Field,
}

impl Grain {
    pub fn new(seed: u32) -> Self {
        Self {
            coarse: Field::new(seed.wrapping_add(41)),
            joints: Field::new(seed.wrapping_add(42)),
            fine: Field::new(seed.wrapping_add(43)),
        }
    }

    /// What time does to the faces: bulges, beds that stand out or are eaten
    /// back, upright joints, and chips.
    fn weathering(&self, p: Vec3) -> f32 {
        let bulge = self.coarse.solid(p / Vec3::new(13.0, 17.0, 13.0)) * 2.0;
        let flute = self.joints.solid(p / Vec3::new(6.0, 38.0, 6.0));
        let cleft = (1.0 - flute.abs() * 7.5).max(0.0) * 1.7;
        let level = p.dot(DIP) + self.coarse.solid(p / 31.0) * 2.2;
        let bed = level / BED;
        let index = bed.floor();
        let part = bed - index;
        let hard = |index: f32| self.fine.solid(Vec3::new(index * 0.73, 3.3, 0.7)) * 2.3;
        // Hard and soft layers stand out and back, with a crack between.
        let step = lerp(hard(index), hard(index + 1.0), smoothstep(0.86, 1.0, part));
        let crack = smoothstep(0.80, 0.90, part) * smoothstep(1.0, 0.92, part) * 0.55;
        let chips = self.fine.solid(p / Vec3::new(2.3, 1.7, 2.3)) * 0.5;
        bulge + flute * 0.8 + cleft + step.clamp(-1.1, 1.1) + crack + chips
    }
}

/// What the waves have bitten out just above the water, 0 to 1.
fn bite(y: f32) -> f32 {
    smoothstep(WATER_LEVEL - 0.6, WATER_LEVEL + 0.9, y)
        * smoothstep(WATER_LEVEL + 4.6, WATER_LEVEL + 1.6, y)
}

/// A stack's broken faces round a middle.
#[derive(Clone, Debug)]
pub(super) struct Pillar {
    pub at: Vec2,
    pub r: f32,
    pub top: f32,
    /// How far the top leans from the foot.
    pub lean: Vec2,
    pub faces: Vec<(Vec2, f32)>,
    /// Radius at the top as a share of that at the foot.
    pub taper: f32,
}

impl Pillar {
    fn distance(&self, p: Vec3) -> f32 {
        let y = p.y;
        let share = ((y - WATER_LEVEL) / (self.top - WATER_LEVEL)).clamp(0.0, 1.0);
        let q = p.xz() - self.at - self.lean * share;
        let mut side = f32::MIN;
        for (face, far) in &self.faces {
            side = smooth_max(side, q.dot(*face) - self.r * far, 1.2);
        }
        side += self.r * (1.0 - lerp(1.0, self.taper, share));
        side += bite(y) * (0.7 + self.r * 0.07).min(1.7);
        // Its head is broken off along the beds.
        let head = y - self.top + q.dot(DIP.xz()) * 1.25 + q.length_squared() / self.r * 0.05;
        let stack = smooth_max(side, head, 1.6);
        // The platform the waves have left round its foot.
        let shelf = smooth_max(
            q.length() - self.r * 1.55 - 1.5,
            (y - WATER_LEVEL - 0.35 + q.dot(DIP.xz()) * 0.35) * 0.9,
            1.2,
        );
        smooth_min(stack, shelf - (WATER_LEVEL - y).clamp(0.0, 9.0) * 0.5, 0.8)
    }
}

/// A natural arch from `a` to `b`.
#[derive(Clone, Copy, Debug)]
pub(super) struct Span {
    pub a: Vec3,
    pub b: Vec3,
    pub rise: f32,
    pub thick: f32,
}

impl Span {
    fn distance(&self, p: Vec3) -> f32 {
        let along = (self.b - self.a).xz();
        let t = ((p - self.a).xz().dot(along) / along.length_squared().max(1e-3)).clamp(0.0, 1.0);
        let middle = self.a.lerp(self.b, t) + Vec3::Y * self.rise * 4.0 * t * (1.0 - t);
        let mid = (2.0 * t - 1.0).powi(2);
        ((p - middle) * Vec3::new(1.0, 0.8, 1.0)).length() - self.thick * (1.0 + 0.7 * mid)
    }
}

/// Stacks joined by arches, or one alone.
#[derive(Clone, Debug)]
pub(super) struct Stack {
    pub pillars: Vec<Pillar>,
    pub spans: Vec<Span>,
    /// A shaft from the top down to the sea: where, and its radius.
    pub shaft: Option<(Vec2, f32)>,
}

/// Ridges of tilted beds that barely clear the water.
#[derive(Clone, Copy, Debug)]
pub(super) struct Rib {
    pub at: Vec2,
    pub along: Vec2,
    pub long: f32,
    pub wide: f32,
    pub top: f32,
}

impl Rib {
    fn plan(&self, at: Vec2) -> f32 {
        let q = at - self.at;
        let (u, v) = (q.dot(self.along), q.dot(self.along.perp()));
        (Vec2::new(u / self.long, v / self.wide).length() - 1.0) * self.wide
    }

    fn distance(&self, p: Vec3, grain: &Grain) -> f32 {
        let q = p.xz() - self.at;
        let (u, v) = (q.dot(self.along), q.dot(self.along.perp()));
        // Saw teeth: each bed rises slowly and breaks off.
        let saw = (v + 0.9 * grain.coarse.flat(p.xz(), 9.0, 3.0)) / 2.9;
        let index = saw.floor();
        let tooth = saw - index;
        let broken = grain.joints.flat(Vec2::new(u, index * 19.0), 5.5, 7.0);
        let edge = 0.6 * grain.fine.flat(p.xz(), 1.9, 2.0);
        let top = self.top - 1.7 * (1.0 - tooth * smoothstep(1.0, 0.86, tooth)) + 1.25 * broken
            - 1.6 * (u / self.long).powi(2)
            + edge * 0.5;
        let side = self.plan(p.xz()) + 1.1 * grain.coarse.flat(p.xz(), 6.0, 9.0) + edge
            - (WATER_LEVEL - p.y).clamp(0.0, 9.0) * 0.6;
        smooth_max(side, (p.y - top) * 0.62, 0.35)
    }
}

/// A stretch of the cliff's face, between two places along the shore.
#[derive(Clone, Copy, Debug)]
pub(super) struct Stretch {
    pub from: f32,
    pub to: f32,
}

#[derive(Clone, Debug)]
pub(super) enum Shape {
    Stack(Stack),
    Rib(Rib),
    Cliff(Stretch),
}

/// One rock of the Reefs with its bounds.
#[derive(Clone, Debug)]
pub(super) struct Crag {
    pub shape: Shape,
    pub min: Vec3,
    pub max: Vec3,
}

impl Crag {
    /// Edge of a cell of the fine and the coarse mesh, in metres.
    pub fn cells(&self) -> (f32, f32) {
        match self.shape {
            Shape::Stack(_) => (0.55, 1.65),
            Shape::Rib(_) => (0.45, 1.35),
            Shape::Cliff(_) => (0.6, 1.8),
        }
    }

    pub fn stack(stack: Stack) -> Self {
        let mut min = Vec3::new(f32::MAX, FOOT, f32::MAX);
        let mut max = Vec3::splat(f32::MIN);
        let mut grow = |at: Vec2, y: f32, r: f32| {
            min = min.min(Vec3::new(at.x - r, FOOT, at.y - r));
            max = max.max(Vec3::new(at.x + r, y, at.y + r));
        };
        for pillar in &stack.pillars {
            let r = pillar.r * 1.6 + 8.0;
            let high = pillar.top + pillar.r * 0.45 + 4.0;
            grow(pillar.at, high, r);
            grow(pillar.at + pillar.lean, high, pillar.r + 4.0);
        }
        for span in &stack.spans {
            let r = span.thick * 1.7 + 4.0;
            let high = span.a.y.max(span.b.y) + span.rise + r;
            grow(span.a.xz(), high, r);
            grow(span.b.xz(), high, r);
        }
        Self {
            shape: Shape::Stack(stack),
            min,
            max,
        }
    }

    pub fn rib(rib: Rib) -> Self {
        let reach = Vec2::splat(rib.long + 7.0);
        Self {
            shape: Shape::Rib(rib),
            min: (rib.at - reach).extend(FOOT).xzy(),
            max: (rib.at + reach).extend(rib.top + 2.5).xzy(),
        }
    }

    /// Pieces of the cliff from one end of the Reefs to the other, on one
    /// grid so that their seams meet.
    pub fn cliffs(ground: &Ground) -> Vec<Self> {
        let grid = 1.8;
        let long = grid * 26.0;
        let count = (FACED.1 / long).ceil() as i32;
        (-count..count)
            .filter_map(|i| {
                let from = (i as f32 * long).max(-FACED.1);
                let to = ((i + 1) as f32 * long).min(FACED.1);
                // All of it may be the cove's beach.
                if (0..=8).all(|k| ground.in_cove(from.lerp(to, k as f32 / 8.0)) > 0.9) {
                    return None;
                }
                let coast: Vec<_> = (0..=60)
                    .map(|k| {
                        let x = from.lerp(to, k as f32 / 60.0);
                        let coast = ground.coast(x);
                        (coast, coast - ground.behind(x))
                    })
                    .collect();
                let sea = coast.iter().map(|c| c.0).fold(f32::MIN, f32::max) + 9.0;
                let land = coast.iter().map(|c| c.1).fold(f32::MAX, f32::min) - 8.0;
                let snap = |v: f32| (v / grid).floor() * grid;
                let min = Vec3::new(snap(from) - grid, CLIFF_FOOT, snap(land));
                Some(Self {
                    shape: Shape::Cliff(Stretch { from, to }),
                    min,
                    max: Vec3::new(to + grid, BROW + 4.0, sea),
                })
            })
            .collect()
    }

    /// Whether the waves break on it at `at`.
    pub fn stands_at(&self, at: Vec2, ground: &Ground, grain: &Grain) -> bool {
        if !(at.cmpgt(self.min.xz()).all() && at.cmplt(self.max.xz()).all()) {
            return false;
        }
        let standing = Standing {
            crag: self,
            ground,
            grain,
        };
        let upright = standing.upright(at);
        standing.distance(at.extend(WATER_LEVEL + 0.1).xzy(), upright) < 0.0
    }
}

/// The land over one spot of the cliff.
#[derive(Clone, Copy, Default)]
pub(super) struct Upright {
    inland: f32,
    /// Turns metres across the shore into metres from the face.
    slant: f32,
    top: f32,
    behind: f32,
}

/// A rock with what shapes it.
pub(super) struct Standing<'a> {
    pub crag: &'a Crag,
    pub ground: &'a Ground,
    pub grain: &'a Grain,
}

impl Standing<'_> {
    fn cliff(&self, p: Vec3, up: Upright) -> f32 {
        let y = p.y;
        let over = y - WATER_LEVEL;
        let batter = over.max(0.0) * 0.09;
        let toe = (1.0 - over).clamp(0.0, 6.0) * 0.8;
        let face = -up.inland * up.slant + batter - toe + bite(y) * 1.3;
        // It stands out of the turf at the brow and dives under it behind.
        let dive = smoothstep(up.behind + 2.2, up.behind + 5.4, up.inland);
        let top = up.top + 0.35 - 3.2 * dive;
        let below = top - y;
        let worn = lerp(0.22, 1.0, smoothstep(0.4, 4.5, below));
        let mut d = smooth_max(face, -below, 1.3);
        if d.abs() < WORN {
            d += self.grain.weathering(p) * worn;
        }
        for cave in &self.ground.caves {
            let off = (p.x - cave.x).abs();
            if off > cave.half + 9.0 {
                continue;
            }
            // It narrows and sinks as it goes in.
            let deep = (up.inland / cave.deep).clamp(0.0, 1.0);
            let size = 1.0 - 0.45 * deep * deep;
            let q = Vec2::new(off / cave.half, (over + 1.0) / (cave.high + 1.0)) / size;
            let hollow = ((q.length() - 1.0) * cave.half).max(up.inland - cave.deep)
                + self.grain.fine.solid(p / 2.6) * 0.5;
            d = smooth_max(d, -hollow, 0.9);
        }
        d
    }

    fn plain(&self, p: Vec3, stack: &Stack) -> f32 {
        let mut d = f32::MAX;
        for pillar in &stack.pillars {
            d = smooth_min(d, pillar.distance(p), 1.0);
        }
        for span in &stack.spans {
            d = smooth_min(d, span.distance(p), 3.5);
        }
        d
    }
}

impl Solid for Standing<'_> {
    type Upright = Upright;

    fn bounds(&self) -> (Vec3, Vec3) {
        (self.crag.min, self.crag.max)
    }

    fn upright(&self, at: Vec2) -> Upright {
        if !matches!(self.crag.shape, Shape::Cliff(_)) {
            return default();
        }
        let ground = self.ground;
        let inland = ground.coast(at.x) - at.y;
        let along = (ground.coast(at.x + 1.0) - ground.coast(at.x - 1.0)) / 2.0;
        let top = ground.plateau(at, inland, LAND);
        Upright {
            inland,
            slant: 1.0 / (1.0 + along * along).sqrt(),
            top: ground.rock_top(at, inland, top),
            behind: ground.behind(at.x),
        }
    }

    fn distance(&self, p: Vec3, up: Upright) -> f32 {
        match &self.crag.shape {
            Shape::Cliff(_) => self.cliff(p, up),
            Shape::Rib(rib) => rib.distance(p, self.grain),
            Shape::Stack(stack) => {
                let mut d = self.plain(p, stack);
                if d.abs() < WORN {
                    d += self.grain.weathering(p);
                }
                if let Some((at, r)) = stack.shaft {
                    let shaft =
                        p.xz().distance(at) - r * (1.0 + self.grain.fine.solid(p / 2.0) * 0.3);
                    d = smooth_max(d, -shaft, 0.5);
                }
                d
            }
        }
    }

    fn settled(&self, p: Vec3, reach: f32) -> Option<bool> {
        match &self.crag.shape {
            Shape::Stack(stack) => {
                let d = self.plain(p, stack);
                let far = WORN + reach * 1.4;
                (d > far).then_some(false)
            }
            Shape::Rib(rib) => (rib.plan(p.xz()) > 9.0 + reach * 1.2).then_some(false),
            Shape::Cliff(_) => {
                let inland = self.ground.coast(p.x) - p.z;
                // Clefts are narrow: do not trust a distance beside one.
                (inland < -(WORN + 8.0) - reach * 3.0).then_some(false)
            }
        }
    }

    fn shows(&self, p: Vec3) -> bool {
        let Shape::Cliff(stretch) = &self.crag.shape else {
            return true;
        };
        if p.x < stretch.from - 0.9 || p.x > stretch.to + 0.9 {
            return false;
        }
        let up = self.upright(p.xz());
        // Under the ground behind.
        up.inland < up.behind + 5.6 && (up.inland < up.behind + 2.4 || p.y > up.top - 3.4)
    }
}
