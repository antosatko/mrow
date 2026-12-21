//! Sky and light: Bevy's procedural atmosphere, a fixed afternoon sun, and
//! the camera parts that render them (`graphics` sets how fine the shadows
//! are, and the exposure and colours). The atmosphere
//! also lights the scene: its sky becomes the ambient light and reflections,
//! and its haze (aerial perspective) fades distant land toward the sky.

use bevy::{
    light::{
        Atmosphere, AtmosphereEnvironmentMapLight, CascadeShadowConfig,
        atmosphere::{Falloff, PhaseFunction, ScatteringMedium, ScatteringTerm},
        light_consts::lux,
    },
    pbr::AtmosphereSettings,
    prelude::*,
};
use mrow_core::state::AppState;

use super::air::clear_air;
use crate::{camera::GameplayCamera, settings::PlayerSettings};

/// Atmosphere metres per world metre. The loaded world ends a few hundred
/// metres out, too close for real air to haze it; scaling the air keeps the
/// sky's look and makes the haze grow over our distances instead.
const AIR_SCALE: f32 = 10.0;
/// Sun height above the horizon and compass bearing, in radians: an
/// afternoon sun, low enough for shadows that show the terrain shape.
const SUN_ELEVATION: f32 = 0.7;
const SUN_BEARING: f32 = 0.7;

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
        CascadeShadowConfig::default(),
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

/// Gives the gameplay camera what renders the sky and lights by it.
pub(crate) fn dress_camera(
    add: On<Add<GameplayCamera>>,
    settings: Res<PlayerSettings>,
    mut commands: Commands,
) {
    let side = settings.graphics.reflection_side();
    commands.entity(add.entity).insert((
        AtmosphereSettings::default(),
        // The sky's reflection map at its set size; Bevy's default 128 px is
        // too blurry for calm water, which mirrors it.
        AtmosphereEnvironmentMapLight {
            size: UVec2::splat(side),
            ..default()
        },
        clear_air(),
    ));
}
