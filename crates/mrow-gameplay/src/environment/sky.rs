//! Sky and light: Bevy's procedural atmosphere, a fixed afternoon sun, and
//! the camera parts that render them (HDR, exposure, bloom). The atmosphere
//! also lights the scene: its sky becomes the ambient light and reflections,
//! and its haze (aerial perspective) fades distant land toward the sky.

use bevy::{
    camera::Exposure,
    light::{
        Atmosphere, AtmosphereEnvironmentMapLight, CascadeShadowConfigBuilder,
        atmosphere::{Falloff, PhaseFunction, ScatteringMedium, ScatteringTerm},
        light_consts::lux,
    },
    pbr::AtmosphereSettings,
    post_process::bloom::Bloom,
    prelude::*,
    render::view::{ColorGrading, ColorGradingGlobal, ColorGradingSection},
};
use mrow_core::state::AppState;

use super::air::clear_air;
use crate::camera::GameplayCamera;

/// Atmosphere metres per world metre. The loaded world ends a few hundred
/// metres out, too close for real air to haze it; scaling the air keeps the
/// sky's look and makes the haze grow over our distances instead.
const AIR_SCALE: f32 = 10.0;
/// Sun height above the horizon and compass bearing, in radians: an
/// afternoon sun, low enough for shadows that show the terrain shape.
const SUN_ELEVATION: f32 = 0.7;
const SUN_BEARING: f32 = 0.7;

/// How bright the picture is, in EV100 (lower is brighter). By the book
/// sunlight is 15, but that is for sunlit white; our grass and the sky came
/// out dark and grey.
const EXPOSURE: f32 = 13.7;
/// How much stronger than real the colours are, before and after the
/// tonemapper, which takes some of them away.
const SATURATION: (f32, f32) = (1.12, 1.15);

#[derive(Component)]
pub(crate) struct Sun;

pub(crate) fn spawn_sky(mut commands: Commands, mut media: ResMut<Assets<ScatteringMedium>>) {
    let atmosphere = Atmosphere::earth(media.add(hazy_air()));
    let planet_center = -Vec3::Y * atmosphere.inner_radius / AIR_SCALE;
    commands.spawn((
        Name::new("Atmosphere"),
        atmosphere,
        Transform::from_translation(planet_center).with_scale(Vec3::splat(1.0 / AIR_SCALE)),
        DespawnOnExit::<AppState>(AppState::InGame),
    ));
    commands.spawn((
        Name::new("Sun"),
        Sun,
        DirectionalLight {
            // Real sunlight: the atmosphere dims and warms it on its way down.
            illuminance: lux::RAW_SUNLIGHT,
            shadow_maps_enabled: true,
            ..default()
        },
        // Tight first cascades keep the car's shadow sharp under it.
        CascadeShadowConfigBuilder {
            num_cascades: 4,
            minimum_distance: 0.1,
            first_cascade_far_bound: 12.0,
            maximum_distance: 300.0,
            ..default()
        }
        .build(),
        Transform::from_rotation(Quat::from_euler(
            EulerRot::YXZ,
            SUN_BEARING,
            -SUN_ELEVATION,
            0.0,
        )),
        DespawnOnExit::<AppState>(AppState::InGame),
    ));
}

/// Earth's air with a light, low aerosol haze, so distance reads as depth
/// without washing out the land.
fn hazy_air() -> ScatteringMedium {
    let mut air = ScatteringMedium::earth(256, 256);
    air.terms.push(ScatteringTerm {
        absorption: Vec3::splat(2.0e-7),
        scattering: Vec3::splat(4.0e-6),
        // About a 3 km scale height of the 100 km atmosphere.
        falloff: Falloff::Exponential { scale: 0.03 },
        phase: PhaseFunction::Mie { asymmetry: 0.75 },
    });
    air
}

/// Colours a little richer than real, for a bright, friendly world.
fn vivid_colors() -> ColorGrading {
    let section = ColorGradingSection {
        saturation: SATURATION.0,
        ..default()
    };
    ColorGrading {
        global: ColorGradingGlobal {
            post_saturation: SATURATION.1,
            ..default()
        },
        shadows: section,
        midtones: section,
        highlights: section,
    }
}

/// Gives the gameplay camera what renders the sky and lights by it.
pub(crate) fn dress_camera(add: On<Add<GameplayCamera>>, mut commands: Commands) {
    commands.entity(add.entity).insert((
        AtmosphereSettings::default(),
        // The sky's reflection map; the default 128 px is too blurry for
        // calm water, which mirrors it.
        AtmosphereEnvironmentMapLight {
            size: UVec2::splat(512),
            ..default()
        },
        Exposure { ev100: EXPOSURE },
        vivid_colors(),
        clear_air(),
        // Only what is brighter than white glows: the sun and its glints.
        Bloom {
            intensity: 0.08,
            ..Bloom::NATURAL
        },
    ));
}
