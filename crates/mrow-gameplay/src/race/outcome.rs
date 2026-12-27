//! How a race can end, and what its own rules tell the player on the way.

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Medal {
    Bronze,
    Silver,
    Gold,
}

impl Medal {
    pub const fn key(self) -> &'static str {
        match self {
            Self::Bronze => "bronze",
            Self::Silver => "silver",
            Self::Gold => "gold",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        [Self::Bronze, Self::Silver, Self::Gold]
            .into_iter()
            .find(|medal| medal.key() == key)
    }
}

/// What puts the player out of a race.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Loss {
    #[default]
    Clock,
    /// Last when the time came.
    Last,
    /// The train was there first, ran them over, or arrived without them.
    Train,
    Caught,
    OffTracks,
    LeftBehind,
}

/// What a race's own rules have to say to the player as it goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RaceNote {
    /// Metres to the front of the train.
    TrainBehind(f32),
    /// Seconds left to get back onto the tracks.
    OffTrack(f32),
    /// Seconds spent on the roof so far.
    OnRoof(f32),
    OffRoof,
}

/// How a race's own rules decide it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Verdict {
    Lost(Loss),
    /// With this time.
    Won(f32),
}

/// How a race ended for the player.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RaceOutcome {
    /// Seconds taken, or `None` if the clock ran out first.
    pub time: Option<f32>,
    /// Place among `field` cars.
    pub place: usize,
    pub field: usize,
    pub medal: Option<Medal>,
    /// What it was lost by, without a time.
    pub loss: Loss,
    /// The best time before this race, and whether this one beat it.
    pub best: Option<f32>,
    pub record: bool,
}
