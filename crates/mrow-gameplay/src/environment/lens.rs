//! Raindrops on the camera's lens: a full-screen pass (`lens.wesl`) that
//! bends the picture through small drops while it rains. The idea is from the
//! raindrops effect in bevy-vfx-bag; the drops here are made in the shader
//! instead of read from a texture.

use avian3d::prelude::{Physics, PhysicsTime};
use bevy::{
    anti_alias::taa::TemporalAntiAliasing,
    asset::embedded_asset,
    core_pipeline::{
        Core3dSystems,
        fullscreen_material::{FullscreenMaterial, FullscreenMaterialPlugin},
    },
    ecs::{schedule::ScheduleConfigs, system::BoxedSystem},
    post_process::{bloom::bloom, motion_blur::motion_blur},
    prelude::*,
    render::{RenderApp, extract_component::ExtractComponent, render_resource::ShaderType},
    shader::ShaderRef,
};

use crate::{
    camera::GameplayCamera,
    graphics::rain_strength,
    settings::PlayerSettings,
    terrain::{SNOW_LINE, smoothstep},
    weather::Weather,
};

const SHADER: &str = "embedded://mrow_gameplay/environment/lens.wesl";

pub(super) fn plugin(app: &mut App) {
    embedded_asset!(app, "lens.wesl");
    app.add_plugins(FullscreenMaterialPlugin::<WetLens>::default());
}

#[derive(Component, ExtractComponent, Clone, Copy, Default, ShaderType)]
#[extract_app(RenderApp)]
pub(crate) struct WetLens {
    /// How wet the lens is (0 to 1), seconds, how strongly drops show, and
    /// one unused.
    lens: Vec4,
}

impl FullscreenMaterial for WetLens {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    /// After motion blur, which would smear the drops, which sit on the
    /// lens, along the world's motion. Before bloom, as every other effect
    /// comes after that: two effects without an order between them hand the
    /// picture on wrongly, and what came before them is lost.
    fn schedule_configs(system: ScheduleConfigs<BoxedSystem>) -> ScheduleConfigs<BoxedSystem> {
        system
            .in_set(Core3dSystems::PostProcess)
            .after(motion_blur)
            .before(bloom)
    }
}

/// Wets the lens with the rain. A dry lens has no pass at all.
pub(super) fn wet_the_lens(
    mut commands: Commands,
    time: Res<Time>,
    physics: Res<Time<Physics>>,
    weather: Res<Weather>,
    settings: Res<PlayerSettings>,
    mut cameras: Query<
        (
            Entity,
            &GlobalTransform,
            Option<&mut WetLens>,
            Has<TemporalAntiAliasing>,
        ),
        With<GameplayCamera>,
    >,
) {
    for (entity, camera, lens, blended) in &mut cameras {
        // Snow does not stick.
        let rain = 1.0 - smoothstep(SNOW_LINE - 18.0, SNOW_LINE - 6.0, camera.translation().y);
        let wet = if settings.graphics.raindrops {
            weather.look().rain * rain
        } else {
            0.0
        };
        let strength = rain_strength(blended);
        match lens {
            None if wet > 0.0 => {
                commands.entity(entity).insert(WetLens {
                    lens: Vec4::new(wet, 0.0, strength, 0.0),
                });
            }
            Some(_) if wet <= 0.0 => {
                commands.entity(entity).remove::<WetLens>();
            }
            Some(mut lens) if !physics.is_paused() => {
                lens.lens.x = wet;
                lens.lens.z = strength;
                // Wrapped where every drop's cycle is whole (`lens.wesl`).
                lens.lens.y = (lens.lens.y + time.delta_secs()) % 600.0;
            }
            _ => {}
        }
    }
}
