//! What is built where: the site, town, forecast station, and road
//! that reach a point.

use std::{collections::HashSet, sync::Arc};

use bevy::prelude::*;

use super::{Built, PAD_BLEND, TerrainHeight};
use crate::terrain::{
    Bridge, CHUNK_SIZE, Feature, Reach, RiverPoint, Site, SiteKind, SiteMap, SummitMap,
    roads::facing,
    sites::Entrance,
    towns::{Surroundings, Town, TownMap},
};

/// Open land between a town's rim and another site's pad, in metres:
/// room for a driveway from each.
const TOWN_CLEAR: f32 = 160.0;
/// Open land between a site's rim and the Spires, where their road comes
/// ashore.
const SPIRES_CLEAR: f32 = 150.0;

impl TerrainHeight {
    /// The site whose pad or blend reaches world `point`, if any.
    pub fn site_near(&self, point: Vec2) -> Option<Site> {
        self.site_beside(point, self.town_in_cell(TownMap::cell_of(point)).as_ref())
    }

    /// `site_near`, where `town` is known to be that of the point's cell.
    pub(in crate::terrain) fn site_beside(
        &self,
        point: Vec2,
        town: Option<&Arc<Town>>,
    ) -> Option<Site> {
        if let Some(town) = town.filter(|town| town.reaches(point)) {
            return Some(town.site);
        }
        self.sites
            .near(point, |x, z| self.raw(x, z), |p, m| self.near_water(p, m))
            .filter(|site| clear_of(site, town) && self.off_spires(site))
            .map(|site| self.turned(site))
    }

    /// `site` turned so that the roads to its neighbours run through it
    /// with as little of a turn as can be.
    fn turned(&self, mut site: Site) -> Site {
        let region = SiteMap::region_of(site.center);
        site.yaw = self
            .sites
            .turned
            .get_or_init(region, || facing(self, &site));
        site
    }

    /// The site in a region (`SiteMap::region_of`), if one stands there.
    /// A town is in the region of its centre.
    pub fn site_in_region(&self, region: IVec2) -> Option<Site> {
        self.standing(region).map(|site| match site.kind {
            SiteKind::Town => site,
            _ => self.turned(site),
        })
    }

    /// `site_in_region` before the site is turned to its roads, which looks
    /// at the sites around it.
    pub(in crate::terrain) fn standing(&self, region: IVec2) -> Option<Site> {
        let town = self.town_in_cell(TownMap::cell_of_region(region));
        if let Some(town) = &town
            && SiteMap::region_of(town.site.center) == region
        {
            return Some(town.site);
        }
        self.sites
            .in_region(region, |x, z| self.raw(x, z), |p, m| self.near_water(p, m))
            .filter(|site| clear_of(site, town.as_ref()) && self.off_spires(site))
    }

    /// The town in a cell (`TownMap::cell_of`), if one stands there.
    pub fn town_in_cell(&self, cell: IVec2) -> Option<Arc<Town>> {
        if !self.features.towns {
            return None;
        }
        let station_near = |point: Vec2, distance: f32| {
            let low = SummitMap::cell_of(point - distance);
            let high = SummitMap::cell_of(point + distance);
            (low.x..=high.x)
                .flat_map(|x| (low.y..=high.y).map(move |z| IVec2::new(x, z)))
                .filter_map(|cell| self.station_in_cell(cell))
                .any(|station| station.center.distance(point) < distance)
        };
        self.towns
            .in_cell(
                cell,
                &Surroundings {
                    broad: &|p| self.broad(p.x, p.y).height,
                    raw: &|p| self.raw(p.x, p.y),
                    near_water: &|p, margin| self.near_water(p, margin),
                    near_lake: &|p, margin| {
                        let water = self.water(p);
                        water.lake < margin || (water.marsh && water.outside < margin)
                    },
                    reaches: &|low, high| self.reaches_between(low, high),
                    station_near: &station_near,
                },
            )
            .filter(|town| self.off_spires(&town.site))
    }

