//! What the ghost says, one line after another, and the player's answer to
//! its question. The game goes on meanwhile.

use std::collections::VecDeque;

use bevy::prelude::*;

use super::{
    Act, Event,
    story::{Errand, LostPart, Story},
};
use crate::{
    audio::{Sfx, SoundCue},
    controls::{ActionInput, Asked, InputAction},
    ui_stack::UiStack,
};

/// Seconds a line stands.
const STANDS: f32 = 4.2;

/// A line of the ghost's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    Stay,
    Cold,
    /// The question. It stands until it is answered.
    Offer,
    Thanks,
    Refused,
    Scared,
    /// The player got away from the fight.
    Fled,
    Beaten,
    Robbed,
    /// One of its parts is back.
    Back(LostPart),
    /// All of them are.
    Whole,
    Grudge,
    Hunt,
    Engine,
    Freed,
    /// It took a blow for the player.
    Spared,
}

impl Line {
    /// Its id in the strings, `ghost.line.<key>`.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Stay => "stay",
            Self::Cold => "cold",
            Self::Offer => "offer",
            Self::Thanks => "thanks",
            Self::Refused => "refused",
            Self::Scared => "scared",
            Self::Fled => "fled",
            Self::Beaten => "beaten",
            Self::Robbed => "robbed",
            Self::Back(part) => part.key(),
            Self::Whole => "whole",
            Self::Grudge => "grudge",
            Self::Hunt => "hunt",
            Self::Engine => "engine",
            Self::Freed => "freed",
            Self::Spared => "spared",
        }
    }
}

/// The lines still to come, the first of them being said.
#[derive(Debug, Default)]
pub(super) struct Talk {
    lines: VecDeque<Line>,
    /// Seconds the first has stood.
    stood: f32,
    /// It has not been heard yet.
    fresh: bool,
}

impl Talk {
    /// Says `lines` in place of whatever was being said.
    pub(super) fn say(&mut self, lines: &[Line]) {
        self.lines = lines.iter().copied().collect();
        self.stood = 0.0;
        self.fresh = true;
    }

    pub(super) fn line(&self) -> Option<Line> {
        self.lines.front().copied()
    }
}

pub(super) fn speak(
    time: Res<Time>,
    mut event: ResMut<Event>,
    mut asked: ResMut<Asked>,
    mut cues: MessageWriter<SoundCue>,
) {
    asked.set_if_neq(Asked(event.asks()));
    let Some(line) = event.talk.line() else {
        return;
    };
    let waits = event.asks();
    let talk = &mut event.talk;
    if std::mem::take(&mut talk.fresh) {
        let voice = match line {
            Line::Refused | Line::Robbed => Sfx::Growl,
            Line::Scared | Line::Fled | Line::Beaten => Sfx::Call,
            _ => Sfx::Groan,
        };
        cues.write(SoundCue::flat(voice).gain(0.45));
    }
    talk.stood += time.delta_secs();
    if talk.stood > STANDS && !waits {
        talk.lines.pop_front();
        talk.stood = 0.0;
        talk.fresh = true;
    }
}

pub(super) fn answer(
    input: ActionInput,
    ui: Res<UiStack>,
    mut story: ResMut<Story>,
    mut event: ResMut<Event>,
    mut cues: MessageWriter<SoundCue>,
) {
    if !event.asks() || !ui.is_empty() || input.typing() {
        return;
    }
    if input.just_pressed(InputAction::Accept) {
        story.errand = Some(Errand::at(event.spot));
        event.enter(Act::Errand);
        event.talk.say(&[Line::Thanks]);
        cues.write(SoundCue::flat(Sfx::Praise));
    } else if input.just_pressed(InputAction::Decline) {
        event.enter(Act::Fighting { angry: false });
        event.talk.say(&[Line::Refused]);
    }
}
