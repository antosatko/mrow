//! What each kind of place is built from: a list of primitive pieces in the
//! site's local frame, laid out from the site's seed so a place that
//! streams back in looks the same.

use std::f32::consts::{FRAC_PI_2, PI};

use bevy::prelude::*;

use crate::terrain::{Site, SiteKind, SplitMix};

/// The unit meshes pieces are scaled from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// A box.
    Block,
    /// A gable: a triangular prism with its ridge along local Z.
    Roof,
    /// An upright cylinder.
    Column,
    /// A four-sided pyramid.
    Spire,
    /// A sphere, half sunk into what it sits on.
    Dome,
}

/// Surface colours, in `Paint::ALL` order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Paint {
    White,
    Cream,
    Ochre,
    Brick,
    BarnRed,
    RoofDark,
    RoofRed,
    Glass,
    Steel,
    Concrete,
    Wood,
    Hay,
    Sign,
    /// The red lamp on a mast.
    Beacon,
}

impl Paint {
    pub const ALL: [Self; 14] = [
        Self::White,
        Self::Cream,
        Self::Ochre,
        Self::Brick,
        Self::BarnRed,
        Self::RoofDark,
        Self::RoofRed,
        Self::Glass,
        Self::Steel,
        Self::Concrete,
        Self::Wood,
        Self::Hay,
        Self::Sign,
        Self::Beacon,
    ];

    /// sRGB base colour and perceptual roughness.
    pub const fn look(self) -> ([f32; 3], f32) {
        match self {
            Self::White => ([0.86, 0.85, 0.82], 0.85),
            Self::Cream => ([0.85, 0.78, 0.62], 0.85),
            Self::Ochre => ([0.78, 0.60, 0.33], 0.85),
            Self::Brick => ([0.58, 0.30, 0.22], 0.9),
            Self::BarnRed => ([0.55, 0.14, 0.11], 0.85),
            Self::RoofDark => ([0.24, 0.24, 0.27], 0.8),
            Self::RoofRed => ([0.52, 0.22, 0.16], 0.8),
            Self::Glass => ([0.12, 0.16, 0.2], 0.15),
            Self::Steel => ([0.62, 0.64, 0.66], 0.45),
            Self::Concrete => ([0.55, 0.54, 0.52], 0.95),
            Self::Wood => ([0.40, 0.28, 0.17], 0.9),
            Self::Hay => ([0.80, 0.68, 0.36], 1.0),
            Self::Sign => ([0.95, 0.72, 0.12], 0.5),
            Self::Beacon => ([1.0, 0.12, 0.08], 0.5),
        }
    }

    /// How brightly it shines by itself.
    pub const fn glow(self) -> f32 {
        match self {
            Self::Beacon => 40_000.0,
            _ => 0.0,
        }
    }

    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|paint| *paint == self)
            .unwrap_or(0)
    }
}

/// One primitive of a place, in the site's local frame (Y from the pad).
#[derive(Clone, Copy, Debug)]
pub struct Piece {
    pub shape: Shape,
    pub center: Vec3,
    pub size: Vec3,
    pub yaw: f32,
    pub paint: Paint,
    /// Whether the car collides with it.
    pub solid: bool,
}

/// Collects pieces, placing each through a local origin and heading.
struct Builder {
    pieces: Vec<Piece>,
    origin: Vec3,
    yaw: f32,
}

impl Builder {
    fn at(&mut self, origin: Vec2, yaw: f32) -> &mut Self {
        self.origin = Vec3::new(origin.x, 0.0, origin.y);
        self.yaw = yaw;
        self
    }

    fn add(&mut self, shape: Shape, center: Vec3, size: Vec3, paint: Paint, solid: bool) {
        self.pieces.push(Piece {
            shape,
            center: self.origin + Quat::from_rotation_y(self.yaw) * center,
            size,
            yaw: self.yaw,
            paint,
            solid,
        });
    }

    /// A gabled house facing local +Z, its front door and windows on that
    /// side.
    fn house(&mut self, size: Vec3, wall: Paint, roof: Paint) {
        let Vec3 { x: w, y: h, z: d } = size;
        self.add(Shape::Block, Vec3::Y * h / 2.0, size, wall, true);
        let pitch = w.min(d) * 0.45;
        self.add(
            Shape::Roof,
            Vec3::Y * (h + pitch / 2.0),
            Vec3::new(w + 0.6, pitch, d + 0.6),
            roof,
            false,
        );
        let front = d / 2.0 + 0.03;
        self.add(
            Shape::Block,
            Vec3::new(0.0, 1.05, front),
            Vec3::new(1.0, 2.1, 0.08),
            Paint::Wood,
            false,
        );
        for side in [-1.0, 1.0] {
            self.add(
                Shape::Block,
                Vec3::new(side * w * 0.3, h * 0.55, front),
                Vec3::new(1.1, 1.1, 0.08),
                Paint::Glass,
                false,
            );
        }
    }
}

