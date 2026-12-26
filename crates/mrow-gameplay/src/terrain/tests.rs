//! Tests of the terrain's collider, chunks and streaming.

use super::*;

/// The collider must match the rendered surface: a ray straight down at a
/// grid point hits at the height the mesh has there.
#[test]
fn the_collider_matches_the_height_field() {
    let height = TerrainHeight::new(3);
    let coord = ChunkCoord(IVec2::new(4, 2));
    let data = mesh::ChunkData::generate(&height, coord);
    let (_, collider) = data.build();
    let center = coord.center();
    let step = CHUNK_SIZE / CHUNK_CELLS as f32;
    for (ix, iz) in [(3, 7), (20, 5), (11, 29)] {
        let local = Vec2::new(ix as f32 * step, iz as f32 * step) - CHUNK_SIZE / 2.0;
        let world = center + local;
        let expected = height.height(world.x, world.y);
        let hit = collider
            .cast_ray(
                Vec3::ZERO,
                Quat::IDENTITY,
                Vec3::new(local.x, 500.0, local.y),
                Vec3::NEG_Y,
                1000.0,
                true,
            )
            .expect("ray hits the chunk");
        let hit_height = 500.0 - hit.0;
        assert!(
            (hit_height - expected).abs() < 1e-2,
            "({ix}, {iz}): {hit_height} vs {expected}"
        );
    }
}
