//! How farmland is laid out: a gently bent lattice of long grassy hills, with
//! lower hills across between them, and in each patch they enclose two large
//! fields side by side. What grows on a field, what lines a road through a
//! patch, and which field edges carry a dirt track are all picked per patch,
//! so every part of the terrain that asks about a point gets one answer.

use bevy::prelude::*;
use noise::{NoiseFn, Perlin};

use super::{roads::mix, smoothstep};

/// Distance between the long hills, and between the hills across, in metres.
const SPACING: Vec2 = Vec2::new(360.0, 520.0);
/// Distance from a hill's crest to its foot: long hills, hills across.
const FOOT: Vec2 = Vec2::new(48.0, 38.0);
/// Height of the hills: long ones, then those across.
const CREST: Vec2 = Vec2::new(9.5, 6.5);
/// Percent of the hills across that are missing, for longer fields.
const OPEN: u64 = 30;
/// How far the lattice is bent, and over what distance, in metres.
const BEND: f32 = 65.0;
const BEND_SCALE: f64 = 700.0;
/// Half the grass margin between the two fields of a patch.
const MARGIN: f32 = 3.0;
/// Percent of lines along a crest, and through the middle of patches, that
/// carry a track where a road crosses them.
const TRACKED: [u64; 2] = [50, 90];

/// What grows on a field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Crop {
    Wheat,
    Greens,
    Stubble,
    /// Bare furrows.
    Ploughed,
}

/// What stands along a road through a patch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lining {
    Open,
    Fence,
    Trees,
    Canal,
}

/// The field at a point.
#[derive(Clone, Copy, Debug)]
pub struct Field {
    /// How far inside the field the point is: 0 at its edge, 1 within.
    pub cover: f32,
    pub crop: Crop,
    /// Unit vector along its rows, on the XZ plane.
    pub rows: Vec2,
    /// Any number, the same all over the field.
    pub mark: u32,
}

/// A line of the lattice a track may follow, along the long hills (`axis` 1)
/// or across them (0): over the crest of a row of hills where `index` is
/// even, through the middle of a row of patches where it is odd.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Edge {
    pub axis: usize,
    pub index: i32,
}

/// The farmland lattice of one world seed.
pub struct Farmland {
    seed: u64,
    /// Unit vector of the lattice's first axis, across the long hills.
    across: Vec2,
    bend: Perlin,
}

impl Farmland {
    pub fn new(seed: u32) -> Self {
        let turn = mix(u64::from(seed) ^ 0xFA12) % 3600;
        Self {
            seed: u64::from(seed),
            across: Vec2::from_angle((turn as f32 / 10.0).to_radians()),
            bend: Perlin::new(seed.wrapping_add(13)),
        }
    }

    fn bend(&self, point: Vec2) -> Vec2 {
        let p = [
            f64::from(point.x) / BEND_SCALE,
            f64::from(point.y) / BEND_SCALE,
        ];
        Vec2::new(
            self.bend.get(p) as f32,
            self.bend.get([p[0] + 51.7, p[1] - 23.9]) as f32,
        ) * BEND
    }

    /// Lattice coordinates of a world point: metres across the long hills,
    /// then along them.
    pub fn to_lattice(&self, point: Vec2) -> Vec2 {
        let bent = point + self.bend(point);
        Vec2::new(bent.dot(self.across), bent.dot(self.across.perp()))
    }

    /// The world point at lattice coordinates `at`.
    pub fn from_lattice(&self, at: Vec2) -> Vec2 {
        let bent = self.across * at.x + self.across.perp() * at.y;
        // The bend changes slowly, so this settles to well under a
        // millimetre.
        (0..10).fold(bent, |point, _| bent - self.bend(point))
    }

    fn pick(&self, salt: u64, at: IVec2) -> u64 {
        mix(mix(self.seed ^ salt << 32) ^ (u64::from(at.x as u32) << 32 | u64::from(at.y as u32)))
    }

    /// Whether the hill across at line `patch.y` stands in row `patch.x`.
    fn crossed(&self, patch: IVec2) -> bool {
        self.pick(1, patch) % 100 >= OPEN
    }

