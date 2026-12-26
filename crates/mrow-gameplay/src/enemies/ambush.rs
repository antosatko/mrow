//! The music of an ambush: it strikes up when raiders or a hunter
//! (`hunters.rs`), which has its own version as Vrana
//! does, are after the player close by, and dies away a little after the last
//! of them is dead or shaken off. The big fights have their own.

use bevy::prelude::*;

use super::{Enemy, Mood, named::Vrana};
use crate::{
    audio::{Movement, Score},
    car::Car,
    hunters::Hunter,
};

/// How near (m) a raider on the hunt must be, and seconds of peace after
/// which the music ends.
const NEAR: f32 = 130.0;
const PEACE: f32 = 6.0;

pub(super) fn play_music(
    time: Res<Time>,
    cars: Query<&Transform, With<Car>>,
    raiders: Query<(&Enemy, &Transform, Has<Vrana>), Without<Car>>,
    hunters: Query<&Hunter>,
    mut score: ResMut<Score>,
    mut peace: Local<Option<f32>>,
) {
    let Ok(car) = cars.single() else {
        return;
    };
    let hunter = (hunters.iter()).find(|hunter| hunter.fighting);
    let hunter = hunter.map(|hunter| hunter.music);
    let raided = (raiders.iter())
        .filter(|(raider, place, _)| {
            raider.mood == Mood::Hunting && place.translation.distance(car.translation) < NEAR
        })
        .map(|(.., vrana)| vrana)
        .max();
    let raided = raided.map(|vrana| {
        if vrana {
            Movement::GhostHunt
        } else {
            Movement::Ambush
        }
    });
    let hunter = hunter.or(raided.filter(|music| *music == Movement::GhostHunt));
    let wanted = hunter.or(raided);
    let hunted = wanted.is_some();
    match score.0 {
        // The swamp ghost's quiet pieces give way too (`swamp/music.rs`).
        Movement::Calm | Movement::GhostFar | Movement::GhostPeace => {
            if let Some(wanted) = wanted {
                score.0 = wanted;
                *peace = Some(0.0);
            }
        }
        // A hunter that joins the raiders brings its own; nothing changes it
        // back while anyone is left.
        Movement::Ambush if peace.is_some() && hunter.is_some() => {
            score.0 = wanted.unwrap_or(Movement::Ambush);
            *peace = Some(0.0);
        }
        Movement::Ambush | Movement::Tank | Movement::Heli | Movement::GhostHunt => {
            // Played from the console, it goes on until told otherwise.
            let Some(quiet) = peace.as_mut() else {
                return;
            };
            *quiet = if hunted {
                0.0
            } else {
                *quiet + time.delta_secs()
            };
            if *quiet > PEACE {
                score.0 = Movement::Calm;
                *peace = None;
            }
        }
        _ => *peace = None,
    }
}
