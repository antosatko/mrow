//! What each kind of place is built from: a list of primitive pieces in the
//! site's local frame, laid out from the site's seed so a place that
//! streams back in looks the same. The road runs through along the local X
//! axis; everything keeps off it, and fronts face it (+Z).

mod rail_station;

use std::f32::consts::FRAC_PI_2;

use bevy::prelude::*;

use super::pieces::{Building, Paint, Piece, Shape};
use crate::terrain::{Site, SiteKind, SplitMix};
pub use rail_station::rail_station;

/// Collects pieces, placing each through a local origin and heading.
struct Builder<'a> {
    pieces: Vec<Piece>,
    origin: Vec3,
    yaw: f32,
    /// The building the pieces added now stand in for.
    stands_for: Option<Building>,
    /// Height of the ground at a local point.
    ground: &'a dyn Fn(Vec2) -> f32,
}

impl Builder<'_> {
    fn at(&mut self, origin: Vec2, yaw: f32) -> &mut Self {
        self.origin = Vec3::new(origin.x, (self.ground)(origin), origin.y);
        self.yaw = yaw;
        self
    }

    fn add(&mut self, shape: Shape, center: Vec3, size: Vec3, paint: Paint, solid: bool) {
        let rotation = Quat::from_rotation_y(self.yaw);
        self.pieces.push(Piece {
            shape,
            center: self.origin + rotation * center,
            size,
            rotation,
            paint,
            solid,
            stands_for: self.stands_for,
        });
    }

    /// Stands a variant of `building`'s model at the current origin; the
    /// pieces `parts` adds are its colliders, and drawn when there is no
    /// model.
    fn building(&mut self, building: Building, variant: u8, parts: impl FnOnce(&mut Self)) {
        self.add(
            Shape::Model(building, variant),
            Vec3::ZERO,
            Vec3::ONE,
            Paint::White,
            false,
        );
        self.stands_for = Some(building);
        parts(self);
        self.stands_for = None;
    }

    /// A line painted on the ground from `start` to `end`, in short pieces
    /// that each lie along the slope there.
    fn line(&mut self, start: Vec2, end: Vec2, width: f32) {
        const PIECE: f32 = 1.2;
        let pieces = (start.distance(end) / PIECE).ceil().max(1.0);
        let on_ground = |at: Vec2| Vec3::new(at.x, (self.ground)(at), at.y);
        for piece in 0..pieces as usize {
            let [a, b] = [0.0, 1.0].map(|t| start.lerp(end, (piece as f32 + t) / pieces));
            let aside = (b - a).normalize_or_zero().perp() * 0.5;
            let middle = (a + b) / 2.0;
            let along = on_ground(b) - on_ground(a);
            let across = on_ground(middle + aside) - on_ground(middle - aside);
            let up = across.cross(along);
            let up = if up.y < 0.0 { -up } else { up };
            self.pieces.push(Piece {
                shape: Shape::Block,
                // Its top barely shows.
                center: (on_ground(a) + on_ground(b)) / 2.0 - Vec3::Y * 0.015,
                // Overlapping a little, so no gap opens where they bend.
                size: Vec3::new(width, 0.07, along.length() + 0.03),
                rotation: Transform::default().looking_to(along, up).rotation,
                paint: Paint::White,
                solid: false,
                stands_for: None,
            });
        }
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
        stands_for: None,
        // A pad is level.
        ground: &|_| 0.0,
    };
    let mut rng = SplitMix::from_key(site.seed);
    match site.kind {
        SiteKind::Warehouse => warehouse(&mut builder, &mut rng),
        SiteKind::GasStation => builder.building(Building::GasStation, 0, gas_station),
        SiteKind::Farm => farm(&mut builder),
        SiteKind::Station => station(&mut builder),
        // Built chunk by chunk with the terrain.
        SiteKind::Town => {}
    }
    builder.pieces
}

