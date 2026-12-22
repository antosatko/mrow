//! Where fixtures stand: electricity poles along roads (`roads/roadside.rs`
//! lays the lines), now and then with a utility box at the foot; signs at
//! level crossings; machines
//! and clutter around each farm's yard; and concrete barriers and a bin at
//! rest sites.

use std::f32::consts::PI;

use bevy::prelude::*;

use super::Fixture;
use crate::terrain::{
    CHUNK_SIZE, ChunkCoord, PropKind, PropPlacement, Site, SiteKind, TerrainHeight,
};

/// One pole in this many has a utility box at its foot.
const BOXED: u64 = 6;
/// How far a crossing's signs stand from the middle of the line, and from
/// that of the road.
const SIGN_BEFORE: f32 = 6.6;
const SIGN_BESIDE: f32 = 5.4;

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
        let half = Vec2::splat(CHUNK_SIZE / 2.0);
        let (low, high) = (self.coord.center() - half, self.coord.center() + half);
        if !(at.cmpge(low).all() && at.cmplt(high).all()) {
            return;
        }
        let local = at - self.coord.center();
        self.props.push(PropPlacement {
            kind: PropKind::Fixture(fixture),
            position: Vec3::new(local.x, self.height.height(at.x, at.y), local.y),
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

    /// A sign on the right of the road each way, before the rails.
    fn crossings(&mut self) {
        let height = self.height;
        for crossing in height.railways.crossings(self.coord.0, height) {
            // Farther along the road where it crosses at a slant.
            let slant = crossing.road.perp_dot(crossing.rails).abs().max(0.35);
            let beside = SIGN_BESIDE * crossing.road.dot(crossing.rails).abs();
            let before = ((SIGN_BEFORE + beside) / slant).min(26.0);
            for ahead in [crossing.road, -crossing.road] {
                let right = ahead.perp();
                let at = crossing.at - ahead * before + right * SIGN_BESIDE;
                if (at - crossing.at).perp_dot(crossing.rails).abs() > SIGN_BEFORE - 1.0 {
                    self.stand(Fixture::CrossingSign, at, yaw_of(right), 0);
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
    if let Some(site) = height.site_near(coord.center())
        && site.kind == SiteKind::Farm
    {
        lot.farm(&site);
    }
    lot.rests();
    lot.props
}
