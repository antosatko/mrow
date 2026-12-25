//! Which subjects a photo shows. Things that stand somewhere are looked up
//! around the camera and count when they are in the frame, near enough, and
//! not behind land; what the land is comes from where lines of sight spread
//! over the picture meet it; weather is all around.

use std::sync::Arc;

use bevy::prelude::*;

use super::{Subject, shot::Shot};
use crate::{
    day::Day,
    terrain::{
        Biome, CHUNK_SIZE, LandmarkKind, REGION, SNOW_LINE, SiteKind, Spires, SummitMap,
        TerrainHeight, TownKind, WATER_LEVEL,
    },
    weather::Look,
};

/// Lines of sight over the picture, across and down.
const RAYS: UVec2 = UVec2::new(11, 7);
/// Where areas and weather sort among subjects by how much a picture is of
/// them: after any one thing, which is at most 1.5 from the middle.
const AREA: f32 = 2.0;
const WEATHER: f32 = 4.0;
/// Clouds that hide the sun and the moon, as `Look::cloud`.
const OVERCAST: f32 = 0.6;
/// How much night there is, as `Day::night`, once the light turns to evening.
const EVENING: f32 = 0.15;
/// The moon stands at least this high, as `Day::height`, and the sun lower
/// than this in the evening.
const MOON_HEIGHT: f32 = 0.34;
/// The share of the way one can see at which things still stand out: beyond
/// it they fade into the haze or the edge of the drawn land.
const PLAIN: f32 = 0.85;
/// How far off a forecast station can be photographed, in metres. This and
/// the other reaches keep a thing from counting when it is a speck.
const STATION_REACH: f32 = 130.0;

/// A subject that moves or comes and goes, where the world has it now, and
/// from how far it can be photographed.
pub(super) struct Mover {
    pub subject: Subject,
    pub at: Vec3,
    pub reach: f32,
}

/// All a photo is judged by.
pub(super) struct Scene {
    pub shot: Shot,
    /// How far the land shows, in metres.
    pub sight: f32,
    pub look: Look,
    pub day: Day,
    pub movers: Vec<Mover>,
}

/// The subjects in the picture, what it is most of first: things by how near
/// the middle they are, then land by its share, then weather.
pub(super) fn recognise(scene: &Scene, land: &TerrainHeight) -> Vec<Subject> {
    let mut view = View {
        scene,
        land,
        spires: land.biomes.crossing_near(scene.shot.eye.xz(), 100.0),
        found: Vec::new(),
    };
    for mover in &scene.movers {
        view.thing(mover.subject, &[mover.at], mover.reach);
    }
    view.landmarks();
    view.sites();
    view.ways();
    view.lighthouse();
    view.areas();
    view.sky();
    let mut found = view.found;
    found.sort_by(|a, b| a.1.total_cmp(&b.1));
    let mut subjects = Vec::new();
    for (subject, _) in found {
        if !subjects.contains(&subject) {
            subjects.push(subject);
        }
    }
    subjects
}

struct View<'a> {
    scene: &'a Scene,
    land: &'a TerrainHeight,
    /// The Spires around the camera.
    spires: Option<Arc<Spires>>,
    /// With where they sort.
    found: Vec<(Subject, f32)>,
}

