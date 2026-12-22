//! What the water near a point does there: the valley it carves, and the
//! water itself, its height, and its current. Where several waters are near
//! each counts by how close it is, so valleys and surfaces run into one
//! another without a step.

use bevy::prelude::*;

use super::{Feature, REACH, Reach};
use crate::terrain::{WATER_LEVEL, smoothstep};

/// The most a levee raises the ground, in metres.
const MAX_LEVEE: f32 = 3.0;
/// How far from the water a levee reaches, in metres.
const LEVEE_REACH: f32 = 30.0;
/// How far below its surface a lake's floor lies at least, away from the
/// shore.
const LAKE_DEPTH: f32 = 2.6;

/// One water as seen from a point.
struct Near {
    /// The ground it carves there.
    ground: f32,
    /// Height of its surface nearest the point.
    surface: f32,
    /// How far the point is outside the water (negative inside).
    outside: f32,
    /// Its current there, in metres per second.
    current: Vec2,
    /// How much it breaks into white water there, 0 to 1.
    white: f32,
}

impl Feature {
    fn near(&self, point: Vec2) -> Near {
        match self {
            Self::Reach(Reach(a, b)) => {
                let along = b.position - a.position;
                let t = ((point - a.position).dot(along) / along.length_squared().max(1e-6))
                    .clamp(0.0, 1.0);
                let distance = point.distance(a.position + along * t);
                let mix = |a: f32, b: f32| a + (b - a) * t;
                let width = mix(a.width, b.width);
                let surface = mix(a.surface, b.surface);
                let steep = (a.surface - b.surface).max(0.0) / along.length().max(1.0);
                let fall = mix(a.fall, b.fall).max(steep);
                let outside = distance - width;
                let ground = if outside < 0.0 {
                    // Shelving at the edges, flat in the middle.
                    // A fall wears its bed down, or rock would show through.
                    let depth = 0.3 + 0.1 * width + 1.2 * smoothstep(0.1, 0.35, fall);
                    surface - depth * (1.0 - (distance / width).powi(3))
                } else {
                    surface + bank(outside, width)
                };
                // Fastest in the middle, slack along the banks.
                let share = 1.0 - 0.6 * (distance / width).min(1.0).powi(2);
                let speed = (0.5 + 8.0 * fall.sqrt()).min(4.5) * share;
                Near {
                    ground,
                    surface,
                    outside,
                    current: along.normalize_or_zero() * speed,
                    white: smoothstep(0.05, 0.2, fall),
                }
            }
            Self::Lake(lake) => {
                let outside = lake.outside(point);
                let ground = if outside < 0.0 {
                    lake.level - LAKE_DEPTH * (1.0 - (outside / 14.0).exp())
                } else {
                    lake.level + outside * 0.1 + outside * outside * 0.012
                };
                Near {
                    ground,
                    surface: lake.level,
                    outside,
                    current: Vec2::ZERO,
                    white: 0.0,
                }
            }
            Self::Pool(pool) => {
                let outside = pool.outside(point);
                let ground = if outside < 0.0 {
                    pool.floor(point)
                } else {
                    pool.level + 0.4 + outside * 0.25 + outside * outside * 0.012
                };
                Near {
                    ground,
                    surface: pool.level,
                    outside,
                    current: Vec2::ZERO,
                    white: 0.0,
                }
            }
        }
    }
}

/// How far a river's valley has climbed above the water `outside` metres
/// from its edge: a low bank, a flood plain as wide as the river makes it,
/// and sides that steepen until they reach past any land.
fn bank(outside: f32, width: f32) -> f32 {
    let plain = width * 1.4;
    let beyond = (outside - plain).max(0.0);
    let lip = 0.2 + 0.03 * width.min(10.0);
    lip * smoothstep(0.0, 2.5, outside)
        + 0.06 * outside.min(plain)
        + 0.2 * beyond
        + 0.008 * beyond * beyond
        + 60.0 * smoothstep(REACH * 0.75, REACH, outside)
}

/// What water does to the ground at one point.
#[derive(Clone, Copy, Debug)]
pub struct WaterSample {
    /// The valley floor the water carves here (`INFINITY` if none).
    pub carve: f32,
    /// The lowest the ground may be here: just above the nearby water's
    /// surface, falling away from its edge (`NEG_INFINITY` if none). Where
    /// water would stand above the land beside it, the land rises into a
    /// rim or levee that holds it.
    pub levee: f32,
    /// How far the point is from the nearest water's edge within `REACH`
    /// (`INFINITY` if there is none that near).
    pub outside: f32,
    /// The same, counting only lakes, not marsh pools: roads keep clear of
    /// lakes but cross pools on banks of their own.
    pub lake: f32,
    /// Surface height of the water nearby (`NEG_INFINITY` if none).
    pub surface: f32,
    /// Whether the nearest water is a marsh pool.
    pub marsh: bool,
    /// The water's current, in metres per second.
    pub current: Vec2,
    /// How much of it is white water, 0 to 1.
    pub white: f32,
}

