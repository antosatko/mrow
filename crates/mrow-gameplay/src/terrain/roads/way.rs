//! Finding the way along the roads to the nearest wanted place: a shortest
//! path search from site to site, which routes roads as it reaches them. The
//! climbs to forecast stations branch off along the way: they are looked for
//! on every road travelled, and a car on one is first led down it.

use super::*;
use crate::terrain::{SiteKind, SiteMap};
use std::collections::BTreeMap;

/// How far from the start a road may be to set out on, in metres.
const START_REACH: f32 = 1500.0;
/// Roads this much farther than the nearest one still count as under the
/// car: roads that leave a place together share their first stretch.
const SAME_ROAD: f32 = 6.0;
/// Places looked at before giving up.
const MAX_PLACES: usize = 60;
/// Two roads run together where their points are this close, in metres.
pub(super) const TOGETHER: f32 = 1.5;
/// Spacing of points laid across a place, as along a road.
pub(super) const STEP: f32 = 4.0;

/// The best way found to a place so far.
struct Reached {
    site: Placed,
    length: f32,
    points: Vec<Vec3>,
    /// Up a climb: there is no going on from here.
    top: bool,
}

impl Reached {
    fn new(site: Placed, points: Vec<Vec3>, top: bool) -> Self {
        Self {
            site,
            length: length(&points),
            points,
            top,
        }
    }
}

impl RoadMap {
    /// The way along the roads from near `from` to the nearest site that is
    /// `wanted` (given its region), as points on the road surface. It starts
    /// at the road point nearest `from`. Slow where roads are not routed yet.
    /// A station's region is its summit cell; with `stations`, only those are
    /// wanted.
    pub fn way(
        &self,
        from: Vec2,
        stations: bool,
        wanted: impl Fn(IVec2, &Site) -> bool,
        height: &TerrainHeight,
    ) -> Option<Vec<Vec3>> {
        let way = self.by_places(from, stations, false, wanted, height)?;
        Some(self.straightened(way, height))
    }

    /// The same to a place that may be a town, but never through one.
    pub fn way_around_towns(
        &self,
        from: Vec2,
        wanted: impl Fn(IVec2, &Site) -> bool,
        height: &TerrainHeight,
    ) -> Option<Vec<Vec3>> {
        if height.town_near(from).is_some() {
            return None;
        }
        let way = self.by_places(from, false, true, wanted, height)?;
        Some(self.straightened(way, height))
    }

    /// `way`, by other roads wherever one parts from it and comes back to it
    /// sooner: roads between other places may run beside its own.
    fn straightened(&self, mut way: Vec<Vec3>, height: &TerrainHeight) -> Vec<Vec3> {
        /// How often roads are asked for along the way, in points.
        const EVERY: usize = 60;
        let mut roads: Vec<Arc<Road>> = Vec::new();
        for point in way.iter().step_by(EVERY) {
            for road in self.roads_near(point.xz(), EVERY as f32 * STEP, height) {
                if !roads.iter().any(|known| Arc::ptr_eq(known, &road)) {
                    roads.push(road);
                }
            }
        }
        for road in roads {
            way = cut(way, &driven(&road));
        }
        way
    }

