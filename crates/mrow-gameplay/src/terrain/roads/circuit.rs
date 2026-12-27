//! The loop of roads round a world whose places stand in a ring
//! (`plan::Places::Ring`), for races in laps.

use super::{way::*, *};
use crate::terrain::SiteMap;

/// How many points of two roads that meet at a place are looked at for a
/// stretch they share.
const MEETING: usize = 60;
/// Most a loop may bend back over itself: two points of it this far apart
/// along it are farther than `BESIDE` apart on the ground.
const APART: usize = 25;
const BESIDE: f32 = 9.0;

impl RoadMap {
    /// The way once round the ring, its end short of its start by one step.
    /// None if a place found no ground, or two of them no road.
    pub fn circuit(&self, height: &TerrainHeight) -> Option<Vec<Vec3>> {
        let places: Vec<Placed> = (height.sites.ring().iter())
            .map(|at| {
                let region = SiteMap::region_of(*at);
                Some((region, height.site_in_region(region)?))
            })
            .collect::<Option<_>>()?;
        if places.len() < 3 {
            return None;
        }
        let mut points: Vec<Vec3> = Vec::new();
        for (index, from) in places.iter().enumerate() {
            let to = &places[(index + 1) % places.len()];
            let mut onward = surface(&self.road(from, to, height)?.points);
            if ordered(from, to).0.0 != from.0 {
                onward.reverse();
            }
            if points.is_empty() {
                points = onward;
                continue;
            }
            // Only where they meet: the last road ends where the first began.
            let end = points.split_off(points.len().saturating_sub(MEETING));
            let rest = onward.split_off(onward.len().min(MEETING));
            points.extend(join(&end, &onward, &from.1, height));
            points.extend(rest);
        }
        close(&mut points);
        single(&points).then_some(points)
    }
}

/// Lets the end of the way run into its start: past the place both meet at,
/// or where a trunk they share forks.
fn close(points: &mut Vec<Vec3>) {
    let near = points.len() / 4;
    let fork = (0..near).rev().find_map(|on| {
        (points.len() - near..points.len())
            .find(|off| points[*off].xz().distance(points[on].xz()) < TOGETHER)
            .map(|off| (on, off))
    });
    if let Some((on, off)) = fork {
        points.truncate(off);
        points.drain(..on);
        return;
    }
    if let (Some(&end), Some(&start)) = (points.last(), points.first()) {
        let steps = (end.distance(start) / STEP) as usize;
        points.extend((1..steps).map(|i| end.lerp(start, i as f32 / steps as f32)));
    }
}

/// Whether the loop nowhere runs beside itself.
fn single(points: &[Vec3]) -> bool {
    let count = points.len();
    (0..count).step_by(3).all(|a| {
        (a + APART..count)
            .step_by(2)
            .all(|b| count - (b - a) < APART || points[a].xz().distance(points[b].xz()) > BESIDE)
    })
}