/// The fixed pieces of a rest site, its road along X and the site towards
/// -Z: parking bays, a shelter, and a sign. `ground` gives the height of a
/// local point over the road's middle.
pub fn rest_site(ground: &dyn Fn(Vec2) -> f32) -> Vec<Piece> {
    let mut b = Builder {
        pieces: Vec::new(),
        origin: Vec3::ZERO,
        yaw: 0.0,
        stands_for: None,
        ground,
    };
    for bay in 0..9u8 {
        let x = (f32::from(bay) - 4.0) * 3.4;
        b.line(Vec2::new(x, -6.5), Vec2::new(x, -11.1), 0.14);
    }
    b.at(Vec2::new(-16.0, -15.0), 0.0);
    b.building(Building::RestShelter, 0, rest_shelter);
    b.at(Vec2::new(26.0, -7.0), 0.0);
    b.building(Building::ParkingSign, 0, parking_sign);
    b.pieces
}

/// A gabled roof on four posts, over a table.
fn rest_shelter(b: &mut Builder) {
    b.add(
        Shape::Block,
        Vec3::Y * 0.38,
        Vec3::new(1.9, 0.76, 1.5),
        Paint::Wood,
        true,
    );
    for (x, z) in [(-1.8, -1.2), (-1.8, 1.2), (1.8, -1.2), (1.8, 1.2)] {
        b.add(
            Shape::Block,
            Vec3::new(x, 1.1, z),
            Vec3::new(0.16, 2.6, 0.16),
            Paint::Wood,
            true,
        );
    }
    b.at(Vec2::new(-16.0, -15.0), FRAC_PI_2).add(
        Shape::Roof,
        Vec3::Y * 2.85,
        Vec3::new(3.6, 0.9, 5.0),
        Paint::RoofDark,
        false,
    );
}

/// A blue P, read from both ways along the road.
fn parking_sign(b: &mut Builder) {
    b.add(
        Shape::Column,
        Vec3::Y * 1.3,
        Vec3::new(0.1, 2.8, 0.1),
        Paint::Steel,
        true,
    );
    b.add(
        Shape::Block,
        Vec3::Y * 2.9,
        Vec3::new(0.08, 1.2, 1.2),
        Paint::Blue,
        false,
    );
    for side in [-1.0, 1.0] {
        // Its stem is on the left as one reads it.
        let mut stroke = |across: f32, up: f32, wide: f32, high: f32| {
            b.add(
                Shape::Block,
                Vec3::new(side * 0.05, 2.9 + up, side * -across),
                Vec3::new(0.02, high, wide),
                Paint::White,
                false,
            );
        };
        stroke(-0.2, 0.0, 0.14, 0.8);
        stroke(0.0, 0.33, 0.4, 0.14);
        stroke(0.0, -0.03, 0.4, 0.14);
        stroke(0.2, 0.15, 0.14, 0.5);
    }
}

/// A long hall with loading docks and an office at its side, behind a paved
/// yard with stacks of containers at both ends.
fn warehouse(b: &mut Builder, rng: &mut SplitMix) {
    const WALLS: [Paint; 3] = [Paint::Steel, Paint::White, Paint::Cream];
    const TRIMS: [Paint; 3] = [Paint::Blue, Paint::BarnRed, Paint::Sign];
    const CRATES: [Paint; 5] = [
        Paint::Blue,
        Paint::BarnRed,
        Paint::Ochre,
        Paint::Steel,
        Paint::Brick,
    ];
    let look = rng.next() as usize % WALLS.len();
    b.building(Building::Warehouse, look as u8, |b| {
        hall(b, WALLS[look], TRIMS[look]);
    });

    // Containers, in rows along the yard's ends, some two high.
    for (x, rows) in [(-37.0f32, 4u8), (35.0, 3)] {
        for row in 0..rows {
            let z = -13.0 - 3.4 * f32::from(row);
            let high = 1 + rng.next() as u8 % 2;
            for level in 0..high {
                let look = rng.next() as usize % CRATES.len();
                let askew = (rng.unit() - 0.5) * 0.06;
                b.at(Vec2::new(x, z), askew);
                b.origin.y += 2.62 * f32::from(level);
                b.building(Building::Container, look as u8, |b| {
                    b.add(
                        Shape::Block,
                        Vec3::Y * 1.3,
                        Vec3::new(6.1, 2.6, 2.44),
                        CRATES[look],
                        true,
                    );
                });
            }
        }
    }
}

