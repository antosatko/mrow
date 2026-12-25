//! Sound: `SoundCue` messages that any system writes to play a one-shot, the
//! mix they and the loops share, and the camera as the listener. What there
//! is to play is in `audio/bank.rs`.

mod ambience;
mod bank;
mod clip;
mod cues;
mod drone;
mod engine;
mod loops;
mod score;
mod ships;
mod spires;
mod tunnel;

use avian3d::prelude::*;
use bevy::{
    audio::{AddAudioSource, SpatialScale, Volume},
    ecs::system::SystemParam,
    prelude::*,
};
use mrow_core::state::AppState;

use crate::{GameplaySet, camera::GameplayCamera, settings::PlayerSettings};
pub use bank::Sfx;
use bank::SoundBank;
use clip::{Clip, ClipLoader, ClipSound, Knobs};
pub(crate) use drone::Drone;
pub use engine::GhostMotor;
pub use score::{Movement, Score};

/// Play `sfx` once, at a point in the world (heard from the camera) or, with
/// no point, straight to the speakers.
#[derive(Message, Clone, Copy, Debug)]
pub struct SoundCue {
    pub sfx: Sfx,
    pub at: Option<Vec3>,
    /// Loudness before the volume settings, about 0 to 1.
    pub gain: f32,
}

impl SoundCue {
    pub fn at(sfx: Sfx, point: Vec3) -> Self {
        Self {
            sfx,
            at: Some(point),
            gain: 1.0,
        }
    }

    pub fn flat(sfx: Sfx) -> Self {
        Self {
            sfx,
            at: None,
            gain: 1.0,
        }
    }

    pub fn gain(mut self, gain: f32) -> Self {
        self.gain = gain;
        self
    }
}

/// Small generator for picking variations and pitch.
#[derive(Resource)]
struct SoundRng(u32);

impl SoundRng {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1u32 << 24) as f32
    }
}

/// A playing one-shot, counted against its sound's voice limit.
#[derive(Component)]
struct Voice(Sfx);

/// A cue whose sound is still on its way through the air.
struct Travelling {
    cue: SoundCue,
    wait: f32,
}

/// How far loud bangs push the loops down at the moment, 0 to 1.
#[derive(Resource, Default)]
struct Duck(f32);

/// How much of a bang's loudness the loops give way by, and how fast they
/// come back, per second.
const DUCKING: f32 = 0.5;
const DUCK_RECOVERY: f32 = 2.6;
/// Speed of sound (m/s), and the distance under which its delay is skipped.
const SOUND_SPEED: f32 = 343.0;
const PROMPT: f32 = 40.0;
/// Beyond this distance a bang plays its far-off version.
const FAR: f32 = 110.0;
/// One-shots that would be quieter than this are not played.
const FAINT: f32 = 0.012;

/// A volume setting under the master volume, as an amplitude: percents on a
/// squared curve, so the low end stays usable.
fn amplitude(settings: &PlayerSettings, percent: f32) -> f32 {
    let share = settings.volume / 100.0 * percent / 100.0;
    share * share
}

/// The amplitude of the world's sounds.
fn world(settings: &PlayerSettings) -> f32 {
    amplitude(settings, settings.sounds_volume)
}

/// What every loop needs to follow the mix.
#[derive(SystemParam)]
struct Mix<'w> {
    settings: Res<'w, PlayerSettings>,
    duck: Res<'w, Duck>,
    inside: Res<'w, tunnel::Inside>,
    time: Res<'w, Time>,
    physics: Res<'w, Time<Physics>>,
}

impl Mix<'_> {
    /// What a loop's volume is multiplied by.
    fn loops(&self) -> f32 {
        world(&self.settings) * (1.0 - self.duck.0)
    }

    /// The same for the player's own engine, which bangs push down less, as
    /// it is what tells the car's speed.
    fn engine(&self) -> f32 {
        world(&self.settings) * (1.0 - 0.3 * self.duck.0)
    }

    /// How far the listener is inside a tunnel, 0 to 1.
    fn inside(&self) -> f32 {
        self.inside.tunnel
    }

    /// How strongly walls around the listener ring, 0 to 1.
    fn ring(&self) -> f32 {
        self.inside.ring
    }

    /// What music's volume is multiplied by. Bangs push it down less.
    fn music(&self) -> f32 {
        amplitude(&self.settings, self.settings.music_volume) * (1.0 - 0.4 * self.duck.0)
    }

    fn dt(&self) -> f32 {
        self.time.delta_secs()
    }

    fn paused(&self) -> bool {
        self.physics.is_paused()
    }
}

pub(crate) struct AudioPlugin;