impl WaterSample {
    const DRY: Self = Self {
        carve: f32::INFINITY,
        levee: f32::NEG_INFINITY,
        outside: f32::INFINITY,
        lake: f32::INFINITY,
        surface: f32::NEG_INFINITY,
        marsh: false,
        current: Vec2::ZERO,
        white: 0.0,
    };

    /// What `features`, those of the cell `point` is in, do there.
    pub(in crate::terrain) fn among(features: &[Feature], point: Vec2) -> Self {
        let mut sample = Self::DRY;
        let (mut total, mut ground, mut surface) = (0.0, 0.0, 0.0);
        let (mut current, mut white) = (Vec2::ZERO, 0.0);
        for feature in features {
            let near = feature.near(point);
            let outside = near.outside;
            if outside >= REACH {
                continue;
            }
            // In the water by how deep in it, outside by how close to it.
            let weight = if outside < 0.0 {
                (1.0 - outside).powf(1.5)
            } else {
                (1.0 + outside).powi(-3) * (1.0 - outside / REACH).powi(2)
            };
            total += weight;
            ground += near.ground * weight;
            surface += near.surface * weight;
            current += near.current * weight;
            white += near.white * weight;
            if outside < sample.outside {
                sample.outside = outside;
                sample.marsh = matches!(feature, Feature::Pool(_));
            }
            if matches!(feature, Feature::Lake(_)) {
                sample.lake = sample.lake.min(outside);
            }
        }
        if total > 0.0 {
            sample.carve = ground / total;
            sample.surface = surface / total;
            sample.current = current / total;
            sample.white = white / total;
            // A rim only right beside the water, and none where the water is
            // at sea level (the sea holds it). Both fade gradually, so no
            // end of a reach shows as a step.
            let fade = smoothstep(WATER_LEVEL, WATER_LEVEL + 1.5, sample.surface)
                * smoothstep(LEVEE_REACH, LEVEE_REACH * 0.5, sample.outside);
            let rim = sample.surface + 0.4 - sample.outside.max(0.0) * 0.2;
            sample.levee = rim - (1.0 - fade) * 500.0;
        }
        sample
    }

    /// How high a surface drawn a little past the water's edge stands at
    /// `point`: outside the water as low as the lowest beside it, so that it
    /// goes under the bank even where a lake stands high above its outlet.
    pub(super) fn edge(&self, features: &[Feature], point: Vec2) -> f32 {
        if self.outside < 0.0 {
            return self.surface;
        }
        (features.iter().map(|feature| feature.near(point)))
            .filter(|near| near.outside < 6.0)
            .map(|near| near.surface)
            .fold(self.surface, f32::min)
    }

    /// Strength of the erosion filter here: none in the water and on its
    /// strand, full a little way up the bank.
    pub fn erosion(&self) -> f32 {
        smoothstep(1.0, 14.0, self.outside)
    }

    /// `ground` with the valley carved into it, rounded where the valley
    /// side meets the land.
    pub fn carved(&self, ground: f32) -> f32 {
        // A low rim at most, and none built up out of the sea.
        let rim = MAX_LEVEE * smoothstep(WATER_LEVEL - 1.0, WATER_LEVEL + 1.0, ground);
        let levee = self.levee.min(ground + rim);
        let held = if levee > ground - 1.0 {
            -smooth_min(-ground, -levee, 1.0)
        } else {
            ground
        };
        // Sharp at the water's edge, or the rounding would sink the bank
        // under the water; round further up.
        let round = 0.2 + 5.0 * smoothstep(0.0, 25.0, self.outside);
        smooth_min(held, self.carve, round)
    }

    /// The height of the water's surface at the point, if it is in water.
    pub fn water_surface(&self) -> Option<f32> {
        (self.outside < 0.0).then_some(self.surface)
    }
}

fn smooth_min(a: f32, b: f32, k: f32) -> f32 {
    if a.is_infinite() {
        return b;
    }
    if b.is_infinite() {
        return a;
    }
    let h = (0.5 + 0.5 * (b - a) / k).clamp(0.0, 1.0);
    b + (a - b) * h - k * h * (1.0 - h)
}
