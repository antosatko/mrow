//! The races on offer: what kind each is, the world and place it is run in,
//! the car it is driven with, and the custom race the player sets up.

use super::designs;
use crate::{
    parts::CustomCar,
    terrain::{Features, Places, WorldPlan},
    utilities::Utility,
    vehicle::{MAX_LEVEL, STAT_COUNT, VehicleBuild, VehicleModel},
    weather::WeatherKind,
};

/// How a race is won.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RaceKind {
    /// Along a road against a clock that every checkpoint tops up.
    #[default]
    TimedRun,
    /// To a point across country, whichever way one likes.
    CrossCountry,
    /// Along a road through checkpoints, against rivals.
    RoadRace,
    /// Laps of a loop of roads, for a place.
    Circuit,
    /// The same, but the last car is out every `CUT` seconds, until one is
    /// left.
    LastCar,
    /// From one town to the next by road, before the train gets there.
    Train,
    /// Along the track, with a train behind.
    Chased,
    /// On the roof of a train, for as long as possible, and into the station.
    Stowaway,
    /// To a point across country before the swamps' ghost.
    Duel,
    /// In the light of a helicopter, wherever it goes.
    Spotlight,
    /// Across country with a tank after the player.
    Tank,
    /// Across country with raiders after the player.
    Hounds,
    /// Along the sea road through a battle of warships.
    Signal,
    /// About the fields, to ruin all that stands and lies there in time.
    Harvest,
    /// By road in a car that blows up when it is slow.
    NoBrakes,
    /// Down a mountain's hairpin track, or straight down its side.
    Downhill,
}

impl RaceKind {
    /// Those the player's own race can be.
    pub const ALL: [Self; 3] = [Self::TimedRun, Self::CrossCountry, Self::RoadRace];

    pub const fn key(self) -> &'static str {
        match self {
            Self::TimedRun => "timed",
            Self::CrossCountry => "cross-country",
            Self::RoadRace => "road",
            Self::Circuit => "circuit",
            Self::LastCar => "last-car",
            Self::Train => "train",
            Self::Chased => "chased",
            Self::Stowaway => "stowaway",
            Self::Duel => "duel",
            Self::Spotlight => "spotlight",
            Self::Tank => "tank",
            Self::Hounds => "hounds",
            Self::Signal => "signal",
            Self::NoBrakes => "no-brakes",
            Self::Harvest => "harvest",
            Self::Downhill => "downhill",
        }
    }

    /// Whether it is about a train (`race/rails.rs`).
    pub const fn rails(self) -> bool {
        matches!(self, Self::Train | Self::Chased | Self::Stowaway)
    }

    /// Whether the car can be wrecked in it (`race/shelled.rs`).
    pub const fn harms(self) -> bool {
        matches!(self, Self::Tank | Self::Signal | Self::Harvest)
    }

    /// Whether it goes round a loop.
    pub const fn laps(self) -> bool {
        matches!(self, Self::Circuit | Self::LastCar)
    }
}

/// What land a cross-country race looks for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Land {
    #[default]
    Any,
    /// From high up down into the lowland.
    Downhill,
    /// Where no straight line gets there: hills, bays and cliffs lie
    /// between.
    Broken,
    /// Over the strait the Spires stand in, by their road or by water.
    Spires,
    /// Swamp all the way, with pools in between.
    Swamp,
    /// Past woods, but not through the thick of them.
    Wooded,
}

/// The car a race is driven with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RaceCar {
    /// This one, so every attempt is on equal terms.
    Given {
        build: VehicleBuild,
        utilities: &'static [Utility],
    },
    /// One of the whole models, as the player picks; all else is set.
    Picked,
    /// The player's own from the garage, with a utility if allowed.
    Own { utility: bool },
}

/// One race: everything needed to lay it out and start it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Challenge {
    /// Stable id for strings and records; `CUSTOM` for the player's own race.
    pub id: &'static str,
    pub kind: RaceKind,
    /// The world it is run in.
    pub seed: u32,
    /// Length of the course in metres, along it; of one lap in a loop.
    pub length: f32,
    /// Times round a loop.
    pub laps: u8,
    /// Where the places of a loop's world stand.
    pub places: Places,
    pub land: Land,
    pub car: RaceCar,
    pub rivals: u8,
    pub weather: WeatherKind,
    /// The hour it starts at, or that of any drive.
    pub hour: Option<f32>,
}

