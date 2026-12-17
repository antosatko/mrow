//! The arrow that shows the way in a race where the road does not: its
//! ViewModel, the material that draws it (`way_arrow.wesl`), and their
//! projection.

use bevy::{
    asset::embedded_asset,
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
    shader::ShaderRef,
};
use mrow_gameplay::{camera::GameplayCamera, car::Car, race::Race};

/// How fast it turns and fades, per second.
const TURNING: f32 = 12.0;
const FADING: f32 = 8.0;

/// The node that shows the arrow.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(crate) struct WayArrowFace;

#[derive(ShaderType, Clone, Debug, Default, PartialEq)]
struct WayArrowUniform {
    look: Vec4,
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub(crate) struct WayArrowMaterial {
    #[uniform(0)]
    arrow: WayArrowUniform,
}

impl UiMaterial for WayArrowMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://mrow_game_ui/way_arrow.wesl".into()
    }
}

#[derive(Resource, Debug, Default, PartialEq)]
pub(crate) struct WayArrowViewModel {
    /// Radians clockwise from where the camera looks.
    turn: f32,
    opacity: f32,
}

pub(crate) fn plugin(app: &mut App) {
    embedded_asset!(app, "way_arrow.wesl");
    app.add_plugins(UiMaterialPlugin::<WayArrowMaterial>::default())
        .init_resource::<WayArrowViewModel>();
}

pub(crate) fn sync_way_arrow_view_model(
    time: Res<Time>,
    race: Res<Race>,
    cars: Query<&Transform, With<Car>>,
    cameras: Query<&GlobalTransform, With<GameplayCamera>>,
    faces: Query<(), With<WayArrowFace>>,
    mut view_model: ResMut<WayArrowViewModel>,
) {
    let (Ok(car), Ok(camera)) = (cars.single(), cameras.single()) else {
        return;
    };
    if faces.is_empty() {
        return;
    }
    let share = |speed: f32| 1.0 - (-speed * time.delta_secs()).exp();
    let (mut turn, mut opacity) = (view_model.turn, view_model.opacity);
    if let Some(to) = race.way(car.translation) {
        // X is east and Z south, so a positive angle is to the right.
        let wanted = (camera.forward().xz()).angle_to((to - car.translation).xz());
        if opacity < 0.05 {
            turn = wanted;
        }
        let short = Rot2::radians(turn).angle_to(Rot2::radians(wanted));
        turn = Rot2::radians(turn + short * share(TURNING)).as_radians();
        opacity += (1.0 - opacity) * share(FADING);
    } else {
        opacity -= opacity * share(FADING);
        if opacity < 0.01 {
            opacity = 0.0;
        }
    }
    view_model.set_if_neq(WayArrowViewModel { turn, opacity });
}

pub(crate) fn way_arrow_projection(
    view_model: Res<WayArrowViewModel>,
    faces: Query<(Entity, Option<&MaterialNode<WayArrowMaterial>>), With<WayArrowFace>>,
    mut materials: ResMut<Assets<WayArrowMaterial>>,
    mut commands: Commands,
) {
    let arrow = WayArrowUniform {
        look: Vec4::new(view_model.turn, view_model.opacity, 0.0, 0.0),
    };
    for (entity, material) in &faces {
        let Some(material) = material else {
            let material = materials.add(WayArrowMaterial {
                arrow: arrow.clone(),
            });
            commands.entity(entity).insert(MaterialNode(material));
            continue;
        };
        if view_model.is_changed()
            && let Some(mut material) = materials.get_mut(&material.0)
        {
            material.arrow.clone_from(&arrow);
        }
    }
}
