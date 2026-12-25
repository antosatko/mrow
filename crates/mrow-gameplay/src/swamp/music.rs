//! What the music plays to the event. Vrana's hunt is part of an ambush
//! (`enemies/ambush.rs`), which also cuts into the quieter pieces here.

use bevy::prelude::*;

use super::{Act, Event, Story};
use crate::audio::{Movement, Score};

/// Seconds the music goes on once the ghost is free.
const PEACE: f32 = 50.0;

/// Sets the score as the acts change. `ours` is what it set and has not taken
/// back, so that the music of others, and of the console, is left alone.
pub(super) fn play(
    event: Res<Event>,
    story: Res<Story>,
    mut score: ResMut<Score>,
    mut ours: Local<Option<Movement>>,
) {
    let wanted = match event.act {
        Act::Talking => Some(Movement::Ghost),
        Act::Fighting { angry: false } => Some(Movement::GhostFight),
        Act::Fighting { angry: true } => Some(Movement::GhostBroken),
        Act::Errand => Some(Movement::GhostFar),
        Act::Left if story.blessed() && event.clock < PEACE => Some(Movement::GhostPeace),
        _ => None,
    };
    if ours.is_some_and(|ours| score.0 != ours) {
        *ours = None;
    }
    if *ours == wanted {
        return;
    }
    let ambushed = matches!(score.0, Movement::Ambush | Movement::GhostHunt);
    let first = matches!(event.act, Act::Talking | Act::Fighting { .. });
    if ours.is_some() || score.0 == Movement::Calm || (ambushed && first) {
        score.0 = wanted.unwrap_or_default();
        *ours = wanted;
    }
}