pub const CUSTOM: &str = "custom";
/// The most rivals a race can have.
pub const MAX_RIVALS: u8 = 7;
/// Top speed (m/s) target times are worked out for when the player brings
/// any car.
const OPEN_TOP_SPEED: f32 = 44.0;

/// Seconds between two cars being taken out of `RaceKind::LastCar`.
pub const CUT: f32 = 25.0;

/// Driving levels (power, top speed, grip, handling) of a whole model where
/// the player picks one, and of the rivals there. Each is best at something:
/// the hatchback in bends, the rally car on the straights, the buggy at
/// getting away, and the truck at pushing the others about.
const fn picked(model: VehicleModel) -> [u8; 4] {
    match model {
        VehicleModel::Hatchback => [6, 6, 8, 10],
        VehicleModel::Rally => [7, 9, 7, 6],
        VehicleModel::Buggy => [10, 7, 5, 8],
        VehicleModel::Truck => [9, 7, 7, 5],
    }
}

/// How levels are spread about what a race gives its rivals: 7 of each is as
/// `picked` has it.
const MIDDLE: i8 = 7;

impl RaceCar {
    /// The car it comes to if the player picks `model`.
    pub(crate) fn with(self, model: VehicleModel) -> Self {
        match self {
            Self::Picked => given(model, picked(model), &[]),
            car => car,
        }
    }
}

impl Challenge {
    /// What rival `number` drives: models take turns, each with its own
    /// strengths, and on the whole as good as the car the race gives,
    /// whatever the player comes with.
    pub(super) fn rival_build(&self, number: usize) -> VehicleBuild {
        const TURNS: [VehicleModel; 4] = [
            VehicleModel::Rally,
            VehicleModel::Buggy,
            VehicleModel::Hatchback,
            VehicleModel::Truck,
        ];
        let model = TURNS[(number + self.seed as usize) % TURNS.len()];
        let better = match self.car {
            RaceCar::Given { build, .. } => {
                let sum: u8 = build.levels[..4].iter().sum();
                (sum / 4).cast_signed() - MIDDLE
            }
            _ => 0,
        };
        let mut levels = [1; STAT_COUNT];
        for (level, own) in levels.iter_mut().zip(picked(model)) {
            *level = own.saturating_add_signed(better).clamp(1, MAX_LEVEL);
        }
        VehicleBuild {
            model,
            levels,
            custom: None,
        }
    }

    /// The world it is run in, with no more in it than it needs.
    pub fn world(&self) -> WorldPlan {
        if self.kind.rails() {
            return WorldPlan {
                features: Features {
                    places: true,
                    towns: true,
                    railways: true,
                    landmarks: true,
                    ..Features::NONE
                },
                ..WorldPlan::full(self.seed)
            };
        }
        let bare = |features| WorldPlan {
            features,
            ..WorldPlan::full(self.seed)
        };
        match self.kind {
            RaceKind::Duel => {
                return bare(Features {
                    rivers: true,
                    ..Features::NONE
                });
            }
            RaceKind::Tank | RaceKind::Hounds => {
                return bare(Features {
                    landmarks: true,
                    ..Features::NONE
                });
            }
            RaceKind::Downhill => {
                return WorldPlan {
                    winding: true,
                    ..bare(Features {
                        places: true,
                        summits: true,
                        ..Features::NONE
                    })
                };
            }
            RaceKind::Signal => {
                return bare(Features {
                    spires: true,
                    ..Features::NONE
                });
            }
            RaceKind::Spotlight | RaceKind::NoBrakes | RaceKind::Harvest => {
                return bare(Features {
                    places: true,
                    landmarks: true,
                    ..Features::NONE
                });
            }
            _ => {}
        }
        if !self.kind.laps() {
            return WorldPlan::full(self.seed);
        }
        WorldPlan {
            seed: self.seed,
            features: Features {
                places: true,
                landmarks: true,
                ..Features::NONE
            },
            places: self.places,
            least_land: Some(2),
            winding: false,
        }
    }

    pub fn is_custom(&self) -> bool {
        self.id == CUSTOM
    }

