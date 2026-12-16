//! Which places the roads join: the sites whose roads can reach a tile, the
//! pairs among them that a road joins, and the keys roads are cached under.

use std::f32::consts::TAU;

use bevy::prelude::*;

use super::{CELL, INFLUENCE, MAX_LENGTH, ROUTE_MARGIN, TILE, TOWN_MARGIN, track};
use crate::terrain::{Site, SiteKind, SiteMap, TerrainHeight, sites::Entrance};

/// A site and the region it stands in.
pub(in crate::terrain) type Placed = (IVec2, Site);

/// The corners of the tile holding `cell`.
pub(super) fn tile_bounds(cell: IVec2) -> (Vec2, Vec2) {
    let low = (cell.as_vec2() * CELL / TILE).floor() * TILE;
    (low, low + Vec2::splat(TILE))
}

/// How far around the tile holding `cell` roads matter to it: in and near
/// farmland, as far as the tracks off them reach.
pub(super) fn track_reach(cell: IVec2, height: &TerrainHeight) -> f32 {
    const ACROSS: i32 = 8;
    let (low, _) = tile_bounds(cell);
    let farmed = (0..=ACROSS).any(|x| {
        (0..=ACROSS).any(|z| {
            let at = low + IVec2::new(x, z).as_vec2() * (TILE / ACROSS as f32);
            height.farmland_at(at) > 0.2
        })
    });
    if farmed { track::REACH } else { 0.0 }
}

/// The circle holding every site with a road that can come within `around`
/// metres of the tile holding `cell`.
pub(super) fn site_circle(cell: IVec2, around: f32) -> (Vec2, f32) {
    let (low, high) = tile_bounds(cell);
    let reach = MAX_LENGTH + TOWN_MARGIN + INFLUENCE + around;
    ((low + high) / 2.0, TILE * 0.71 + reach)
}

pub(super) fn sites_near_tile(cell: IVec2, around: f32, height: &TerrainHeight) -> Vec<Placed> {
    let (center, radius) = site_circle(cell, around);
    sites_within(height, center, radius)
}

/// How far a road between `a` and `b` may wander from the box around them.
pub(super) fn margin(a: &Site, b: &Site) -> f32 {
    if [a, b].iter().any(|site| site.kind == SiteKind::HillTown) {
        TOWN_MARGIN
    } else {
        ROUTE_MARGIN
    }
}

/// Whether a road between `a` and `b` can reach the square from `low` to
/// `high`.
pub(super) fn may_cross(a: &Site, b: &Site, low: Vec2, high: Vec2) -> bool {
    let margin = Vec2::splat(margin(a, b) + INFLUENCE);
    let box_low = a.center.min(b.center) - margin;
    let box_high = a.center.max(b.center) + margin;
    box_high.cmpge(low).all() && box_low.cmple(high).all()
}

pub(super) fn regions_within(center: Vec2, radius: f32) -> impl Iterator<Item = IVec2> {
    let low = SiteMap::region_of(center - radius);
    let high = SiteMap::region_of(center + radius);
    (low.x..=high.x).flat_map(move |x| (low.y..=high.y).map(move |z| IVec2::new(x, z)))
}

/// The sites standing within `radius` of `center`, with their regions, in
/// a fixed order.
pub(super) fn sites_within(height: &TerrainHeight, center: Vec2, radius: f32) -> Vec<Placed> {
    regions_within(center, radius)
        .filter_map(|region| Some((region, height.site_in_region(region)?)))
        .filter(|(_, site)| site.center.distance(center) <= radius)
        .collect()
}

/// The pair in key order.
pub(super) fn ordered<'a>(
    a: &'a (IVec2, Site),
    b: &'a (IVec2, Site),
) -> (&'a (IVec2, Site), &'a (IVec2, Site)) {
    if (a.0.x, a.0.y) < (b.0.x, b.0.y) {
        (a, b)
    } else {
        (b, a)
    }
}

/// The pairs of joined sites whose roads may reach the square from `low` to
/// `high`.
pub(super) fn pairs_near(low: Vec2, high: Vec2, height: &TerrainHeight) -> Vec<(Placed, Placed)> {
    let reach = low.distance(high) / 2.0 + MAX_LENGTH + TOWN_MARGIN;
    let sites = sites_within(height, (low + high) / 2.0, reach);
    let mut pairs = Vec::new();
    for (index, a) in sites.iter().enumerate() {
        for b in &sites[index + 1..] {
            if may_cross(&a.1, &b.1, low, high) && joined(height, &a.1, &b.1) {
                pairs.push((*a, *b));
            }
        }
    }
    pairs
}

