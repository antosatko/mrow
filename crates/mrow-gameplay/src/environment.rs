//! The world's look around the drive: the sun, sky and haze (one procedural
//! atmosphere, so they always agree), the sea, the cloud layer with its
//! shadows, and how the weather (`weather.rs`) shows: dimmer light, fog,
//! rain, drops on the lens, and lightning. Ground and grass belong to
//! `terrain`.

mod air;
mod clouds;
mod ground_fog;
mod lens;
mod lightning;
mod mist;
mod rain;
mod sea;
mod sky;

use bevy::prelude::*;
use mrow_core::state::AppState;

use crate::GameplaySet;

pub(crate) use air::daylight;
pub(crate) use clouds::CloudsReady;
pub(crate) use lightning::Lightning;
#[cfg(feature = "raytracing")]
pub(crate) use sea::tell_water;
pub(crate) use sea::{RiverWater, Sea, SeaMaterial, Waves, surf_material};
pub(crate) use sky::Sun;

pub(crate) use mist::{MistBeam, MistLamp, MistUniform};

pub struct EnvironmentPlugin;

impl Plugin for EnvironmentPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            clouds::CloudPlugin,
            sea::plugin,
            rain::plugin,
            lens::plugin,
            mist::plugin,
            ground_fog::plugin,
        ))
        .init_resource::<lightning::Lightning>()
        .init_resource::<air::LandMist>()
        .add_observer(sky::dress_camera)
        .add_systems(Startup, lightning::setup_bolts)
        // During loading, so the loading screen covers their first
        // frames and shader compiles (`warmup`).
        .add_systems(
            OnEnter(AppState::Loading),
            (
                (sky::spawn_sky, sea::spawn_sea, clouds::spawn_clouds).chain(),
                rain::spawn_rain,
                (mist::spawn_mist, ground_fog::spawn_fog),
                lightning::reset_lightning,
            ),
        )
        .add_systems(
            Update,
            (
                (sea::follow_sea, sea::rain_on_water),
                sky::turn_sun.before(clouds::drift_clouds),
                lightning::strike,
                (
                    clouds::drift_clouds,
                    (air::breathe_mist, air::shade_the_day).chain(),
                    air::wet_the_ground,
                    rain::fall,
                    (mist::lay_mist, ground_fog::lay_fog),
                    lens::wet_the_lens,
                )
                    .after(lightning::strike),
            )
                .in_set(GameplaySet::Simulation)
                .run_if(in_state(AppState::InGame)),
        );
    }
}
