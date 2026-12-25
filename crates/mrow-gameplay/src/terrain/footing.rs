//! How the ground drives: each ground kind's grip, rolling drag, and the
//! grip rain takes from it, and the grid of them every chunk keeps so a
//! wheel can look up the ground under it in the fixed step.

use bevy::prelude::*;

use super::{
    CHUNK_CELLS, CHUNK_SIZE,
    height::{ASPHALT, DIRT, GRASS, KINDS, MUD, ROCK, SAND, SNOW, SOIL, smoothstep},
};

/// How one kind of ground, or a blend of them, drives.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Footing {
    /// Multiplier on the tire's friction limit.
    pub grip: f32,
    /// Share of `grip` that soaked ground loses.
    pub wet_loss: f32,
    /// Multiplier on the car's rolling resistance.
    pub drag: f32,
}

impl Footing {
    /// Anything that is not the ground: bridge decks, towns, buildings.
    pub const PAVED: Self = KIND_FOOTING[ASPHALT];

    /// Grip left when the ground is `wet` (0 dry to 1 soaked).
    pub fn grip(&self, wet: f32) -> f32 {
        self.grip * (1.0 - self.wet_loss * wet)
    }

    /// How this ground drives for a car that is `off_road` (0 to 1) at home
    /// on it: that share of the grip it lacks and the drag it adds is gone.
    pub fn eased(self, off_road: f32) -> Self {
        Self {
            grip: self.grip + (1.0 - self.grip).max(0.0) * off_road,
            drag: self.drag - (self.drag - 1.0).max(0.0) * off_road,
            ..self
        }
    }

    /// The footing of ground made of `weights` of each kind (summing to 1).
    pub fn blend(weights: &[f32; KINDS]) -> Self {
        let mut blended = Self {
            grip: 0.0,
            wet_loss: 0.0,
            drag: 0.0,
        };
        for (kind, weight) in KIND_FOOTING.iter().zip(weights) {
            blended.grip += kind.grip * weight;
            blended.wet_loss += kind.wet_loss * weight;
            blended.drag += kind.drag * weight;
        }
        blended
    }
}

const fn footing(grip: f32, wet_loss: f32, drag: f32) -> Footing {
    Footing {
        grip,
        wet_loss,
        drag,
    }
}

/// Each ground kind's footing, in ground-kind order. Grass is the
/// reference the car's tuning was set on.
const KIND_FOOTING: [Footing; KINDS] = {
    let mut kinds = [footing(1.0, 0.0, 1.0); KINDS];
    kinds[GRASS] = footing(1.0, 0.18, 2.0);
    kinds[DIRT] = footing(0.92, 0.28, 2.5);
    kinds[ROCK] = footing(0.97, 0.15, 1.5);
    kinds[SAND] = footing(0.78, 0.05, 7.0);
    kinds[SNOW] = footing(0.6, 0.0, 4.0);
    kinds[ASPHALT] = footing(1.1, 0.2, 1.0);
    kinds[SOIL] = footing(0.82, 0.3, 6.0);
    kinds[MUD] = footing(0.6, 0.25, 12.0);
    kinds
};

/// How much each kind of ground there is under a tyre.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Going {
    pub paved: f32,
    pub loose: f32,
    pub grassy: f32,
    pub muddy: f32,
}

impl Going {
    /// Told from how the ground drives: tarmac rolls freest, bare earth and
    /// sand grip less than grass, and mud drags most.
    pub(crate) fn under(footing: Footing, wet: f32, in_water: bool) -> Self {
        if in_water {
            return Self {
                muddy: 1.0,
                ..default()
            };
        }
        let paved = 1.0 - smoothstep(1.05, 1.5, footing.drag);
        let soft = smoothstep(4.0, 6.0, footing.drag);
        let muddy = smoothstep(7.5, 11.0, footing.drag).max(soft * wet);
        let rest = (1.0 - paved) * (1.0 - muddy);
        let loose = 1.0 - smoothstep(0.93, 0.995, footing.grip);
        Self {
            paved,
            loose: rest * loose,
            grassy: rest * (1.0 - loose),
            muddy: (1.0 - paved) * muddy,
        }
    }

    pub(crate) fn add(&mut self, other: Self, share: f32) {
        self.paved += other.paved * share;
        self.loose += other.loose * share;
        self.grassy += other.grassy * share;
        self.muddy += other.muddy * share;
    }
}

/// Grid points along one side of a chunk's footing grid.
const POINTS: usize = CHUNK_CELLS / 2 + 1;
/// Metres between grid points.
const SPACING: f32 = CHUNK_SIZE / (POINTS - 1) as f32;
/// Largest grip and drag a grid point can store.
const MAX_GRIP: f32 = 2.0;
const MAX_DRAG: f32 = 16.0;

/// One chunk's footing every `SPACING` metres, by z and then x, first row at
/// its -Z edge; quantized, since it is kept for every loaded chunk.
#[derive(Component)]
pub struct ChunkFooting {
    center: Vec2,
    /// Grip, wet loss, and drag, each as a share of its range in 255ths.
    points: Vec<[u8; 3]>,
}

impl ChunkFooting {
    /// The grid of a chunk centred on `center`, from the footing at every
    /// vertex of its mesh (`CHUNK_CELLS + 1` a side, by z and then x).
    pub fn new(center: Vec2, vertices: &[Footing]) -> Self {
        let verts = CHUNK_CELLS + 1;
        let quantize = |value: f32, max: f32| ((value / max).clamp(0.0, 1.0) * 255.0).round() as u8;
        let points = (0..POINTS)
            .flat_map(|z| (0..POINTS).map(move |x| (x, z)))
            .map(|(x, z)| {
                let at = vertices[z * 2 * verts + x * 2];
                [
                    quantize(at.grip, MAX_GRIP),
                    quantize(at.wet_loss, 1.0),
                    quantize(at.drag, MAX_DRAG),
                ]
            })
            .collect();
        Self { center, points }
    }

    /// The footing at world point `at`, blended between grid points.
    pub fn at(&self, at: Vec2) -> Footing {
        let local = ((at - self.center + CHUNK_SIZE * 0.5) / SPACING)
            .clamp(Vec2::ZERO, Vec2::splat((POINTS - 1) as f32 - 1e-3));
        let (x, z) = (local.x as usize, local.y as usize);
        let (fx, fz) = (local.x.fract(), local.y.fract());
        let mut sum = [0.0; 3];
        for (dx, dz, weight) in [
            (0, 0, (1.0 - fx) * (1.0 - fz)),
            (1, 0, fx * (1.0 - fz)),
            (0, 1, (1.0 - fx) * fz),
            (1, 1, fx * fz),
        ] {
            let point = self.points[(z + dz) * POINTS + x + dx];
            for (total, value) in sum.iter_mut().zip(point) {
                *total += f32::from(value) / 255.0 * weight;
            }
        }
        Footing {
            grip: sum[0] * MAX_GRIP,
            wet_loss: sum[1],
            drag: sum[2] * MAX_DRAG,
        }
    }
}