/// The pieces of the place at `site`.
pub fn layout(site: &Site) -> Vec<Piece> {
    let mut builder = Builder {
        pieces: Vec::new(),
        origin: Vec3::ZERO,
        yaw: 0.0,
    };
    let mut rng = SplitMix::from_key(site.seed);
    match site.kind {
        SiteKind::Town => town(&mut builder, &mut rng, site.radius()),
        SiteKind::GasStation => gas_station(&mut builder),
        SiteKind::Farm => farm(&mut builder, &mut rng),
        SiteKind::Station => station(&mut builder),
        // Built chunk by chunk with the terrain.
        SiteKind::HillTown => {}
    }
    builder.pieces
}

/// Houses on both sides of a street along X, a square in the middle with a
/// well, and a church tower behind it.
fn town(b: &mut Builder, rng: &mut SplitMix, radius: f32) {
    const WALLS: [Paint; 4] = [Paint::White, Paint::Cream, Paint::Ochre, Paint::Brick];
    const ROOFS: [Paint; 2] = [Paint::RoofDark, Paint::RoofRed];
    let pick = |rng: &mut SplitMix, n: usize| ((rng.unit() * n as f32) as usize).min(n - 1);
    let end = radius - 8.0;
    for side in [-1.0f32, 1.0] {
        let mut x = -end;
        while x < end {
            let size = Vec3::new(
                6.0 + rng.unit() * 3.5,
                3.5 + rng.unit() * 2.5,
                6.0 + rng.unit() * 2.5,
            );
            let next = x + size.x + 2.5 + rng.unit() * 4.0;
            let center = x + size.x / 2.0;
            if center.abs() > 15.0 && center + size.x / 2.0 < end {
                let z = side * (6.0 + size.z / 2.0 + rng.unit() * 2.0);
                // Fronts face the street.
                let yaw = if side > 0.0 { PI } else { 0.0 };
                let wall = WALLS[pick(rng, WALLS.len())];
                let roof = ROOFS[pick(rng, ROOFS.len())];
                b.at(Vec2::new(center, z), yaw).house(size, wall, roof);
            }
            x = next;
        }
    }
    // The church: a nave behind the square and a tower at its front.
    b.at(Vec2::new(0.0, -24.0), 0.0).house(
        Vec3::new(9.0, 7.0, 14.0),
        Paint::White,
        Paint::RoofDark,
    );
    b.at(Vec2::ZERO, 0.0);
    b.add(
        Shape::Block,
        Vec3::new(0.0, 8.0, -15.0),
        Vec3::new(4.5, 16.0, 4.5),
        Paint::White,
        true,
    );
    b.add(
        Shape::Spire,
        Vec3::new(0.0, 19.0, -15.0),
        Vec3::new(5.0, 6.0, 5.0),
        Paint::RoofDark,
        false,
    );
    b.add(
        Shape::Column,
        Vec3::Y * 0.45,
        Vec3::new(2.4, 0.9, 2.4),
        Paint::Concrete,
        true,
    );
}

/// Pumps under a canopy, a shop with a glass front, and a sign on a pole.
fn gas_station(b: &mut Builder) {
    b.at(Vec2::ZERO, 0.0);
    for (x, z) in [(-1.5, -3.0), (-1.5, 3.0), (7.5, -3.0), (7.5, 3.0)] {
        b.add(
            Shape::Column,
            Vec3::new(x, 2.4, z),
            Vec3::new(0.4, 4.8, 0.4),
            Paint::Steel,
            true,
        );
    }
    b.add(
        Shape::Block,
        Vec3::new(3.0, 5.0, 0.0),
        Vec3::new(12.0, 0.4, 9.0),
        Paint::White,
        false,
    );
    b.add(
        Shape::Block,
        Vec3::new(3.0, 4.7, 0.0),
        Vec3::new(12.2, 0.35, 9.2),
        Paint::BarnRed,
        false,
    );
    for z in [-1.4, 1.4] {
        b.add(
            Shape::Block,
            Vec3::new(3.0, 0.1, z),
            Vec3::new(5.0, 0.2, 1.2),
            Paint::Concrete,
            false,
        );
        b.add(
            Shape::Block,
            Vec3::new(3.0, 1.0, z),
            Vec3::new(0.7, 1.7, 0.5),
            Paint::BarnRed,
            true,
        );
        b.add(
            Shape::Block,
            Vec3::new(3.0, 1.35, z),
            Vec3::new(0.74, 0.5, 0.3),
            Paint::Glass,
            false,
        );
    }
    // The shop, its glass front toward the pumps.
    b.add(
        Shape::Block,
        Vec3::new(-12.0, 1.8, 0.0),
        Vec3::new(7.0, 3.6, 10.0),
        Paint::White,
        true,
    );
    b.add(
        Shape::Block,
        Vec3::new(-12.0, 3.75, 0.0),
        Vec3::new(7.4, 0.3, 10.4),
        Paint::RoofDark,
        false,
    );
    b.add(
        Shape::Block,
        Vec3::new(-8.47, 1.5, 0.0),
        Vec3::new(0.08, 2.2, 7.0),
        Paint::Glass,
        false,
    );
    b.add(
        Shape::Column,
        Vec3::new(12.0, 3.5, 8.0),
        Vec3::new(0.3, 7.0, 0.3),
        Paint::Steel,
        true,
    );
    b.add(
        Shape::Block,
        Vec3::new(12.0, 7.6, 8.0),
        Vec3::new(0.3, 1.8, 2.8),
        Paint::Sign,
        false,
    );
}

