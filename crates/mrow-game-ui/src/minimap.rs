//! The race minimap: its ViewModel (the land, the course, the next gate and
//! the rivals as seen from the car), the material that draws it
//! (`minimap.wesl`), and their projection.

use bevy::{
    asset::embedded_asset,
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
    shader::ShaderRef,
};
use mrow_gameplay::{
    car::Car,
    race::{Race, RaceMap},
};

/// Metres from the car to the rim, on a road and across country, where the
/// way is longer to look ahead for.
const ROAD_RADIUS: f32 = 260.0;
const OPEN_RADIUS: f32 = 480.0;
/// Course points shown, and rivals at most.
const POINTS: usize = 64;
const RIVALS: usize = 8;

/// The node that shows the map.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(crate) struct MinimapFace;

#[derive(ShaderType, Clone, Debug, Default, PartialEq)]
pub(crate) struct MinimapUniform {
    place: Vec4,
    gate: Vec4,
    counts: Vec4,
    line: [Vec4; POINTS / 2],
    rivals: [Vec4; RIVALS / 2],
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub(crate) struct MinimapMaterial {
    #[uniform(0)]
    map: MinimapUniform,
    #[texture(1)]
    #[sampler(2)]
    land: Option<Handle<Image>>,
}

impl UiMaterial for MinimapMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://mrow_game_ui/minimap.wesl".into()
    }
}

#[derive(Resource, Debug, Default, PartialEq)]
pub(crate) struct MinimapViewModel {
    map: MinimapUniform,
    land: Option<Handle<Image>>,
}

pub(crate) fn plugin(app: &mut App) {
    embedded_asset!(app, "minimap.wesl");
    app.add_plugins(UiMaterialPlugin::<MinimapMaterial>::default())
        .init_resource::<MinimapViewModel>();
}

pub(crate) fn sync_minimap_view_model(
    race: Res<Race>,
    land: Res<RaceMap>,
    cars: Query<&Transform, With<Car>>,
    faces: Query<(), With<MinimapFace>>,
    mut view_model: ResMut<MinimapViewModel>,
) {
    let Ok(car) = cars.single() else {
        return;
    };
    if faces.is_empty() {
        return;
    }
    let at = car.translation.xz();
    // Pointing straight up or down, the car has no heading; its belly does.
    let forward = (car.rotation * Vec3::NEG_Z)
        .xz()
        .try_normalize()
        .unwrap_or(Vec2::NEG_Y);
    let right = Vec2::new(-forward.y, forward.x);
    let course = race.course();
    let radius = if course.on_road {
        ROAD_RADIUS
    } else {
        OPEN_RADIUS
    };
    let seen = |point: Vec2| {
        let off = (point - at) / radius;
        Vec2::new(off.dot(right), off.dot(forward))
    };
    let mut map = MinimapUniform::default();
    let span = land.span.max(1.0);
    let place = (at - land.low) / span;
    let look = forward * radius / span;
    map.place = Vec4::new(place.x, place.y, look.x, look.y);
    if let Some(gate) = race.next_gate()
        && !course.hidden
    {
        let gate = seen(gate.at.xz());
        map.gate = Vec4::new(gate.x, gate.y, 1.0, 0.0);
    }
    map.gate.w = f32::from(u8::from(land.image.is_some()));
    // Across country there is no one way to show.
    let mut points = 0;
    if course.on_road && !course.hidden {
        let reach = radius * 1.5;
        let step = reach * 2.0 / (POINTS - 1) as f32;
        // Whole steps along the course, so the line does not shimmer.
        let first = ((race.along() - reach) / step).floor() * step;
        for index in 0..POINTS {
            let along = first + step * index as f32;
            if (0.0..=course.length()).contains(&along) {
                pack(&mut map.line, points, seen(course.at(along).xz()));
                points += 1;
            }
        }
    }
    let mut rivals = 0;
    for rival in &land.rivals {
        let rival = seen(*rival);
        if rival.length() < 1.1 && rivals < RIVALS {
            pack(&mut map.rivals, rivals, rival);
            rivals += 1;
        }
    }
    map.counts = Vec4::new(points as f32, rivals as f32, 0.0, 0.0);
    view_model.set_if_neq(MinimapViewModel {
        map,
        land: land.image.clone(),
    });
}

/// Two points fill each vector.
fn pack(into: &mut [Vec4], index: usize, point: Vec2) {
    let pair = &mut into[index / 2];
    if index.is_multiple_of(2) {
        (pair.x, pair.y) = (point.x, point.y);
    } else {
        (pair.z, pair.w) = (point.x, point.y);
    }
}

pub(crate) fn minimap_projection(
    view_model: Res<MinimapViewModel>,
    faces: Query<(Entity, Option<&MaterialNode<MinimapMaterial>>), With<MinimapFace>>,
    mut materials: ResMut<Assets<MinimapMaterial>>,
    mut commands: Commands,
) {
    for (entity, material) in &faces {
        let Some(material) = material else {
            let material = materials.add(MinimapMaterial {
                map: view_model.map.clone(),
                land: view_model.land.clone(),
            });
            commands.entity(entity).insert(MaterialNode(material));
            continue;
        };
        if view_model.is_changed()
            && let Some(mut material) = materials.get_mut(&material.0)
        {
            material.map.clone_from(&view_model.map);
            material.land.clone_from(&view_model.land);
        }
    }
}
