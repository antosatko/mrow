//! Places of interest: where towns, gas stations, and farms stand. Each
//! square region of the world may hold one, picked from the seed; the
//! height field flattens a pad under it, and its ground cover (a street, a
//! forecourt, ploughed fields) comes from here. Pure functions of the seed,
//! with each region's checked site cached.

use std::{
    collections::HashMap,
    sync::{PoisonError, RwLock},
};

use bevy::prelude::*;

use super::{
    height::{SNOW_LINE, WATER_LEVEL, smoothstep},
    scatter::SplitMix,
};

/// Side of the square region that holds at most one site, in metres.
pub const REGION: f32 = 600.0;
/// Width of the blend from a site's flat pad back to the terrain.
pub const PAD_BLEND: f32 = 45.0;
/// Chance that a region has a site candidate.
const CHANCE: f32 = 0.95;
/// No sites this close to the world origin, where a new game starts.
const START_CLEAR: f32 = 300.0;
/// Most a pad may differ from the ground it replaces, in metres.
const MAX_CUT: f32 = 16.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SiteKind {
    /// Houses along a street, with a church tower.
    Town,
    /// A whole town over a hill (`towns/` picks where, not this map). Its
    /// radius is that of its land; the ground in it is not flat.
    HillTown,
    /// A forecourt with pumps under a canopy and a shop.
    GasStation,
    /// A barn, silo, and farmhouse beside ploughed fields.
    Farm,
    /// A weather station on a big mountain, at the end of a winding road
    /// (`summits.rs` picks where, not this map).
    Station,
}

impl SiteKind {
    /// Radius of the flat pad.
    pub const fn radius(self) -> f32 {
        match self {
            Self::Town => 58.0,
            Self::HillTown => 460.0,
            Self::GasStation => 24.0,
            Self::Farm => 46.0,
            Self::Station => 11.0,
        }
    }

    /// The kind of place this is to shops and the guide.
    pub const fn trades_as(self) -> Self {
        match self {
            Self::HillTown => Self::Town,
            kind => kind,
        }
    }
}

/// How near a hill town's market place its shop is, in metres.
const MARKET: f32 = 34.0;

/// One place of interest. Its local frame has +X along the street or
/// field rows; `yaw` turns it into the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Site {
    pub kind: SiteKind,
    pub center: Vec2,
    /// Height of the flat pad.
    pub ground: f32,
    pub yaw: f32,
    /// Seeds the layout of the buildings.
    pub seed: u64,
    /// Where it trades: its middle, or a hill town's market place.
    pub shop: Vec2,
}

/// Where a road may join a place: a straight, level driveway clear of the
/// place's buildings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Entrance {
    /// Where the road ends, inside the place.
    pub inner: Vec2,
    /// Unit vector out of the place along the driveway.
    pub out: Vec2,
}

impl Site {
    /// How far around `shop` it trades.
    pub fn shop_radius(&self) -> f32 {
        match self.kind {
            SiteKind::HillTown => MARKET,
            kind => kind.radius(),
        }
    }

    /// The driveways roads may join (`TerrainHeight::entrances` knows a hill
    /// town's), matching the buildings in
    /// `places/layout.rs`: both ends of a town's street, the lane between a
    /// station's pumps and shop and the open side of its forecourt, and the
    /// gaps into a farm's yard.
    pub fn entrances(&self) -> Vec<Entrance> {
        let (sin, cos) = self.yaw.sin_cos();
        let turn = |v: Vec2| Vec2::new(v.x * cos + v.y * sin, v.y * cos - v.x * sin);
        let local: &[(Vec2, Vec2)] = match self.kind {
            SiteKind::Town => &[
                (Vec2::new(14.0, 0.0), Vec2::X),
                (Vec2::new(-14.0, 0.0), Vec2::NEG_X),
            ],
            SiteKind::GasStation => &[
                (Vec2::new(-5.0, 14.0), Vec2::Y),
                (Vec2::new(-5.0, -14.0), Vec2::NEG_Y),
                (Vec2::new(16.0, 0.0), Vec2::X),
            ],
            SiteKind::Farm => &[
                (Vec2::new(-2.0, 12.0), Vec2::Y),
                (Vec2::new(-2.0, -12.0), Vec2::NEG_Y),
                (Vec2::new(-14.0, 3.0), Vec2::NEG_X),
            ],
            SiteKind::Station => &[(Vec2::new(0.0, 4.0), Vec2::Y)],
            SiteKind::HillTown => &[],
        };
        local
            .iter()
            .map(|&(inner, out)| Entrance {
                inner: self.center + turn(inner),
                out: turn(out),
            })
            .collect()
    }

    pub fn radius(&self) -> f32 {
        self.kind.radius()
    }

    /// A world point in the site's local frame.
    pub fn local(&self, world: Vec2) -> Vec2 {
        let offset = world - self.center;
        let (sin, cos) = self.yaw.sin_cos();
        Vec2::new(
            offset.x * cos - offset.y * sin,
            offset.x * sin + offset.y * cos,
        )
    }

