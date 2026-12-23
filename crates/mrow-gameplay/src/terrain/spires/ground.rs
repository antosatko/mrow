//! The land of the Spires: deep sea floor, the sea road's rocky bank,
//! skerries, shingle around the feet of the rocks, and the shore at both
//! ends.

use bevy::prelude::*;

use super::{
    course::{Course, REACH},
    noise::{Field, lerp, smooth_max},
    pier::Pier,
    rock::Rock,
};
use crate::terrain::{WATER_LEVEL, smoothstep};

/// Half the level top of the bank.
const BANK: f32 = 5.4;
const DEEP: f32 = WATER_LEVEL - 34.0;
/// How far from a rock's side fallen stone lies.
pub(super) const APRON: f32 = 40.0;

pub(super) struct Ground {
    channels: Field,
    warp: Field,
    rough: Field,
    hills: Field,
}

impl Ground {
    pub fn new(seed: u32) -> Self {
        Self {
            channels: Field::new(seed.wrapping_add(5)),
            warp: Field::new(seed.wrapping_add(6)),
            rough: Field::new(seed.wrapping_add(7)),
            hills: Field::new(seed.wrapping_add(1)),
        }
    }

    /// How far inland `at` is from the wandering shore; negative at sea.
    pub fn inland(&self, at: Vec2) -> f32 {
        at.y.abs() - (REACH - 150.0)
            + self.warp.flat(at, 130.0, 5.0) * 46.0
            + self.warp.flat(at, 37.0, 8.0) * 12.0
    }

    /// The land's height at `at`, where `rocks` are those near.
    pub fn at<'a>(
        &self,
        at: Vec2,
        course: &Course,
        pier: Option<&Pier>,
        rocks: impl Iterator<Item = &'a Rock>,
    ) -> f32 {
        let noise = |size: f32, offset: f32| self.warp.flat(at, size, offset);
        let rough = self.rough.flat(at, 5.0, 0.0) * 0.6 + self.rough.flat(at, 1.9, 3.0) * 0.25;

        // The mainland rises beyond a wandering shore.
        let shore = self.inland(at);
        let mut y = if shore < 0.0 {
            (WATER_LEVEL + shore * 0.5).max(DEEP)
        } else {
            let hills = self.hills.flat(at, 160.0, 0.0) * 3.0;
            WATER_LEVEL + shore.min(18.0) * 0.32 + smoothstep(10.0, 170.0, shore) * (7.0 + hills)
        };

        // Skerries: low and broken, here and there, so they are places to
        // dare and not a way across.
        let q = at + Vec2::new(noise(380.0, 0.0), noise(380.0, 41.3)) * 110.0;
        let some = smoothstep(0.12, 0.34, noise(240.0, 61.0));
        if some > 0.0 {
            let line = self.channels.flat(q, 360.0, 0.0).abs();
            let spine = line + noise(45.0, 13.7) * 0.02 + rough * 0.012;
            let crest = WATER_LEVEL + 0.4 + noise(70.0, 23.1) * 3.4;
            let skerry = lerp(DEEP, crest, smoothstep(0.17, 0.01, spine) * some);
            y = smooth_max(y, skerry, 1.5);
        }

        // Fallen rock and shingle around the feet of the rocks.
        let foot = rocks
            .map(|rock| rock.from_side(at))
            .fold(f32::MAX, f32::min);
        if foot < APRON {
            let apron = WATER_LEVEL - 1.6 + noise(33.0, 71.0) * 5.0 - foot.max(0.0) * 0.55 + rough;
            y = smooth_max(y, apron, 2.0);
        }

        let near = course.near(at, 90.0);
        if let Some(near) = &near {
            // The bank: a level top, a verge that comes and goes, and a
            // broken slope into the water.
            let verge = BANK + (0.8 + noise(52.0, 13.0) * 9.0).max(0.0) + noise(13.0, 37.0) * 1.6;
            let out = (near.distance - verge).max(0.0);
            let drop = out * 0.62 + smoothstep(0.0, 7.0, out) * 1.3;
            let bumps = smoothstep(BANK - 0.6, BANK + 2.5, near.distance) * (rough * 1.5 - 0.3);
            // It gives way under a viaduct.
            let bank = lerp(
                near.y - 0.05 - drop + bumps,
                DEEP,
                smoothstep(0.15, 0.95, near.bridge),
            );
            let cut = smoothstep(BANK + 9.0, BANK, near.distance) * (1.0 - near.bridge);
            y = lerp(y.max(bank), bank, cut);
            if near.bridge > 0.5 {
                // And nothing pokes through its deck.
                y = lerp(y, y.min(near.y - 4.0), smoothstep(16.0, 8.0, near.distance));
            }
        }
        if let Some(pier) = pier {
            y = pier.shape(at, y, near.map_or(90.0, |near| near.distance));
        }
        y.max(DEEP)
    }
}