    /// The way from place to place, each by its own road.
    fn by_places(
        &self,
        from: Vec2,
        stations: bool,
        past_towns: bool,
        wanted: impl Fn(IVec2, &Site) -> bool,
        height: &TerrainHeight,
    ) -> Option<Vec<Vec3>> {
        let mut open: Vec<Reached> = Vec::new();
        let mut starts = self.starts(from, height);
        let mut lead = Vec::new();
        let mut set_out = from;
        if let Some((station, down)) = self.climb_under(from, &starts, height) {
            let (nearest, _) = nearest_point(&down, from)?;
            if stations && wanted(station.0, &station.1) {
                let mut up = down[..=nearest].to_vec();
                up.reverse();
                open.push(Reached::new(station, up, true));
            }
            lead = down[nearest..].to_vec();
            set_out = lead.last()?.xz();
            starts = self.starts(set_out, height);
        }
        let town = height.town_near(from).filter(|_| lead.is_empty());
        if let Some(town) = &town
            && !stations
            && wanted(SiteMap::region_of(town.site.center), &town.site)
        {
            return Some(town.way(from, town.site.shop)).filter(|way| !way.is_empty());
        }
        for (road, a, b) in starts {
            let (nearest, _) = nearest_point(&road, set_out)?;
            // Out of a town along its streets.
            if let Some(town) = &town
                && road[nearest].xz().distance(town.site.center) < town.site.radius()
            {
                lead = town.way(from, road[nearest].xz());
            }
            let mut back = road[..=nearest].to_vec();
            back.reverse();
            for (site, points) in [(a, back), (b, road[nearest..].to_vec())] {
                let points = [&lead[..], &points].concat();
                if stations {
                    open.extend(self.climbs_along(&points, &wanted, height));
                }
                open.push(Reached::new(site, points, false));
            }
        }
        let mut done: BTreeMap<(i32, i32), ()> = BTreeMap::new();
        while done.len() < MAX_PLACES {
            let next =
                (0..open.len()).min_by(|a, b| open[*a].length.total_cmp(&open[*b].length))?;
            let here = open.swap_remove(next);
            if here.top {
                return Some(here.points);
            }
            let barred = past_towns && here.site.1.kind == SiteKind::Town;
            if !stations && wanted(here.site.0, &here.site.1) {
                let mut points = here.points;
                if here.site.1.kind == SiteKind::Town
                    && let Some(end) = points.last().map(|end| end.xz())
                    && let Some(town) = height.town_near(end)
                {
                    // Not there yet: another road may still be shorter with
                    // the streets that follow it.
                    points.extend(town.way(end, here.site.1.shop));
                    open.push(Reached::new(here.site, points, true));
                    continue;
                }
                return Some(points);
            }
            if done.insert(here.site.0.into(), ()).is_some() || barred {
                continue;
            }
            for other in sites_within(height, here.site.1.center, MAX_LENGTH) {
                if done.contains_key(&other.0.into()) || other.0 == here.site.0 {
                    continue;
                }
                let Some(road) = self.road(&here.site, &other, height) else {
                    continue;
                };
                let mut onward = driven(&road);
                if ordered(&here.site, &other).0.0 != here.site.0 {
                    onward.reverse();
                }
                let points = join(&here.points, &onward, &here.site.1, height);
                if stations {
                    open.extend(self.climbs_along(&points, &wanted, height));
                }
                open.push(Reached::new(other, points, false));
            }
            // And on by the links and sea roads that start or end here.
            let center = here.site.1.center;
            for (from, to, mut onward) in self.joins_near(center, height) {
                let other = if from.0 == here.site.0 {
                    to
                } else if to.0 == here.site.0 {
                    onward.reverse();
                    from
                } else {
                    continue;
                };
                if done.contains_key(&other.0.into()) {
                    continue;
                }
                let points = join(&here.points, &onward, &here.site.1, height);
                if stations {
                    open.extend(self.climbs_along(&points, &wanted, height));
                }
                open.push(Reached::new(other, points, false));
            }
        }
        None
    }

    /// The links and sea roads around `at`: the places each leads between, and
    /// the way.
    fn joins_near(&self, at: Vec2, height: &TerrainHeight) -> Vec<(Placed, Placed, Vec<Vec3>)> {
        let mut joins = Vec::new();
        for (home, links) in links::links_near(self, at, at, height) {
            joins.extend(links.iter().map(|link| (home, link.to, surface(&link.way))));
        }
        for ([from, to], way) in self.sea_joins(at, height) {
            joins.push((from, to, surface(&way)));
        }
        joins
    }

    /// The climbs to wanted stations that branch off `points`, each with the
    /// way along them to its top.
    fn climbs_along(
        &self,
        points: &[Vec3],
        wanted: &impl Fn(IVec2, &Site) -> bool,
        height: &TerrainHeight,
    ) -> Vec<Reached> {
        let (low, high) = points.iter().fold(
            (Vec2::INFINITY, Vec2::NEG_INFINITY),
            |(low, high), point| (low.min(point.xz()), high.max(point.xz())),
        );
        climb::stations_near(low, high, height)
            .filter(|(cell, station)| wanted(*cell, station))
            .filter_map(|placed| {
                let mut up = driven(&*self.climb(placed.0, height)?);
                up.reverse();
                let (off, gap) = nearest_point(points, up[0].xz())?;
                let way = [&points[..off], &up].concat();
                (gap < TOGETHER).then(|| Reached::new(placed, way, true))
            })
            .collect()
    }

    /// The climb nearest `from`, from its station down, if it is nearer than
    /// every road in `starts`.
    fn climb_under(
        &self,
        from: Vec2,
        starts: &[(Vec<Vec3>, Placed, Placed)],
        height: &TerrainHeight,
    ) -> Option<(Placed, Vec<Vec3>)> {
        let road = starts
            .iter()
            .filter_map(|(points, ..)| nearest_point(points, from))
            .map(|(_, distance)| distance)
            .fold(f32::INFINITY, f32::min);
        climb::stations_near(from, from, height)
            .filter_map(|placed| {
                let down = driven(&*self.climb(placed.0, height)?);
                let (_, distance) = nearest_point(&down, from)?;
                Some((distance, placed, down))
            })
            .filter(|(distance, ..)| *distance < road)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, placed, down)| (placed, down))
    }

    /// The roads that pass nearest `from`, each with the sites at its first
    /// and last point.
    fn starts(&self, from: Vec2, height: &TerrainHeight) -> Vec<(Vec<Vec3>, Placed, Placed)> {
        let sites = sites_within(height, from, START_REACH);
        let mut roads = Vec::new();
        for (index, a) in sites.iter().enumerate() {
            for b in &sites[index + 1..] {
                let Some(road) = self.road(a, b, height) else {
                    continue;
                };
                let (a, b) = ordered(a, b);
                let points = driven(&road);
                if let Some((_, distance)) = nearest_point(&points, from) {
                    roads.push((distance, (points, *a, *b)));
                }
            }
        }
        for (start, end, points) in self.joins_near(from, height) {
            if let Some((_, distance)) = nearest_point(&points, from) {
                roads.push((distance, (points, start, end)));
            }
        }
        let nearest = roads.iter().map(|(d, _)| *d).fold(f32::INFINITY, f32::min);
        roads.retain(|(distance, _)| *distance < nearest + SAME_ROAD);
        roads.into_iter().map(|(_, road)| road).collect()
    }
}

