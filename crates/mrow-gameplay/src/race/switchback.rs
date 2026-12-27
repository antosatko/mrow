//! `RaceKind::Downhill`: from a forecast station down its hairpin track. Only
//! every third hairpin has a gate, so between them the mountainside itself is
//! the short way.

use bevy::prelude::*;

use super::course::{Course, START_LINE, STEP};
use crate::terrain::{SummitMap, TerrainHeight};

/// Stations looked at, from the world's start on, and how many cells out.
const STATIONS: usize = 3;
const CELLS: i32 = 2;
/// A hairpin turns by this much (radians) within this many metres, and the
/// next is at least so far on.
const TURNS: f32 = 2.1;
const WITHIN: f32 = 68.0;
const APART: f32 = 64.0;
/// One in so many has a gate.
const GATED: usize = 3;
/// The least hairpins and metres that make a race.
const LEAST: (usize, f32) = (6, 1100.0);

/// The track with the most hairpins, of those nearest the world's start.
pub(super) fn course(height: &TerrainHeight) -> Option<Course> {
    (stations(height).into_iter().take(STATIONS))
        .filter_map(|(cell, _)| {
            let road = height.roads.climb(cell, height)?;
            // It is laid out from the station down.
            let way: Vec<Vec3> = (road.points.iter())
                .map(|point| point.position.extend(point.height).xzy())
                .collect();
            let course = Course::by_road(&way)?;
            let hairpins = hairpins(&course);
            let enough = hairpins.len() >= LEAST.0 && course.length() >= LEAST.1;
            enough.then_some((course, hairpins))
        })
        .max_by_key(|(_, hairpins)| hairpins.len())
        .map(|(mut course, hairpins)| {
            course.mark_at(hairpins.into_iter().skip(GATED - 1).step_by(GATED));
            course.cuts = true;
            course
        })
}

/// The forecast stations about the world's start, the nearest first: their
/// cells and middles.
pub(super) fn stations(height: &TerrainHeight) -> Vec<(IVec2, Vec2)> {
    let home = SummitMap::cell_of(Vec2::ZERO);
    let mut stations: Vec<(IVec2, Vec2)> = (-CELLS..=CELLS)
        .flat_map(|x| (-CELLS..=CELLS).map(move |z| home + IVec2::new(x, z)))
        .filter_map(|cell| Some((cell, height.station_in_cell(cell)?.center)))
        .collect();
    stations.sort_by(|a, b| a.1.length().total_cmp(&b.1.length()));
    stations
}

/// Where along the course the middle of each hairpin is.
fn hairpins(course: &Course) -> Vec<f32> {
    let bend = |along: f32| {
        let steps = (WITHIN / STEP) as usize;
        (0..steps)
            .map(|step| {
                let at = along + (step as f32 - steps as f32 * 0.5) * STEP;
                let (from, to) = (course.direction(at).xz(), course.direction(at + STEP).xz());
                from.angle_to(to)
            })
            .sum::<f32>()
            .abs()
    };
    let mut found: Vec<(f32, f32)> = Vec::new();
    let mut along = START_LINE + APART;
    while along < course.length() - APART {
        let sharp = bend(along);
        if sharp > TURNS {
            match found.last_mut() {
                Some(last) if along - last.0 < APART => {
                    if sharp > last.1 {
                        *last = (along, sharp);
                    }
                }
                _ => found.push((along, sharp)),
            }
        }
        along += STEP;
    }
    found.into_iter().map(|(along, _)| along).collect()
}