    /// Top speed the target times assume, so they do not depend on the car
    /// the player brings.
    pub fn reference_speed(&self) -> f32 {
        match self.car {
            RaceCar::Given { build, .. } => build.tuning().top_speed,
            RaceCar::Own { .. } | RaceCar::Picked => OPEN_TOP_SPEED,
        }
    }
}

/// Levels are Power, Top speed, Grip, Handling, Armor, Energy, Gunnery; the
/// last three do nothing in a race.
const fn given(model: VehicleModel, driving: [u8; 4], utilities: &'static [Utility]) -> RaceCar {
    let [power, speed, grip, handling] = driving;
    RaceCar::Given {
        build: VehicleBuild {
            model,
            levels: [power, speed, grip, handling, 1, 1, 1],
            custom: None,
        },
        utilities,
    }
}

/// The same with a car from `race/designs.rs`. How strong it is, is up to the
/// race and not its parts, which bring their looks, weight and tyres.
const fn designed(car: CustomCar, driving: [u8; 4], utilities: &'static [Utility]) -> RaceCar {
    let [power, speed, grip, handling] = driving;
    RaceCar::Given {
        build: VehicleBuild {
            model: VehicleModel::Hatchback,
            levels: [power, speed, grip, handling, 1, 1, 1],
            custom: Some(car),
        },
        utilities,
    }
}

const BASE: Challenge = Challenge {
    id: CUSTOM,
    kind: RaceKind::TimedRun,
    seed: 0,
    length: 3000.0,
    laps: 1,
    places: Places::Scattered,
    land: Land::Any,
    car: RaceCar::Own { utility: true },
    rivals: 0,
    weather: WeatherKind::Clear,
    hour: None,
};

/// Gives laps of about three kilometres.
const SMALL_RING: Places = Places::Ring {
    stops: 4,
    radius: 420,
};

