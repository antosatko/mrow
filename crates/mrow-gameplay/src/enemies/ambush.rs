//! The music of an ambush: it strikes up when raiders or a hunter
//! (`hunters.rs`) are after the player close by, and dies away a little after
//! the last of them is dead or shaken off. The big fights have their own.

use bevy::prelude::*;

use super::{Enemy, Mood};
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
    raiders: Query<(&Enemy, &Transform), Without<Car>>,
    hunters: Query<&Hunter>,
    mut score: ResMut<Score>,
    mut peace: Local<Option<f32>>,
) {
    let Ok(car) = cars.single() else {
        return;
    };
    let hunted = raiders.iter().any(|(raider, place)| {
        raider.mood == Mood::Hunting && place.translation.distance(car.translation) < NEAR
    }) || hunters.iter().any(|hunter| hunter.fighting);
    match score.0 {
        Movement::Calm if hunted => {
            score.0 = Movement::Ambush;
            *peace = Some(0.0);
        }
        Movement::Ambush => {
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
