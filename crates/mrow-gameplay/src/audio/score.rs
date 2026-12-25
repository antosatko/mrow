//! The score: loops of drums, strings and voices for the Spires, all in one
//! key and time, that are brought in and out by what is going on, and a
//! theme of its own for each of the other fights. One source plays them all,
//! so they never drift apart.

use std::{
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
    time::Duration,
};

use bevy::{
    audio::{AudioSinkPlayback, ChannelCount, Decodable, Sample, SampleRate, Source},
    prelude::*,
};
use mrow_core::state::AppState;

use super::{
    Mix, Sfx, SoundBank,
    clip::{Clip, RATE, channel_count, output_rate},
    spires::Surroundings,
};
use crate::terrain::smoothstep;

/// What the score plays to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Movement {
    /// Nothing but the place itself, and only in the Spires.
    #[default]
    Calm,
    /// Something is out there.
    Watch,
    /// The fight with the ships.
    Fleet,
    /// The fight with what comes after them. It strikes up at once, not at
    /// the next bar.
    Deep,
    /// The fight with the wrecks off the lighthouse. Like the next, a whole
    /// piece that plays alone, from its start.
    Wrecks,
    /// The same from far off, while they have lost the player or mourn.
    WrecksFar,
    /// The wrecks on their way home.
    Rest,
    /// The armoured train.
    Legion,
    /// Raiders after the player, and the same music for a tank and for a
    /// helicopter.
    Ambush,
    Tank,
    Heli,
    /// The ghost car of the swamps: its theme as it speaks, and the same from
    /// far off while its parts are looked for.
    Ghost,
    GhostFar,
    /// The fight with it, and with what is left of it once it is robbed.
    GhostFight,
    GhostBroken,
    /// After the raider who has its engine.
    GhostHunt,
    GhostPeace,
}

impl Movement {
    /// Whether it plays to a fight.
    pub(crate) const fn fight(self) -> bool {
        !matches!(
            self,
            Self::Calm | Self::Watch | Self::Rest | Self::Ghost | Self::GhostFar | Self::GhostPeace
        )
    }
}

impl Movement {
    pub const ALL: [Self; 17] = [
        Self::Calm,
        Self::Watch,
        Self::Fleet,
        Self::Deep,
        Self::Wrecks,
        Self::WrecksFar,
        Self::Rest,
        Self::Legion,
        Self::Ambush,
        Self::Tank,
        Self::Heli,
        Self::Ghost,
        Self::GhostFar,
        Self::GhostFight,
        Self::GhostBroken,
        Self::GhostHunt,
        Self::GhostPeace,
    ];

    pub const fn id(self) -> &'static str {
        match self {
            Self::Calm => "calm",
            Self::Watch => "watch",
            Self::Fleet => "fleet",
            Self::Deep => "deep",
            Self::Wrecks => "wrecks",
            Self::WrecksFar => "wrecks-far",
            Self::Rest => "rest",
            Self::Legion => "legion",
            Self::Ambush => "ambush",
            Self::Tank => "ambush-tank",
            Self::Heli => "ambush-heli",
            Self::Ghost => "ghost",
            Self::GhostFar => "ghost-far",
            Self::GhostFight => "ghost-fight",
            Self::GhostBroken => "ghost-broken",
            Self::GhostHunt => "ghost-hunt",
            Self::GhostPeace => "ghost-at-peace",
        }
    }

    /// How loud each of `LAYERS` is.
    const fn levels(self) -> [f32; LAYERS.len()] {
        match self {
            Self::Calm => layered([1.6, 0.0, 0.0, 0.0, 0.0, 0.0]),
            Self::Watch => layered([1.6, 1.0, 0.0, 0.0, 0.0, 0.0]),
            Self::Fleet => layered([0.7, 0.8, 1.0, 0.9, 0.0, 0.0]),
            Self::Deep => layered([0.7, 0.0, 0.9, 0.9, 1.0, 1.0]),
            Self::Wrecks => alone(6, 0.9),
            Self::WrecksFar => alone(6, 0.22),
            Self::Legion => alone(7, 0.85),
            Self::Ambush => alone(8, 0.7),
            Self::Tank => alone(9, 0.75),
            Self::Heli => alone(10, 0.7),
            Self::Rest => alone(11, 0.9),
            Self::Ghost => alone(12, 0.75),
            Self::GhostFar => alone(12, 0.4),
            Self::GhostFight => alone(13, 0.85),
            Self::GhostBroken => alone(14, 0.85),
            Self::GhostHunt => alone(15, 0.8),
            Self::GhostPeace => alone(16, 0.7),
        }
    }

    /// Whether it starts from the beginning, at once, after `before`.
    const fn strikes_up(self, before: Self) -> bool {
        if matches!(
            (before, self),
            (Self::WrecksFar, Self::Wrecks)
                | (Self::Ghost, Self::GhostFar)
                | (Self::GhostFar, Self::Ghost)
        ) {
            return false;
        }
        matches!(
            self,
            Self::Deep
                | Self::Wrecks
                | Self::Rest
                | Self::Legion
                | Self::Ambush
                | Self::Tank
                | Self::Heli
                | Self::Ghost
                | Self::GhostFar
                | Self::GhostFight
                | Self::GhostBroken
                | Self::GhostHunt
                | Self::GhostPeace
        )
    }
}

