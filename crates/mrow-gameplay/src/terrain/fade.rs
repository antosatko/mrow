//! Dithering the land and what stands on it into the sky at the view distance.

use bevy::{camera::visibility::VisibilityRange, prelude::*};

use super::{
    CHUNK_SIZE, GroundMaterial, TerrainMaterial, ground, imposters::Detail, lod::GroundLevel,
};
use crate::settings::PlayerSettings;

/// Distances from the camera where the land starts to fade into the sky
/// and where it is gone, for a view distance in chunks. It ends inside the
/// loaded square, so its corners and streaming never show.
pub fn visible_range(view_distance: u32) -> Vec2 {
    let end = (view_distance as f32 - 0.5).max(1.0) * CHUNK_SIZE;
    Vec2::new((end - 1.5 * CHUNK_SIZE).max(0.0), end)
}

/// Marks a mesh that dithers out between the two `visible_range` distances.
/// Props dither as a whole; a terrain chunk is too big for that, so its
/// shader dithers each pixel by its own distance and the chunk is only
/// culled once all of it is past the end.
#[derive(Component)]
pub struct DistanceFade;

/// The range a `DistanceFade` mesh is drawn in at `view_distance`; a prop
/// mesh with a `Detail` draws only its side of the imposter handoff, and a
/// ground mesh only its level's distances.
pub(super) fn fade_range(
    view_distance: u32,
    level: Option<&GroundLevel>,
    detail: Option<&Detail>,
) -> VisibilityRange {
    let range = visible_range(view_distance);
    if let Some(range) = detail.and_then(|detail| detail.range(range)) {
        return range;
    }
    if let Some(level) = level {
        // A chunk's centre is at most half a diagonal (~45 m) from its
        // nearest point, so past this it has no pixel left inside the fade.
        return level.range(range.y + CHUNK_SIZE * 0.75);
    }
    VisibilityRange {
        start_margin: 0.0..0.0,
        end_margin: range.x..range.y,
        use_aabb: true,
    }
}

/// Gives a `DistanceFade` mesh its range as it spawns. A system would do so
/// a frame late, and everything on a new chunk past the fade would flash up
/// at full strength for that frame.
pub(super) fn fade_new_mesh(
    added: On<Add<DistanceFade>>,
    settings: Res<PlayerSettings>,
    levels: Query<&GroundLevel>,
    details: Query<&Detail>,
    mut commands: Commands,
) {
    let range = fade_range(
        settings.graphics.view_chunks(),
        levels.get(added.entity).ok(),
        details.get(added.entity).ok(),
    );
    commands.entity(added.entity).try_insert(range);
}

/// Gives a mesh its handoff range when its `Detail` comes after its
/// `DistanceFade`, as it does when spawning adds it in a second command:
/// left at the plain fade, models and imposters would both draw out to the
/// view distance.
pub(super) fn fade_new_detail(
    added: On<Add<Detail>>,
    settings: Res<PlayerSettings>,
    faded: Query<Option<&GroundLevel>, With<DistanceFade>>,
    details: Query<&Detail>,
    mut commands: Commands,
) {
    let Ok(level) = faded.get(added.entity) else {
        return;
    };
    let range = fade_range(
        settings.graphics.view_chunks(),
        level,
        details.get(added.entity).ok(),
    );
    commands.entity(added.entity).try_insert(range);
}

/// Moves every fade, and the ground and river shaders' own, to a changed
/// view distance.
pub(super) fn update_fades(
    settings: Res<PlayerSettings>,
    mut shown: Local<Option<u32>>,
    mut commands: Commands,
    ground: Option<Res<TerrainMaterial>>,
    mut grounds: ResMut<Assets<GroundMaterial>>,
    water: Option<Res<crate::environment::RiverWater>>,
    mut waters: ResMut<Assets<crate::environment::SeaMaterial>>,
    all: Query<(Entity, Option<&GroundLevel>, Option<&Detail>), With<DistanceFade>>,
) {
    // Other settings change far more often, while a slider is dragged.
    let view = settings.graphics.view_chunks();
    if shown.replace(view) == Some(view) {
        return;
    }
    let range = visible_range(view);
    if let Some(ground) = &ground {
        ground::set_fade(&mut grounds, &ground.levels, range);
    }
    if let Some(water) = &water {
        water.set_fade(&mut waters, range);
    }
    for (entity, level, detail) in &all {
        // A shorter view distance unloads chunks in this same frame, so some
        // may be gone by the time this is carried out.
        commands.entity(entity).try_insert(fade_range(
            settings.graphics.view_chunks(),
            level,
            detail,
        ));
    }
}
