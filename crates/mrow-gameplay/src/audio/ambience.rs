//! The land around the player, heard when the car is slow or still: birds,
//! insects, frogs, leaves and water, by the biome, the height and the
//! weather, and the swamps' own night with its fireflies. The Spires are loud
//! enough to be heard at speed.

use bevy::prelude::*;
use mrow_core::state::AppState;

use super::{
    Mix, Sfx, SoundBank,
    clip::{Clip, ClipSound},
    loops::{LoopLevel, looping},
    spires::Surroundings,
};
use crate::{
    camera::GameplayCamera,
    car::{Car, CarTelemetry},
    fireflies::Gathering,
    terrain::{Biome, SNOW_LINE, Terrain, WATER_LEVEL, smoothstep},
    weather::Weather,
};

/// Seconds between looks at the surroundings.
const LOOK_EVERY: f32 = 0.6;
/// Speeds (m/s) over which the engine and wind drown the land out, and what
/// is left of it.
const DROWNED: (f32, f32) = (6.0, 28.0);
const LEFT: f32 = 0.2;
/// The same for the sea and wind of the Spires.
const LEFT_SPIRES: f32 = 0.8;
/// And for their birds, dripping and pier.
const LEFT_NEAR: f32 = 0.6;
/// How near water is heard (m).
const BANK: f32 = 22.0;
/// Distances (m) from gathered fireflies at which their shimmer is at its
/// loudest and is gone.
const SHIMMER: (f32, f32) = (10.0, 80.0);
/// How far a loop's level moves toward its target per second.
const FADE: f32 = 0.7;

/// One loop of the surroundings: its sound, and how present it is and is
/// becoming.
#[derive(Component)]
pub(super) struct Surrounding {
    sfx: Sfx,
    now: f32,
    target: f32,
}

const SOUNDS: [Sfx; 12] = [
    Sfx::Leaves,
    Sfx::Birds,
    Sfx::Insects,
    Sfx::Frogs,
    Sfx::Water,
    Sfx::Surf,
    Sfx::Howl,
    Sfx::Seabirds,
    Sfx::Drips,
    Sfx::Pier,
    Sfx::SwampNight,
    Sfx::FireflyShimmer,
];

