//! Sound inside tunnels: whether the camera is in one, and the one echo that
//! every one-shot heard there is sent to. Engines ring in an `Echo` of their
//! own (`audio/engine.rs`), and the other loops change their levels.

mod echo;

use std::{
    num::NonZero,
    sync::{Arc, Mutex},
    time::Duration,
};

use avian3d::prelude::*;
use bevy::{
    audio::{
        AudioSinkPlayback, AudioSource, ChannelCount, Decodable, Sample, SampleRate, Source, Volume,
    },
    prelude::*,
};
use mrow_core::state::AppState;

use super::master;
use crate::{
    settings::PlayerSettings,
    terrain::{Terrain, smoothstep},
};
pub(super) use echo::Echo;
use echo::{RATE, RING};

/// Metres before and past the portal over which the tunnel closes in.
const PORTAL: (f32, f32) = (-2.0, 14.0);
/// How fast it does at most, per second.
const CLOSING: f32 = 5.0;
/// Loudness of the echo beside the sound itself.
const LEVEL: f32 = 0.75;
/// Most sounds fed into the echo at once.
const MOST: usize = 24;

/// How far the listener is inside a tunnel, 0 to 1.
#[derive(Resource, Default)]
pub(super) struct Inside(pub f32);

type Sent = <AudioSource as Decodable>::Decoder;

/// Sounds on their way into the echo, each with its loudness.
#[derive(Resource, Clone, Default)]
pub(super) struct EchoInbox(Arc<Mutex<Vec<(Sent, f32)>>>);

impl EchoInbox {
    pub fn send(&self, sound: &AudioSource, gain: f32) {
        if let Ok(mut inbox) = self.0.lock()
            && inbox.len() < MOST
        {
            inbox.push((sound.decoder(), gain));
        }
    }
}

/// The echo as something to play. It never ends, so it is played `ONCE`.
#[derive(Asset, TypePath)]
pub(super) struct TunnelSound(EchoInbox);

impl Decodable for TunnelSound {
    type Decoder = TunnelStream;

    fn decoder(&self) -> TunnelStream {
        TunnelStream {
            inbox: self.0.clone(),
            sounds: Vec::new(),
            echo: Echo::new(),
            left: 0,
        }
    }
}

/// Samples between looks into the inbox.
const LOOK_EVERY: u32 = 64;

pub(super) struct TunnelStream {
    inbox: EchoInbox,
    sounds: Vec<(Sent, f32)>,
    echo: Echo,
    left: u32,
}

impl Iterator for TunnelStream {
    type Item = Sample;

    fn next(&mut self) -> Option<Sample> {
        if self.left == 0 {
            self.left = LOOK_EVERY;
            // Never waits: what is missed now is taken next time.
            if let Ok(mut inbox) = self.inbox.0.try_lock() {
                let room = MOST.saturating_sub(self.sounds.len()).min(inbox.len());
                self.sounds.extend(inbox.drain(..room));
            }
        }
        self.left -= 1;
        let mut sum = 0.0;
        self.sounds.retain_mut(|(sound, gain)| match sound.next() {
            Some(sample) => {
                sum += sample * *gain;
                true
            }
            None => false,
        });
        let out = self.echo.sample(sum);
        Some(out / (1.0 + out * out).sqrt())
    }
}

impl Source for TunnelStream {
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> ChannelCount {
        NonZero::<u16>::MIN
    }

    fn sample_rate(&self) -> SampleRate {
        const { NonZero::new(RATE).unwrap() }
    }

    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

/// The playing echo, and how long since the listener was in a tunnel.
#[derive(Component, Default)]
pub(super) struct TunnelEcho {
    outside: f32,
}

pub(super) fn start(
    mut commands: Commands,
    running: Query<(), With<TunnelEcho>>,
    inbox: Res<EchoInbox>,
    mut sounds: ResMut<Assets<TunnelSound>>,
) {
    if running.is_empty() {
        commands.spawn((
            AudioPlayer(sounds.add(TunnelSound(inbox.clone()))),
            PlaybackSettings::ONCE.with_volume(Volume::Linear(0.0)),
            TunnelEcho::default(),
            DespawnOnExit(AppState::InGame),
        ));
    }
}

/// Finds out whether the camera is in a tunnel, and runs the echo while it
/// may still ring.
pub(super) fn listen(
    time: Res<Time>,
    physics: Res<Time<Physics>>,
    settings: Res<PlayerSettings>,
    terrain: Res<Terrain>,
    ears: Query<&GlobalTransform, With<SpatialListener>>,
    mut inside: ResMut<Inside>,
    mut echoes: Query<(&mut TunnelEcho, &mut AudioSink)>,
) {
    let target = ears.iter().next().map_or(0.0, |ear| {
        let at = ear.translation();
        match terrain.height.bore(at.xz()) {
            Some(bore) if bore.holds(at.y) => smoothstep(PORTAL.0, PORTAL.1, bore.inside),
            _ => 0.0,
        }
    });
    let step = CLOSING * time.delta_secs();
    inside.0 += (target - inside.0).clamp(-step, step);
    for (mut echo, mut sink) in &mut echoes {
        echo.outside = if inside.0 > 0.0 {
            0.0
        } else {
            echo.outside + time.delta_secs()
        };
        if physics.is_paused() || echo.outside > RING * 1.5 {
            sink.pause();
        } else {
            sink.play();
            sink.set_volume(Volume::Linear(LEVEL * master(&settings)));
        }
    }
}
