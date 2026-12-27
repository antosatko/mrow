//! Places of interest: where warehouses, gas stations, and farms stand. Each
//! square region of the world may hold one, picked from the seed; the
//! height field flattens a pad under it, and its ground cover (a yard, a
//! forecourt, ploughed fields) comes from here. Pure functions of the seed,
//! with each region's checked site cached.

use bevy::prelude::*;

use super::{
    height::{SNOW_LINE, WATER_LEVEL, smoothstep},
    once_map::OnceMap,
    plan::{Places, WorldPlan},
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
/// What stands at the places of a ring: roads run straight past it.
const RING_KIND: SiteKind = SiteKind::GasStation;
/// Most a pad may differ from the ground it replaces, in metres.
const MAX_CUT: f32 = 16.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SiteKind {
    /// A hall with loading docks behind a yard, and stacks of containers.
    Warehouse,
    /// A whole town over a hill (`towns/` picks where, not this map). Its
    /// radius is that of its land; the ground in it is not flat.
    Town,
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
            Self::Warehouse => 58.0,
            Self::Town => 460.0,
            Self::GasStation => 24.0,
            Self::Farm => 46.0,
            Self::Station => 11.0,
        }
    }

    /// The kind of place this is to shops and the guide.
    pub const fn trades_as(self) -> Self {
        match self {
            Self::Town => Self::Warehouse,
            kind => kind,
        }
    }
}

/// How near a town's market place its shop is, in metres.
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
    /// Where it trades: its middle, or a town's market place.
    pub shop: Vec2,
}

/// Where a road may join a place: straight and level, clear of the place's
/// buildings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Entrance {
    /// Where the road ends, inside the place.
    pub inner: Vec2,
    /// Unit vector out of the place along the driveway.
    pub out: Vec2,
}

impl Site {
    /// Where the driveway out at `entrance` passes the place's edge.
    pub(super) fn edge(&self, entrance: &Entrance) -> Vec2 {
        let depth = (entrance.inner - self.center).dot(entrance.out);
        entrance.inner + entrance.out * (self.radius() - depth)
    }

    /// How far around `shop` it trades.
    pub fn shop_radius(&self) -> f32 {
        match self.kind {
            SiteKind::Town => MARKET,
            kind => kind.radius(),
        }
    }

    /// Where roads may join (`TerrainHeight::entrances` knows a hill
    /// town's). A road runs straight through a place along its local X axis,
    /// with the buildings (`places/layout.rs`) beside it: one comes in from
    /// either side, and they meet in the middle. A station is at the top of
    /// its road.
    pub fn entrances(&self) -> Vec<Entrance> {
        let (sin, cos) = self.yaw.sin_cos();
        let along = Vec2::new(cos, -sin);
        let through = |out: Vec2| Entrance {
            inner: self.center,
            out,
        };
        match self.kind {
            SiteKind::Warehouse | SiteKind::GasStation | SiteKind::Farm => {
                vec![through(along), through(-along)]
            }
            SiteKind::Station => {
                let out = Vec2::new(sin, cos);
                vec![Entrance {
                    inner: self.center + out * 4.0,
                    out,
                }]
            }
            SiteKind::Town => Vec::new(),
        }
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

    /// How much bare ground (dirt) the site lays at a world point, `0..=1`:
    /// a farm's yard on one side of the road and its ploughed field on the
    /// other.
    pub fn cover(&self, world: Vec2) -> f32 {
        if self.kind != SiteKind::Farm {
            return 0.0;
        }
        let local = self.local(world);
        let r = self.radius();
        let field = smoothstep(r - 4.0, r - 9.0, local.length()) * smoothstep(8.0, 11.0, local.y);
        let furrows = (local.x * 1.6).sin() * 0.5 + 0.5;
        let yard = smoothstep(16.0, 11.0, local.distance(Vec2::new(0.0, -14.0))) * 0.8;
        (field * (0.5 + 0.5 * furrows)).max(yard)
    }

    /// How much of the ground at a world point is the paved yard between the
    /// road and the buildings, `0..=1`.
    pub fn paving(&self, world: Vec2) -> f32 {
        // Half its width, and its far side from the road.
        let (half, depth) = match self.kind {
            SiteKind::GasStation => (16.0, 23.0),
            SiteKind::Warehouse => (44.0, 36.0),
            _ => return 0.0,
        };
        let local = self.local(world);
        let inside = (half - local.x.abs())
            .min(local.y + depth)
            .min(-local.y)
            .min(self.radius() - local.length());
        smoothstep(-0.5, 0.5, inside)
    }
}

/// The sites of one world seed, checked against the ground once per
/// region.
pub struct SiteMap {
    seed: u32,
    /// Whether the world has places at all.
    places: bool,
    /// The only places there are, in a world that has them in a ring.
    ring: Option<Vec<Vec2>>,
    checked: OnceMap<IVec2, Option<Site>>,
    /// Which way each site that stands is turned, by its region.
    pub(super) turned: OnceMap<IVec2, f32>,
}

impl SiteMap {
    pub fn new(plan: WorldPlan) -> Self {
        Self {
            seed: plan.seed,
            places: plan.features.places,
            ring: (plan.places != Places::Scattered).then(|| plan.ring()),
            checked: OnceMap::default(),
            turned: OnceMap::default(),
        }
    }

    pub fn region_of(world: Vec2) -> IVec2 {
        (world / REGION).floor().as_ivec2()
    }

    /// The places of a ring in order, if the world has one.
    pub(super) fn ring(&self) -> &[Vec2] {
        self.ring.as_deref().unwrap_or_default()
    }

    /// `at` moved as far inside its region as a site of any kind needs.
    pub(super) fn kept_in(at: Vec2) -> Vec2 {
        let margin = RING_KIND.radius() + PAD_BLEND + 4.0;
        let low = Self::region_of(at).as_vec2() * REGION;
        at.clamp(low + margin, low + REGION - margin)
    }

    /// The site a region would hold if the ground allows it. Kept inside
    /// the region with room for its pad and blend, so a point only ever
    /// looks at its own region.
    pub(super) fn candidate(&self, region: IVec2) -> Option<Site> {
        if !self.places {
            return None;
        }
        if let Some(ring) = &self.ring {
            let center = *ring.iter().find(|at| Self::region_of(**at) == region)?;
            let mut rng = SplitMix::new(self.seed ^ 0x51_7E5, region);
            return Some(Site {
                kind: RING_KIND,
                center,
                ground: 0.0,
                yaw: rng.unit() * std::f32::consts::TAU,
                seed: rng.next(),
                shop: center,
            });
        }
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
            SiteKind::Warehouse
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
        self.checked.get_or_init(region, || {
            self.candidate(region).and_then(|mut site| {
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
            })
        })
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