/// A barn, silo, and farmhouse around a yard on the -X side, ploughed
/// fields (in the ground) on the +X side behind a fence, and hay bales.
fn farm(b: &mut Builder, rng: &mut SplitMix) {
    b.at(Vec2::new(-22.0, -9.0), FRAC_PI_2).house(
        Vec3::new(14.0, 6.0, 10.0),
        Paint::BarnRed,
        Paint::RoofDark,
    );
    b.at(Vec2::new(-24.0, 12.0), FRAC_PI_2).house(
        Vec3::new(8.0, 4.0, 7.0),
        Paint::Cream,
        Paint::RoofRed,
    );
    b.at(Vec2::ZERO, 0.0);
    b.add(
        Shape::Column,
        Vec3::new(-11.0, 5.5, -16.0),
        Vec3::new(4.4, 11.0, 4.4),
        Paint::Steel,
        true,
    );
    b.add(
        Shape::Dome,
        Vec3::new(-11.0, 11.0, -16.0),
        Vec3::splat(4.4),
        Paint::Steel,
        false,
    );
    // The fence between yard and fields: posts and two rails.
    let half = 34.0;
    let mut z = -half;
    while z <= half {
        b.add(
            Shape::Block,
            Vec3::new(6.0, 0.6, z),
            Vec3::new(0.15, 1.2, 0.15),
            Paint::Wood,
            false,
        );
        z += 3.0;
    }
    for y in [0.5, 1.0] {
        b.add(
            Shape::Block,
            Vec3::new(6.0, y, 0.0),
            Vec3::new(0.08, 0.12, half * 2.0),
            Paint::Wood,
            false,
        );
    }
    for _ in 0..7 {
        let at = Vec3::new(12.0 + rng.unit() * 22.0, 0.6, (rng.unit() - 0.5) * 40.0);
        b.add(
            Shape::Column,
            at,
            Vec3::new(1.5, 1.2, 1.5),
            Paint::Hay,
            true,
        );
    }
}

/// A forecast station: a hut, a radar dome on its tower, and a striped mast
/// with a lamp on top.
fn station(b: &mut Builder) {
    b.at(Vec2::new(-4.0, -3.5), 0.0)
        .house(Vec3::new(6.0, 3.0, 4.5), Paint::White, Paint::RoofRed);
    b.at(Vec2::ZERO, 0.0);
    let column = |b: &mut Builder, at: Vec3, width: f32, height: f32, paint, solid| {
        b.add(
            Shape::Column,
            at + Vec3::Y * height / 2.0,
            Vec3::new(width, height, width),
            paint,
            solid,
        );
    };
    // The radar.
    let tower = Vec3::new(4.5, 0.0, -4.0);
    column(b, tower, 1.8, 5.0, Paint::Concrete, true);
    column(b, tower + Vec3::Y * 5.0, 3.4, 0.3, Paint::Steel, false);
    b.add(
        Shape::Dome,
        tower + Vec3::Y * 6.9,
        Vec3::splat(3.8),
        Paint::White,
        false,
    );
    // The mast.
    let mast = Vec3::new(-6.5, 0.0, 4.0);
    for band in 0..6u8 {
        let paint = if band % 2 == 0 {
            Paint::BarnRed
        } else {
            Paint::White
        };
        let from = mast + Vec3::Y * 2.5 * f32::from(band);
        column(b, from, 0.28, 2.5, paint, band == 0);
    }
    b.add(
        Shape::Block,
        mast + Vec3::Y * 13.2,
        Vec3::new(2.2, 0.12, 0.12),
        Paint::Steel,
        false,
    );
    b.add(
        Shape::Dome,
        mast + Vec3::Y * 15.2,
        Vec3::splat(0.7),
        Paint::Beacon,
        false,
    );
    // A louvred box of thermometers on legs.
    let shelter = Vec3::new(5.5, 0.0, 4.5);
    column(b, shelter, 0.15, 1.3, Paint::Wood, true);
    b.add(
        Shape::Block,
        shelter + Vec3::Y * 1.6,
        Vec3::new(0.8, 0.7, 0.8),
        Paint::White,
        false,
    );
}
