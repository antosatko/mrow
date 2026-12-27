//! Climbs that are all hairpins, for worlds that ask for them
//! (`WorldPlan::winding`): between the two ends of the track found for a
//! forecast station (`climb.rs`) the way swings from side to side like a river
//! in a plain.

use std::{f32::consts::TAU, sync::Arc};

use bevy::prelude::*;

use super::{
    Road, RoadPoint,
    climb::{crowded, ease_grade, settle},
    sites_within,
};
use crate::terrain::{Site, TerrainHeight, WATER_LEVEL};

/// Metres of the track kept at either end: at least, and at most.
const KEPT: (f32, f32) = (30.0, 150.0);
/// How far the way swings round from straight on, in radians, and metres along
/// it for two hairpins; every pair is tried.
const SWINGS: [f32; 4] = [1.95, 1.85, 1.75, 1.6];
const WAVES: [f32; 5] = [270.0, 300.0, 330.0, 360.0, 240.0];
/// Metres between its points, and the tightest radius it may have.
const EACH: f32 = 4.0;
const TIGHTEST: f32 = 16.0;
/// How far it stays from other roads and the pads of places, and how deep it
/// may be dug in.
const CLEAR: f32 = 26.0;
const DEEPEST: f32 = 13.0;

/// The way from `station` down to where `track` meets a road, or `None` if the
/// mountain has no room for it.
pub(super) fn between(
    height: &TerrainHeight,
    station: &Site,
    roads: &[Arc<Road>],
    track: &[RoadPoint],
) -> Option<Vec<RoadPoint>> {
    let (first, last) = ends(track)?;
    let (from, to) = (track[first].position, track[last].position);
    let sites = sites_within(height, station.center, from.distance(to) + 400.0);
    let free = |at: Vec2| {
        let water = height.water(at);
        let pad = (sites.iter()).any(|(_, site)| {
            site.center.distance(at) < site.radius() + CLEAR && at.distance(from) > CLEAR
        });
        let beside = (roads.iter()).any(|road| {
            (road.points.iter().step_by(3)).any(|point| point.position.distance(at) < CLEAR)
        });
        !pad && !beside
            && height.natural(at.x, at.y) > WATER_LEVEL + 2.0
            && water.outside > 16.0
            && water.lake > 35.0
            && height.town_near(at).is_none()
    };
    let shapes = WAVES
        .into_iter()
        .flat_map(|wave| SWINGS.map(|swing| (wave, swing)))
        .flat_map(|(wave, swing)| [(wave, swing), (wave, -swing)]);
    shapes
        .filter_map(|(wave, swing)| {
            let way = swinging(from, to, wave, swing)?;
            if !way.iter().skip(8).rev().skip(8).all(|at| free(*at)) {
                return None;
            }
            lay(height, track, (first, last), &way)
        })
        .max_by_key(Vec::len)
}

/// The points of `track` where it is left and joined again: near its ends,
/// where it runs most nearly toward the other one.
fn ends(track: &[RoadPoint]) -> Option<(usize, usize)> {
    let mut along = vec![0.0];
    for pair in track.windows(2) {
        along.push(along[along.len() - 1] + pair[0].position.distance(pair[1].position));
    }
    let long = *along.last()?;
    let way = |index: usize| {
        let after = (index + 2).min(track.len() - 1);
        (track[after].position - track[index.saturating_sub(2)].position).normalize_or_zero()
    };
    let kept = |far: f32| (KEPT.0..KEPT.1.min(long * 0.3)).contains(&far);
    let starts = (0..track.len()).filter(|index| kept(along[*index]));
    starts
        .flat_map(|a| {
            let stops = (a..track.len()).filter(|index| kept(long - along[*index]));
            stops.map(move |b| (a, b)).collect::<Vec<_>>()
        })
        .map(|(a, b)| {
            let straight = (track[b].position - track[a].position).normalize_or_zero();
            ((a, b), way(a).dot(straight) + way(b).dot(straight))
        })
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(ends, _)| ends)
}

/// A line from one place to another whose heading swings to either side by
/// `swing`, once there and back about every `wave` metres.
fn swinging(from: Vec2, to: Vec2, wave: f32, swing: f32) -> Option<Vec<Vec2>> {
    const STEPS: usize = 120;
    // One wave of length 1, to know how far on it gets.
    let round = |step: usize| (step as f32 + 0.5) / STEPS as f32;
    let one: f32 = (0..STEPS)
        .map(|step| (swing * (round(step) * TAU).sin()).cos())
        .sum::<f32>()
        / STEPS as f32;
    let straight = to - from;
    let waves = (straight.length() / (wave * one)).round().max(1.0);
    let wave = straight.length() / (waves * one);
    if wave / (TAU * swing.abs()) < TIGHTEST {
        return None;
    }
    let count = (wave * waves / EACH).round() as usize;
    let each = wave * waves / count as f32;
    let axis = straight.normalize_or(Vec2::X);
    let mut at = from;
    let mut way = vec![at];
    for step in 0..count {
        let turn = swing * ((step as f32 + 0.5) / count as f32 * waves * TAU).sin();
        at += Vec2::from_angle(turn).rotate(axis) * each;
        way.push(at);
    }
    Some(way)
}

/// The whole track, with `way` in place of what lies between its `ends`.
fn lay(
    height: &TerrainHeight,
    track: &[RoadPoint],
    (first, last): (usize, usize),
    way: &[Vec2],
) -> Option<Vec<RoadPoint>> {
    let mut places: Vec<Vec2> = track[..first].iter().map(|point| point.position).collect();
    places.extend(way);
    places.extend(track[last + 1..].iter().map(|point| point.position));
    let count = places.len();
    let (joins, tail) = ([first, first + way.len()], track.len() - last - 1);
    // Ease the bends where the two meet.
    for _ in 0..12 {
        let old = places.clone();
        for join in joins {
            for i in join.saturating_sub(7).max(2)..(join + 7).min(count - 2) {
                places[i] = (old[i - 1] + old[i] * 2.0 + old[i + 1]) / 4.0;
            }
        }
    }
    let mut heights = settle(height, &places);
    let mut fixed = vec![false; count];
    for i in 0..first {
        (heights[i], fixed[i]) = (track[i].height, true);
    }
    for i in 0..tail {
        let (own, old) = (count - 1 - i, track.len() - 1 - i);
        (heights[own], fixed[own]) = (track[old].height, true);
    }
    ease_grade(&places, &mut heights, &fixed);
    let deep = (places.iter().zip(&heights))
        .any(|(at, level)| height.natural(at.x, at.y) - level > DEEPEST);
    if deep || crowded(&places, &heights) {
        return None;
    }
    let plain = track[first];
    Some(
        (places.into_iter().zip(heights).enumerate())
            .map(|(i, (position, level))| {
                let like = if i < first {
                    track[i]
                } else if i >= count - tail {
                    track[track.len() - (count - i)]
                } else {
                    plain
                };
                RoadPoint {
                    position,
                    height: level,
                    ..like
                }
            })
            .collect(),
    )
}
