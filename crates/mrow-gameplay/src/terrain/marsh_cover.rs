//! What grows about the marsh pools of the swamps: lily pads on the water,
//! reeds in the shallows, and sedge, ferns, marsh plants, a few rotten logs
//! and what glows by night on the mounds and banks. Like the cover of the
//! woods (`cover.rs`) it is drawn only near the camera, and each kind stands
//! only where there is a model of it.

use std::f32::consts::TAU;

use bevy::prelude::*;
use noise::{NoiseFn, Perlin};

use super::{
    CHUNK_SIZE, ChunkCoord, PropKind, PropPlacement, SplitMix, biome::Biome, fixtures::Fixture,
    height::TerrainHeight, smoothstep,
};

/// Side of the cells it is scattered over, one try in each.
const CELL: f32 = 2.3;
/// How far from the water it grows, in metres.
const BANK: f32 = 24.0;

pub(super) fn placed(height: &TerrainHeight, seed: u32, coord: ChunkCoord) -> Vec<PropPlacement> {
    let center = coord.center();
    let corner = center - Vec2::splat(CHUNK_SIZE / 2.0);
    // Most land is no swamp, which is cheap to tell.
    let swampy = [0.0, 0.5, 1.0].iter().any(|x| {
        [0.0, 0.5, 1.0].iter().any(|z| {
            let at = corner + Vec2::new(*x, *z) * CHUNK_SIZE;
            height.biomes.weights(at.x, at.y)[Biome::SWAMP] > 0.0
        })
    });
    if !swampy {
        return Vec::new();
    }
    let mut rng = SplitMix::new(seed ^ 0x3A25_C0E5, coord.0);
    let patches = Perlin::new(seed ^ 0x3A25);
    let cells = (CHUNK_SIZE / CELL) as i32;
    let mut cover = Vec::new();
    for row in 0..cells {
        for column in 0..cells {
            let (jx, jz, keep, roll) = (rng.unit(), rng.unit(), rng.unit(), rng.unit());
            let mut pick = SplitMix::from_key(rng.next());
            let at = corner + Vec2::new(column as f32 + jx, row as f32 + jz) * CELL;
            if keep >= height.biomes.weights(at.x, at.y)[Biome::SWAMP] {
                continue;
            }
            let water = height.water(at);
            if !water.marsh
                || water.outside > BANK
                || height.on_road(at)
                || height.on_site(at, 3.0)
                || !height.landmarks.clear(height, at)
            {
                continue;
            }
            let ground = height.height(at.x, at.y);
            let above = ground - water.surface;
            let patch = |size: f64, offset: f64| {
                let p = [f64::from(at.x) / size + offset, f64::from(at.y) / size];
                smoothstep(0.3, 0.7, patches.get(p) as f32 * 0.5 + 0.5)
            };
            let Some(kind) = choose(above, water.outside, patch, roll) else {
                continue;
            };
            // A long log would hang off a slope.
            if kind == PropKind::Fixture(Fixture::MossyLog)
                && height.normal(at.x, at.y, 1.0).y < 0.96
            {
                continue;
            }
            let floats = kind == PropKind::Fixture(Fixture::LilyPads);
            let y = if floats {
                water.surface + 0.01
            } else {
                ground - 0.04
            };
            let size = pick.unit();
            let scale = match kind {
                PropKind::Fixture(Fixture::GlowMushrooms) => 0.6 + 0.4 * size,
                PropKind::Fixture(Fixture::MossyLog) => 0.8 + 0.4 * size,
                _ => 0.8 + 0.7 * size,
            };
            let local = at - center;
            cover.push(PropPlacement {
                kind,
                position: Vec3::new(local.x, y, local.y),
                yaw: pick.unit() * TAU,
                pitch: 0.0,
                scale,
                variant: pick.next() as u32,
            });
        }
    }
    cover
}

/// What grows on ground this far `above` the water and `outside` its shore,
/// if anything; `roll` is uniform in `[0, 1)`.
fn choose(
    above: f32,
    outside: f32,
    patch: impl Fn(f64, f64) -> f32,
    roll: f32,
) -> Option<PropKind> {
    use Fixture::{Fern, GlowMushrooms, GlowPlants, LilyPads, MarshPlants, MossyLog, Sedge, Weeds};
    let kind = PropKind::Fixture;
    let chances: &[(PropKind, f32)] = if above < -0.02 {
        let shallow = smoothstep(-0.45, -0.1, above);
        &[
            (kind(LilyPads), 0.3 * patch(17.0, 0.0) * (1.0 - shallow)),
            (PropKind::Reeds, (0.06 + 0.34 * patch(12.0, 31.0)) * shallow),
        ]
    } else {
        // Thickest by the water.
        let lush = smoothstep(BANK, 9.0, outside);
        let glade = patch(27.0, 73.0);
        &[
            (kind(GlowMushrooms), 0.018 * lush),
            (kind(GlowPlants), (0.006 + 0.06 * glade * glade) * lush),
            (kind(MossyLog), 0.005 * lush),
            (kind(Sedge), (0.14 + 0.26 * patch(14.0, 11.0)) * lush),
            (kind(MarshPlants), (0.1 + 0.2 * patch(10.0, 47.0)) * lush),
            (kind(Fern), (0.05 + 0.18 * patch(19.0, 5.0)) * lush),
            (kind(Weeds), 0.07 * lush),
        ]
    };
    let mut left = roll;
    for &(kind, chance) in chances {
        if left < chance {
            return Some(kind);
        }
        left -= chance;
    }
    None
}
