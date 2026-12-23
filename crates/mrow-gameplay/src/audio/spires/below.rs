//! Hints that something lives in the water of the Spires: now and then, and
//! never while the score is up, a far call, a groan of the deep, or a heavy
//! swell close by. The birds know first. Nothing here is ever explained.

use bevy::prelude::*;

use super::{super::SoundRng, Surroundings, afloat};
use crate::{
    audio::{
        Sfx, SoundCue,
        score::{Movement, Score},
    },
    camera::GameplayCamera,
    car::CarTelemetry,
    terrain::Terrain,
};

/// Seconds in the Spires before the first hint, and between hints: at least,
/// and at most this much more.
const FIRST: f32 = 40.0;
const EVERY: (f32, f32) = (65.0, 95.0);
/// Seconds the birds are silent before one, and about how long after.
const KNOWN: f32 = 6.0;
const AFTER: f32 = 9.0;
/// Speed (m/s) under which a swell close by would be noticed.
const LINGERING: f32 = 9.0;

/// When the next hint comes, and what is still to follow the last one.
pub(in crate::audio) struct Hints {
    wait: f32,
    quiet: f32,
    answer: Option<(f32, Vec3)>,
}

impl Default for Hints {
    fn default() -> Self {
        Self {
            wait: FIRST,
            quiet: 0.0,
            answer: None,
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(in crate::audio) fn stir(
    time: Res<Time<avian3d::prelude::Physics>>,
    terrain: Res<Terrain>,
    score: Res<Score>,
    telemetry: Res<CarTelemetry>,
    cameras: Query<&GlobalTransform, With<GameplayCamera>>,
    mut around: ResMut<Surroundings>,
    mut rng: ResMut<SoundRng>,
    mut cues: MessageWriter<SoundCue>,
    mut hints: Local<Hints>,
) {
    let dt = time.delta_secs();
    if around.share < 0.5 || score.0 != Movement::Calm {
        *hints = default();
        around.hush = (around.hush - dt * 0.3).max(0.0);
        return;
    }
    let Ok(camera) = cameras.single() else {
        return;
    };
    let ear = camera.translation();
    hints.wait -= dt;
    hints.quiet -= dt;
    let hushed = hints.wait < KNOWN || hints.quiet > 0.0;
    let toward = if hushed { 1.0 } else { 0.0 };
    // They stop all at once, and take heart again slowly.
    let rate = if hushed { 0.8 } else { 0.12 };
    around.hush += (toward - around.hush).clamp(-rate * dt, rate * dt);

    if let Some((wait, at)) = &mut hints.answer {
        *wait -= dt;
        if *wait <= 0.0 {
            cues.write(SoundCue::at(Sfx::Call, *at).gain(0.4));
            hints.answer = None;
        }
    }
    if hints.wait > 0.0 {
        return;
    }
    hints.wait = EVERY.0 + EVERY.1 * rng.next();
    hints.quiet = AFTER;
    let lingering = telemetry.speed.abs() < LINGERING;
    let pick = rng.next();
    let (sfx, away, gain) = if lingering && pick < 0.4 {
        (Sfx::Swell, (35.0, 70.0), 0.8)
    } else if pick < 0.6 {
        (Sfx::Groan, (90.0, 170.0), 0.6)
    } else {
        (Sfx::Call, (170.0, 300.0), 0.75)
    };
    let Some(at) = afloat(&terrain, &mut rng, ear, away) else {
        // No room for it here; soon somewhere else.
        hints.wait = KNOWN;
        return;
    };
    cues.write(SoundCue::at(sfx, at).gain(gain));
    // Sometimes a call is heard again, from elsewhere.
    if sfx == Sfx::Call && rng.next() < 0.45 {
        hints.answer =
            afloat(&terrain, &mut rng, ear, (240.0, 340.0)).map(|at| (11.0 + 8.0 * rng.next(), at));
    }
}
