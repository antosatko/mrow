//! Where fixtures stand: electricity poles along roads (`roads/roadside.rs`
//! lays the lines), now and then with a utility box at the foot; signs at
//! level crossings; lamps, fences and name boards on station platforms; machines
//! and clutter around each farm's yard; concrete barriers and a bin at rest
//! sites; what towns say stands in them; and the lighthouse's buildings on
//! the Reefs.

use std::f32::consts::PI;

use bevy::prelude::*;

use super::Fixture;
use crate::terrain::{
    CHUNK_SIZE, ChunkCoord, PLATFORM, PLATFORM_TOP, PropKind, PropPlacement, Site, SiteKind,
    TerrainHeight, TownMap,
};

/// One pole in this many has a utility box at its foot.
const BOXED: u64 = 6;
/// How far a crossing's signs stand from the middle of the line, and from
/// that of the road.
const SIGN_BEFORE: f32 = 6.6;
const SIGN_BESIDE: f32 = 5.4;
/// The posts there: how far before the rails and on which side, and how far
/// from the middle of the road.
const POSTS: [(f32, f32); 4] = [(5.0, -1.0), (5.0, 1.0), (8.4, -1.0), (8.4, 1.0)];
const POST_BESIDE: f32 = 4.6;

/// A farm's kit in its own frame, where the road runs along X and the
/// buildings stand at negative Z (`places/layout.rs`): where it stands, how
/// it is turned, and which variant it is.
const FARM_KIT: [(Fixture, f32, f32, f32, u32); 19] = [
    (Fixture::Tractor, -4.0, -12.5, 0.0, 0),
    (Fixture::Jerrycan, -1.6, -11.2, 0.4, 0),
    (Fixture::HayWagon, 5.5, -12.0, PI, 0),
    (Fixture::Trailer, -24.0, -11.0, 0.15, 0),
    (Fixture::Silo, 27.5, -22.5, 0.0, 0),
    (Fixture::Windmill, -34.0, -27.0, 0.6, 0),
    (Fixture::FarmStand, -31.0, -8.8, 0.0, 0),
    (Fixture::Barrel, 18.0, -11.0, 0.0, 0),
    (Fixture::Barrel, 18.7, -10.0, 1.3, 0),
    (Fixture::Barrel, 17.3, -9.9, 2.4, 0),
    (Fixture::Crate, -8.5, -16.8, 0.1, 0),
    (Fixture::Crate, -7.4, -17.6, 1.2, 1),
    (Fixture::Sacks, -12.5, -18.8, 0.0, 0),
    (Fixture::GasBottle, -18.6, -22.0, 0.0, 0),
    (Fixture::GasBottle, -18.6, -22.5, 1.0, 0),
    (Fixture::Generator, 24.5, -12.0, 0.5, 0),
    (Fixture::Tyre, 15.4, -17.7, 0.0, 0),
    (Fixture::Tyre, 16.2, -17.7, 0.1, 0),
    (Fixture::Barrel, 8.6, -17.0, 0.0, 0),
];

/// What stands on one chunk.
struct Lot<'a> {
    height: &'a TerrainHeight,
    coord: ChunkCoord,
    props: Vec<PropPlacement>,
}

