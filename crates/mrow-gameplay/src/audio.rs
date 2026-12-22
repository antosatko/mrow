//! Sound: the bank of sound files (`assets/audio/`, built by
//! `tools/make_sounds.py`), `SoundCue` messages that any system writes to
//! play a one-shot, and the camera as the listener. Missing files are
//! skipped, so the game runs silent without them.

mod cues;
mod loops;

use bevy::{
    audio::{DefaultSpatialScale, SpatialScale, Volume},
    prelude::*,
};
use mrow_core::state::AppState;

use crate::{GameplaySet, camera::GameplayCamera, settings::PlayerSettings};

/// Every sound the game plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sfx {
    Engine,
    Skid,
    Wind,
    RailCharge,
    MachineGun,
    Cannon,
    Scattergun,
    Mortar,
    RailFire,
    /// The scattergun's pump.
    Rack,
    /// A jammed machine gun venting.
    Steam,
    Explosion,
    HitWood,
    HitRock,
    HitMetal,
    /// The car taking a blow.
    Crash,
    /// Touching down after a jump.
    Land,
    Pickup,
    UiClick,
    Rain,
    Thunder,
}

impl Sfx {
    const ALL: [Self; 21] = [
        Self::Engine,
        Self::Skid,
        Self::Wind,
        Self::RailCharge,
        Self::MachineGun,
        Self::Cannon,
        Self::Scattergun,
        Self::Mortar,
        Self::RailFire,
        Self::Rack,
        Self::Steam,
        Self::Explosion,
        Self::HitWood,
        Self::HitRock,
        Self::HitMetal,
        Self::Crash,
        Self::Land,
        Self::Pickup,
        Self::UiClick,
        Self::Rain,
        Self::Thunder,
    ];

    /// The file stem and number of variations: one file is `<stem>.ogg`,
    /// several are `<stem>-0.ogg`, `<stem>-1.ogg`, ...
    const fn files(self) -> (&'static str, usize) {
        match self {
            Self::Engine => ("engine", loops::ENGINE_LAYERS.len()),
            Self::Skid => ("skid", 1),
            Self::Wind => ("wind", 1),
            Self::RailCharge => ("rail-charge", 1),
            Self::MachineGun => ("machine-gun", 3),
            Self::Cannon => ("cannon", 2),
            Self::Scattergun => ("scattergun", 2),
            Self::Mortar => ("mortar", 2),
            Self::RailFire => ("rail-fire", 5),
            Self::Rack => ("rack", 5),
            Self::Steam => ("steam", 1),
            Self::Explosion => ("explosion", 4),
            Self::HitWood => ("hit-wood", 3),
            Self::HitRock => ("hit-rock", 2),
            Self::HitMetal => ("hit-metal", 5),
            Self::Crash => ("crash", 3),
            Self::Land => ("land", 1),
            Self::Pickup => ("pickup", 4),
            Self::UiClick => ("ui-click", 5),
            Self::Rain => ("rain", 1),
            Self::Thunder => ("thunder", 3),
        }
    }

    /// Most copies of this sound playing at once; more are dropped, so
    /// rapid fire does not pile up into noise.
    const fn max_voices(self) -> usize {
        match self {
            Self::MachineGun | Self::HitWood | Self::HitRock | Self::HitMetal => 8,
            Self::Explosion => 6,
            _ => 3,
        }
    }
}

/// Play `sfx` once, at a point in the world (heard from the camera) or, with
/// no point, straight to the speakers.
#[derive(Message, Clone, Copy, Debug)]
pub struct SoundCue {
    pub sfx: Sfx,
    pub at: Option<Vec3>,
    /// Loudness before the master volume, about 0 to 1.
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

/// Loaded sounds by `Sfx`, in `Sfx::ALL` order.
#[derive(Resource)]
struct SoundBank(Vec<Vec<Handle<AudioSource>>>);

impl SoundBank {
    fn variants(&self, sfx: Sfx) -> &[Handle<AudioSource>] {
        let index = Sfx::ALL.iter().position(|s| *s == sfx).unwrap_or(0);
        &self.0[index]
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

/// The master volume as an amplitude: the setting's percent on a squared
/// curve, so the slider's low end stays usable.
fn master(settings: &PlayerSettings) -> f32 {
    let share = settings.volume / 100.0;
    share * share
}

/// Distance (m) within which world sounds play at full volume; beyond it
/// they fall off with the square of the distance.
const FULL_VOLUME_DISTANCE: f32 = 18.0;

pub(crate) struct AudioPlugin;

impl Plugin for AudioPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<SoundCue>()
            .insert_resource(DefaultSpatialScale(SpatialScale::new(
                1.0 / FULL_VOLUME_DISTANCE,
            )))
            .insert_resource(SoundRng(0x2545_f491))
            .add_systems(Startup, load_sounds)
            .add_systems(Update, (add_listener, play_cues))
            .add_systems(
                Update,
                (
                    loops::start_car_loops,
                    loops::start_enemy_engines,
                    loops::start_diesels,
                    loops::drive_diesels,
                    loops::drive_car_loops,
                    loops::drive_enemy_engines,
                    cues::car_cues,
                    cues::enemy_cues,
                    cues::notice_cues,
                )
                    .after(GameplaySet::Simulation)
                    .before(play_cues)
                    .run_if(in_state(AppState::InGame)),
            );
    }
}

fn load_sounds(mut commands: Commands, server: Res<AssetServer>) {
    let bank = Sfx::ALL
        .iter()
        .map(|sfx| {
            let (stem, count) = sfx.files();
            let paths: Vec<String> = if count == 1 {
                vec![format!("audio/{stem}.ogg")]
            } else {
                (0..count)
                    .map(|i| format!("audio/{stem}-{i}.ogg"))
                    .collect()
            };
            paths
                .into_iter()
                .filter(|path| crate::assets::asset_exists(path))
                .map(|path| server.load(path))
                .collect()
        })
        .collect();
    commands.insert_resource(SoundBank(bank));
}

/// The camera hears the world; its ears sit a head's width apart.
fn add_listener(mut commands: Commands, cameras: Query<Entity, Added<GameplayCamera>>) {
    for camera in &cameras {
        commands.entity(camera).insert(SpatialListener::new(0.4));
    }
}

fn play_cues(
    mut commands: Commands,
    mut cues: MessageReader<SoundCue>,
    bank: Option<Res<SoundBank>>,
    voices: Query<&Voice>,
    settings: Res<PlayerSettings>,
    mut rng: ResMut<SoundRng>,
) {
    let Some(bank) = bank else {
        cues.clear();
        return;
    };
    let master = master(&settings);
    let mut playing: Vec<Sfx> = voices.iter().map(|voice| voice.0).collect();
    for cue in cues.read() {
        let variants = bank.variants(cue.sfx);
        let voices = playing.iter().filter(|sfx| **sfx == cue.sfx).count();
        if variants.is_empty() || master <= 0.0 || voices >= cue.sfx.max_voices() {
            continue;
        }
        playing.push(cue.sfx);
        let pick = (rng.next() * variants.len() as f32) as usize % variants.len();
        let settings = PlaybackSettings::DESPAWN
            .with_volume(Volume::Linear(cue.gain * master))
            .with_speed(0.93 + rng.next() * 0.14)
            .with_spatial(cue.at.is_some());
        commands.spawn((
            AudioPlayer::new(variants[pick].clone()),
            settings,
            Transform::from_translation(cue.at.unwrap_or_default()),
            Voice(cue.sfx),
        ));
    }
}
