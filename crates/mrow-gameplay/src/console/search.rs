//! Finding teleport destinations: the centre of the nearest stretch of a
//! biome, the way into the nearest place of a kind, the bank of the
//! nearest river, and the nearest mud.

use std::collections::{HashMap, VecDeque};

use bevy::prelude::*;

use super::pace::Pace;

use crate::terrain::{
    Biome, LandmarkKind, MUD, REGION, RIVER_TILE, ROAD_HALF_WIDTH, RailStop, Reach, RiverMap,
    Sight, Site, SiteKind, SiteMap, SummitMap, TRUCK_WIDTH, TerrainHeight, TownKind, WATER_LEVEL,
};

/// Spacing of the grid biomes are searched on, in metres.
const STEP: f32 = 64.0;
/// Rings of grid cells searched for a biome (16 km).
const BIOME_RINGS: i32 = 250;
/// A cell belongs to a biome's stretch above this weight.
const MEMBER: f32 = 0.5;
/// Cells of one stretch looked at before taking its centre (about 80 km²).
const MAX_CELLS: usize = 20_000;
/// Rings of regions searched for a place.
const PLACE_RINGS: i32 = 12;
/// Rings of cells searched for a forecast station (about 11 km).
const STATION_RINGS: i32 = 8;
/// Rings of river tiles searched for a river (about 4 km).
const RIVER_RINGS: i32 = 4;
/// Spacing of the grid mud is searched on, and its rings (1.5 km).
const MUD_STEP: f32 = 16.0;
const MUD_RINGS: i32 = 94;
/// How far along each axis Spires are looked for, in metres.
const SPIRES_REACH: f32 = 30_000.0;
/// A point counts as mud above this share of it.
const MUDDY: f32 = 0.35;

/// The middle of the nearest stretch of `biome` from `from`: the dry spot
/// nearest the cell farthest from the stretch's edge.
pub(super) fn biome_center(
    height: &TerrainHeight,
    from: Vec2,
    biome: Biome,
    pace: &Pace,
) -> Option<Vec2> {
    let index = Biome::ALL.iter().position(|b| *b == biome)?;
    let weight = |cell: IVec2| {
        let at = from + cell.as_vec2() * STEP;
        height.biomes.weights(at.x, at.y)[index]
    };
    let seed = (0..=BIOME_RINGS)
        .take_while(|_| pace.go_on())
        .find_map(|ring| {
            ring_cells(ring)
                .filter(|cell| weight(*cell) > MEMBER)
                .min_by_key(|cell| cell.length_squared())
        })?;

    // Flood the stretch, then peel it from its edge inward: the last cells
    // reached are its middle.
    let mut members = HashMap::from([(seed, u32::MAX)]);
    let mut queue = VecDeque::from([seed]);
    while let Some(cell) = queue.pop_front() {
        if members.len() >= MAX_CELLS {
            break;
        }
        if members.len() % 64 == 0 && !pace.go_on() {
            return None;
        }
        for next in neighbours(cell) {
            if !members.contains_key(&next) && weight(next) > MEMBER {
                members.insert(next, u32::MAX);
                queue.push_back(next);
            }
        }
    }
    let mut edge: VecDeque<IVec2> = members
        .keys()
        .copied()
        .filter(|cell| neighbours(*cell).any(|next| !members.contains_key(&next)))
        .collect();
    for cell in &edge {
        members.insert(*cell, 0);
    }
    while let Some(cell) = edge.pop_front() {
        let depth = members[&cell] + 1;
        for next in neighbours(cell) {
            if members.get(&next) == Some(&u32::MAX) {
                members.insert(next, depth);
                edge.push_back(next);
            }
        }
    }
    // The sea covers parts of every biome, so the middle may lie deep in it.
    let mut inner: Vec<(IVec2, u32)> = members.into_iter().collect();
    inner.sort_by_key(|(cell, depth)| (std::cmp::Reverse(*depth), cell.length_squared()));
    let middle = inner.into_iter().map(|(cell, _)| cell).find(|cell| {
        let at = from + cell.as_vec2() * STEP;
        height.height(at.x, at.y) > WATER_LEVEL + 1.0
    })?;
    dry_spot(height, from + middle.as_vec2() * STEP)
}

