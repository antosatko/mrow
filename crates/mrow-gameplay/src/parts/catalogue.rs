//! The catalogue of car parts: every part of every slot, what it does to the
//! stats, what it weighs, and what the rest of the car must know of its
//! shape. `tools/blender_parts.py` builds the models; the numbers of `Shape`
//! are theirs.

use bevy::prelude::*;

use super::PartSlot;
use crate::vehicle::{STAT_COUNT, Stat};

/// Levels of the all-stock car, in `Stat::ALL` order.
pub(super) const BASE: [u8; STAT_COUNT] = [6, 7, 7, 8, 4, 5, 7];

/// One pair of lenses in car space: the one on the right, and its size. As
/// wide as tall, it is round.
#[derive(Debug)]
pub(crate) struct Lens {
    pub at: Vec3,
    pub size: Vec2,
}

impl Lens {
    pub fn round(&self) -> bool {
        self.size.x == self.size.y
    }
}

pub(crate) const fn lens(x: f32, y: f32, z: f32, wide: f32, tall: f32) -> Lens {
    Lens {
        at: Vec3::new(x, y, z),
        size: Vec2::new(wide, tall),
    }
}

/// What other parts, lamps, guns and utilities go by, in car space.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Shape {
    Plain,
    Cabin {
        /// Height of the gun's mount, 4 cm over the roof it stands on.
        gun: f32,
        wing: Vec3,
    },
    Nose {
        /// Height of the hood where utilities stand.
        hood: f32,
        lamps: &'static [Lens],
    },
    Tail {
        lamps: &'static [Lens],
    },
    /// How far ahead or behind it reaches at the height of a ram plate, or of
    /// what hangs on the tail.
    Front(f32),
    Rear(f32),
    /// How far out to the sides it reaches.
    Flanks(f32),
}

#[derive(Debug)]
pub struct PartSpec {
    /// Stable id for files, strings and saves.
    pub key: &'static str,
    /// Whether it has a model and a picture.
    pub model: bool,
    changes: [i8; STAT_COUNT],
    /// Kilograms more than the stock part.
    pub mass: i16,
    pub(crate) off_road: f32,
    pub(crate) shape: Shape,
}

impl PartSpec {
    /// Levels it adds to `stat`, or takes.
    pub fn change(&self, stat: Stat) -> i8 {
        self.changes[stat.index()]
    }

    /// Whether it is made for driving off the road.
    pub fn rough(&self) -> bool {
        self.off_road > 0.0
    }

    const fn shaped(self, shape: Shape) -> Self {
        Self { shape, ..self }
    }

    /// Without a model: a bare place, or something inside the car.
    const fn unseen(self) -> Self {
        Self {
            model: false,
            ..self
        }
    }

    const fn off_road(self, off_road: f32) -> Self {
        Self { off_road, ..self }
    }
}

/// `changes` are Power, Top speed, Grip, Handling, Armor, Energy, Gunnery.
const fn part(key: &'static str, changes: [i8; STAT_COUNT], mass: i16) -> PartSpec {
    PartSpec {
        key,
        model: true,
        changes,
        mass,
        off_road: 0.0,
        shape: Shape::Plain,
    }
}

const NONE: [i8; STAT_COUNT] = [0; STAT_COUNT];

const fn cabin(gun: f32, wing_y: f32, wing_z: f32) -> Shape {
    Shape::Cabin {
        gun,
        wing: Vec3::new(0.0, wing_y, wing_z),
    }
}

const CABINS: &[PartSpec] = &[
    part("hatch", NONE, 0).shaped(cabin(0.76, 0.7, 1.4)),
    part("saloon", [0, 1, 0, -1, 0, 0, 0], 30).shaped(cabin(0.755, 0.292, 1.78)),
    part("fastback", [0, 1, 0, 0, 0, 0, -1], 10).shaped(cabin(0.740, 0.335, 1.73)),
    part("estate", [0, 0, 0, -1, 0, 1, 0], 45).shaped(cabin(0.758, 0.7, 1.71)),
    part("van", [0, -1, 0, -1, 0, 2, 0], 90).shaped(cabin(0.904, 0.845, 1.76)),
    part("pickup", [0, 0, 0, 0, -1, 0, 1], -20).shaped(cabin(0.750, 0.42, 1.79)),
    part("cage", [0, 0, 0, 1, -2, 0, 1], -110).shaped(cabin(0.768, 0.222, 1.72)),
    part("bunker", [0, -1, 0, 0, 2, 0, -1], 160).shaped(cabin(0.758, 0.72, 1.4)),
];

