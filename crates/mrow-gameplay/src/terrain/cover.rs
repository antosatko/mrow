//! Ground cover: ferns in patches on the forest floor and along wood edges,
//! tall weeds and clumps of wild flowers on road verges, dry branches and
//! mossy rocks under the trees, and all of them along overgrown or stony
//! shores. It is drawn only near the camera
//! (`Fixture::reach`), and the plants have no body, so the car drives
//! through them; a mossy rock is knocked aside like other rocks.

use std::f32::consts::TAU;

use bevy::prelude::*;
use noise::{NoiseFn, Perlin};

use super::{
    CHUNK_SIZE, ChunkCoord, PropKind, PropPlacement, SplitMix,
    fixtures::Fixture,
    height::{TerrainHeight, in_tree_band},
    scatter::in_field,
    smoothstep,
    vegetation::woodiness,
};

/// Side of the cells cover is scattered over, one try in each.
const CELL: f32 = 4.0;
/// No cover this close to the world origin, where the car starts.
const CLEAR_START_RADIUS: f32 = 35.0;
/// How far from a road's centre line its verge reaches.
const VERGE: f32 = 15.0;
/// How far from the water its shore's growth reaches.
const SHORE: f32 = 10.0;

/// The ground cover of one chunk.
pub fn placed(height: &TerrainHeight, seed: u32, coord: ChunkCoord) -> Vec<PropPlacement> {
    let mut rng = SplitMix::new(seed ^ 0xC0E5, coord.0);
    let patches = Perlin::new(seed ^ 0xC0E5);
    let corner = coord.center() - Vec2::splat(CHUNK_SIZE / 2.0);
    let cells = (CHUNK_SIZE / CELL) as i32;
    let mut cover = Vec::new();
    for row in 0..cells {
        for column in 0..cells {
            let (jx, jz, roll) = (rng.unit(), rng.unit(), rng.unit());
            let mut pick = SplitMix::from_key(rng.next());
            let world = corner + Vec2::new(column as f32 + jx, row as f32 + jz) * CELL;
            let Some((fixture, most)) = choose(height, &patches, world, roll) else {
                continue;
            };
            let count = 1 + (pick.next() % most) as usize;
            for _ in 0..count {
                let around = Vec2::from_angle(pick.unit() * TAU) * pick.unit() * 1.2;
                let at = if count == 1 { world } else { world + around };
                cover.extend(seat(height, coord, at, fixture, &mut pick));
            }
        }
    }
    cover
}

/// What grows in the cell at `world`, if anything, and at most how many
/// of it in a clump; `roll` is uniform in `[0, 1)`.
fn choose(
    height: &TerrainHeight,
    patches: &Perlin,
    world: Vec2,
    roll: f32,
) -> Option<(Fixture, u64)> {
    let woods = woodiness(height, world);
    let verge = height
        .road(world)
        .map_or(0.0, |road| smoothstep(VERGE, VERGE - 4.0, road.distance));
    let patch = |size: f64, offset: f64| {
        let p = [
            f64::from(world.x) / size + offset,
            f64::from(world.y) / size,
        ];
        patches.get(p) as f32 * 0.5 + 0.5
    };
    let (ferns, blooms) = (patch(23.0, 0.0), patch(11.0, 57.0));
    let edge = woods * (1.0 - woods) * 4.0;
    let mut chances = [
        (
            Fixture::Fern,
            (0.04 + 0.22 * ferns) * woods + 0.1 * edge * ferns,
            2,
        ),
        (Fixture::Branches, 0.025 * woods, 1),
        (Fixture::MossRock, 0.012 * woods, 1),
        (Fixture::Weeds, 0.12 * verge + 0.06 * edge + 0.006, 1),
        (
            Fixture::Flowers,
            (0.36 * verge + 0.08 * edge + 0.02) * blooms,
            5,
        ),
    ];
    let water = height.water(world);
    if water.outside < SHORE && !water.marsh {
        let shore = height.shore(world, &water);
        let near = smoothstep(SHORE, 3.0, water.outside);
        let lush = shore.overgrown * near;
        let lush = lush * if water.lake < SHORE { 1.7 } else { 1.0 };
        chances[0].1 += 0.22 * lush;
        chances[2].1 += 0.3 * shore.stony * smoothstep(7.0, 1.0, water.outside);
        chances[3].1 += 0.28 * lush;
        chances[4].1 += 0.12 * lush * blooms;
    }
    let mut left = roll;
    for (fixture, chance, most) in chances {
        if left < chance {
            return Some((fixture, most));
        }
        left -= chance;
    }
    None
}

/// `fixture` placed at `at` in `coord`, a little sunk into the ground (a
/// rock into the lowest ground under it); `None` where nothing may grow.
fn seat(
    height: &TerrainHeight,
    coord: ChunkCoord,
    at: Vec2,
    fixture: Fixture,
    rng: &mut SplitMix,
) -> Option<PropPlacement> {
    if at.length() < CLEAR_START_RADIUS
        || height.on_site(at, 3.0)
        || height.on_road(at)
        || height.near_water(
            at,
            if fixture == Fixture::MossRock {
                -2.5
            } else {
                0.4
            },
        )
        || in_field(height, at)
        || !height.landmarks.clear(height, at)
    {
        return None;
    }
    let ground = height.height(at.x, at.y);
    if !in_tree_band(ground) {
        return None;
    }
    let size = rng.unit();
    let (scale, sink) = match fixture {
        Fixture::MossRock => (0.6 + 0.6 * size, 0.12),
        Fixture::Flowers => (0.9 + 0.5 * size, 0.02),
        _ => (0.8 + 0.5 * size, 0.04),
    };
    let mut y = ground;
    match fixture {
        // A long branch would hang off a slope.
        Fixture::Branches if height.normal(at.x, at.y, 1.0).y < 0.93 => return None,
        Fixture::MossRock => {
            let reach = 0.7 * scale;
            for step in 0..4 {
                let around = at + Vec2::from_angle(step as f32 * TAU / 4.0) * reach;
                y = y.min(height.height(around.x, around.y));
            }
            if ground - y > reach {
                return None;
            }
        }
        _ => {}
    }
    let local = at - coord.center();
    Some(PropPlacement {
        kind: PropKind::Fixture(fixture),
        position: Vec3::new(local.x, y - sink * scale, local.y),
        yaw: rng.unit() * TAU,
        pitch: 0.0,
        scale,
        variant: rng.next() as u32,
    })
}