impl Plugin for AudioPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<SoundCue>()
            .init_asset::<Clip>()
            .init_asset_loader::<ClipLoader>()
            .add_audio_source::<ClipSound>()
            .add_audio_source::<engine::EngineSound>()
            .insert_resource(SoundRng(0x2545_f491))
            .init_resource::<Duck>()
            .init_resource::<engine::EngineLoops>()
            .init_resource::<tunnel::Inside>()
            .init_resource::<spires::Surroundings>()
            .init_resource::<Score>()
            .add_audio_source::<score::ScoreSound>()
            .add_systems(OnEnter(AppState::InGame), score::reset)
            .init_resource::<tunnel::EchoInbox>()
            .add_audio_source::<tunnel::TunnelSound>()
            .add_systems(Startup, (bank::load_sounds, engine::load_loops))
            .add_systems(Update, (add_listener, engine::gather_loops, play_cues))
            .add_systems(
                Update,
                (
                    (
                        engine::start_player,
                        engine::start_rivals,
                        (
                            engine::start_trains,
                            engine::start_ships,
                            engine::start_ghosts,
                        ),
                        loops::start,
                        ambience::start,
                        tunnel::start,
                        score::start,
                        (spires::start_falls, ships::start, drone::start),
                        (spires::look, spires::below::stir, tunnel::listen).chain(),
                    ),
                    (
                        engine::drive_player,
                        engine::drive_rivals,
                        (
                            engine::drive_trains,
                            engine::drive_ships,
                            engine::drive_ghosts,
                        ),
                        loops::drive,
                        ambience::drive,
                        cues::blows,
                        cues::suspension,
                        cues::water,
                        cues::enemies,
                        cues::notices,
                        (spires::drive_falls, ships::drive, ships::hail, drone::drive),
                        spires::break_waves,
                        score::conduct,
                    ),
                )
                    .after(GameplaySet::Simulation)
                    .before(play_cues)
                    .run_if(in_state(AppState::InGame)),
            );
    }
}

/// The camera hears the world. The gap between its ears is negative because
/// rodio makes the farther ear the louder one, which would swap left and
/// right.
fn add_listener(mut commands: Commands, cameras: Query<Entity, Added<GameplayCamera>>) {
    for camera in &cameras {
        commands.entity(camera).insert(SpatialListener::new(-0.4));
    }
}

#[allow(clippy::too_many_arguments)]
fn play_cues(
    mut commands: Commands,
    time: Res<Time>,
    mut cues: MessageReader<SoundCue>,
    bank: Option<Res<SoundBank>>,
    clips: Res<Assets<Clip>>,
    mut sounds: ResMut<Assets<ClipSound>>,
    (inside, echo): (Res<tunnel::Inside>, Res<tunnel::EchoInbox>),
    voices: Query<&Voice>,
    ears: Query<&GlobalTransform, With<SpatialListener>>,
    settings: Res<PlayerSettings>,
    mut rng: ResMut<SoundRng>,
    mut duck: ResMut<Duck>,
    mut travelling: Local<Vec<Travelling>>,
) {
    let Some(bank) = bank else {
        cues.clear();
        return;
    };
    let dt = time.delta_secs();
    duck.0 *= (-DUCK_RECOVERY * dt).exp();
    let ear = ears.iter().next().map(GlobalTransform::translation);
    let distance = |cue: &SoundCue| match (cue.at, ear) {
        (Some(at), Some(ear)) => at.distance(ear),
        _ => 0.0,
    };

    let mut due = Vec::new();
    travelling.retain_mut(|sound| {
        sound.wait -= dt;
        if sound.wait <= 0.0 {
            due.push(sound.cue);
        }
        sound.wait > 0.0
    });
    for cue in cues.read() {
        let distance = distance(cue);
        if distance > PROMPT {
            travelling.push(Travelling {
                cue: *cue,
                wait: distance / SOUND_SPEED,
            });
        } else {
            due.push(*cue);
        }
    }

    let world = world(&settings);
    let interface = amplitude(&settings, settings.interface_volume);
    let mut playing: Vec<Sfx> = voices.iter().map(|voice| voice.0).collect();
    for cue in due {
        let distance = distance(&cue);
        let sfx = match cue.sfx.far() {
            Some(far) if distance > FAR => far,
            _ => cue.sfx,
        };
        let volume = if sfx.interface() { interface } else { world };
        let reach = sfx.reach();
        let heard = cue.gain * (reach / distance.max(reach)).powi(2);
        let variants = bank.variants(sfx);
        let voices = playing.iter().filter(|other| **other == sfx).count();
        if variants.is_empty() || heard * volume < FAINT || voices >= sfx.max_voices() {
            continue;
        }
        let pick = (rng.next() * variants.len() as f32) as usize % variants.len();
        let Some(clip) = clips.get(&variants[pick]) else {
            continue;
        };
        playing.push(sfx);
        if sfx.ducks() {
            duck.0 = duck.0.max((heard * DUCKING).min(DUCKING));
        }
        let speed = 1.0 + (rng.next() * 2.0 - 1.0) * sfx.pitch_spread();
        let sound = ClipSound {
            clip: clip.clone(),
            endless: false,
            from: 0.0,
            knobs: Knobs::new(speed, 1.0),
        };
        if inside.ring > 0.0 && sfx.echoes() {
            echo.send(&sound, heard * inside.ring);
        }
        let settings = PlaybackSettings::DESPAWN
            .with_volume(Volume::Linear(cue.gain * volume))
            .with_spatial(cue.at.is_some())
            .with_spatial_scale(SpatialScale::new(1.0 / reach));
        commands.spawn((
            AudioPlayer(sounds.add(sound)),
            settings,
            Transform::from_translation(cue.at.unwrap_or_default()),
            Voice(sfx),
        ));
    }
}