/// The hall and its office, the lamps along the road, and the sign.
fn hall(b: &mut Builder, wall: Paint, trim: Paint) {
    // The hall, its docks toward the road.
    let hall = Vec3::new(42.0, 8.0, 20.0);
    let (middle, front) = (Vec2::new(-5.0, -36.0), -26.0);
    b.at(middle, 0.0);
    b.add(Shape::Block, Vec3::Y * hall.y / 2.0, hall, wall, true);
    b.add(
        Shape::Block,
        Vec3::Y * (hall.y - 0.7),
        Vec3::new(hall.x + 0.1, 1.2, hall.z + 0.1),
        trim,
        false,
    );
    b.at(middle, FRAC_PI_2).add(
        Shape::Roof,
        Vec3::Y * (hall.y + 1.1),
        Vec3::new(hall.z + 0.8, 2.2, hall.x + 0.8),
        Paint::RoofDark,
        false,
    );
    for dock in 0..5u8 {
        let x = middle.x + (f32::from(dock) - 2.0) * 7.6;
        b.at(Vec2::new(x, front), 0.0);
        b.add(
            Shape::Block,
            Vec3::new(0.0, 2.3, 0.03),
            Vec3::new(4.4, 4.6, 0.1),
            trim,
            false,
        );
        b.add(
            Shape::Block,
            Vec3::new(0.0, 2.1, 0.07),
            Vec3::new(3.6, 4.2, 0.12),
            Paint::Concrete,
            false,
        );
        for side in [-2.5, 2.5] {
            b.add(
                Shape::Column,
                Vec3::new(side, 0.5, 0.9),
                Vec3::new(0.25, 1.0, 0.25),
                Paint::Sign,
                false,
            );
        }
    }
    b.at(Vec2::new(middle.x, front + 1.4), 0.0).add(
        Shape::Block,
        Vec3::Y * 5.1,
        Vec3::new(37.0, 0.25, 2.8),
        Paint::RoofDark,
        false,
    );

    // The office.
    b.at(Vec2::new(21.5, -32.0), 0.0);
    b.add(
        Shape::Block,
        Vec3::Y * 2.8,
        Vec3::new(11.0, 5.6, 12.0),
        Paint::White,
        true,
    );
    b.add(
        Shape::Block,
        Vec3::Y * 5.75,
        Vec3::new(11.5, 0.3, 12.5),
        Paint::RoofDark,
        false,
    );
    for y in [1.6, 4.1] {
        b.add(
            Shape::Block,
            Vec3::new(if y < 2.0 { 1.3 } else { 0.0 }, y, 6.0),
            Vec3::new(if y < 2.0 { 7.0 } else { 9.6 }, 1.2, 0.12),
            Paint::Glass,
            false,
        );
    }
    b.add(
        Shape::Block,
        Vec3::new(-4.0, 1.1, 6.0),
        Vec3::new(1.1, 2.2, 0.12),
        trim,
        false,
    );

    // Lamps along the road, and the sign.
    for x in [-24.0, 24.0] {
        b.at(Vec2::new(x, -8.0), 0.0);
        b.add(
            Shape::Column,
            Vec3::Y * 4.0,
            Vec3::new(0.25, 8.0, 0.25),
            Paint::Steel,
            true,
        );
        b.add(
            Shape::Block,
            Vec3::new(0.0, 8.0, -0.8),
            Vec3::new(0.5, 0.2, 2.0),
            Paint::White,
            false,
        );
    }
    b.at(Vec2::new(44.0, -8.5), 0.0);
    for x in [-1.8, 1.8] {
        b.add(
            Shape::Column,
            Vec3::new(x, 1.5, 0.0),
            Vec3::new(0.2, 3.0, 0.2),
            Paint::Steel,
            true,
        );
    }
    b.add(
        Shape::Block,
        Vec3::Y * 3.2,
        Vec3::new(5.0, 1.6, 0.25),
        trim,
        false,
    );
}

