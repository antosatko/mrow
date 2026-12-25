//! How a gathering of fireflies scatters once what drew it there is gone:
//! from the middle outward they fly off to all sides and up, and go out one
//! after the other.

use std::f32::consts::TAU;

use bevy::prelude::*;

use super::Swarm;
use crate::terrain::smoothstep;

/// Seconds until the last has gone out.
pub(super) const PARTING: f32 = 14.0;
/// Seconds until the first and the last go out, and how long each takes.
const OUT: (f32, f32) = (4.0, 10.0);
const FADING: f32 = 4.0;
/// Seconds each metre from the middle holds one back, and at most.
const HELD: f32 = 0.12;
const HELD_MOST: f32 = 2.0;
/// How fast they fly off, in m/s, and seconds until they are that fast.
const SPEED: (f32, f32) = (3.0, 6.5);
const STARTING: f32 = 1.5;

/// A swarm on its way apart.
pub(super) struct Parting {
    /// How many were out as it began, 0 to 1.
    pub share: f32,
    /// Seconds since then.
    pub clock: f32,
}

impl Parting {
    /// How far one that was at `from`, relative to the middle, has flown.
    pub fn flight(&self, from: Vec3, seed: f32) -> Vec3 {
        let time = (self.clock - (from.length() * HELD).min(HELD_MOST)).max(0.0);
        // Slow at first, then steady.
        let time = time * time / (time + STARTING);
        // Mostly away from the middle, each a little to its own side.
        let astray = Vec2::from_angle(seed * 31.0 * TAU) * 0.5;
        let out = (from.xz().normalize_or_zero() + astray).normalize_or(Vec2::X);
        let rise = 0.15 + 0.5 * (seed * 17.0).fract();
        let speed = SPEED.0 + (SPEED.1 - SPEED.0) * (seed * 7.0).fract();
        Vec3::new(out.x, rise, out.y) * speed * time
    }

    /// How much of one still shows.
    pub fn left(&self, seed: f32) -> f32 {
        let end = OUT.0 + (OUT.1 - OUT.0) * seed;
        1.0 - smoothstep(end, end + FADING, self.clock)
    }

    /// How many are left of all there could be, 0 to 1.
    pub fn drawn(&self) -> f32 {
        self.share * (1.0 - self.clock / PARTING).max(0.0)
    }
}

impl Swarm {
    /// Sends them off from where they are, `share` of them being out.
    pub(super) fn part(&mut self, share: f32) {
        if self.parting.is_some() {
            return;
        }
        for fly in &mut self.flies {
            fly.home = fly.at;
            fly.turn = 0.0;
            fly.drawn = 0.0;
        }
        self.closing = false;
        self.parting = Some(Parting { share, clock: 0.0 });
    }
}
