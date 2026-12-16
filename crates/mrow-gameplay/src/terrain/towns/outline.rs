//! How far a hill town's land reaches in each direction: to its full reach
//! over open land, and short of rivers, lakes, the sea, and high ground.

use bevy::prelude::*;

use super::{REACH, Surroundings};
use crate::terrain::{SNOW_LINE, WATER_LEVEL, sites::PAD_BLEND};

const DIRECTIONS: usize = 72;
const STEP: f32 = 20.0;
/// Least and average reach of a town worth laying out, in metres.
const LEAST: f32 = 130.0;
const AVERAGE: f32 = 320.0;
/// Most the reach may change per radian, as a share of it, so the outline
/// has no spikes.
const TURN: f32 = 1.1;
/// Open land kept between the rim's blend and the water, in metres.
const BANK: f32 = 8.0;

#[derive(Clone)]
pub(super) struct Outline([f32; DIRECTIONS]);

impl Outline {
    /// The outline of the land around `center`; `None` where there is too
    /// little.
    pub fn find(center: Vec2, around: &Surroundings) -> Option<Self> {
        let open = |at: Vec2| {
            let height = (around.broad)(at);
            height > WATER_LEVEL + 5.0
                && height < SNOW_LINE - 14.0
                && !(around.near_water)(at, STEP / 2.0 + BANK)
        };
        let mut rim = [0.0; DIRECTIONS];
        // A few directions first: most places fail there.
        for coarse in [true, false] {
            for (i, rim) in rim.iter_mut().enumerate() {
                if (i % 9 == 0) != coarse {
                    continue;
                }
                let out = Self::direction(i);
                let steps = ((REACH + PAD_BLEND) / STEP).ceil() as usize;
                let clear = (0..=steps)
                    .take_while(|&k| open(center + out * k as f32 * STEP))
                    .count();
                *rim = (clear as f32 * STEP - STEP - PAD_BLEND).min(REACH);
                if clear > steps {
                    *rim = REACH;
                }
                if *rim < LEAST {
                    return None;
                }
            }
        }
        let gap = std::f32::consts::TAU / DIRECTIONS as f32;
        for _ in 0..2 {
            for i in 0..DIRECTIONS {
                for next in [(i + 1) % DIRECTIONS, (i + DIRECTIONS - 1) % DIRECTIONS] {
                    rim[next] = rim[next].min(rim[i] * (1.0 + TURN * gap));
                }
            }
            for i in (0..DIRECTIONS).rev() {
                let next = (i + DIRECTIONS - 1) % DIRECTIONS;
                rim[next] = rim[next].min(rim[i] * (1.0 + TURN * gap));
            }
        }
        (rim.iter().sum::<f32>() / DIRECTIONS as f32 > AVERAGE).then_some(Self(rim))
    }

    fn direction(i: usize) -> Vec2 {
        Vec2::from_angle(i as f32 / DIRECTIONS as f32 * std::f32::consts::TAU)
    }

    /// The reach in the direction of `at`.
    pub fn reach(&self, at: Vec2) -> f32 {
        let turn = at.to_angle().rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU;
        let place = turn * DIRECTIONS as f32;
        let i = place as usize % DIRECTIONS;
        let (a, b) = (self.0[i], self.0[(i + 1) % DIRECTIONS]);
        a + (b - a) * place.fract()
    }

    /// The rim as a closed line.
    pub fn line(&self) -> Vec<Vec2> {
        (0..=DIRECTIONS)
            .map(|i| Self::direction(i) * self.0[i % DIRECTIONS])
            .collect()
    }

    /// Directions in which the land goes on openly past the rim, where a
    /// road may come in.
    pub fn open_ways(&self) -> Vec<Vec2> {
        let full = |i: usize| self.0[i % DIRECTIONS] >= REACH - 1.0;
        (0..DIRECTIONS)
            .filter(|&i| (0..3).all(|k| full(i + k) && full(i + DIRECTIONS - k)))
            .map(Self::direction)
            .collect()
    }
}
