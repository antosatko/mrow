//! What the freed ghost does for the player from dusk to dawn: the car has
//! more energy, grip and armour, and mud does not slow it. Once a night it
//! takes the blow that would have wrecked the car.

use bevy::prelude::*;

use super::{Event, story::Story, talk::Line};
use crate::{
    audio::{Sfx, SoundCue},
    camera::CameraShake,
    car::Car,
    notifications::GameNotice,
    particles::{self, Burst as _},
    weather::Weather,
};

/// How much more energy, grip and armour the car has.
const MORE: f32 = 1.2;
/// `Day::night` from which on it is night.
const DARK: f32 = 0.5;
/// Durability a rescue leaves, as a share, and seconds nothing hurts the car
/// after it.
pub(crate) const LEAVES: f32 = 0.25;
const SAFE: f32 = 3.0;

/// The ghost took a blow.
#[derive(Message, Clone, Copy, Debug)]
pub(crate) struct Spared;

/// How it stands tonight.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub(crate) struct Blessing {
    /// Whether it was night a moment ago, once that is known.
    night: Option<bool>,
    on: bool,
    /// It has not taken a blow yet tonight.
    ready: bool,
    /// Seconds left in which nothing hurts the car.
    safe: f32,
}

impl Blessing {
    /// How much more energy, grip and armour the car has.
    pub(crate) fn boon(&self) -> f32 {
        if self.on { MORE } else { 1.0 }
    }

    pub(crate) fn on(&self) -> bool {
        self.on
    }

    /// Whether a rescue still shields the car.
    pub(crate) fn shields(&self) -> bool {
        self.safe > 0.0
    }

    /// Takes a blow that would wreck the car, if it can.
    pub(crate) fn rescue(&mut self) -> bool {
        let rescues = self.on && self.ready;
        if rescues {
            self.ready = false;
            self.safe = SAFE;
        }
        rescues
    }
}

pub(super) fn reset(mut blessing: ResMut<Blessing>) {
    *blessing = default();
}

pub(super) fn bless(
    time: Res<Time>,
    weather: Res<Weather>,
    story: Res<Story>,
    mut blessing: ResMut<Blessing>,
    mut cues: MessageWriter<SoundCue>,
) {
    let night = weather.day().night > DARK;
    // Not for a drive that begins, or a ghost that is freed, by night.
    if story.blessed() && blessing.night == Some(!night) {
        cues.write(SoundCue::flat(if night {
            Sfx::BlessingDusk
        } else {
            Sfx::BlessingDawn
        }));
    }
    *blessing = Blessing {
        night: Some(night),
        on: story.blessed() && night,
        // One just done is written down by `spare`.
        ready: story.spared != Some(weather.tonight()) && blessing.safe <= 0.0,
        safe: (blessing.safe - time.delta_secs()).max(0.0),
    };
}

/// Shows the rescue, and writes it down.
#[allow(clippy::too_many_arguments)]
pub(super) fn spare(
    mut commands: Commands,
    mut spared: MessageReader<Spared>,
    weather: Res<Weather>,
    cars: Query<&Transform, With<Car>>,
    mut story: ResMut<Story>,
    mut event: ResMut<Event>,
    mut shake: ResMut<CameraShake>,
    mut notices: MessageWriter<GameNotice>,
) {
    if spared.read().count() == 0 {
        return;
    }
    story.spared = Some(weather.tonight());
    event.talk.say(&[Line::Spared]);
    shake.add(0.5);
    notices.write(GameNotice::Spared);
    if let Ok(car) = cars.single() {
        let at = car.translation;
        commands.burst(move |p| {
            p.flare(at, Vec3::new(0.4, 0.8, 1.0), 24.0, 1.1);
            particles::ring(p, at, 8.0);
        });
        commands.write_message(SoundCue::flat(Sfx::GhostRescue));
    }
    info!("The ghost took a blow for the player");
}
