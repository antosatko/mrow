//! Interface sounds: a click whenever a button or other control is
//! activated, by pointer or keyboard.

use bevy::{prelude::*, ui_widgets::Activate};
use mrow_gameplay::audio::{Sfx, SoundCue};

pub(crate) fn click(_activate: On<Activate>, mut cues: MessageWriter<SoundCue>) {
    cues.write(SoundCue::flat(Sfx::UiClick).gain(0.6));
}