impl Lot<'_> {
    /// Stands `fixture` at `at` with its local X turned `yaw` from the
    /// world's, if that is on this chunk.
    fn stand(&mut self, fixture: Fixture, at: Vec2, yaw: f32, variant: u32) {
        self.stand_on(self.height.height(at.x, at.y), fixture, at, yaw, variant);
    }

    /// The same on something at height `y`.
    fn stand_on(&mut self, y: f32, fixture: Fixture, at: Vec2, yaw: f32, variant: u32) {
        let half = Vec2::splat(CHUNK_SIZE / 2.0);
        let (low, high) = (self.coord.center() - half, self.coord.center() + half);
        if !(at.cmpge(low).all() && at.cmplt(high).all()) {
            return;
        }
        let local = at - self.coord.center();
        self.props.push(PropPlacement {
            kind: PropKind::Fixture(fixture),
            position: Vec3::new(local.x, y, local.y),
            yaw,
            pitch: 0.0,
            scale: 1.0,
            variant,
        });
    }

    fn poles(&mut self) {
        let height = self.height;
        for pole in height.roads.roadside(self.coord.0, height).poles.iter() {
            self.stand(
                Fixture::Pole,
                pole.at,
                yaw_of(pole.across),
                (pole.key >> 8) as u32,
            );
            if pole.key % BOXED == 0 {
                let along = pole.across.perp();
                let at = pole.at + along * 1.2 - pole.across * 0.3;
                self.stand(
                    Fixture::UtilityBox,
                    at,
                    yaw_of(along),
                    (pole.key >> 16) as u32,
                );
            }
        }
    }

    /// A sign on the right of the road each way, before the rails, and
    /// striped posts on both sides.
    fn crossings(&mut self) {
        let height = self.height;
        for crossing in height.railways.crossings(self.coord.0, height) {
            // Farther along the road where it crosses at a slant.
            let slant = crossing.road.perp_dot(crossing.rails).abs().max(0.35);
            let beside = SIGN_BESIDE * crossing.road.dot(crossing.rails).abs();
            let before = ((SIGN_BEFORE + beside) / slant).min(26.0);
            let edge = POST_BESIDE * crossing.road.dot(crossing.rails).abs();
            for ahead in [crossing.road, -crossing.road] {
                for (before, side) in POSTS {
                    let before = (before + edge) / slant;
                    let at = crossing.at - ahead * before + ahead.perp() * side * POST_BESIDE;
                    if !height.railways.near(at, 4.5, height) {
                        self.stand(Fixture::CrossingPost, at, yaw_of(ahead.perp()), 0);
                    }
                }
                let right = ahead.perp();
                let at = crossing.at - ahead * before + right * SIGN_BESIDE;
                if (at - crossing.at).perp_dot(crossing.rails).abs() > SIGN_BEFORE - 1.0 {
                    self.stand(Fixture::CrossingSign, at, yaw_of(right), 0);
                }
            }
        }
    }

    /// The streets, gardens and parks of towns.
    fn towns(&mut self) {
        let half = Vec2::splat(CHUNK_SIZE / 2.0);
        let middle = self.coord.center();
        let Some(town) = self.height.town_in_cell(TownMap::cell_of(middle)) else {
            return;
        };
        for thing in town.things_in(middle - half, middle + half) {
            self.stand(thing.fixture, thing.at, yaw_of(thing.along), thing.variant);
        }
    }

    /// What a car can knock over on the platforms of a railway station; the
    /// rest of it is in `places/layout/rail_station.rs`.
    fn stations(&mut self) {
        let height = self.height;
        let Some(rails) = height.railways.on(self.coord.0, height) else {
            return;
        };
        for stop in &rails.stops {
            // The far edge of the platform on the town's side, where the
            // building leaves a gap in the fence, and of the other one.
            for (side, back, gap) in [(1.0, 8.85, 14.0), (-1.0, 7.85, 0.0)] {
                let away = stop.town * side;
                let mut put = |fixture, x: f32, inset: f32| {
                    let at = stop.middle.xz() + stop.along * x + away * (back - inset);
                    let y = stop.middle.y + PLATFORM_TOP;
                    // The front of each, its local Z, faces the track.
                    self.stand_on(y, fixture, at, yaw_of(away.perp()), 0);
                };
                for i in 0..(PLATFORM * 2.0 / 4.0) as i32 {
                    let x = i as f32 * 4.0 + 2.0 - PLATFORM;
                    if x.abs() > gap {
                        put(Fixture::StationFence, x, 0.1);
                    }
                }
                for i in -3..=3i8 {
                    let x = f32::from(i) * 20.0;
                    // On the town's side the canopy is in the middle.
                    if gap == 0.0 || x.abs() > 20.0 {
                        put(Fixture::StationLamp, x, 0.9);
                    }
                }
                for x in [-50.0, 50.0] {
                    put(Fixture::StationBoard, x, 0.5);
                }
            }
        }
    }

    fn farm(&mut self, site: &Site) {
        let turn = Quat::from_rotation_y(site.yaw);
        for (fixture, x, z, yaw, variant) in FARM_KIT {
            let at = site.center + (turn * Vec3::new(x, 0.0, z)).xz();
            self.stand(fixture, at, site.yaw + yaw, variant);
        }
    }

    /// Barriers between the lay-by's parking and its tables, and a bin.
    fn rests(&mut self) {
        let height = self.height;
        for rest in height.roads.rests(self.coord.0, height).iter() {
            let yaw = rest.yaw();
            for (index, x) in [-15.2, -13.6, 13.6, 15.2].into_iter().enumerate() {
                self.stand(Fixture::Barrier, rest.world(x, 12.4), yaw, index as u32 / 2);
            }
            self.stand(Fixture::Barrel, rest.world(-4.0, 13.4), yaw, 0);
        }
    }
}

impl Lot<'_> {
    /// What stands round the lighthouse of the Reefs, if they reach here.
    fn reefs(&mut self) {
        let Some(reef) = self
            .height
            .biomes
            .reef_near(self.coord.center(), CHUNK_SIZE)
        else {
            return;
        };
        for stand in reef.stands() {
            let at = reef.to_world(stand.at);
            let yaw = reef.yaw_of(stand.way);
            self.stand(stand.fixture, at, yaw, stand.variant);
        }
    }
}

/// The yaw that turns a prop's local X axis to `axis`.
fn yaw_of(axis: Vec2) -> f32 {
    (-axis.y).atan2(axis.x)
}

/// Every fixture on the chunk at `coord`.
pub(in crate::terrain) fn placed(height: &TerrainHeight, coord: ChunkCoord) -> Vec<PropPlacement> {
    let mut lot = Lot {
        height,
        coord,
        props: Vec::new(),
    };
    lot.poles();
    lot.crossings();
    lot.stations();
    if let Some(site) = height.site_near(coord.center())
        && site.kind == SiteKind::Farm
    {
        lot.farm(&site);
    }
    lot.rests();
    lot.towns();
    lot.reefs();
    lot.props
}