/// The way along `road`. A bridge's deck is laid straight from end to end
/// whatever the road does between them, so the way over it is too.
pub(super) fn driven(road: &Road) -> Vec<Vec3> {
    let mut way = surface(&road.points);
    let deck = |index: &usize| road.points[*index].bridge && !road.viaducts.contains(index);
    let mut index = 0;
    while index < way.len() {
        let long = (index..way.len()).take_while(deck).count();
        if long > 0 {
            // As in `Road::bridges`, it reaches a point further each way.
            let first = index.saturating_sub(1);
            let last = (index + long).min(way.len() - 1);
            let (from, to) = (way[first], way[last]);
            for between in first..=last {
                let share = (between - first) as f32 / (last - first).max(1) as f32;
                way[between] = from.lerp(to, share);
            }
        }
        index += long + 1;
    }
    way
}

fn surface(points: &[RoadPoint]) -> Vec<Vec3> {
    points
        .iter()
        .map(|point| point.position.extend(point.height).xzy())
        .collect()
}

fn length(points: &[Vec3]) -> f32 {
    points
        .windows(2)
        .map(|pair| pair[0].distance(pair[1]))
        .sum()
}

/// The index of the point nearest `from`, and its distance.
/// `way` along `road` instead wherever it leaves it and meets it again by a
/// longer way.
fn cut(way: Vec<Vec3>, road: &[Vec3]) -> Vec<Vec3> {
    /// How near (m) both are where one can turn from one into the other, and
    /// what it must save.
    const MEET: f32 = 3.0;
    const SAVES: f32 = 6.0;
    let meets = |point: &Vec3| {
        let (index, _) = nearest_point(road, point.xz())?;
        (road[index].distance(*point) < MEET).then_some(index)
    };
    let mut out: Vec<Vec3> = Vec::with_capacity(way.len());
    // Where the way was last on the road: its own index, that on the road.
    let mut left: Option<(usize, usize)> = None;
    for (index, point) in way.iter().enumerate() {
        if let Some(on) = meets(point) {
            if let Some((from, off)) = left
                && index > from + 1
            {
                let mut across = road[off.min(on)..=off.max(on)].to_vec();
                if on < off {
                    across.reverse();
                }
                if length(&across) + SAVES < length(&way[from..=index]) {
                    out.truncate(out.len() - (index - from - 1));
                    out.extend(across);
                }
            }
            left = Some((index, on));
        }
        out.push(*point);
    }
    out
}

fn nearest_point(points: &[Vec3], from: Vec2) -> Option<(usize, f32)> {
    points
        .iter()
        .map(|point| point.xz().distance(from))
        .enumerate()
        .min_by(|(_, a), (_, b)| a.total_cmp(b))
}

/// `before`, which ends at `site`, going on along `onward`, which starts
/// there. Where both share a stretch of road the way turns off at the fork
/// instead of driving into the place and back out.
pub(super) fn join(
    before: &[Vec3],
    onward: &[Vec3],
    site: &Site,
    height: &TerrainHeight,
) -> Vec<Vec3> {
    let fork = (0..onward.len()).rev().find_map(|on| {
        before
            .iter()
            .position(|point| point.xz().distance(onward[on].xz()) < TOGETHER)
            .map(|off| (off, on))
    });
    if let Some((off, on)) = fork {
        return [&before[..off], &onward[on..]].concat();
    }
    let mut points = before.to_vec();
    if let (Some(&end), Some(&start)) = (before.last(), onward.first()) {
        if site.kind != SiteKind::Town {
            // Down the village street, or across the forecourt or yard.
            let steps = (end.distance(start) / STEP) as usize;
            points.extend((1..steps).map(|i| end.lerp(start, i as f32 / steps as f32)));
        } else if let Some(town) = height.town_near(end.xz()) {
            points.extend(town.way(end.xz(), start.xz()));
        }
    }
    points.extend_from_slice(onward);
    points
}