/// The places the one at `center` is joined to that can be reached, and the
/// way the road to each would best set out.
fn ways(height: &TerrainHeight, center: Vec2) -> Vec<(Vec2, Vec2)> {
    standing_within(height, center, MAX_LENGTH)
        .map(|near| near.center)
        .filter(|near| *near != center && joined_at(height, center, *near))
        .filter_map(|near| {
            let [out, _] = height.roads.scout(center, near, height)?;
            Some((near, out))
        })
        .collect()
}

/// Shares `doors` (the ways they face) out to the roads along `ways`: the door of each road, and how bad that is. Each road gets a door
/// that faces its way where it can, but no door is left without one, so a
/// place with several roads is a way through.
fn share_out(ways: &[(Vec2, Vec2)], doors: &[Vec2]) -> (Vec<usize>, f32) {
    /// What leaving a door without a road costs, against a road that sets
    /// out the wrong way (2).
    const UNUSED: f32 = 5.0;
    let count = doors.len();
    let plans = count.pow(ways.len() as u32);
    (0..plans)
        .map(|plan| {
            let choice: Vec<usize> = (0..ways.len())
                .map(|road| plan / count.pow(road as u32) % count)
                .collect();
            let turns: f32 = (ways.iter().zip(&choice))
                .map(|((_, way), &door)| 1.0 - doors[door].dot(*way))
                .sum();
            let unused = (0..count).filter(|door| !choice.contains(door)).count();
            (choice, turns + UNUSED * unused as f32)
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap_or_default()
}

/// Which of `site`'s `entrances` the road to `other` had better use.
pub(super) fn assigned(
    height: &TerrainHeight,
    site: &Site,
    other: &Site,
    entrances: &[Entrance],
) -> usize {
    let ways = ways(height, site.center);
    let doors: Vec<Vec2> = entrances.iter().map(|entrance| entrance.out).collect();
    let (choice, _) = share_out(&ways, &doors);
    (ways.iter().zip(choice))
        .find(|((near, _), _)| *near == other.center)
        .map_or(0, |(_, door)| door)
}

/// The yaw at which the roads to the neighbours of `site` run through it
/// most directly; its own where it has none.
pub(in crate::terrain) fn facing(height: &TerrainHeight, site: &Site) -> f32 {
    const TURNS: usize = 24;
    let ways = ways(height, site.center);
    if ways.is_empty() {
        return site.yaw;
    }
    (0..TURNS)
        .map(|turn| site.yaw + turn as f32 * TAU / TURNS as f32)
        .map(|yaw| {
            let along = Vec2::new(yaw.cos(), -yaw.sin());
            (yaw, share_out(&ways, &[along, -along]).1)
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map_or(site.yaw, |(yaw, _)| yaw)
}

/// The cache key of the road between two sites.
pub(super) fn key_of(a: &(IVec2, Site), b: &(IVec2, Site)) -> (IVec2, IVec2) {
    let (a, b) = ordered(a, b);
    (a.0, b.0)
}

/// A key as a tuple, for ordering.
pub(super) fn flat((a, b): (IVec2, IVec2)) -> (i32, i32, i32, i32) {
    (a.x, a.y, b.x, b.y)
}

/// Whether a road joins `a` and `b`: they are close enough, and no third
/// site is nearer to both of them than they are to each other.
pub(super) fn joined(height: &TerrainHeight, a: &Site, b: &Site) -> bool {
    joined_at(height, a.center, b.center)
}

fn joined_at(height: &TerrainHeight, a: Vec2, b: Vec2) -> bool {
    let gap = a.distance(b);
    gap <= MAX_LENGTH
        && !standing_within(height, (a + b) / 2.0, gap).any(|c| {
            let c = c.center;
            c != a && c != b && c.distance(a).max(c.distance(b)) < gap
        })
}

/// The sites within `radius` of `center`, not turned to their roads yet:
/// which way they turn comes from what is joined.
fn standing_within(
    height: &TerrainHeight,
    center: Vec2,
    radius: f32,
) -> impl Iterator<Item = Site> {
    regions_within(center, radius)
        .filter_map(|region| height.standing(region))
        .filter(move |site| site.center.distance(center) <= radius)
}