/// Where the sea road leaves the nearer shore of the nearest Spires, looking
/// along it.
pub(super) fn spires_shore(height: &TerrainHeight, from: Vec2) -> Option<(Vec2, f32)> {
    let crossings = height.biomes.crossings(from, from, SPIRES_REACH);
    let ways = crossings.iter().flat_map(|(_, crossing)| {
        let road = crossing.road();
        // On the bank between the rune stones, looking out to sea.
        let last = road.len().saturating_sub(1);
        [(16, 28), (last.saturating_sub(16), last.saturating_sub(28))]
            .map(|(at, ahead)| (road[at.min(last)].at, road[ahead.min(last)].at))
    });
    let (at, ahead) = ways.min_by(|a, b| from.distance(a.0).total_cmp(&from.distance(b.0)))?;
    let way = (ahead - at).normalize_or(Vec2::NEG_Y);
    Some((at, (-way.x).atan2(-way.y)))
}

/// The Reefs nearest `from`.
fn nearest_reef(
    height: &TerrainHeight,
    from: Vec2,
) -> Option<std::sync::Arc<crate::terrain::Reef>> {
    let reefs = height.biomes.reefs(from, from, SPIRES_REACH);
    (reefs.into_iter()).map(|(_, reef)| reef).min_by(|a, b| {
        from.distance(a.center())
            .total_cmp(&from.distance(b.center()))
    })
}

/// On the beach of the nearest Reefs, looking out along the earth pier.
pub(super) fn reefs(height: &TerrainHeight, from: Vec2) -> Option<(Vec2, f32)> {
    let (root, way) = nearest_reef(height, from)?.pier();
    Some((root - way * 8.0, (-way.x).atan2(-way.y)))
}

/// Before the door of the nearest lighthouse, facing it.
pub(super) fn lighthouse(height: &TerrainHeight, from: Vec2) -> Option<(Vec2, f32)> {
    let (foot, door) = nearest_reef(height, from)?.lighthouse();
    let way = -door;
    Some((foot.xz() + door * 11.0, (-way.x).atan2(-way.y)))
}

/// Behind the harpoon gun at the end of the nearest earth pier, facing out.
pub(super) fn harpoon(height: &TerrainHeight, from: Vec2) -> Option<(Vec2, f32)> {
    let (foot, way) = nearest_reef(height, from)?.harpoon();
    Some((foot.xz() - way * 6.5, (-way.x).atan2(-way.y)))
}

/// Just short of the nearest pier of the Spires, looking out along it.
pub(super) fn pier(height: &TerrainHeight, from: Vec2) -> Option<(Vec2, f32)> {
    let crossings = height.biomes.crossings(from, from, SPIRES_REACH);
    let piers = crossings.iter().filter_map(|(_, spires)| spires.pier());
    let (root, way) = piers.min_by(|a, b| from.distance(a.0).total_cmp(&from.distance(b.0)))?;
    Some((root - way * 12.0, (-way.x).atan2(-way.y)))
}

/// On the nearest pier with ships off it, near its end and facing them.
pub(super) fn ships(height: &TerrainHeight, from: Vec2) -> Option<(Vec2, f32)> {
    let crossings = height.biomes.crossings(from, from, SPIRES_REACH);
    let spots = crossings.iter().filter_map(|(_, spires)| {
        let (root, way) = spires.pier()?;
        let (ships, _) = crate::ships::offing(spires)?;
        Some((root + way * 62.0, ships))
    });
    let (at, ships) = spots.min_by(|a, b| from.distance(a.0).total_cmp(&from.distance(b.0)))?;
    let way = ships - at;
    Some((at, (-way.x).atan2(-way.y)))
}