    /// How much bare ground (dirt) the site lays at a world point, `0..=1`.
    pub fn cover(&self, world: Vec2) -> f32 {
        let local = self.local(world);
        let r = self.radius();
        match self.kind {
            SiteKind::GasStation => smoothstep(r - 2.0, r - 6.0, local.length()),
            SiteKind::Town => {
                let street = smoothstep(5.0, 3.5, local.y.abs());
                let square = smoothstep(12.0, 9.0, local.length());
                street.max(square) * smoothstep(r - 2.0, r - 10.0, local.x.abs())
            }
            SiteKind::Farm => {
                let field =
                    smoothstep(r - 4.0, r - 9.0, local.length()) * smoothstep(5.0, 8.0, local.x);
                let furrows = (local.y * 1.6).sin() * 0.5 + 0.5;
                let yard = smoothstep(14.0, 10.0, local.distance(Vec2::new(-16.0, 0.0))) * 0.8;
                (field * (0.5 + 0.5 * furrows)).max(yard)
            }
            SiteKind::Station | SiteKind::HillTown => 0.0,
        }
    }
}

/// The sites of one world seed, checked against the ground once per
/// region.
pub struct SiteMap {
    seed: u32,
    checked: RwLock<HashMap<IVec2, Option<Site>>>,
}

impl SiteMap {
    pub fn new(seed: u32) -> Self {
        Self {
            seed,
            checked: RwLock::default(),
        }
    }

    pub fn region_of(world: Vec2) -> IVec2 {
        (world / REGION).floor().as_ivec2()
    }

    /// The site a region would hold if the ground allows it. Kept inside
    /// the region with room for its pad and blend, so a point only ever
    /// looks at its own region.
    pub(super) fn candidate(&self, region: IVec2) -> Option<Site> {
        let mut rng = SplitMix::new(self.seed ^ 0x51_7E5, region);
        if rng.unit() >= CHANCE {
            return None;
        }
        let pick = rng.unit();
        let kind = if pick < 0.4 {
            SiteKind::GasStation
        } else if pick < 0.75 {
            SiteKind::Farm
        } else {
            SiteKind::Town
        };
        let margin = kind.radius() + PAD_BLEND + 4.0;
        let span = REGION - 2.0 * margin;
        let center = region.as_vec2() * REGION
            + Vec2::splat(margin)
            + Vec2::new(rng.unit(), rng.unit()) * span;
        if center.length() < START_CLEAR {
            return None;
        }
        Some(Site {
            kind,
            center,
            ground: 0.0,
            yaw: rng.unit() * std::f32::consts::TAU,
            seed: rng.next(),
            shop: center,
        })
    }

    /// The site in `region`, if one stands there. `raw` is the unflattened
    /// terrain height: the pad must be above the beach, below the snow,
    /// close to the ground around it, and clear of rivers and lakes
    /// (`near_water(point, margin)`).
    pub fn in_region(
        &self,
        region: IVec2,
        raw: impl Fn(f32, f32) -> f32,
        near_water: impl Fn(Vec2, f32) -> bool,
    ) -> Option<Site> {
        if let Some(known) = self
            .checked
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&region)
        {
            return *known;
        }
        let site = self.candidate(region).and_then(|mut site| {
            site.ground = raw(site.center.x, site.center.y);
            let level = WATER_LEVEL + 3.0..SNOW_LINE - 15.0;
            let r = site.radius();
            let flat = [r * 0.5, r, r + PAD_BLEND * 0.5].into_iter().all(|ring| {
                (0..8).all(|i| {
                    let at = site.center
                        + Vec2::from_angle(i as f32 * std::f32::consts::FRAC_PI_4) * ring;
                    (raw(at.x, at.y) - site.ground).abs() < MAX_CUT
                })
            });
            // The pad and the blend around it must stay clear of water.
            let reach = r + PAD_BLEND + 8.0;
            let dry = !near_water(site.center, reach)
                && (0..12).all(|i| {
                    let out = Vec2::from_angle(i as f32 * std::f32::consts::TAU / 12.0);
                    !near_water(site.center + out * reach * 0.6, reach * 0.45)
                });
            (level.contains(&site.ground) && flat && dry).then_some(site)
        });
        self.checked
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(region, site);
        site
    }

    /// The site whose pad or blend reaches `world`, if any. Most points are
    /// turned away by the candidate alone, without sampling the ground.
    pub fn near(
        &self,
        world: Vec2,
        raw: impl Fn(f32, f32) -> f32,
        near_water: impl Fn(Vec2, f32) -> bool,
    ) -> Option<Site> {
        let region = Self::region_of(world);
        let candidate = self.candidate(region)?;
        if world.distance(candidate.center) > candidate.radius() + PAD_BLEND {
            return None;
        }
        self.in_region(region, raw, near_water)
    }
}