/// Pumps under a canopy beside the road, a shop with a glass front behind
/// them, and a sign on a pole at the roadside.
fn gas_station(b: &mut Builder) {
    b.at(Vec2::new(0.0, -11.0), 0.0);
    for (x, z) in [(-4.5, -3.0), (-4.5, 3.0), (4.5, -3.0), (4.5, 3.0)] {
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
        Vec3::Y * 5.0,
        Vec3::new(12.0, 0.4, 8.4),
        Paint::White,
        false,
    );
    b.add(
        Shape::Block,
        Vec3::Y * 4.7,
        Vec3::new(12.2, 0.35, 8.6),
        Paint::BarnRed,
        false,
    );
    b.add(
        Shape::Block,
        Vec3::Y * 0.1,
        Vec3::new(7.0, 0.2, 1.2),
        Paint::Concrete,
        false,
    );
    for x in [-2.0, 2.0] {
        b.add(
            Shape::Block,
            Vec3::new(x, 1.0, 0.0),
            Vec3::new(0.7, 1.7, 0.5),
            Paint::BarnRed,
            true,
        );
        b.add(
            Shape::Block,
            Vec3::new(x, 1.35, 0.0),
            Vec3::new(0.5, 0.5, 0.54),
            Paint::Glass,
            false,
        );
    }
    // The shop, its glass front toward the pumps.
    b.at(Vec2::new(0.0, -20.0), 0.0);
    b.add(
        Shape::Block,
        Vec3::Y * 1.8,
        Vec3::new(12.0, 3.6, 6.0),
        Paint::White,
        true,
    );
    b.add(
        Shape::Block,
        Vec3::Y * 3.75,
        Vec3::new(12.4, 0.3, 6.4),
        Paint::RoofDark,
        false,
    );
    b.add(
        Shape::Block,
        Vec3::new(0.0, 1.5, 3.03),
        Vec3::new(9.0, 2.2, 0.08),
        Paint::Glass,
        false,
    );
    b.at(Vec2::new(13.5, -7.5), 0.0);
    b.add(
        Shape::Column,
        Vec3::Y * 3.5,
        Vec3::new(0.3, 7.0, 0.3),
        Paint::Steel,
        true,
    );
    // Read from both ways along the road.
    b.add(
        Shape::Block,
        Vec3::Y * 7.6,
        Vec3::new(0.3, 1.8, 2.8),
        Paint::Sign,
        false,
    );
}

/// A barn, silo, and farmhouse around a yard on one side of the road. The
/// field on the other, its fence, and the hay are part of the terrain
/// (`terrain/furnishings.rs`).
fn farm(b: &mut Builder) {
    b.at(Vec2::new(10.0, -23.0), 0.0);
    b.building(Building::Barn, 0, |b| {
        b.house(Vec3::new(14.0, 6.0, 10.0), Paint::BarnRed, Paint::RoofDark);
    });
    b.at(Vec2::new(-13.0, -24.0), 0.0);
    b.building(Building::Farmhouse, 0, |b| {
        b.house(Vec3::new(8.0, 4.0, 7.0), Paint::Cream, Paint::RoofRed);
        // The porch.
        b.add(
            Shape::Block,
            Vec3::new(0.0, 0.2, 4.2),
            Vec3::new(8.0, 0.4, 1.4),
            Paint::Wood,
            true,
        );
    });
    b.at(Vec2::new(21.0, -16.0), 0.0);
    b.building(Building::TallSilo, 0, |b| {
        b.add(
            Shape::Column,
            Vec3::Y * 5.5,
            Vec3::new(4.4, 11.0, 4.4),
            Paint::Steel,
            true,
        );
        b.add(
            Shape::Dome,
            Vec3::Y * 11.0,
            Vec3::splat(4.4),
            Paint::Steel,
            false,
        );
    });
}

/// A forecast station: a hut, a radar dome on its tower, and a striped mast
/// with a lamp on top.
fn station(b: &mut Builder) {
    let mast = Vec3::new(-6.5, 0.0, 4.0);
    b.building(Building::WeatherStation, 0, |b| instruments(b, mast));
    b.at(Vec2::ZERO, 0.0);
    b.add(
        Shape::Dome,
        mast + Vec3::Y * 15.2,
        Vec3::splat(0.7),
        Paint::Beacon,
        false,
    );
}

/// All of the station but the lamp on its mast.
fn instruments(b: &mut Builder, mast: Vec3) {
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