/// The way into the nearest `kind` of place from `from`: a spot just inside
/// its pad, and the heading that drives in along its street or yard. Only
/// towns of `town` count, where given.
pub(super) fn place_entrance(
    height: &TerrainHeight,
    from: Vec2,
    kind: SiteKind,
    town: Option<TownKind>,
    pace: &Pace,
) -> Option<(Vec2, f32)> {
    let home = SiteMap::region_of(from);
    let mut best: Option<(f32, Vec2, f32)> = None;
    for ring in 0..=PLACE_RINGS {
        // A nearer place can still be one ring further out.
        if best.is_some_and(|(distance, ..)| distance < (ring - 1) as f32 * REGION) {
            break;
        }
        for cell in ring_cells(ring) {
            if !pace.go_on() {
                return None;
            }
            let Some(site) = height.site_in_region(home + cell) else {
                continue;
            };
            if site.kind != kind {
                continue;
            }
            let r = site.radius();
            if kind == SiteKind::Town {
                let kind_of = || height.town_near(site.center).map(|t| t.kind);
                if town.is_some() && kind_of() != town {
                    continue;
                }
                // Where a road comes in, facing the town.
                for entrance in height.entrances(&site) {
                    let distance = from.distance(entrance.inner);
                    if best.is_none_or(|(nearest, ..)| distance < nearest) {
                        let yaw = entrance.out.x.atan2(entrance.out.y);
                        best = Some((distance, entrance.inner, yaw));
                    }
                }
                continue;
            }
            // On the road through it.
            let (local, direction) = (Vec2::new(-(r - 3.0), 0.0), Vec2::X);
            let turn = Quat::from_rotation_y(site.yaw);
            let at = site.center + (turn * Vec3::new(local.x, 0.0, local.y)).xz();
            let toward = (turn * Vec3::new(direction.x, 0.0, direction.y)).xz();
            let distance = from.distance(at);
            if best.is_none_or(|(nearest, ..)| distance < nearest) {
                best = Some((distance, at, (-toward.x).atan2(-toward.y)));
            }
        }
    }
    best.map(|(_, at, yaw)| (at, yaw))
}

/// Where to see `sight` in the nearest town that has it.
pub(super) fn town_sight(
    height: &TerrainHeight,
    from: Vec2,
    sight: Sight,
    pace: &Pace,
) -> Option<(Vec2, f32)> {
    let home = SiteMap::region_of(from);
    let mut best: Option<(f32, Vec2, Vec2)> = None;
    for ring in 0..=PLACE_RINGS {
        // A town reaches into the next region.
        if best.is_some_and(|(distance, ..)| distance < (ring - 2) as f32 * REGION) {
            break;
        }
        for cell in ring_cells(ring) {
            if !pace.go_on() {
                return None;
            }
            let town = (height.site_in_region(home + cell))
                .filter(|site| site.kind == SiteKind::Town)
                .and_then(|site| height.town_near(site.center));
            if let Some((at, look)) = town.and_then(|town| town.viewpoint(sight)) {
                let distance = from.distance(at);
                if best.is_none_or(|(nearest, ..)| distance < nearest) {
                    best = Some((distance, at, look));
                }
            }
        }
    }
    best.map(|(_, at, look)| (at, (-look.x).atan2(-look.y)))
}

/// Beside the nearest forecast station, facing it.
pub(super) fn station(height: &TerrainHeight, from: Vec2, pace: &Pace) -> Option<(Vec2, f32)> {
    let (_, site) = nearest_station(height, from, pace)?;
    // The open side, across from the hut.
    let out = (Quat::from_rotation_y(site.yaw) * Vec3::Z).xz();
    let at = site.center + out * (site.radius() - 1.0);
    Some((at, out.x.atan2(out.y)))
}

/// In the yard of the nearest railway station with a line, facing its
/// building. With `through`, one with a line on to both sides.
pub(super) fn rail_station(
    height: &TerrainHeight,
    from: Vec2,
    through: bool,
    pace: &Pace,
) -> Option<(Vec2, f32)> {
    let stop = (height.railways).nearest_stop(from, through, height, || pace.go_on())?;
    let at = stop.middle.xz() + stop.town * (RailStop::YARD.1 - 3.0);
    Some((at, stop.town.x.atan2(stop.town.y)))
}

/// In front of the nearest landmark of `kind`, facing it.
pub(super) fn landmark(
    height: &TerrainHeight,
    from: Vec2,
    kind: LandmarkKind,
    pace: &Pace,
) -> Option<(Vec2, f32)> {
    let home = (from / kind.cell()).floor().as_ivec2();
    let found = (0..=12).find_map(|ring| {
        ring_cells(ring)
            .take_while(|_| pace.go_on())
            .filter_map(|cell| height.landmarks.in_cell(height, kind, home + cell))
            .min_by(|a, b| from.distance(a.at).total_cmp(&from.distance(b.at)))
    })?;
    let front = Vec2::new(found.yaw.sin(), found.yaw.cos());
    let at = found.at + front * 25.0;
    Some((at, (-front.x).atan2(-front.y)))
}