/// The premade races, in the order the list shows them. Each has a world of
/// its own, picked for a course that suits it.
pub const CHALLENGES: [Challenge; 23] = [
    Challenge {
        id: "ring-road",
        kind: RaceKind::Circuit,
        seed: 44,
        length: 3060.0,
        laps: 2,
        places: SMALL_RING,
        car: designed(designs::RING_ROAD, [6, 6, 7, 9], &[]),
        rivals: 5,
        ..BASE
    },
    Challenge {
        id: "last-car",
        kind: RaceKind::LastCar,
        seed: 7,
        length: 2670.0,
        laps: 5,
        places: SMALL_RING,
        car: RaceCar::Picked,
        rivals: 7,
        ..BASE
    },
    Challenge {
        id: "train",
        kind: RaceKind::Train,
        seed: 9,
        length: 3900.0,
        car: designed(designs::TRAIN, [7, 6, 8, 9], &[]),
        ..BASE
    },
    Challenge {
        id: "chased",
        kind: RaceKind::Chased,
        seed: 2,
        length: 3420.0,
        car: designed(designs::CHASED, [8, 6, 8, 9], &[]),
        ..BASE
    },
    Challenge {
        id: "stowaway",
        kind: RaceKind::Stowaway,
        seed: 3,
        length: 2760.0,
        car: designed(
            designs::STOWAWAY,
            [8, 7, 8, 9],
            &[Utility::Springs, Utility::Gyro, Utility::RocketBoost],
        ),
        ..BASE
    },
    Challenge {
        id: "dead-heat",
        kind: RaceKind::Duel,
        seed: 2,
        length: 1800.0,
        land: Land::Swamp,
        car: designed(designs::DEAD_HEAT, [8, 6, 8, 8], &[]),
        hour: Some(23.0),
        ..BASE
    },
    Challenge {
        id: "spotlight",
        kind: RaceKind::Spotlight,
        seed: 1,
        length: 2800.0,
        car: designed(designs::SPOTLIGHT, [9, 7, 9, 9], &[]),
        weather: WeatherKind::Storm,
        hour: Some(23.5),
        ..BASE
    },
    Challenge {
        id: "old-soldier",
        kind: RaceKind::Tank,
        seed: 8,
        length: 2600.0,
        land: Land::Wooded,
        car: designed(designs::OLD_SOLDIER, [8, 6, 8, 8], &[]),
        weather: WeatherKind::Cloudy,
        ..BASE
    },
    Challenge {
        id: "fog-signal",
        kind: RaceKind::Signal,
        seed: 7,
        length: 2000.0,
        car: RaceCar::Picked,
        weather: WeatherKind::Fog,
        hour: Some(4.5),
        ..BASE
    },
    Challenge {
        id: "no-brakes",
        kind: RaceKind::NoBrakes,
        seed: 4,
        length: 4000.0,
        car: given(VehicleModel::Truck, [9, 7, 8, 7], &[]),
        weather: WeatherKind::Cloudy,
        ..BASE
    },
    Challenge {
        id: "bad-harvest",
        kind: RaceKind::Harvest,
        seed: 38,
        length: 500.0,
        car: designed(
            designs::BAD_HARVEST,
            [10, 7, 10, 10],
            &[Utility::RocketBoost],
        ),
        ..BASE
    },
    Challenge {
        id: "hounds",
        kind: RaceKind::Hounds,
        seed: 3,
        length: 3000.0,
        car: designed(designs::HOUNDS, [8, 7, 8, 9], &[]),
        ..BASE
    },
    Challenge {
        id: "switchback",
        kind: RaceKind::Downhill,
        seed: 1,
        length: 1800.0,
        car: designed(designs::SWITCHBACK, [9, 6, 9, 9], &[]),
        rivals: 3,
        hour: Some(7.5),
        ..BASE
    },
    Challenge {
        id: "first-lap",
        seed: 7823,
        length: 2500.0,
        car: given(VehicleModel::Hatchback, [6, 6, 7, 9], &[]),
        ..BASE
    },
    Challenge {
        id: "afterburner",
        seed: 9467,
        length: 4000.0,
        car: given(VehicleModel::Rally, [8, 9, 9, 8], &[Utility::RocketBoost]),
        ..BASE
    },
    Challenge {
        id: "wet-delivery",
        seed: 8919,
        length: 3000.0,
        car: given(VehicleModel::Truck, [9, 5, 8, 5], &[]),
        weather: WeatherKind::Rain,
        ..BASE
    },
    Challenge {
        id: "crow-flies",
        kind: RaceKind::CrossCountry,
        seed: 10_152,
        length: 2200.0,
        land: Land::Broken,
        car: given(VehicleModel::Rally, [9, 7, 9, 8], &[]),
        rivals: 3,
        ..BASE
    },
    Challenge {
        id: "summit-drop",
        kind: RaceKind::CrossCountry,
        seed: 10_426,
        length: 2000.0,
        land: Land::Downhill,
        car: given(
            VehicleModel::Hatchback,
            [6, 7, 7, 8],
            &[Utility::Gyro, Utility::Glider],
        ),
        ..BASE
    },
    Challenge {
        id: "strait-crossing",
        kind: RaceKind::CrossCountry,
        seed: 10_563,
        length: 2000.0,
        land: Land::Spires,
        car: given(
            VehicleModel::Rally,
            [9, 9, 9, 6],
            &[Utility::FloatRing, Utility::Propeller],
        ),
        ..BASE
    },
    Challenge {
        id: "open-country",
        kind: RaceKind::CrossCountry,
        seed: 8097,
        length: 2400.0,
        land: Land::Broken,
        rivals: 5,
        ..BASE
    },
    Challenge {
        id: "country-road",
        kind: RaceKind::RoadRace,
        seed: 10_700,
        length: 3000.0,
        car: given(VehicleModel::Hatchback, [6, 6, 7, 9], &[]),
        rivals: 3,
        ..BASE
    },
    Challenge {
        id: "heavy-haulage",
        kind: RaceKind::RoadRace,
        seed: 7138,
        length: 3000.0,
        car: given(VehicleModel::Truck, [9, 5, 8, 5], &[]),
        rivals: 5,
        weather: WeatherKind::Cloudy,
        ..BASE
    },
    Challenge {
        id: "grand-tour",
        kind: RaceKind::RoadRace,
        seed: 7001,
        length: 10000.0,
        car: RaceCar::Own { utility: false },
        rivals: 5,
        ..BASE
    },
];

/// The race the player sets up, in a world of their choice.
pub const fn custom() -> Challenge {
    Challenge { rivals: 3, ..BASE }
}

/// A world for a custom race.
pub fn race_seed() -> u32 {
    crate::world::new_seed()
}
