//! Where fireflies live: in clumps over the pools, reeds and banks of marshes,
//! worked out off the main thread for the land around the eye, by night only.

use bevy::{
    platform::collections::HashMap,
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
};

use super::{Fly, SEEN, Swarm, abroad};
use crate::{
    camera::GameplayCamera,
    terrain::{Biome, SplitMix, Terrain, TerrainHeight, smoothstep},
    weather::Weather,
};

/// Side of the tiles they are worked out in, and of the clumps in one.
const TILE: f32 = 64.0;
const CLUMP: f32 = 16.0;
/// Most in one clump.
const MOST: f32 = 9.0;
/// How far from the water they live: all of them, and the last.
const SHORE: (f32, f32) = (5.0, 16.0);
/// Tiles worked out at once.
const AT_ONCE: usize = 3;

enum Tile {
    Sought(Task<Vec<Swarm>>),
    Found(Vec<Swarm>),
}

#[derive(Resource, Default)]
pub(super) struct Haunts(HashMap<IVec2, Tile>);

impl Haunts {
    pub(super) fn swarms(&mut self) -> impl Iterator<Item = &mut Swarm> {
        self.0.values_mut().flat_map(|tile| match tile {
            Tile::Found(swarms) => swarms.as_mut_slice(),
            Tile::Sought(_) => &mut [],
        })
    }
}

pub(super) fn reset(mut haunts: ResMut<Haunts>) {
    haunts.0.clear();
}

/// Keeps the tiles about the eye while any fireflies are out.
pub(super) fn settle(
    terrain: Res<Terrain>,
    weather: Res<Weather>,
    cameras: Query<&GlobalTransform, With<GameplayCamera>>,
    mut haunts: ResMut<Haunts>,
) {
    if abroad(&weather) <= 0.0 {
        if !haunts.0.is_empty() {
            haunts.0.clear();
        }
        return;
    }
    let Ok(camera) = cameras.single() else {
        return;
    };
    let eye = camera.translation().xz();
    let away = |tile: IVec2| {
        let low = tile.as_vec2() * TILE;
        eye.distance(eye.clamp(low, low + TILE))
    };
    haunts.0.retain(|tile, _| away(*tile) < SEEN.1 + TILE);
    let mut busy = 0;
    for tile in haunts.0.values_mut() {
        if let Tile::Sought(task) = tile {
            match block_on(poll_once(task)) {
                Some(swarms) => *tile = Tile::Found(swarms),
                None => busy += 1,
            }
        }
    }
    let low = ((eye - SEEN.1) / TILE).floor().as_ivec2();
    let high = ((eye + SEEN.1) / TILE).floor().as_ivec2();
    let tiles = (low.x..=high.x).flat_map(|x| (low.y..=high.y).map(move |z| IVec2::new(x, z)));
    for tile in tiles.filter(|tile| away(*tile) < SEEN.1) {
        if busy >= AT_ONCE {
            break;
        }
        if haunts.0.contains_key(&tile) {
            continue;
        }
        // Most land is no swamp, which is cheap to tell.
        let swampy = [0.0, 0.5, 1.0].iter().any(|x| {
            [0.0, 0.5, 1.0].iter().any(|z| {
                let at = (tile.as_vec2() + Vec2::new(*x, *z)) * TILE;
                terrain.height.biomes.weights(at.x, at.y)[Biome::SWAMP] > 0.0
            })
        });
        let found = if swampy {
            busy += 1;
            let (height, seed) = (terrain.height.clone(), terrain.seed);
            Tile::Sought(
                AsyncComputeTaskPool::get().spawn(async move { live(&height, seed, tile) }),
            )
        } else {
            Tile::Found(Vec::new())
        };
        haunts.0.insert(tile, found);
    }
}

/// The clumps of `tile`.
fn live(height: &TerrainHeight, seed: u32, tile: IVec2) -> Vec<Swarm> {
    let across = (TILE / CLUMP) as i32;
    let cells = (0..across).flat_map(|x| (0..across).map(move |z| IVec2::new(x, z)));
    cells
        .filter_map(|cell| clump(height, seed, tile * across + cell))
        .collect()
}

fn clump(height: &TerrainHeight, seed: u32, cell: IVec2) -> Option<Swarm> {
    let mut rng = SplitMix::new(seed ^ 0xF1EF_1135, cell);
    let middle = (cell.as_vec2() + 0.5) * CLUMP;
    let swamp = height.biomes.weights(middle.x, middle.y)[Biome::SWAMP];
    // Some clumps are thick, most are thin.
    let thick = rng.unit();
    // Each leans to amber or to green.
    let green = 0.08 + 0.75 * rng.unit().powi(2);
    let most = (MOST * swamp * (0.2 + 0.8 * thick * thick)).round() as usize;
    if most == 0 {
        return None;
    }
    let anchor = middle.extend(height.height(middle.x, middle.y)).xzy();
    let mut flies = Vec::new();
    for _ in 0..most {
        let at = middle + (Vec2::new(rng.unit(), rng.unit()) - 0.5) * CLUMP;
        let (kept, up) = (rng.unit(), rng.unit());
        let water = height.water(at);
        if !water.marsh || kept > smoothstep(SHORE.1, SHORE.0, water.outside) || height.on_road(at)
        {
            continue;
        }
        let ground = height.height(at.x, at.y).max(water.surface);
        // Most keep low, among the reeds.
        let home = Vec3::new(at.x, ground + 0.6 + 2.2 * up * up, at.y) - anchor;
        flies.push(Fly::new(home, ground + 0.25 - anchor.y, green, &mut rng));
    }
    (!flies.is_empty()).then_some(Swarm {
        surface: height.water(middle).surface,
        anchor,
        flies,
        closing: false,
        parting: None,
    })
}