    /// The patch at lattice coordinates `at`, named after its first stretch
    /// where hills across are missing, with the distances to the crests of
    /// the nearest hills around it.
    fn patch(&self, at: Vec2) -> (IVec2, Vec2) {
        let line = (at / SPACING).round();
        let mut off = (at - line * SPACING).abs();
        let mut patch = (at / SPACING).floor().as_ivec2();
        if !self.crossed(IVec2::new(patch.x, line.y as i32)) {
            off.y = f32::INFINITY;
        }
        for _ in 0..4 {
            if self.crossed(patch) {
                break;
            }
            patch.y -= 1;
        }
        (patch, off)
    }

    /// Height of the farmland's hills at a world point, in metres.
    pub fn hills(&self, point: Vec2) -> f32 {
        let at = self.to_lattice(point);
        let (_, off) = self.patch(at);
        let bump = |x: f32| (1.0 - x * x).max(0.0).powi(2);
        let [long, across] = (off / FOOT).to_array().map(bump);
        // Hills rise and fall along their length.
        let roll = |x: f32, y: f32| self.bend.get([f64::from(x), f64::from(y)]) as f32;
        let long_height = CREST.x * (0.85 + 0.35 * roll(at.y / 190.0, at.x / 900.0 + 7.3));
        let across_height = CREST.y * (0.85 + 0.35 * roll(at.x / 150.0 - 3.1, at.y / 900.0));
        long * long_height + across * across_height * (1.0 - long)
    }

    /// The field at or nearest a world point. On the hills and margins its
    /// `cover` is 0.
    pub fn field(&self, point: Vec2) -> Field {
        let at = self.to_lattice(point);
        let (patch, off) = self.patch(at);
        let middle = at.x - (at.x / SPACING.x).floor() * SPACING.x - SPACING.x / 2.0;
        let inside = (off - FOOT).min_element().min(middle.abs() - MARGIN);
        let side = IVec2::new(patch.x * 2 + i32::from(middle > 0.0), patch.y);
        let crop = match self.pick(2, side) % 100 {
            0..35 => Crop::Wheat,
            35..62 => Crop::Greens,
            62..80 => Crop::Stubble,
            _ => Crop::Ploughed,
        };
        let rows = if self.pick(3, side) % 100 < 75 {
            self.across.perp()
        } else {
            self.across
        };
        Field {
            cover: smoothstep(0.0, 2.5, inside),
            crop,
            rows,
            mark: self.pick(7, side) as u32,
        }
    }

    /// What lines a road at a world point and how strongly (0 near the
    /// hills, 1 among the fields), and for a canal, towards which side of
    /// the road it lies.
    pub fn lining(&self, point: Vec2) -> (Lining, f32, Vec2) {
        let at = self.to_lattice(point);
        let (patch, off) = self.patch(at);
        let amount = smoothstep(-2.0, 14.0, (off - FOOT).min_element());
        let pick = self.pick(4, patch);
        let lining = match pick % 100 {
            0..8 => Lining::Open,
            8..30 => Lining::Fence,
            30..65 => Lining::Trees,
            _ => Lining::Canal,
        };
        let along = if pick >> 32 & 1 == 0 { 1.0 } else { -1.0 };
        let side = (self.across + self.across.perp() * along).normalize();
        let side = if pick >> 33 & 1 == 0 { side } else { -side };
        (lining, amount, side)
    }

    /// The kind of tree planted along the roads of the patch at a world
    /// point: any number.
    pub fn planted(&self, point: Vec2) -> u32 {
        let (patch, _) = self.patch(self.to_lattice(point));
        self.pick(6, patch) as u32
    }

    /// The line along `axis` that a step between the lattice coordinates
    /// `from` and `to` crosses, if it carries a track.
    pub fn crossed_edge(&self, axis: usize, from: Vec2, to: Vec2) -> Option<Edge> {
        // A line along one axis lies at a fixed coordinate on the other.
        let fixed = 1 - axis;
        let row = |at: Vec2| (at[fixed] / (SPACING[fixed] / 2.0)).floor() as i32;
        let (a, b) = (row(from), row(to));
        let index = a.max(b);
        let share = TRACKED[usize::from(index % 2 != 0)];
        let carries = self.pick(5, IVec2::new(axis as i32, index)) % 100 < share;
        (a != b && carries).then_some(Edge { axis, index })
    }

    /// Lattice coordinates of the point `along` metres down `edge`.
    pub fn on_edge(&self, edge: Edge, along: f32) -> Vec2 {
        let fixed = 1 - edge.axis;
        let mut at = Vec2::ZERO;
        at[fixed] = edge.index as f32 * SPACING[fixed] / 2.0;
        at[edge.axis] = along;
        at
    }
}