const NOSES: &[PartSpec] = &[
    part("hatch", NONE, 0).shaped(Shape::Nose {
        hood: 0.13,
        lamps: &[lens(0.565, -0.09, -1.85, 0.22, 0.11)],
    }),
    part("retro", [0, -1, 0, 0, 0, 1, 0], 0).shaped(Shape::Nose {
        hood: 0.175,
        lamps: &[lens(0.59, -0.02, -1.811, 0.196, 0.196)],
    }),
    part("wedge", [0, 1, 0, 0, -1, 0, 0], -20).shaped(Shape::Nose {
        hood: 0.082,
        lamps: &[lens(0.49, -0.125, -1.838, 0.31, 0.06)],
    }),
    part("muscle", [1, 0, 0, -1, 0, 0, 0], 35).shaped(Shape::Nose {
        hood: 0.185,
        lamps: &[
            lens(0.45, -0.05, -1.817, 0.132, 0.132),
            lens(0.61, -0.05, -1.817, 0.132, 0.132),
        ],
    }),
    part("offroad", [0, -1, 0, 0, 1, 0, 0], 25).shaped(Shape::Nose {
        hood: 0.187,
        lamps: &[lens(0.45, -0.02, -1.848, 0.184, 0.184)],
    }),
    part("rally", [0, 0, 0, 1, 0, -1, 0], 10).shaped(Shape::Nose {
        hood: 0.147,
        lamps: &[
            lens(0.165, -0.095, -1.851, 0.168, 0.168),
            lens(0.48, -0.095, -1.851, 0.168, 0.168),
        ],
    }),
    part("plated", [0, -1, 0, -1, 2, 0, 0], 90).shaped(Shape::Nose {
        hood: 0.155,
        lamps: &[lens(0.52, -0.085, -1.811, 0.134, 0.134)],
    }),
];

const SIDES: &[PartSpec] = &[
    part("hatch", NONE, 0),
    part("sport", [0, 1, 0, 0, -1, 0, 0], -10),
    part("woody", [0, 0, 0, 0, -1, 1, 0], 20),
    part("stripped", [0, 0, 0, 1, -1, 0, 0], -70),
    part("plated", [0, 0, 0, -1, 2, 0, 0], 110),
];

const TAILS: &[PartSpec] = &[
    part("hatch", NONE, 0).shaped(Shape::Tail {
        lamps: &[lens(0.64, -0.01, 1.882, 0.22, 0.085)],
    }),
    part("retro", [0, -1, 1, 0, 0, 0, 0], 0).shaped(Shape::Tail {
        lamps: &[
            lens(0.665, 0.035, 1.881, 0.08, 0.08),
            lens(0.665, -0.055, 1.881, 0.08, 0.08),
        ],
    }),
    part("sport", [0, 1, 0, 0, -1, 0, 0], -10).shaped(Shape::Tail {
        lamps: &[lens(0.545, 0.07, 1.876, 0.23, 0.07)],
    }),
    part("utility", [0, 0, 0, -1, 0, 1, 0], 20).shaped(Shape::Tail {
        lamps: &[lens(0.635, 0.075, 1.887, 0.084, 0.084)],
    }),
    part("plated", [0, 0, 0, 0, 1, 0, 0], 60).shaped(Shape::Tail {
        lamps: &[lens(0.558, 0.0, 1.866, 0.115, 0.165)],
    }),
];

const FRONT_BUMPERS: &[PartSpec] = &[
    part("hatch", NONE, 0).shaped(Shape::Front(1.9)),
    part("none", [0, 0, 0, 1, -1, 0, 0], -20).unseen(),
    part("splitter", [0, 0, 1, 0, -1, 0, 0], 0).shaped(Shape::Front(1.96)),
    part("chrome", NONE, 10).shaped(Shape::Front(1.975)),
    part("bullbar", [0, -1, 0, 0, 1, 0, 0], 35).shaped(Shape::Front(2.03)),
    part("skid", [0, 0, 0, -1, 1, 0, 0], 30).shaped(Shape::Front(2.035)),
];

const REAR_BUMPERS: &[PartSpec] = &[
    part("hatch", NONE, 0).shaped(Shape::Rear(1.9)),
    part("none", [1, 0, 0, 0, -1, 0, 0], -15).unseen(),
    part("diffuser", [0, 1, 0, 0, -1, 0, 0], 0).shaped(Shape::Rear(1.9)),
    part("chrome", NONE, 10).shaped(Shape::Rear(1.94)),
    part("bar", [0, 0, 0, -1, 1, 0, 0], 35).shaped(Shape::Rear(1.95)),
];

