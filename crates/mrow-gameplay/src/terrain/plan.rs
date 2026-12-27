//! What a world is made of: its seed, and which features it has. A drive's
//! world has them all; a race's has only what its course needs, so the rest is
//! never worked out. Read once per cell or tile, never per point of ground.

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

/// Everything a world follows from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WorldPlan {
    pub seed: u32,
    pub features: Features,
}

impl WorldPlan {
    /// The whole world of a seed, as drives have it.
    pub const fn full(seed: u32) -> Self {
        Self {
            seed,
            features: Features::ALL,
        }
    }
}

impl From<u32> for WorldPlan {
    fn from(seed: u32) -> Self {
        Self::full(seed)
    }
}
