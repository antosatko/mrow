//! What a race's minimap shows: a picture of the land around the course,
//! drawn while the world loads, and where the rivals are.

use std::sync::Arc;

use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
};

use super::{Course, Race};
use crate::terrain::{Terrain, TerrainHeight, WATER_LEVEL};

/// Pixels along each side, and the land shown beyond the course, in metres.
const PIXELS: u32 = 320;
const MARGIN: f32 = 450.0;
/// The colour of roads.
const ROAD: Vec3 = Vec3::new(0.70, 0.67, 0.58);

#[derive(Resource, Default)]
pub struct RaceMap {
    /// Seen from above, north at the top, once it is drawn.
    pub image: Option<Handle<Image>>,
    /// The picture's north-west corner, and its side in metres.
    pub low: Vec2,
    pub span: f32,
    pub rivals: Vec<Vec2>,
    course: Arc<Course>,
    task: Option<Task<Vec<u8>>>,
}

/// Draws the map of a new course on the task pool.
pub(super) fn draw_map(
    race: Res<Race>,
    terrain: Option<Res<Terrain>>,
    mut map: ResMut<RaceMap>,
    mut images: ResMut<Assets<Image>>,
) {
    if !Arc::ptr_eq(&race.course, &map.course) && !race.course.points.is_empty() {
        let Some(terrain) = terrain else {
            return;
        };
        let points = || race.course.points.iter().map(|point| point.xz());
        let low = points().reduce(Vec2::min).unwrap_or_default() - MARGIN;
        let high = points().reduce(Vec2::max).unwrap_or_default() + MARGIN;
        let span = (high - low).max_element();
        let low = (low + high - span) * 0.5;
        let height = terrain.height.clone();
        *map = RaceMap {
            low,
            span,
            course: race.course.clone(),
            task: Some(
                AsyncComputeTaskPool::get().spawn(async move { land(&height, low, span, PIXELS) }),
            ),
            ..default()
        };
        return;
    }
    if map.task.is_none() {
        return;
    }
    let Some(pixels) = map
        .bypass_change_detection()
        .task
        .as_mut()
        .and_then(|task| block_on(poll_once(task)))
    else {
        return;
    };
    map.task = None;
    map.image = Some(images.add(Image::new(
        Extent3d {
            width: PIXELS,
            height: PIXELS,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )));
}

/// The sea, rivers, lakes and marsh pools in blue, roads and streets pale, and land from green to bare rock and snow by its height,
/// lit from the north-west so hills show.
pub(super) fn land(height: &TerrainHeight, low: Vec2, span: f32, pixels: u32) -> Vec<u8> {
    let side = pixels as usize;
    let step = span / pixels as f32;
    let places: Vec<Vec2> = (0..side * side)
        .map(|index| {
            let pixel = Vec2::new((index % side) as f32, (index / side) as f32) + 0.5;
            low + pixel * step
        })
        .collect();
    let (ground, water): (Vec<f32>, Vec<f32>) = (places.iter())
        .map(|at| (height.height(at.x, at.y), height.water_surface(*at)))
        .unzip();
    let mut bytes = Vec::with_capacity(side * side * 4);
    for (index, here) in ground.iter().enumerate() {
        let (x, y) = (index % side, index / side);
        let east = ground[y * side + (x + 1).min(side - 1)];
        let south = ground[(y + 1).min(side - 1) * side + x];
        let color = if *here < water[index] {
            let depth = ((water[index] - here) / 18.0).clamp(0.0, 1.0);
            Vec3::new(0.16, 0.40, 0.62).lerp(Vec3::new(0.07, 0.20, 0.38), depth)
        } else {
            let rise = here - WATER_LEVEL;
            let land = Vec3::new(0.33, 0.45, 0.24)
                .lerp(Vec3::new(0.47, 0.43, 0.36), (rise / 60.0).clamp(0.0, 1.0))
                .lerp(
                    Vec3::new(0.85, 0.87, 0.9),
                    ((rise - 70.0) / 40.0).clamp(0.0, 1.0),
                );
            let light = 1.0 + ((east - here) + (south - here)) / step * 0.9;
            land * light.clamp(0.45, 1.5)
        };
        // Roads, no thinner than can be seen, and streets.
        let color = match height.paved(places[index], step * 0.6) {
            0.0 => color,
            share => color.lerp(ROAD, share),
        };
        let byte = |value: f32| (value.clamp(0.0, 1.0) * 255.0) as u8;
        bytes.extend([byte(color.x), byte(color.y), byte(color.z), u8::MAX]);
    }
    bytes
}
