//! What grows on the rocks: pines on every head and ledge, birches lower
//! down, bushes and ferns in the cracks.

use std::{collections::BTreeMap, f32::consts::TAU};

use bevy::prelude::*;

use super::{
    course::Course,
    noise::between,
    rock::{Grain, Rock},
    surface::Shape,
};
use crate::terrain::{
    PropKind, PropPlacement, SplitMix, WATER_LEVEL, fixtures::Fixture, smoothstep,
    vegetation::Species,
};

/// Plants for `rock`, whose coarse surface is `shape`: one try per small
/// patch of it, then set down on the true surface.
pub(super) fn on_rock(
    seed: u32,
    rock: &Rock,
    shape: &Shape,
    course: &Course,
    grain: &Grain,
) -> Vec<PropPlacement> {
    let far = rock.cliff && rock.cell > 2.0;
    let patch = if far { 7.0 } else { 4.2 };
    let mut patches: BTreeMap<(i32, i32, i32), usize> = BTreeMap::new();
    for (i, (p, n)) in shape.positions.iter().zip(&shape.normals).enumerate() {
        if n.y < 0.5 || p.y < WATER_LEVEL + 2.5 {
            continue;
        }
        let key = |v: f32, size: f32| (v / size).floor() as i32;
        let best = patches
            .entry((key(p.x, patch), key(p.y, 6.0), key(p.z, patch)))
            .or_insert(i);
        if shape.normals[*best].y < n.y {
            *best = i;
        }
    }
    let mut plants = Vec::new();
    for (key, i) in patches {
        let rng = &mut SplitMix::new(seed ^ 0x5EED, IVec2::new(key.0 * 7919 + key.1, key.2));
        let rough = shape.positions[i];
        let over = Rock::over(course, grain, rough.xz());
        let depth = |y: f32| rock.solid(rough.with_y(y), over, grain);
        // Down onto the surface from just over it.
        let Some(y) = (0..16)
            .map(|step| rough.y + 2.4 - step as f32 * 0.35)
            .find(|y| depth(*y) < 0.0)
        else {
            continue;
        };
        let p = rough.with_y(y);
        if course
            .near(p.xz(), 8.5)
            .is_some_and(|near| p.y < near.y + 9.0)
        {
            continue;
        }
        // Nothing grows up into the rock above it.
        let clear = |h: f32| depth(y + h) > 0.6;
        let high = smoothstep(WATER_LEVEL + 95.0, WATER_LEVEL + 150.0, y);
        let roll = rng.unit();
        let mut put = |rng: &mut SplitMix, kind, sunk: f32, scale: f32, variant: u32| {
            plants.push(PropPlacement {
                kind,
                position: p - Vec3::Y * sunk,
                yaw: rng.unit() * TAU,
                pitch: 0.0,
                scale,
                variant,
            });
        };
        let tree = |species: Species, rng: &mut SplitMix| species.mark(rng.next() as u32);
        if shape.normals[i].y > 0.72 && clear(5.0) && clear(9.0) {
            if roll < 0.62 - high * 0.5 {
                let pine = rng.unit() > 0.16 || y > WATER_LEVEL + 70.0;
                let species = if pine {
                    Species::Conifer
                } else {
                    Species::Pioneer
                };
                // Wind keeps the exposed ones short.
                let scale = between(rng, 0.55, 1.15) * (1.0 - 0.25 * high);
                let variant = tree(species, rng);
                put(rng, PropKind::Tree, 0.35, scale, variant);
            } else if roll < 0.8 {
                let (scale, variant) = (between(rng, 0.8, 1.7), rng.next() as u32);
                put(rng, PropKind::Bush, 0.1, scale, variant);
            }
        } else if clear(2.2) && !far {
            if roll < 0.25 {
                let (scale, variant) = (between(rng, 0.7, 1.5), rng.next() as u32);
                put(rng, PropKind::Bush, 0.25, scale, variant);
            } else if roll < 0.45 {
                let (scale, variant) = (between(rng, 0.9, 1.8), rng.next() as u32);
                put(rng, PropKind::Fixture(Fixture::Fern), 0.08, scale, variant);
            }
        }
    }
    plants
}
