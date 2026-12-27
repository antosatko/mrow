//! Rivals give way when the player runs into them: they lose their grip for
//! a moment, slide off, and have to catch the car again. Burnt-out ones
//! never get it back.

use avian3d::prelude::*;
use bevy::prelude::*;

use super::wreck::Burnt;
use crate::car::{AiCar, Car};

/// Seconds until a shoved car has all its grip again.
const RECOVERY: f32 = 1.1;
/// How little a wreck holds on to the road.
const WRECK: f32 = 0.8;

pub(super) fn shove(
    time: Res<Time>,
    collisions: Collisions,
    players: Query<Entity, With<Car>>,
    mut rivals: Query<(&mut AiCar, Has<Burnt>)>,
) {
    let recovered = time.delta_secs() / RECOVERY;
    for (mut rival, burnt) in &mut rivals {
        let least = if burnt { WRECK } else { 0.0 };
        rival.shoved = (rival.shoved - recovered).max(least);
    }
    let Ok(player) = players.single() else {
        return;
    };
    for pair in collisions.iter().filter(|pair| pair.is_touching()) {
        let other = match (pair.body1, pair.body2) {
            (Some(a), Some(b)) if a == player => b,
            (Some(a), Some(b)) if b == player => a,
            _ => continue,
        };
        if let Ok((mut rival, _)) = rivals.get_mut(other) {
            rival.shoved = 1.0;
        }
    }
}