/// The loops of the Spires, which play together, and nothing else.
const fn layered(loops: [f32; 6]) -> [f32; LAYERS.len()] {
    let mut levels = [0.0; LAYERS.len()];
    let mut layer = 0;
    while layer < loops.len() {
        levels[layer] = loops[layer];
        layer += 1;
    }
    levels
}

/// One whole piece of `LAYERS`, and nothing else.
const fn alone(piece: usize, level: f32) -> [f32; LAYERS.len()] {
    let mut levels = [0.0; LAYERS.len()];
    levels[piece] = level;
    levels
}

/// What the score plays to now. Whoever runs a fight sets it, and sets it
/// back to `Calm` when it is over.
#[derive(Resource, Default)]
pub struct Score(pub Movement);

/// The loops, each a whole number of bars long but for the whole pieces,
/// from the wrecks' on, which have their own time.
const LAYERS: [Sfx; 17] = [
    Sfx::ScoreBed,
    Sfx::ScorePulse,
    Sfx::ScoreDrums,
    Sfx::ScoreStrings,
    Sfx::ScoreVoices,
    Sfx::ScoreDeep,
    Sfx::ScoreWrecks,
    Sfx::ScoreLegion,
    Sfx::ScoreAmbush,
    Sfx::ScoreTank,
    Sfx::ScoreHeli,
    Sfx::ScoreRest,
    Sfx::ScoreGhost,
    Sfx::ScoreGhostFight,
    Sfx::ScoreGhostBroken,
    Sfx::ScoreGhostHunt,
    Sfx::ScoreGhostPeace,
];
/// Seconds in a bar: four beats at 96 a minute, as in `tools/sounds/score.py`.
const BAR: f64 = 2.5;
/// How fast a layer comes in and goes out, per second.
const IN: f32 = 5.0;
const OUT: f32 = 0.5;
/// Loudness of the whole.
const LEVEL: f32 = 1.0;
/// Seconds of silence after which it stops running.
const DONE: f32 = 12.0;

/// Set by the game, read by the audio thread.
#[derive(Default)]
struct Desk {
    levels: [AtomicU32; LAYERS.len()],
    volume: AtomicU32,
    /// Goes up when the score is to strike up from its start.
    strikes: AtomicU32,
}

#[derive(Asset, TypePath)]
pub(super) struct ScoreSound {
    layers: Vec<Clip>,
    desk: Arc<Desk>,
}

impl Decodable for ScoreSound {
    type Decoder = ScoreStream;

    fn decoder(&self) -> ScoreStream {
        ScoreStream {
            layers: self.layers.clone(),
            desk: self.desk.clone(),
            frame: 0,
            right: None,
            now: [0.0; LAYERS.len()],
            wanted: [0.0; LAYERS.len()],
            volume: 0.0,
            strikes: self.desk.strikes.load(Ordering::Relaxed),
            dip: 1.0,
        }
    }
}

pub(super) struct ScoreStream {
    layers: Vec<Clip>,
    desk: Arc<Desk>,
    /// Frames since the start.
    frame: u64,
    /// The right half of the frame whose left was just put out.
    right: Option<f32>,
    now: [f32; LAYERS.len()],
    wanted: [f32; LAYERS.len()],
    volume: f32,
    strikes: u32,
    /// Falls to 0 before a jump back to the start, so that it does not click.
    dip: f32,
}