impl View<'_> {
    /// How high the land stands, or the rock of the Spires on it.
    fn stands(&self, at: Vec2) -> f32 {
        let land = self.land.height(at.x, at.y);
        let rock = (self.spires.as_ref()).and_then(|spires| spires.rock_top(at));
        rock.map_or(land, |rock| rock.max(land))
    }

    /// Notes `subject` if any of these points of it can be seen.
    fn thing(&mut self, subject: Subject, points: &[Vec3], reach: f32) {
        let shot = &self.scene.shot;
        let off = (points.iter())
            .filter(|at| at.distance(shot.eye) < reach)
            .filter_map(|at| Some((shot.frames(*at)?, *at)))
            .filter(|(_, at)| shot.clear(|at| self.stands(at), *at))
            .map(|(off, _)| off)
            .min_by(f32::total_cmp);
        if let Some(off) = off {
            self.found.push((subject, off));
        }
    }

    /// The cells of a grid of this `side` within `reach` of the camera, and
    /// that reach where the land does not show so far.
    fn around(&self, reach: f32, side: f32) -> (impl Iterator<Item = IVec2> + use<>, f32) {
        let reach = reach.min(self.scene.sight * PLAIN);
        let eye = self.scene.shot.eye.xz();
        let first = ((eye - reach) / side).floor().as_ivec2();
        let last = ((eye + reach) / side).floor().as_ivec2();
        let cells =
            (first.x..=last.x).flat_map(move |x| (first.y..=last.y).map(move |z| IVec2::new(x, z)));
        (cells, reach)
    }

    fn landmarks(&mut self) {
        for kind in LandmarkKind::ALL {
            let (subject, tall, reach) = match kind {
                LandmarkKind::Lodge => (Subject::Lodge, 5.0, 70.0),
                LandmarkKind::RadioMast => (Subject::RadioMast, 26.0, 350.0),
                LandmarkKind::HuntingStand => (Subject::HuntingStand, 4.0, 60.0),
                LandmarkKind::Lookout => (Subject::Lookout, 12.0, 150.0),
            };
            let (cells, reach) = self.around(reach, kind.cell());
            for cell in cells {
                if let Some(found) = self.land.landmarks.in_cell(self.land, kind, cell) {
                    self.thing(subject, &upright(found.at, found.ground, tall), reach);
                }
            }
        }
    }

    fn sites(&mut self) {
        let (cells, reach) = self.around(110.0, REGION);
        for cell in cells {
            let Some(site) = self.land.site_in_region(cell) else {
                continue;
            };
            let subject = match site.kind {
                SiteKind::Farm => Subject::Farm,
                SiteKind::GasStation => Subject::GasStation,
                SiteKind::Warehouse => Subject::Warehouse,
                // Towns are found by their streets (`areas`).
                SiteKind::Town | SiteKind::Station => continue,
            };
            self.thing(subject, &upright(site.center, site.ground, 7.0), reach);
        }
        let reach = STATION_REACH.min(self.scene.sight * PLAIN);
        let eye = self.scene.shot.eye.xz();
        let corners = [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)]
            .map(|corner| SummitMap::cell_of(eye + Vec2::from(corner) * reach));
        for (i, cell) in corners.into_iter().enumerate() {
            if corners[..i].contains(&cell) {
                continue;
            }
            if let Some(site) = self.land.station_in_cell(cell) {
                let points = upright(site.center, site.ground, 6.0);
                self.thing(Subject::ForecastStation, &points, reach);
            }
        }
    }

    fn ways(&mut self) {
        let land = self.land;
        let (cells, reach) = self.around(140.0, CHUNK_SIZE);
        for cell in cells {
            for ramp in land.roads.ramps(cell, land).iter() {
                let middle = ramp.foot + ramp.forward * 10.0;
                self.thing(
                    Subject::RampTruck,
                    &[middle + Vec3::Y * 2.0],
                    reach.min(80.0),
                );
            }
            for rest in land.roads.rests(cell, land).iter() {
                let at = rest.world(0.0, 9.0).extend(rest.middle.y + 1.0).xzy();
                self.thing(Subject::RestSite, &[at], reach.min(80.0));
            }
            for crossing in land.railways.crossings(cell, land) {
                let ground = land.height(crossing.at.x, crossing.at.y);
                let at = crossing.at.extend(ground + 1.0).xzy();
                self.thing(Subject::LevelCrossing, &[at], reach.min(70.0));
            }
            let Some(rails) = land.railways.on(cell, land) else {
                continue;
            };
            for stop in &rails.stops {
                let at = stop.middle + (stop.town * 12.0).extend(4.0).xzy();
                self.thing(Subject::RailStation, &[at], reach);
            }
        }
    }

    fn lighthouse(&mut self) {
        let eye = self.scene.shot.eye.xz();
        let Some(reef) = self.land.biomes.reef_near(eye, 200.0) else {
            return;
        };
        let (foot, _) = reef.lighthouse();
        let points = upright(foot.xz(), foot.y, 18.0);
        self.thing(Subject::Lighthouse, &points, self.scene.sight.min(400.0));
    }

    /// Land, water and towns, by how much of the picture they fill.
    fn areas(&mut self) {
        // Shares of the picture each needs.
        const LAND: f32 = 0.3;
        const COAST: f32 = 0.2;
        const TOWN: f32 = 0.2;
        const WATER: f32 = 0.05;
        const HIGH: f32 = 0.12;
        let shot = &self.scene.shot;
        let surface = |at: Vec2| self.stands(at).max(self.land.water_surface(at));
        let mut shares = [0u32; Subject::ALL.len()];
        for x in 0..RAYS.x {
            for y in 0..RAYS.y {
                let spot = (UVec2::new(x, y).as_vec2() + 0.5) / RAYS.as_vec2() * 2.0 - 1.0;
                let Some(at) = shot.meets(surface, shot.way(spot), self.scene.sight) else {
                    continue;
                };
                for subject in self.ground(at).into_iter().flatten() {
                    shares[subject as usize] += 1;
                }
            }
        }
        for subject in Subject::ALL {
            let share = shares[subject as usize] as f32 / (RAYS.x * RAYS.y) as f32;
            let needed = match subject {
                Subject::Spires | Subject::Reefs => COAST,
                Subject::RiverCity | Subject::MarketTown => TOWN,
                Subject::River | Subject::Lake => WATER,
                Subject::Peaks => HIGH,
                _ => LAND,
            };
            if share >= needed {
                self.found.push((subject, AREA + 1.0 - share));
            }
        }
    }

    /// What the ground is where a line of sight meets it.
    fn ground(&self, at: Vec3) -> [Option<Subject>; 2] {
        let point = at.xz();
        if let Some(town) = (self.land.town_near(point)).filter(|town| town.occupied(point, 6.0)) {
            let subject = match town.kind {
                TownKind::RiverCity => Subject::RiverCity,
                TownKind::MarketTown => Subject::MarketTown,
            };
            return [Some(subject), None];
        }
        let water = self.land.water(point);
        let wet = water
            .water_surface()
            .is_some_and(|level| level > WATER_LEVEL);
        let water = (wet && !water.marsh).then_some(if water.lake < 0.0 {
            Subject::Lake
        } else {
            Subject::River
        });
        let weights = self.land.biome_weights(point);
        let biome = (Biome::ALL.into_iter().zip(weights))
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(biome, _)| biome);
        let sea = at.y < WATER_LEVEL + 0.5;
        let land = match biome {
            // These two reach out over the sea.
            Some(Biome::Spires) => Some(Subject::Spires),
            Some(Biome::Reefs) => Some(Subject::Reefs),
            _ if sea || wet => None,
            _ if at.y > SNOW_LINE => Some(Subject::Peaks),
            Some(Biome::Forest) => Some(Subject::Forest),
            Some(Biome::Rocky) => Some(Subject::Scrubland),
            Some(Biome::Farmland) => Some(Subject::Farmland),
            Some(Biome::Swamp) => Some(Subject::Swamp),
            Some(Biome::Meadow) | None => None,
        };
        [land, water]
    }

    fn sky(&mut self) {
        let Scene {
            shot, look, day, ..
        } = self.scene;
        // Nothing falls or shines in a tunnel.
        let bore = self.land.bore(shot.eye.xz());
        if bore.is_some_and(|bore| bore.holds(shot.eye.y)) {
            return;
        }
        // Rain turns to snow about here (`environment/rain.rs`).
        let snowing = shot.eye.y > SNOW_LINE - 10.0;
        let weather = [
            (Subject::Fog, look.haze > 0.7),
            (Subject::Storm, look.storm > 0.6),
            (Subject::Snow, look.rain > 0.35 && snowing),
            (
                Subject::Rain,
                look.rain > 0.35 && look.storm < 0.4 && !snowing,
            ),
        ];
        for (subject, _) in weather.into_iter().filter(|(_, seen)| *seen) {
            self.found.push((subject, WEATHER));
        }

        if day.night < EVENING {
            return;
        }
        let light = if day.height > MOON_HEIGHT {
            Subject::Moon
        } else {
            Subject::LowSun
        };
        let turned = Quat::from_euler(EulerRot::YXZ, day.bearing, -day.height, 0.0);
        let way = turned * Vec3::Z;
        if look.cloud < OVERCAST
            && look.haze < 0.5
            && let Some(off) = shot.frames(shot.eye + way * 10_000.0)
            && shot
                .meets(|at| self.stands(at), way, self.scene.sight)
                .is_none()
        {
            self.found.push((light, off));
        }
    }
}

/// Points up something `tall` metres high.
fn upright(at: Vec2, ground: f32, tall: f32) -> [Vec3; 2] {
    [0.4, 0.9].map(|share| at.extend(ground + tall * share).xzy())
}
