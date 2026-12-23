//! What the weather does to light and air: clouds dim the sun and leave
//! softer light from the sky, haze closes in, and rain darkens the ground.
//! Swamps and the Spires add a pale mist of their own, whatever the weather
//! (`LandMist`).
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
/// The same for the haze between the Spires, which is thin and cold; the
/// thick of their mist is `mist.rs`.
const SPIRES_MIST: f32 = 0.0013;
const SPIRES_COLOR: Vec3 = Vec3::new(0.70, 0.78, 0.83);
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

/// How deep the car is in the mist of a swamp and of the Spires, each 0 to
/// 1, eased toward their shares of the land under it.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct LandMist {
    swamp: f32,
    spires: f32,
}

pub(super) fn breathe_mist(
    time: Res<Time>,
    terrain: Res<Terrain>,
    focus: Res<TerrainFocus>,
    mut mist: ResMut<LandMist>,
) {
    let at = focus.0;
    let weights = terrain.height.biomes.weights(at.x, at.z);
    let step = time.delta_secs() / MIST_EASE;
    let ease = |now: f32, goal: f32| now + (goal - now).clamp(-step, step);
    let eased = LandMist {
        swamp: ease(mist.swamp, weights[Biome::SWAMP]),
        spires: ease(mist.spires, weights[Biome::SPIRES]),
    };
    mist.set_if_neq(eased);
}

/// `color` of a mist in sunshine, dimmed under clouds as the haze is and lit
/// up by lightning.
fn dimmed(color: Vec3, look: &Look, flash: f32) -> Vec3 {
    color * (1.0 - 0.7 * look.gloom) * (1.0 + 1.5 * flash)
}

/// The colour of the mist that lies between the Spires.
pub(super) fn mist_light(look: &Look, flash: f32) -> Vec3 {
    dimmed(Vec3::new(0.80, 0.85, 0.88), look, flash)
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
    mist: Res<LandMist>,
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
    // Each colours the air as much as it thickens it.
    let layers = [
        (haze, haze_color(&look, flash)),
        (MIST * mist.swamp, dimmed(MIST_COLOR, &look, flash)),
        (
            SPIRES_MIST * mist.spires,
            dimmed(SPIRES_COLOR, &look, flash),
        ),
    ];
    let density: f32 = layers.iter().map(|(density, _)| density).sum();
    let color = if density > 0.0 {
        layers
            .iter()
            .map(|(density, color)| *color * *density)
            .sum::<Vec3>()
            / density
    } else {
        layers[0].1
    };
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
