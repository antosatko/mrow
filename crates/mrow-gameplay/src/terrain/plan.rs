//! What a world is made of: its seed, and which features it has. A drive's
//! world has them all; a race's has only what its course needs, so the rest is
//! never worked out. Read once per cell or tile, never per point of ground.

use bevy::prelude::*;

use super::{SiteMap, SplitMix};

/// The features of a world that can be left out. Leaving one out never moves
/// what the others draw from the seed, but land and roads take the room.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Features {
    pub rivers: bool,
    pub towns: bool,
    /// Need towns, whose stations they join.
    pub railways: bool,
    /// Farms, gas stations and warehouses, which roads join.
    pub places: bool,
    /// Forecast stations and the tracks up to them.
    pub summits: bool,
    pub landmarks: bool,
    pub spires: bool,
    pub reefs: bool,
}

impl Features {
    pub const ALL: Self = Self {
        rivers: true,
        towns: true,
        railways: true,
        places: true,
        summits: true,
        landmarks: true,
        spires: true,
        reefs: true,
    };
    /// Bare land, to add to.
    pub const NONE: Self = Self {
        rivers: false,
        towns: false,
        railways: false,
        places: false,
        summits: false,
        landmarks: false,
        spires: false,
        reefs: false,
    };
}

/// Where a world's places stand.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Places {
    /// All over the land, about one to a region.
    #[default]
    Scattered,
    /// Only `stops` of them, about `radius` metres from the world's origin
    /// and evenly round it, so that the roads between neighbours close a loop.
    Ring { stops: u8, radius: u16 },
}

/// Everything a world follows from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WorldPlan {
    pub seed: u32,
    pub features: Features,
    pub places: Places,
    /// The least the continent layer goes down to, in hundredths: above
    /// about -16 there is no open sea. None leaves it as it is.
    /// Not for worlds with rivers, which then find no sea to run to.
    pub least_land: Option<i8>,
    /// The tracks up to the forecast stations wind from side to side in one
    /// hairpin after the other (`roads/zigzag.rs`).
    pub winding: bool,
}

impl WorldPlan {
    /// The whole world of a seed, as drives have it.
    pub const fn full(seed: u32) -> Self {
        Self {
            seed,
            features: Features::ALL,
            places: Places::Scattered,
            least_land: None,
            winding: false,
        }
    }

    /// The places of a ring in order round it, each in a region of its own.
    /// None where they are scattered, or no turn of the ring gives each one.
    pub(super) fn ring(&self) -> Vec<Vec2> {
        const TURNS: usize = 24;
        let Places::Ring { stops, radius } = self.places else {
            return Vec::new();
        };
        let mut rng = SplitMix::new(self.seed ^ 0x0C1E_C417, IVec2::ZERO);
        (0..TURNS)
            .map(|_| {
                let turn = rng.unit();
                (0..stops)
                    .map(|stop| {
                        // Uneven enough not to look laid out with a compass.
                        let angle = f32::from(stop) + turn + (rng.unit() - 0.5) * 0.3;
                        let out = f32::from(radius) * (0.88 + 0.24 * rng.unit());
                        let around = angle / f32::from(stops) * std::f32::consts::TAU;
                        SiteMap::kept_in(Vec2::from_angle(around) * out)
                    })
                    .collect::<Vec<_>>()
            })
            .find(|ring| {
                let region = |at: &Vec2| SiteMap::region_of(*at);
                (ring.iter().enumerate())
                    .all(|(index, at)| ring[..index].iter().all(|b| region(b) != region(at)))
            })
            .unwrap_or_default()
    }
}

impl From<u32> for WorldPlan {
    fn from(seed: u32) -> Self {
        Self::full(seed)
    }
}
