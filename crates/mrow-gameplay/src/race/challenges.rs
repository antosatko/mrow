//! The races on offer: what kind each is, the world and place it is run in,
//! the car it is driven with, and the custom race the player sets up.

use crate::{
    utilities::Utility,
    vehicle::{VehicleBuild, VehicleModel},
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
}

impl RaceKind {
    pub const ALL: [Self; 3] = [Self::TimedRun, Self::CrossCountry, Self::RoadRace];

    pub const fn key(self) -> &'static str {
        match self {
            Self::TimedRun => "timed",
            Self::CrossCountry => "cross-country",
            Self::RoadRace => "road",
        }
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
}

/// The car a race is driven with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RaceCar {
    /// This one, so every attempt is on equal terms.
    Given {
        build: VehicleBuild,
        utilities: &'static [Utility],
    },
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
    /// Length of the course in metres, along it.
    pub length: f32,
    pub land: Land,
    pub car: RaceCar,
    pub rivals: u8,
    pub weather: WeatherKind,
}

pub const CUSTOM: &str = "custom";
/// The most rivals a race can have.
pub const MAX_RIVALS: u8 = 7;
/// Top speed (m/s) target times are worked out for when the player brings
/// any car.
const OPEN_TOP_SPEED: f32 = 44.0;

impl Challenge {
    pub fn is_custom(&self) -> bool {
        self.id == CUSTOM
    }

    /// Top speed the target times assume, so they do not depend on the car
    /// the player brings.
    pub fn reference_speed(&self) -> f32 {
        match self.car {
            RaceCar::Given { build, .. } => build.tuning().top_speed,
            RaceCar::Own { .. } => OPEN_TOP_SPEED,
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

const BASE: Challenge = Challenge {
    id: CUSTOM,
    kind: RaceKind::TimedRun,
    seed: 0,
    length: 3000.0,
    land: Land::Any,
    car: RaceCar::Own { utility: true },
    rivals: 0,
    weather: WeatherKind::Clear,
};

/// The premade races, in the order the list shows them. Each has a world of
/// its own, picked for a course that suits it.
pub const CHALLENGES: [Challenge; 10] = [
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
