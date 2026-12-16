//! Which places the roads join: the sites whose roads can reach a tile, the
//! pairs among them that a road joins, and the keys roads are cached under.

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

/// Which of `site`'s `entrances` the road to `other` had better use. The
/// roads of a place share its entrances out, each taking the one that faces
/// its way where it can, so a place with several roads is a way through and
/// not the end of them all.
pub(super) fn assigned(
    height: &TerrainHeight,
    site: &Site,
    other: &Site,
    entrances: &[Entrance],
) -> usize {
    /// What leaving an entrance without a road costs, against a road that
    /// sets out the wrong way (2).
    const UNUSED: f32 = 5.0;
    let neighbours: Vec<Vec2> = sites_within(height, site.center, MAX_LENGTH)
        .into_iter()
        .filter(|(_, near)| near.center != site.center && joined(height, site, near))
        .map(|(_, near)| near.center)
        .collect();
    let Some(asked) = neighbours.iter().position(|near| *near == other.center) else {
        return 0;
    };
    let count = entrances.len();
    let choice = |plan: usize, road: usize| plan / count.pow(road as u32) % count;
    let cost = |plan: usize| {
        let turns: f32 = (neighbours.iter().enumerate())
            .map(|(road, near)| {
                let way = (*near - site.center).normalize_or_zero();
                1.0 - entrances[choice(plan, road)].out.dot(way)
            })
            .sum();
        let unused = (0..count)
            .filter(|&door| (0..neighbours.len()).all(|road| choice(plan, road) != door))
            .count();
        turns + UNUSED * unused as f32
    };
    let plans = count.pow(neighbours.len() as u32);
    (0..plans)
        .min_by(|&a, &b| cost(a).total_cmp(&cost(b)))
        .map_or(0, |plan| choice(plan, asked))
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
    let gap = a.center.distance(b.center);
    if gap > MAX_LENGTH {
        return false;
    }
    let middle = (a.center + b.center) / 2.0;
    !sites_within(height, middle, gap).iter().any(|(_, c)| {
        c.center != a.center
            && c.center != b.center
            && c.center.distance(a.center).max(c.center.distance(b.center)) < gap
    })
}
