//! How far a town's land reaches in each direction: to its full reach
//! over open land, and short of rivers, lakes, the sea, and high ground.
//! Where water stops it the town comes close and ends at a quay, its ground
//! dropping to the bank over a short blend.

use bevy::prelude::*;

use super::{REACH, Surroundings};
use crate::terrain::{SNOW_LINE, WATER_LEVEL, sites::PAD_BLEND};

const DIRECTIONS: usize = 72;
const STEP: f32 = 20.0;
/// Least and average reach of a town worth laying out, in metres.
const LEAST: f32 = 130.0;
/// Least reach of a river city toward a lake or the sea.
const LEAST_WET: f32 = 60.0;
const AVERAGE: f32 = 320.0;
const AVERAGE_RIVER: f32 = 260.0;
/// Most the reach may change per radian, as a share of it, so the outline
/// has no spikes.
const TURN: f32 = 1.1;
/// Least height above the sea of a river city's land, in metres.
pub(super) const SHORE: f32 = 2.0;
/// Open land kept between the rim's blend and the water, in metres.
const BANK: f32 = 8.0;
/// Past a quay's rim: how far the ground stays the town's, and where it
/// has dropped to the natural bank, in metres.
pub(super) const QUAY_FLAT: f32 = 8.0;
const QUAY_BLEND: f32 = 18.0;

#[derive(Clone)]
pub(super) struct Outline {
    rim: [f32; DIRECTIONS],
    /// Whether water stops the land in each direction.
    wet: [bool; DIRECTIONS],
}

impl Outline {
    /// The outline of the land around `center`; `None` where there is too
    /// little.
    /// Rivers stop it only with `rivers` set; a river city grows over its
    /// river.
    pub fn find(center: Vec2, around: &Surroundings, rivers: bool) -> Option<Self> {
        let near_water = |at: Vec2, margin: f32| {
            if rivers {
                (around.near_water)(at, margin)
            } else {
                (around.near_lake)(at, margin)
            }
        };
        // A river city may stand lower, as the land along rivers does.
        let shore = if rivers { 5.0 } else { SHORE };
        let open = |at: Vec2| {
            let height = (around.broad)(at);
            height > WATER_LEVEL + shore
                && height < SNOW_LINE - 14.0
                && !near_water(at, STEP / 2.0 + BANK)
        };
        let mut rim = [0.0; DIRECTIONS];
        let mut wet = [false; DIRECTIONS];
        // A few directions first: most places fail there.
        for coarse in [true, false] {
            for i in 0..DIRECTIONS {
                if (i % 9 == 0) != coarse {
                    continue;
                }
                let out = Self::direction(i);
                let steps = ((REACH + PAD_BLEND) / STEP).ceil() as usize;
                let clear = (0..=steps)
                    .take_while(|&k| open(center + out * k as f32 * STEP))
                    .count();
                let end = center + out * clear as f32 * STEP;
                wet[i] = clear <= steps
                    && ((around.broad)(end) <= WATER_LEVEL + shore
                        || near_water(end, STEP / 2.0 + BANK));
                let blend = if wet[i] { QUAY_BLEND } else { PAD_BLEND };
                rim[i] = (clear as f32 * STEP - STEP - blend).min(REACH);
                if clear > steps {
                    rim[i] = REACH;
                }
                // A river city may come close to a lake or the sea, and
                // ends at a quay there.
                let least = if rivers || !wet[i] { LEAST } else { LEAST_WET };
                if rim[i] < least {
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
        let average = if rivers { AVERAGE } else { AVERAGE_RIVER };
        (rim.iter().sum::<f32>() / DIRECTIONS as f32 > average).then_some(Self { rim, wet })
    }

    /// How much the rim in the direction of `at` is a quay, 0 to 1.
    pub fn quay(&self, at: Vec2) -> f32 {
        self.between(at, |i| if self.wet[i] { 1.0 } else { 0.0 })
    }

    /// Where the ground past the rim starts to leave the town's and where
    /// it is natural, in metres past the rim in the direction of `at`.
    pub fn blend(&self, at: Vec2) -> (f32, f32) {
        let quay = self.quay(at);
        (
            QUAY_FLAT * quay,
            PAD_BLEND + (QUAY_BLEND - PAD_BLEND) * quay,
        )
    }

    /// A value per direction, interpolated for the direction of `at`.
    fn between(&self, at: Vec2, value: impl Fn(usize) -> f32) -> f32 {
        let turn = at.to_angle().rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU;
        let place = turn * DIRECTIONS as f32;
        let i = place as usize % DIRECTIONS;
        let (a, b) = (value(i), value((i + 1) % DIRECTIONS));
        a + (b - a) * place.fract()
    }

    fn direction(i: usize) -> Vec2 {
        Vec2::from_angle(i as f32 / DIRECTIONS as f32 * std::f32::consts::TAU)
    }

    /// The reach in the direction of `at`.
    pub fn reach(&self, at: Vec2) -> f32 {
        self.between(at, |i| self.rim[i])
    }

    /// The rim as a closed line.
    pub fn line(&self) -> Vec<Vec2> {
        (0..=DIRECTIONS)
            .map(|i| Self::direction(i) * self.rim[i % DIRECTIONS])
            .collect()
    }

    /// Directions in which the land goes on openly past the rim, where a
    /// road may come in.
    pub fn open_ways(&self) -> Vec<Vec2> {
        let full = |i: usize| self.rim[i % DIRECTIONS] >= REACH - 1.0;
        (0..DIRECTIONS)
            .filter(|&i| (0..3).all(|k| full(i + k) && full(i + DIRECTIONS - k)))
            .map(Self::direction)
            .collect()
    }
}