/// At the foot of the road up to the nearest forecast station, facing up.
pub(super) fn climb(height: &TerrainHeight, from: Vec2, pace: &Pace) -> Option<(Vec2, f32)> {
    let (cell, _) = nearest_station(height, from, pace)?;
    let road = height.roads.climb(cell, height)?;
    // A little past the junction: the road starts at the station.
    let foot = road.points.len().checked_sub(8)?;
    let at = road.points[foot].position;
    let ahead = road.points[foot.checked_sub(2)?].position - at;
    Some((at, (-ahead.x).atan2(-ahead.y)))
}

/// The nearest forecast station and its summit cell.
fn nearest_station(height: &TerrainHeight, from: Vec2, pace: &Pace) -> Option<(IVec2, Site)> {
    let home = SummitMap::cell_of(from);
    (0..=STATION_RINGS).find_map(|ring| {
        ring_cells(ring)
            .take_while(|_| pace.go_on())
            .map(|cell| home + cell)
            .filter_map(|cell| Some((cell, height.station_in_cell(cell)?)))
            .min_by(|(_, a), (_, b)| from.distance(a.center).total_cmp(&from.distance(b.center)))
    })
}

/// A spot on the bank of the nearest river above the sea at least `least`
/// metres from its middle to its bank, facing downstream, searched over the
/// river tiles around `from`.
pub(super) fn river_bank(
    height: &TerrainHeight,
    from: Vec2,
    least: f32,
    pace: &Pace,
) -> Option<(Vec2, f32)> {
    let home = RiverMap::tile_of(from);
    let mut best: Option<(f32, Vec2, f32)> = None;
    for ring in 0..=RIVER_RINGS {
        if best.is_some_and(|(distance, ..)| distance < (ring - 1) as f32 * RIVER_TILE) {
            break;
        }
        for cell in ring_cells(ring) {
            if !pace.go_on() {
                return None;
            }
            for Reach(point, next) in height.reaches_in(home + cell) {
                if point.surface() < WATER_LEVEL + 2.0 || point.width < least {
                    continue;
                }
                let distance = from.distance(point.position);
                if best.is_none_or(|(nearest, ..)| distance < nearest) {
                    let bank = point.position + point.side * (point.width + 7.0);
                    let downstream = next.position - point.position;
                    best = Some((distance, bank, (-downstream.x).atan2(-downstream.y)));
                }
            }
        }
    }
    let (_, bank, yaw) = best?;
    Some((dry_spot(height, bank)?, yaw))
}

/// A spot on the shore of the nearest lake, facing over it.
pub(super) fn lake_shore(height: &TerrainHeight, from: Vec2, pace: &Pace) -> Option<(Vec2, f32)> {
    let home = RiverMap::tile_of(from);
    let lake = (0..=RIVER_RINGS)
        .take_while(|_| pace.go_on())
        .find_map(|ring| {
            ring_cells(ring)
                .flat_map(|cell| height.lakes_in(home + cell))
                .min_by(|a, b| {
                    (from.distance_squared(a.center)).total_cmp(&from.distance_squared(b.center))
                })
        })?;
    let back = (from - lake.center).normalize_or(Vec2::X);
    let shore = (0..200)
        .map(|i| lake.center + back * i as f32 * 5.0)
        .find(|at| lake.outside(*at) > 6.0)?;
    Some((dry_spot(height, shore)?, back.x.atan2(back.y)))
}

/// The nearest point whose ground is mostly mud.
pub(super) fn mud(height: &TerrainHeight, from: Vec2, pace: &Pace) -> Option<Vec2> {
    (0..=MUD_RINGS)
        .take_while(|_| pace.go_on())
        .find_map(|ring| {
            ring_cells(ring)
                .map(|cell| from + cell.as_vec2() * MUD_STEP)
                .filter(|at| height.ground_kinds(*at)[MUD] > MUDDY)
                .min_by(|a, b| {
                    from.distance_squared(*a)
                        .total_cmp(&from.distance_squared(*b))
                })
        })
}

