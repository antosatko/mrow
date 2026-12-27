//! How a race can end, and what its own rules tell the player on the way.

use mrow_core::storage::Storage;

use super::{Challenge, Race, RaceKind, RacePhase, RaceRecords, harvest};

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
    /// The ghost was there first.
    Ghost,
    /// Too long out of the searchlight.
    Dark,
    /// Too slow for too long, with a bomb in the back.
    Blown,
    /// Held fast between the raiders.
    Boxed,
    /// Shot to pieces by the tank, or by warships.
    Shot,
    Shelled,
    /// Wrecked by raiders.
    Rammed,
    /// Came down once too often.
    Landed,
}

/// What a race's own rules have to say to the player as it goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RaceNote {
    /// Metres to the front of the train.
    TrainBehind(f32),
    /// The same, as thrown points hold it up.
    HeldUp(f32),
    Derailed,
    /// Seconds left to get back onto the tracks.
    OffTrack(f32),
    /// Seconds spent on the roof so far.
    OnRoof(f32),
    OffRoof,
    /// Metres between the ghost and the player.
    GhostAhead(f32),
    GhostBehind(f32),
    InTheLight,
    /// Metres back to the light.
    InTheDark(f32),
    /// Seconds until the raiders are let loose.
    HeadStart(f32),
    /// Metres to the nearest of them.
    PackBehind(f32),
    PackLost,
    /// The share of the harvest that is ruined, and the hits in a quick row.
    Ruined {
        share: f32,
        hits: u32,
    },
    /// Metres back to the tank, and on to it.
    TankBehind(f32),
    TankAhead(f32),
    /// Out of time in the dark, and shot at until hit.
    UnderFire,
    /// The least speed, in m/s, and the seconds left to get back to it.
    StayAbove(f32),
    SpeedUp {
        least: f32,
        left: f32,
    },
    /// How often the ground may still be touched.
    Landings(u32),
    /// Seconds until the engine runs again.
    Stalled(f32),
    /// Seconds left to break out from between them.
    BoxedIn(f32),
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

/// Closes the race with the player in `place`, and keeps what it improved.
pub(super) fn end(
    race: &mut Race,
    challenge: &Challenge,
    storage: &Storage,
    records: &mut RaceRecords,
    time: Result<f32, Loss>,
    place: usize,
) {
    let loss = time.err().unwrap_or_default();
    let time = time.ok();
    let medal = match time {
        // By how whole the car is.
        Some(_) if challenge.kind == RaceKind::Harvest => {
            let index = harvest::WHOLE.iter().position(|least| race.whole >= *least);
            medal(0.0, index.unwrap_or(2) + 1, None)
        }
        Some(time) => medal(time, place, race.targets),
        // Being out third of eight is worth something too.
        None if race.cut.is_some() => medal(0.0, place, None),
        None => None,
    };
    let best = records.get(challenge).map(|record| record.time);
    let record = match time {
        Some(time) if !challenge.is_custom() => records.enter(storage, challenge, time, medal),
        _ => false,
    };
    race.place = place;
    race.phase = RacePhase::Over(RaceOutcome {
        time,
        place,
        field: if race.ranked { race.field } else { 1 },
        medal,
        best,
        record,
        loss,
    });
}

/// By time in a race against the clock, else by place.
fn medal(time: f32, place: usize, targets: Option<[f32; 3]>) -> Option<Medal> {
    const MEDALS: [Medal; 3] = [Medal::Gold, Medal::Silver, Medal::Bronze];
    let index = match targets {
        Some(targets) => targets.iter().position(|limit| time <= *limit)?,
        None => place - 1,
    };
    MEDALS.get(index).copied()
}
