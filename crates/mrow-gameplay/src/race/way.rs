//! Where a player who needs showing the way is pointed: the next gate all the
//! time across country, and back to the road in a race on one.

use bevy::prelude::*;

use super::{Race, RacePhase};

/// How far off the road the player is shown back to it.
const ASTRAY: f32 = 14.0;
/// How far along the road from there they are sent.
const REJOIN: f32 = 30.0;

impl Race {
    /// The place to point a car at `at` to, if the road does not show it.
    pub fn way(&self, at: Vec3) -> Option<Vec3> {
        if matches!(self.phase, RacePhase::Over(_)) || self.course.hidden {
            return None;
        }
        if !self.course.on_road {
            return self.next_gate().map(|gate| gate.at);
        }
        let (along, off) = self.course.nearest(at.xz(), self.along, 80.0, 120.0);
        (off > ASTRAY).then(|| self.course.at(along + REJOIN))
    }
}
