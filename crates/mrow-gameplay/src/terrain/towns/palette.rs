//! The colours of a town's houses.

use bevy::prelude::*;

use super::{
    canvas::{Dress, Surface},
    houses::{Front, Style, Trade},
};
use crate::terrain::SplitMix;

const PLASTER: [[f32; 3]; 10] = [
    [0.90, 0.84, 0.72],
    [0.93, 0.90, 0.83],
    [0.88, 0.72, 0.48],
    [0.84, 0.62, 0.46],
    [0.80, 0.54, 0.44],
    [0.86, 0.80, 0.66],
    [0.70, 0.75, 0.70],
    [0.92, 0.79, 0.58],
    [0.66, 0.73, 0.79],
    [0.89, 0.72, 0.66],
];
pub(super) const BRICK: [[f32; 3]; 4] = [
    [0.76, 0.42, 0.32],
    [0.70, 0.38, 0.30],
    [0.80, 0.52, 0.38],
    [0.84, 0.70, 0.54],
];
const TILES: [[f32; 3]; 5] = [
    [0.86, 0.46, 0.33],
    [0.78, 0.40, 0.29],
    [0.90, 0.53, 0.38],
    [0.70, 0.40, 0.33],
    [0.82, 0.50, 0.40],
];
const SLATE: [[f32; 3]; 3] = [[0.50, 0.53, 0.59], [0.44, 0.46, 0.50], [0.56, 0.55, 0.56]];
pub(super) const STONE: [f32; 3] = [0.82, 0.79, 0.71];
const TRIM: [[f32; 3]; 4] = [
    [0.93, 0.91, 0.86],
    [0.88, 0.85, 0.77],
    [0.80, 0.76, 0.68],
    [0.95, 0.95, 0.93],
];
const FRAMES: [[f32; 3]; 4] = [
    [0.95, 0.94, 0.91],
    [0.95, 0.94, 0.91],
    [0.36, 0.26, 0.18],
    [0.30, 0.38, 0.36],
];
/// Doors, shutters and shopfronts.
const ACCENT: [[f32; 3]; 8] = [
    [0.18, 0.36, 0.28],
    [0.20, 0.32, 0.48],
    [0.55, 0.17, 0.14],
    [0.40, 0.26, 0.17],
    [0.36, 0.46, 0.50],
    [0.42, 0.20, 0.34],
    [0.74, 0.52, 0.18],
    [0.16, 0.18, 0.20],
];
pub(super) const BEAMS: [f32; 3] = [0.27, 0.19, 0.13];

pub(super) fn tint([r, g, b]: [f32; 3]) -> Vec3 {
    Color::srgb(r, g, b).to_linear().to_vec3()
}

pub(super) fn pick<T: Copy, const N: usize>(from: &[T; N], rng: &mut SplitMix) -> T {
    from[(rng.unit() * N as f32) as usize % N]
}

/// A house's colours, and whether it is timber-framed.
pub(super) fn dress(style: Style, front: Front, rng: &mut SplitMix) -> (Dress, bool) {
    let shade = 0.93 + 0.12 * rng.unit();
    let kind = rng.unit();
    let timbered = style == Style::OldTown && front != Front::Hall && kind < 0.34;
    let wall = if timbered {
        (
            Surface::Plaster,
            tint(pick(
                &[[0.94, 0.91, 0.83], [0.93, 0.86, 0.70], [0.90, 0.80, 0.70]],
                rng,
            )),
        )
    } else {
        let brick = match style {
            Style::Inner => 0.45,
            Style::OldTown => 0.5,
            _ => 0.3,
        };
        match front {
            Front::Hall => (Surface::Ashlar, tint([0.93, 0.86, 0.72])),
            _ if kind < brick => (Surface::Brick, tint(pick(&BRICK, rng))),
            _ if kind > 0.94 => (Surface::Ashlar, tint(STONE)),
            _ => (Surface::Plaster, tint(pick(&PLASTER, rng))),
        }
    };
    let slate = match style {
        Style::Inner => 0.55,
        Style::OldTown => 0.12,
        _ => 0.25,
    };
    let roof = if rng.unit() < slate || front == Front::Hall {
        (Surface::Slate, tint(pick(&SLATE, rng)))
    } else {
        (Surface::Tiles, tint(pick(&TILES, rng)))
    };
    let accent = match front {
        Front::Trade(Trade::Gunsmith) => tint([0.55, 0.13, 0.11]),
        Front::Trade(Trade::Outfitter) => tint([0.16, 0.28, 0.50]),
        Front::Trade(Trade::Garage) => tint([0.20, 0.42, 0.24]),
        _ => tint(pick(&ACCENT, rng)),
    };
    let dress = Dress {
        wall: (wall.0, wall.1 * shade),
        roof,
        plinth: (Surface::Ashlar, tint([0.62, 0.60, 0.56])),
        trim: if timbered {
            tint(BEAMS)
        } else {
            tint(pick(&TRIM, rng))
        },
        frame: tint(pick(&FRAMES, rng)),
        accent,
        lit: false,
    };
    (dress, timbered)
}