impl ScoreStream {
    /// Moves on to the next frame, taking up what the desk asks for.
    fn step(&mut self) {
        const FRAMES: u64 = (BAR * RATE as f64) as u64;
        let read = |knob: &AtomicU32| f32::from_bits(knob.load(Ordering::Relaxed));
        let asked = self.desk.levels.each_ref().map(read);
        let strikes = self.desk.strikes.load(Ordering::Relaxed);
        let step = 1.0 / RATE as f32;
        if strikes != self.strikes {
            self.dip -= step * 60.0;
            if self.dip <= 0.0 {
                self.strikes = strikes;
                self.frame = 0;
                self.wanted = asked;
                self.now = asked;
            }
        } else {
            self.dip = (self.dip + step * 400.0).min(1.0);
        }
        // Layers come in on the bar, and leave whenever they like.
        let bar = self.frame.is_multiple_of(FRAMES);
        for (layer, asked) in asked.into_iter().enumerate() {
            let wanted = &mut self.wanted[layer];
            if bar || asked < *wanted {
                *wanted = asked;
            }
            let now = &mut self.now[layer];
            let rate = if *wanted > *now { IN } else { OUT };
            *now += (*wanted - *now).clamp(-rate * step, rate * step);
        }
        self.volume += (read(&self.desk.volume) - self.volume) * 40.0 * step;
        self.frame += 1;
    }

    fn heard(&self, channel: usize) -> f32 {
        let mut sum = 0.0;
        for (clip, level) in self.layers.iter().zip(self.now) {
            if level > 0.0 && clip.frames() > 0 {
                let place = self.frame as f64 * f64::from(clip.rate) / f64::from(RATE);
                let channel = channel.min(clip.channels() - 1);
                sum += level * clip.at(place % clip.frames() as f64, channel, true);
            }
        }
        // Rounds off peaks where many layers meet.
        let out = sum * self.dip.max(0.0) * self.volume;
        out / (1.0 + out.powi(4)).sqrt().sqrt()
    }
}

impl Iterator for ScoreStream {
    type Item = Sample;

    fn next(&mut self) -> Option<Sample> {
        if let Some(right) = self.right.take() {
            return Some(right);
        }
        self.step();
        self.right = Some(self.heard(1));
        Some(self.heard(0))
    }
}

impl Source for ScoreStream {
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> ChannelCount {
        channel_count(2)
    }

    fn sample_rate(&self) -> SampleRate {
        output_rate()
    }

    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

/// The playing score.
#[derive(Component)]
pub(super) struct Playing {
    desk: Arc<Desk>,
    movement: Movement,
    silent: f32,
}

pub(super) fn start(
    mut commands: Commands,
    running: Query<(), With<Playing>>,
    bank: Option<Res<SoundBank>>,
    clips: Res<Assets<Clip>>,
    mut scores: ResMut<Assets<ScoreSound>>,
) {
    let (Some(bank), true) = (bank, running.is_empty()) else {
        return;
    };
    let layers: Option<Vec<Clip>> = LAYERS
        .map(|sfx| bank.looping(sfx, &clips))
        .into_iter()
        .collect();
    let Some(layers) = layers else {
        return;
    };
    let desk = Arc::<Desk>::default();
    commands.spawn((
        AudioPlayer(scores.add(ScoreSound {
            layers,
            desk: desk.clone(),
        })),
        // It never ends.
        PlaybackSettings::ONCE,
        Playing {
            desk,
            movement: Movement::Calm,
            silent: 0.0,
        },
        DespawnOnExit(AppState::InGame),
    ));
}

/// Every drive begins calm.
pub(super) fn reset(mut score: ResMut<Score>) {
    *score = default();
}

pub(super) fn conduct(
    mix: Mix,
    score: Res<Score>,
    around: Res<Surroundings>,
    mut playing: Query<(&mut Playing, &mut AudioSink)>,
) {
    for (mut playing, sink) in &mut playing {
        let present = match score.0 {
            Movement::Calm => smoothstep(0.1, 0.7, around.share),
            _ => 1.0,
        };
        let levels = score.0.levels().map(|level| level * present);
        for (knob, level) in playing.desk.levels.iter().zip(levels) {
            knob.store(level.to_bits(), Ordering::Relaxed);
        }
        let volume = (LEVEL * mix.music()).to_bits();
        playing.desk.volume.store(volume, Ordering::Relaxed);
        if playing.movement != score.0 {
            let before = std::mem::replace(&mut playing.movement, score.0);
            if score.0.strikes_up(before) {
                playing.desk.strikes.fetch_add(1, Ordering::Relaxed);
            }
        }
        playing.silent = if levels.iter().any(|level| *level > 0.0) {
            0.0
        } else {
            playing.silent + mix.dt()
        };
        if mix.paused() || playing.silent > DONE {
            sink.pause();
        } else {
            sink.play();
        }
    }
}
