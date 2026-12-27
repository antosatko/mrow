//! The kinds of races, and what follows from each.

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
    /// From high up on wings, touching the ground only so often.
    Glide,
    /// From high up without an engine.
    Coast,
    /// Over the sea, skipping off the water.
    Skips,
    /// By road against rivals, with guns.
    Armed,
    /// By road, with another car for each part of the way.
    Relay,
    /// A long way by road, through a night.
    Journey,
}

impl RaceKind {
    /// Every kind, all of which the player's own race can be.
    pub const ALL: [Self; 22] = [
        Self::TimedRun,
        Self::CrossCountry,
        Self::RoadRace,
        Self::Circuit,
        Self::LastCar,
        Self::Train,
        Self::Chased,
        Self::Stowaway,
        Self::Duel,
        Self::Spotlight,
        Self::Tank,
        Self::Signal,
        Self::NoBrakes,
        Self::Harvest,
        Self::Hounds,
        Self::Downhill,
        Self::Glide,
        Self::Skips,
        Self::Coast,
        Self::Armed,
        Self::Relay,
        Self::Journey,
    ];

    /// Whether its world decides how long it is.
    pub const fn fixed_length(self) -> bool {
        self.laps()
            || self.rails()
            || matches!(
                self,
                Self::Signal | Self::Downhill | Self::Harvest | Self::Skips
            )
    }

    /// Whether it is run against other cars, or can be.
    pub const fn has_rivals(self) -> bool {
        self.laps()
            || matches!(
                self,
                Self::TimedRun
                    | Self::CrossCountry
                    | Self::RoadRace
                    | Self::Tank
                    | Self::Downhill
                    | Self::Armed
                    | Self::Relay
                    | Self::Journey
            )
    }

    /// Whether only the car it brings will do.
    pub const fn brings_car(self) -> bool {
        matches!(
            self,
            Self::Stowaway | Self::NoBrakes | Self::Glide | Self::Skips | Self::Coast | Self::Relay
        )
    }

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
            Self::Glide => "glide",
            Self::Coast => "coast",
            Self::Skips => "skips",
            Self::Armed => "armed",
            Self::Relay => "relay",
            Self::Journey => "journey",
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

    /// Whether cars have guns in it (`race/armed.rs`).
    pub const fn armed(self) -> bool {
        matches!(self, Self::Armed)
    }

    /// Whether it goes round a loop.
    pub const fn laps(self) -> bool {
        matches!(self, Self::Circuit | Self::LastCar)
    }
}