/// The nearest point on a road (off its bridges and out of its tunnels), facing along it.
pub(super) fn road(height: &TerrainHeight, from: Vec2) -> Option<(Vec2, f32)> {
    let mut best: Option<(f32, Vec2, f32)> = None;
    for road in height.roads.roads_near(from, 3000.0, height) {
        for pair in road.points.windows(2) {
            if pair[0].bridge || pair[1].bridge || pair[0].tunnel > 0.0 {
                continue;
            }
            let distance = from.distance(pair[0].position);
            if best.is_none_or(|(nearest, ..)| distance < nearest) {
                let ahead = pair[1].position - pair[0].position;
                best = Some((distance, pair[0].position, (-ahead.x).atan2(-ahead.y)));
            }
        }
    }
    best.map(|(_, at, yaw)| (at, yaw))
}

/// The run-up to the nearest ramp truck: on the road 120 m short of it,
/// in the lane beside it, facing it.
pub(super) fn ramp(height: &TerrainHeight, from: Vec2) -> Option<(Vec2, f32)> {
    let ramp = height
        .roads
        .roads_near(from, 4000.0, height)
        .iter()
        .filter_map(|road| road.ramp())
        .min_by(|a, b| {
            from.distance(a.foot.xz())
                .total_cmp(&from.distance(b.foot.xz()))
        })?;
    let ahead = ramp.forward.xz().normalize();
    let right = Vec2::new(-ahead.y, ahead.x);
    let lane = ROAD_HALF_WIDTH / 2.0;
    let beside = ramp.foot.xz() - right * (ROAD_HALF_WIDTH + 1.5 - TRUCK_WIDTH / 2.0 - lane);
    Some((beside - ahead * 120.0, (-ahead.x).atan2(-ahead.y)))
}

/// On the road short of the nearest tunnel, facing it.
pub(super) fn tunnel(height: &TerrainHeight, from: Vec2) -> Option<(Vec2, f32)> {
    const RUN_UP: f32 = 60.0;
    let roads = height.roads.roads_near(from, 4000.0, height);
    let ends = roads.iter().flat_map(|road| {
        let points = &road.points;
        (1..points.len()).filter_map(move |i| {
            let (a, b) = (points[i - 1], points[i]);
            // Up to a tunnel the depth rises, whichever way the road is listed.
            let (short, ahead) = if a.tunnel < b.tunnel { (a, b) } else { (b, a) };
            (short.tunnel <= -RUN_UP && ahead.tunnel > -RUN_UP)
                .then_some((short.position, ahead.position))
        })
    });
    ends.min_by(|a, b| from.distance(a.0).total_cmp(&from.distance(b.0)))
        .map(|(at, ahead)| {
            let ahead = ahead - at;
            (at, (-ahead.x).atan2(-ahead.y))
        })
}

/// On the road short of the nearest rest site, facing it.
pub(super) fn rest(height: &TerrainHeight, from: Vec2) -> Option<(Vec2, f32)> {
    let roads = height.roads.roads_near(from, 4000.0, height);
    let rest = roads.iter().filter_map(|road| road.rest).min_by(|a, b| {
        from.distance(a.middle.xz())
            .total_cmp(&from.distance(b.middle.xz()))
    })?;
    let at = rest.middle.xz() - rest.along * 40.0;
    Some((at, (-rest.along.x).atan2(-rest.along.y)))
}

/// The nearest point to `near` that is dry, gently sloped, and off any
/// place's pad, spiralling out up to 400 m.
fn dry_spot(height: &TerrainHeight, near: Vec2) -> Option<Vec2> {
    (0..=50).find_map(|ring| {
        ring_cells(ring)
            .map(|cell| near + cell.as_vec2() * 8.0)
            .find(|at| {
                let ground = height.height(at.x, at.y);
                ground > WATER_LEVEL + 1.5
                    && !height.near_water(*at, 2.0)
                    && height.normal(at.x, at.y, 1.0).y > 0.9
                    && !height.on_site(*at, 4.0)
            })
    })
}

/// The cells of the square ring `ring` steps from the origin.
fn ring_cells(ring: i32) -> impl Iterator<Item = IVec2> {
    (-ring..=ring).flat_map(move |x| {
        (-ring..=ring)
            .filter(move |z| x.abs() == ring || z.abs() == ring)
            .map(move |z| IVec2::new(x, z))
    })
}

fn neighbours(cell: IVec2) -> impl Iterator<Item = IVec2> {
    [IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y]
        .into_iter()
        .map(move |step| cell + step)
}