pub(super) fn start(
    mut commands: Commands,
    cars: Query<(), With<Car>>,
    running: Query<&Surrounding>,
    bank: Option<Res<SoundBank>>,
    clips: Res<Assets<Clip>>,
    mut sounds: ResMut<Assets<ClipSound>>,
) {
    let (Some(bank), false) = (bank, cars.is_empty()) else {
        return;
    };
    for sfx in SOUNDS {
        if !running.iter().any(|loop_| loop_.sfx == sfx)
            && let Some(clip) = bank.looping(sfx, &clips)
        {
            commands.spawn((
                looping(clip, &mut sounds, 0.0, PlaybackSettings::ONCE),
                Surrounding {
                    sfx,
                    now: 0.0,
                    target: 0.0,
                },
                DespawnOnExit(AppState::InGame),
            ));
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn drive(
    mix: Mix,
    terrain: Res<Terrain>,
    weather: Res<Weather>,
    telemetry: Res<CarTelemetry>,
    around: Res<Surroundings>,
    gathering: Res<Gathering>,
    cameras: Query<&GlobalTransform, With<GameplayCamera>>,
    mut wait: Local<f32>,
    mut loops: Query<(&mut Surrounding, &mut LoopLevel, &mut AudioSink)>,
) {
    *wait -= mix.dt();
    if *wait <= 0.0
        && let Ok(camera) = cameras.single()
    {
        *wait = LOOK_EVERY;
        let at = camera.translation();
        let biomes = terrain.height.biome_weights(at.xz());
        let in_any = |list: &[(usize, f32)]| {
            let sum: f32 = list
                .iter()
                .map(|&(biome, share)| biomes[biome] * share)
                .sum();
            sum.min(1.0)
        };
        let look = weather.look();
        let calm = (1.0 - 1.4 * look.rain).max(0.0) * (1.0 - 0.8 * look.storm).max(0.0);
        // Nothing sings among the snow.
        let warm = 1.0 - smoothstep(SNOW_LINE - 25.0, SNOW_LINE, at.y);
        for (mut sound, ..) in &mut loops {
            sound.target = match sound.sfx {
                Sfx::Leaves => {
                    let trees = in_any(&[
                        (Biome::FOREST, 1.0),
                        (Biome::SPIRES, 0.2),
                        (Biome::MEADOW, 0.6),
                        (Biome::FARMLAND, 0.6),
                        (Biome::SWAMP, 0.5),
                        (Biome::ROCKY, 0.4),
                    ]);
                    trees * (1.0 + 0.8 * look.storm + 0.3 * look.cloud)
                }
                Sfx::Birds => {
                    let birds = in_any(&[
                        (Biome::FOREST, 1.0),
                        (Biome::MEADOW, 0.7),
                        (Biome::FARMLAND, 0.7),
                        (Biome::SWAMP, 0.3),
                        (Biome::ROCKY, 0.2),
                    ]);
                    birds * calm * warm
                }
                Sfx::Insects => {
                    let grass = in_any(&[
                        (Biome::MEADOW, 1.0),
                        (Biome::FARMLAND, 1.0),
                        (Biome::ROCKY, 0.6),
                        (Biome::SWAMP, 0.4),
                    ]);
                    grass * calm * warm
                }
                // Frogs do not mind the rain.
                Sfx::Frogs => biomes[Biome::SWAMP] * warm,
                Sfx::Water if terrain.height.near_water(at.xz(), BANK) => 1.0,
                // Tight walls keep the sea out, and make the wind sing.
                Sfx::Surf => {
                    let spires = around.share * (1.5 - 0.7 * around.closed + 0.8 * look.storm);
                    spires.max(biomes[Biome::REEFS] * (1.5 + 0.8 * look.storm))
                }
                Sfx::Howl => {
                    let high = smoothstep(8.0, 60.0, at.y - WATER_LEVEL);
                    let sung = 0.45 + 1.1 * around.closed + 0.6 * high + 0.8 * look.storm;
                    around.share * sung
                }
                Sfx::Seabirds => {
                    let spires = around.share * (2.0 - around.closed);
                    spires.max(biomes[Biome::REEFS] * 1.8) * calm
                }
                Sfx::Drips => around.share * around.closed * 2.0,
                Sfx::Pier => around.pier * 1.6,
                Sfx::SwampNight => biomes[Biome::SWAMP] * weather.day().night,
                Sfx::FireflyShimmer => gathering.spot().map_or(0.0, |spot| {
                    let near = 1.0 - smoothstep(SHIMMER.0, SHIMMER.1, spot.distance(at));
                    near * gathering.drawn()
                }),
                _ => 0.0,
            };
        }
    }
    let drowned = smoothstep(DROWNED.0, DROWNED.1, telemetry.speed.abs());
    let step = FADE * mix.dt();
    for (mut sound, mut level, mut sink) in &mut loops {
        let toward = (sound.target - sound.now).clamp(-step, step);
        sound.now += toward;
        let left = match sound.sfx {
            Sfx::Surf | Sfx::Howl => LEFT_SPIRES,
            Sfx::Seabirds | Sfx::Drips | Sfx::Pier => LEFT_NEAR,
            _ => LEFT,
        };
        let hush = match sound.sfx {
            Sfx::Seabirds => around.hush,
            _ => 0.0,
        };
        let heard = (1.0 - (1.0 - left) * drowned) * (1.0 - hush);
        level.follow(
            &mut *sink,
            1.0,
            sound.now * heard * (1.0 - mix.inside()),
            &mix,
        );
    }
}
