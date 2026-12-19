//! What the weather does to light and air: clouds dim the sun and leave
//! softer light from the sky, haze closes in, and rain darkens the ground.
//! Swamps add a pale mist of their own, whatever the weather (`SwampMist`).
//! `haze_color` is what the air fades to, shared with the cloud sheet so
//! the land, the horizon and the clouds meet in one colour.

use bevy::{
    light::{EnvironmentMapLight, light_consts::lux},
    pbr::{DistanceFog, FogFalloff},
    prelude::*,
};

use super::{Sun, lightning::Lightning};
use crate::{
    terrain::{Biome, GroundMaterial, Terrain, TerrainFocus, TerrainMaterial},
    weather::{Look, Weather},
};

/// Fog density (per metre) in the thickest fog.
const THICKEST: f32 = 0.011;
/// Fog density (per metre) the mist adds in the middle of a swamp.
const MIST: f32 = 0.0045;
/// The mist's colour in sunshine: pale and a little green.
const MIST_COLOR: Vec3 = Vec3::new(0.64, 0.71, 0.64);
/// Seconds the mist takes to close in or lift as the car comes and goes.
const MIST_EASE: f32 = 4.0;
/// How much clouds add to the light from the sky, as a share of a clear
/// sky's: what they scatter instead of letting the sun through.
const SKY_GAIN: f32 = 3.0;
/// Light from the sky as a share of the atmosphere's own: a bit more keeps
/// shadows from going black.
const SKY_FILL: f32 = 1.2;

/// The fog every gameplay camera carries from the start, clear, so no
/// shader has to compile when the weather turns.
pub(super) fn clear_air() -> DistanceFog {
    DistanceFog {
        color: Color::BLACK,
        falloff: FogFalloff::Exponential { density: 0.0 },
        ..default()
    }
}

/// How deep in swamp mist the car is, 0 to 1, eased toward the share of
/// swamp under it.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub(super) struct SwampMist(f32);

pub(super) fn breathe_swamp(
    time: Res<Time>,
    terrain: Res<Terrain>,
    focus: Res<TerrainFocus>,
    mut mist: ResMut<SwampMist>,
) {
    let at = focus.0;
    let swamp = terrain.height.biomes.weights(at.x, at.z)[Biome::SWAMP];
    let step = time.delta_secs() / MIST_EASE;
    let eased = mist.0 + (swamp - mist.0).clamp(-step, step);
    if eased != mist.0 {
        mist.0 = eased;
    }
}

/// The colour of thick air: bright in fog, slate under storm clouds, and lit
/// up by lightning.
pub(super) fn haze_color(look: &Look, flash: f32) -> Vec3 {
    let bright = Vec3::new(0.80, 0.88, 0.96);
    let dark = Vec3::new(0.19, 0.23, 0.29);
    bright.lerp(dark, look.gloom) * (1.0 + 1.5 * flash)
}

pub(super) fn shade_the_day(
    weather: Res<Weather>,
    lightning: Res<Lightning>,
    mut suns: Query<&mut DirectionalLight, With<Sun>>,
    mist: Res<SwampMist>,
    mut cameras: Query<(&mut DistanceFog, &mut EnvironmentMapLight)>,
) {
    let look = weather.look();
    let flash = lightning.flash();
    let sun_share = (1.0 - look.gloom).powf(1.25);
    let sunlight = lux::RAW_SUNLIGHT * sun_share * (1.0 + 2.0 * flash);
    for mut sun in &mut suns {
        if sun.illuminance != sunlight {
            sun.illuminance = sunlight;
        }
    }
    let haze = THICKEST * look.haze.powf(1.5);
    let mist_density = MIST * mist.0;
    let density = haze + mist_density;
    // The mist dims under clouds as the haze does, and colours the air as
    // much as it thickens it.
    let mist_color = MIST_COLOR * (1.0 - 0.7 * look.gloom) * (1.0 + 1.5 * flash);
    let share = mist_density / density.max(1e-6);
    let color = haze_color(&look, flash).lerp(mist_color, share);
    let color = Color::linear_rgb(color.x, color.y, color.z);
    // Most under bright clouds and little under black ones. The sky dims
    // with the sun, so undo that too.
    let skylight = SKY_FILL * (1.0 + SKY_GAIN * look.gloom * (1.0 - look.gloom)) / sun_share;
    for (mut fog, mut sky) in &mut cameras {
        let now = match fog.falloff {
            FogFalloff::Exponential { density } => density,
            _ => -1.0,
        };
        if fog.color != color || now != density {
            fog.color = color;
            fog.falloff = FogFalloff::Exponential { density };
        }
        if sky.intensity != skylight {
            sky.intensity = skylight;
        }
    }
}

/// Keeps the ground as wet as the weather made it, in steps too small to
/// see, since every change uploads the material again.
pub(super) fn wet_the_ground(
    weather: Res<Weather>,
    ground: Res<TerrainMaterial>,
    mut materials: ResMut<Assets<GroundMaterial>>,
    mut shown: Local<Option<f32>>,
) {
    let wet = (weather.wet() * 64.0).round() / 64.0;
    if *shown != Some(wet) {
        *shown = Some(wet);
        ground.set_wet(&mut materials, wet);
    }
}