    /// The river reaches in the square from `low` to `high`, each once.
    fn reaches_between(&self, low: Vec2, high: Vec2) -> Vec<(RiverPoint, RiverPoint)> {
        let (first, last) = (
            (low / CHUNK_SIZE).floor().as_ivec2(),
            (high / CHUNK_SIZE).floor().as_ivec2(),
        );
        let mut seen = HashSet::new();
        let mut reaches = Vec::new();
        for z in first.y..=last.y {
            for x in first.x..=last.x {
                for feature in self.water_features(IVec2::new(x, z)).iter() {
                    if let Feature::Reach(Reach(a, b)) = feature {
                        let key = |p: Vec2| (p.x.to_bits(), p.y.to_bits());
                        if seen.insert((key(a.position), key(b.position))) {
                            reaches.push((*a, *b));
                        }
                    }
                }
            }
        }
        reaches
    }

    /// The bridges a town carries its streets over its river on, whose
    /// middle is on the 64 m cell `cell`.
    pub fn town_bridges(&self, cell: IVec2) -> Vec<Bridge> {
        let low = cell.as_vec2() * CHUNK_SIZE;
        let middle = low + CHUNK_SIZE / 2.0;
        self.town_in_cell(TownMap::cell_of(middle))
            .map_or_else(Vec::new, |town| town.bridges_in(low, low + CHUNK_SIZE))
    }

    /// The town whose land or blend reaches `point`, if any.
    pub fn town_near(&self, point: Vec2) -> Option<Arc<Town>> {
        self.town_in_cell(TownMap::cell_of(point))
            .filter(|town| town.reaches(point))
    }

    /// The site or forecast station whose pad or blend reaches `point`.
    pub fn place_at(&self, point: Vec2) -> Option<Site> {
        let station = self.station_in_cell(SummitMap::cell_of(point));
        station
            .filter(|station| station.center.distance(point) < station.radius() + PAD_BLEND)
            .or_else(|| self.site_near(point))
    }

    /// Whether world `point` is on a site's pad, `margin` metres included,
    /// where buildings may stand. In a town that is its streets,
    /// squares, and houses, but not its gardens.
    pub fn on_site(&self, point: Vec2, margin: f32) -> bool {
        if let Some(town) = self.town_near(point) {
            return town.occupied(point, margin);
        }
        [
            self.site_near(point),
            self.station_in_cell(SummitMap::cell_of(point)),
        ]
        .into_iter()
        .flatten()
        .any(|site| point.distance(site.center) < site.radius() + margin)
    }

    /// The forecast station in a cell (`SummitMap::cell_of`), if a peak
    /// there has one.
    pub fn station_in_cell(&self, cell: IVec2) -> Option<Site> {
        if !self.features.summits {
            return None;
        }
        self.summits
            .in_cell(
                cell,
                |p| self.broad(p.x, p.y).height,
                |p| self.raw(p.x, p.y),
            )
            .filter(|station| self.off_spires(station))
    }

    /// Whether `site` stands clear of any Spires and the ends of their
    /// road, and of the Reefs.
    fn off_spires(&self, site: &Site) -> bool {
        let margin = site.radius() + SPIRES_CLEAR;
        self.biomes.crossing_near(site.center, margin).is_none()
            && self
                .biomes
                .reef_near(site.center, site.radius() + 40.0)
                .is_none()
    }

    /// Where roads may join `site`.
    pub(crate) fn entrances(&self, site: &Site) -> Vec<Entrance> {
        match site.kind {
            SiteKind::Town => self
                .town_near(site.center)
                .map_or_else(Vec::new, |town| town.entrances()),
            _ => site.entrances(),
        }
    }

    /// What is built at `point`.
    pub(super) fn built(&self, point: Vec2) -> Built {
        let town = self.town_in_cell(TownMap::cell_of(point));
        Built {
            road: self.road(point),
            rails: self.railways.bed(point, self),
            station: self.station_in_cell(SummitMap::cell_of(point)),
            site: self.site_beside(point, town.as_ref()),
            town: town.filter(|town| town.reaches(point)),
        }
    }
}

/// Whether a town nearby leaves room for `site`.
fn clear_of(site: &Site, town: Option<&Arc<Town>>) -> bool {
    town.is_none_or(|town| {
        let apart = town.site.center.distance(site.center);
        apart > town.site.radius() + site.radius() + TOWN_CLEAR
    })
}
