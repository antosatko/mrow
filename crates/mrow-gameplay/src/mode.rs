//! Game modes: what each one has (weapons, enemies, trade, damage, saving),
//! and the rules the player sets for a drive. Systems ask a mode what it has
//! instead of testing which one it is.

use bevy::prelude::*;

use crate::{parts::CustomCar, race::RaceEntry, vehicle::VehicleBuild, weather::WeatherKind};

/// How a game plays. Picked on the mode screen and saved with the drive.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GameMode {
    /// Enemies, damage, shops, and a build within the vehicle's budget.
    #[default]
    Adventure,
    /// A challenge over a course (`race`), without guns or damage.
    Race,
    /// Free exploration: every stat at the top level, every peaceful
    /// utility, no guns, no enemies, no damage, and the car passes through
    /// trees, rocks, and buildings without being slowed or knocked.
    Zen,
}

impl GameMode {
    /// Every mode, in the order the mode screen lists them.
    pub const ALL: [Self; 3] = [Self::Adventure, Self::Race, Self::Zen];

    /// Stable id for strings and save files.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Adventure => "adventure",
            Self::Race => "race",
            Self::Zen => "zen",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        // What older saves call it.
        if key == "survival" {
            return Some(Self::Adventure);
        }
        Self::ALL.into_iter().find(|mode| mode.key() == key)
    }

    pub fn is_zen(self) -> bool {
        self == Self::Zen
    }

    pub fn is_race(self) -> bool {
        self == Self::Race
    }

    /// A gun on the roof, and the upgrades and reactor that go with it.
    pub fn has_weapons(self) -> bool {
        self == Self::Adventure
    }

    pub fn has_enemies(self) -> bool {
        self == Self::Adventure
    }

    /// Scrap, shops and repairs.
    pub fn has_trade(self) -> bool {
        self == Self::Adventure
    }

    pub fn takes_damage(self) -> bool {
        self == Self::Adventure
    }

    /// Whether the player's car is put together from parts, and not one of
    /// the whole models.
    pub fn has_parts(self) -> bool {
        self == Self::Adventure
    }

    /// Whether a game can be saved and continued later.
    pub fn saves(self) -> bool {
        self != Self::Race
    }

    /// Whether photos go into the journal (`journal`).
    pub fn has_journal(self) -> bool {
        self == Self::Zen
    }

    /// Whether utilities can be swapped during play.
    pub fn refits(self) -> bool {
        self != Self::Race
    }
}

/// Run conditions on the current mode.
/// Guns that shoot: also in the races that have them.
pub(crate) fn with_weapons(mode: Res<GameMode>, entry: Res<RaceEntry>) -> bool {
    mode.has_weapons() || (mode.is_race() && entry.0.kind.armed())
}

pub(crate) fn with_enemies(mode: Res<GameMode>) -> bool {
    mode.has_enemies()
}

pub(crate) fn with_trade(mode: Res<GameMode>) -> bool {
    mode.has_trade()
}

pub(crate) fn racing(mode: Res<GameMode>) -> bool {
    mode.is_race()
}

/// How hard enemies press the player.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Threat {
    Calm,
    #[default]
    Normal,
    Relentless,
}

impl Threat {
    pub const ALL: [Self; 3] = [Self::Calm, Self::Normal, Self::Relentless];

    pub const fn key(self) -> &'static str {
        match self {
            Self::Calm => "calm",
            Self::Normal => "normal",
            Self::Relentless => "relentless",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|threat| threat.key() == key)
    }

    /// How fast enemies arrive and grow stronger, as a multiple of normal.
    pub(crate) const fn pace(self) -> f32 {
        match self {
            Self::Calm => 0.5,
            Self::Normal => 1.0,
            Self::Relentless => 2.0,
        }
    }
}

/// What the player chose for a drive. Saved with it.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DriveRules {
    pub threat: Threat,
    /// Weather that stays for the whole drive; `None` lets it change.
    pub weather: Option<WeatherKind>,
}

/// What the player set up in the garage for the next new game. Saves, zen
/// and some races bring a build of their own.
#[derive(Resource, Clone, Copy, Debug, PartialEq, Eq)]
pub struct GameSetup {
    /// One per mode, so a car picked for one is not taken into another.
    adventure: VehicleBuild,
    zen: VehicleBuild,
    /// The car for races, where the points of the fighting stats stay
    /// spent as the model has them and do not show.
    race: VehicleBuild,
    pub rules: DriveRules,
}

impl Default for GameSetup {
    fn default() -> Self {
        Self {
            adventure: VehicleBuild::refitted(CustomCar::default()),
            zen: VehicleBuild::default(),
            race: VehicleBuild::default(),
            rules: DriveRules::default(),
        }
    }
}

impl GameSetup {
    pub fn build(&self, mode: GameMode) -> &VehicleBuild {
        match mode {
            GameMode::Adventure => &self.adventure,
            GameMode::Race => &self.race,
            GameMode::Zen => &self.zen,
        }
    }

    pub fn build_mut(&mut self, mode: GameMode) -> &mut VehicleBuild {
        match mode {
            GameMode::Adventure => &mut self.adventure,
            GameMode::Race => &mut self.race,
            GameMode::Zen => &mut self.zen,
        }
    }
}
