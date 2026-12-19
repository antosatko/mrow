//! The swamp's own props and where they stand: dead and leaning trees on
//! the mounds and banks of marsh pools, and clumps of reeds and cattails
//! along their water's edge. Dead trees are trees (`PropKind::Tree` with
//! `DEAD` set in their variant, so they topple, burn and get imposters like
//! any tree); their primitive looks are built here. Reeds are a breakable
//! (`breakables.rs`).

use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::prelude::*;

use super::{
    CHUNK_SIZE, ChunkCoord, PropKind, PropPlacement, SplitMix, TerrainHeight, biome::Biome,
    prop_models::Part,
};

/// Set in a tree's variant to pick a dead tree's look.
pub(super) const DEAD: u32 = 1 << 31;
/// Spots tried per chunk, each kept as often as the land is swamp.
const ATTEMPTS: u32 = 36;
/// Share of kept spots tried for a dead tree first; the rest for reeds.
const TREE_SHARE: f32 = 0.35;

/// The swamp props standing on the chunk at `coord`.
pub(super) fn placed(height: &TerrainHeight, seed: u32, coord: ChunkCoord) -> Vec<PropPlacement> {
    let mut rng = SplitMix::new(seed ^ 0x5A4D_9001, coord.0);
    let center = coord.center();
    let mut props = Vec::new();
    for _ in 0..ATTEMPTS {
        let local = Vec2::new(rng.unit() - 0.5, rng.unit() - 0.5) * CHUNK_SIZE;
        let world = center + local;
        let (keep, pick, yaw, lean, scale) = (
            rng.unit(),
            rng.unit(),
            rng.unit() * TAU,
            rng.unit() - 0.5,
            rng.unit(),
        );
        let variant = rng.next() as u32 & !DEAD;
        // The cheapest test first.
        if keep >= height.biomes.weights(world.x, world.y)[Biome::SWAMP] {
            continue;
        }
        let water = height.water(world);
        if !water.marsh
            || water.outside > 14.0
            || height.on_road(world)
            || height.on_site(world, 4.0)
        {
            continue;
        }
        let y = height.height(world.x, world.y);
        let above = y - water.surface;
        let position = Vec3::new(local.x, y, local.y);
        if pick < TREE_SHARE {
            // On mounds and banks out of the water, not too steep.
            if above < 0.2 || height.normal(world.x, world.y, 1.0).y < 0.8 {
                continue;
            }
            props.push(PropPlacement {
                kind: PropKind::Tree,
                position,
                yaw,
                pitch: lean * 0.6,
                scale: 0.75 + scale * 0.6,
                variant: variant | DEAD,
            });
        } else if (-0.4..0.3).contains(&above) && water.outside > -7.0 {
            // At the water's edge, in the shallows or just above them.
            props.push(PropPlacement {
                kind: PropKind::Reeds,
                position,
                yaw,
                pitch: 0.0,
                scale: 0.8 + scale * 0.5,
                variant,
            });
        }
    }
    props
}

/// The primitive looks of dead trees: bare, tapering trunks, some snapped
/// off short, with a few crooked branches.
pub(super) fn dead_tree_looks(
    meshes: &mut Assets<Mesh>,
    bark: Handle<StandardMaterial>,
) -> Vec<Vec<Part>> {
    // Trunk height, then each branch's height up the trunk, length, angle
    // out from upright, and turn about the trunk.
    let shapes: [(f32, &[(f32, f32, f32, f32)]); 3] = [
        (
            6.5,
            &[
                (3.2, 2.2, 0.9, 0.0),
                (4.4, 1.6, 0.7, 2.3),
                (5.3, 1.2, 1.1, 4.1),
            ],
        ),
        (3.4, &[(2.1, 1.4, 1.0, 1.2)]),
        (5.2, &[(2.6, 2.4, 1.2, 3.5), (3.9, 1.4, 0.6, 0.6)]),
    ];
    shapes
        .iter()
        .map(|&(tall, branches)| {
            let trunk = meshes.add(ConicalFrustum {
                radius_top: 0.08,
                radius_bottom: 0.26,
                height: tall,
            });
            let mut parts = vec![(
                trunk,
                bark.clone(),
                Transform::from_xyz(0.0, tall / 2.0, 0.0),
            )];
            for &(up, length, out, turn) in branches {
                let mesh = meshes.add(ConicalFrustum {
                    radius_top: 0.03,
                    radius_bottom: 0.09,
                    height: length,
                });
                let rotation =
                    Quat::from_rotation_y(turn) * Quat::from_rotation_z(out.min(FRAC_PI_2));
                let start = Vec3::Y * up;
                let middle = start + rotation * Vec3::Y * (length / 2.0);
                parts.push((
                    mesh,
                    bark.clone(),
                    Transform::from_translation(middle).with_rotation(rotation),
                ));
            }
            parts
        })
        .collect()
}