const ARCHES: &[PartSpec] = &[
    part("hatch", NONE, 0),
    part("none", NONE, -4).unseen(),
    part("wide", [0, -1, 1, 0, 0, 0, 0], 12),
    part("bolted", [0, 0, 1, -1, 0, 0, 0], 6),
    part("fenders", [0, -1, 0, 0, 1, 0, 0], 18),
];

const SKIRTS: &[PartSpec] = &[
    part("hatch", NONE, 0),
    part("none", NONE, -6).unseen(),
    part("sport", [0, 0, 0, 1, -1, 0, 0], 4),
    part("sliders", [0, 0, 0, -1, 1, 0, 0], 40),
];

const ARMOUR: &[PartSpec] = &[
    part("none", NONE, 0).unseen(),
    part("light", [0, 0, 0, 0, 1, 0, 0], 60).shaped(Shape::Flanks(0.874)),
    part("heavy", [0, -1, 0, -1, 3, 0, 0], 190).shaped(Shape::Flanks(0.93)),
    part("slat", [0, 0, 0, 0, 2, 0, -1], 100).shaped(Shape::Flanks(0.924)),
];

const WINGS: &[PartSpec] = &[
    part("hatch", NONE, 0),
    part("none", NONE, -3).unseen(),
    part("ducktail", [0, -1, 0, 1, 0, 0, 0], 4),
    part("gt", [0, -1, 1, 0, 0, 0, 0], 8),
    part("rally", [0, -2, 2, 0, 0, 0, 0], 12),
];

const RIMS: &[PartSpec] = &[
    part("alloy", NONE, 0),
    part("steel", [0, 0, 0, -1, 1, 0, 0], 20),
    part("mesh", [0, 0, 0, 1, -1, 0, 0], -12),
    part("deep", [0, 0, 1, -1, 0, 0, 0], 4),
    part("turbine", [0, 1, -1, 0, 0, 0, 0], 0),
    part("beadlock", [0, -1, 1, 0, 0, 0, 0], 16),
    part("wire", [0, 0, -1, 1, 0, 0, 0], -8),
];

const TYRES: &[PartSpec] = &[
    part("road", NONE, 0),
    part("slick", [0, 1, 1, 0, -1, 0, 0], -4),
    part("gravel", [0, -1, 0, 0, 0, 0, 0], 4).off_road(0.2),
    part("mud", [0, -1, -1, 0, 0, 0, 0], 12).off_road(0.45),
    part("whitewall", NONE, 0),
];

const ENGINES: &[PartSpec] = &[
    part("stock", NONE, 0),
    part("tuned", [1, 1, 0, 0, -1, -1, 0], 0),
    part("v8", [2, 1, 0, -1, 0, -2, 0], 70),
    part("diesel", [2, -2, 0, -1, 1, 0, 0], 80),
    part("turbine", [-1, 3, 0, -1, -1, 0, 0], -30),
];

const REACTORS: &[PartSpec] = &[
    part("stock", NONE, 0).unseen(),
    part("compact", [0, 0, 0, 1, 0, -1, 0], -40).unseen(),
    part("heavy", [0, 0, 0, -1, 0, 2, 0], 80).unseen(),
    part("overclocked", [0, 0, 0, 0, -2, 3, 0], 10).unseen(),
];

const TURRET_DRIVES: &[PartSpec] = &[
    part("stock", NONE, 0).unseen(),
    part("servo", [0, 0, 0, 0, 0, -1, 2], 0).unseen(),
    part("gyro", [0, -1, 0, 0, 0, 0, 1], 15).unseen(),
    part("hardened", [0, 0, 0, 0, 1, 0, -1], 30).unseen(),
];

pub(super) const fn parts(slot: PartSlot) -> &'static [PartSpec] {
    match slot {
        PartSlot::Cabin => CABINS,
        PartSlot::Nose => NOSES,
        PartSlot::Sides => SIDES,
        PartSlot::Tail => TAILS,
        PartSlot::FrontBumper => FRONT_BUMPERS,
        PartSlot::RearBumper => REAR_BUMPERS,
        PartSlot::Arches => ARCHES,
        PartSlot::Skirts => SKIRTS,
        PartSlot::Armour => ARMOUR,
        PartSlot::Wing => WINGS,
        PartSlot::Rims => RIMS,
        PartSlot::Tyres => TYRES,
        PartSlot::Engine => ENGINES,
        PartSlot::Reactor => REACTORS,
        PartSlot::TurretDrive => TURRET_DRIVES,
    }
}
