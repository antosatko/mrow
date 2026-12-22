//! Sunlight and skylight for Solari, which reads neither quite as the rest
//! of the renderer does.

use bevy::{
    light::GeneratedEnvironmentMapLight,
    pbr::{ExtractedDirectionalLight, prepare_lights},
    prelude::*,
    render::{Render, RenderApp, RenderSystems},
    solari::scene::prepare_raytracing_scene_resources,
};

use super::Raytracing;
use crate::tuning::tune;

/// Light from the sky as a share of what the game's other lighting gets: rays
/// find much of the sky hidden, which that does not know.
const SKY: f32 = 1.3;
/// What clear air as deep as the atmosphere takes from red, green and blue
/// light, as optical depth: `hazy_air` in `environment/sky.rs`, straight up.
const AIR: Vec3 = Vec3::new(0.074, 0.154, 0.284);

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Update, share_sky.after(super::share_picture));
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render.add_systems(
            Render,
            filter_sun
                .in_set(RenderSystems::PrepareResources)
                .after(prepare_lights)
                .before(prepare_raytracing_scene_resources),
        );
    }
}

/// Gives Solari the light from the sky that weather makes, which the game
/// sets on `EnvironmentMapLight` alone; it reads the other.
fn share_sky(
    on: Res<Raytracing>,
    mut cameras: Query<(&EnvironmentMapLight, &mut GeneratedEnvironmentMapLight)>,
) {
    if !on.0 {
        return;
    }
    for (sky, mut rays) in &mut cameras {
        let intensity = sky.intensity * tune("sky", SKY);
        if rays.intensity != intensity {
            rays.intensity = intensity;
        }
    }
}

/// Colours the sun as the air does. Bevy's shaders do that themselves and
/// Solari's do not, so this comes after the lights are ready for the former.
/// Lights are extracted anew each frame, so it does not add up.
fn filter_sun(mut suns: Query<&mut ExtractedDirectionalLight>) {
    for mut sun in &mut suns {
        let height = sun.transform.back().y.max(0.05);
        let left = (-AIR / height).exp();
        sun.color.red *= left.x;
        sun.color.green *= left.y;
        sun.color.blue *= left.z;
    }
}
