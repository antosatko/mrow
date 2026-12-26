//! Parsing console lines: the commands, what each takes, and the ranges
//! their numbers are kept in.

use bevy::prelude::*;

use super::refit::{Refit, parse_paint, parse_part};
use crate::{
    audio::{Movement, Sfx},
    hunters::Caller,
    particles::Show,
    parts::PartSlot,
    ships::{Fitting, RaftTask},
    swamp::GhostOrder,
    terrain::{Biome, LandmarkKind, MAP_SPAN, Sight, SiteKind, TownKind, Trade},
    utilities::Utility,
    vehicle::VehicleModel,
    weapons::Upgrade,
    weather::WeatherKind,
};

/// Side of the square `map` exports when no size is given, in metres.
const MAP_DEFAULT: f32 = 1024.0;
/// Fastest `speed` sets, in km/h.
const MAX_SPEED: f32 = 1000.0;
/// Slowest and fastest `time` runs the game. Much faster would need more
/// physics steps per frame than a frame has time for.
const TIME_SCALE: (f32, f32) = (0.05, 3.0);
/// Most enemies one `spawn` asks for, and copies one `give` adds.
const MAX_SPAWN: usize = 10;
const MAX_GIVE: usize = 50;
/// Scrap `scrap` adds when no amount is given, and the most it adds.
const SCRAP_DEFAULT: usize = 500;
const MAX_SCRAP: usize = 100_000;

/// The commands, in the order `help` lists them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandName {
    Help,
    Tp,
    Pos,
    Map,
    Seed,
    Speed,
    Time,
    Repair,
    Car,
    Part,
    Paint,
    God,
    Give,
    Util,
    Scrap,
    Enemies,
    Spawn,
    Siege,
    Kill,
    Weather,
    Hour,
    Hear,
    Fx,
    Fireflies,
    Ghost,
    Raft,
    Freecam,
    Tune,
    Stop,
    Clear,
}

impl CommandName {
    pub const ALL: [Self; 30] = [
        Self::Help,
        Self::Tp,
        Self::Pos,
        Self::Map,
        Self::Seed,
        Self::Speed,
        Self::Time,
        Self::Repair,
        Self::Car,
        Self::Part,
        Self::Paint,
        Self::God,
        Self::Give,
        Self::Util,
        Self::Scrap,
        Self::Enemies,
        Self::Spawn,
        Self::Siege,
        Self::Kill,
        Self::Weather,
        Self::Hour,
        Self::Hear,
        Self::Fx,
        Self::Fireflies,
        Self::Ghost,
        Self::Raft,
        Self::Freecam,
        Self::Tune,
        Self::Stop,
        Self::Clear,
    ];

    /// The word typed, which is also its key in the strings.
    pub const fn id(self) -> &'static str {
        match self {
            Self::Help => "help",
            Self::Tp => "tp",
            Self::Pos => "pos",
            Self::Map => "map",
            Self::Seed => "seed",
            Self::Speed => "speed",
            Self::Time => "time",
            Self::Repair => "repair",
            Self::Car => "car",
            Self::Part => "part",
            Self::Paint => "paint",
            Self::God => "god",
            Self::Give => "give",
            Self::Util => "util",
            Self::Scrap => "scrap",
            Self::Enemies => "enemies",
            Self::Spawn => "spawn",
            Self::Siege => "siege",
            Self::Kill => "kill",
            Self::Weather => "weather",
            Self::Hour => "hour",
            Self::Hear => "hear",
            Self::Fx => "fx",
            Self::Fireflies => "fireflies",
            Self::Ghost => "ghost",
            Self::Raft => "raft",
            Self::Freecam => "freecam",
            Self::Tune => "tune",
            Self::Stop => "stop",
            Self::Clear => "clear",
        }
    }
}

/// Where `tp` can go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TeleportTarget {
    Biome(Biome),
    Place(SiteKind),
    River,
    /// The bank of a river wide enough for a city to stand on.
    BigRiver,
    /// The shore of a lake.
    Lake,
    /// The pier on the shore of the Spires.
    Pier,
    /// The end of that pier, facing the ships off it.
    Ships,
    /// Before the door of the nearest lighthouse of the Reefs.
    Lighthouse,
    /// At the harpoon gun on the nearest earth pier of the Reefs, facing the
    /// wrecks.
    Harpoon,
    Road,
    /// Down the road from a ramp truck, lined up for the jump.
    Ramp,
    /// Down the road from a rest site.
    Rest,
    /// Down the road from a tunnel, facing it.
    Tunnel,
    /// The yard of a railway station, facing its building.
    Railway,
    /// A railway station with a line on to both sides.
    Junction,
    /// The foot of a mountain road, facing up it.
    Climb,
    /// The nearest patch of mud.
    Mud,
    /// A way into the nearest town of this kind.
    Town(TownKind),
    /// Something in the nearest town that has it.
    Sight(Sight),
    /// In front of the nearest landmark of this kind, facing it.
    Landmark(LandmarkKind),
}

impl TeleportTarget {
    pub const ALL: [Self; 38] = [
        Self::Biome(Biome::Meadow),
        Self::Biome(Biome::Forest),
        Self::Biome(Biome::Rocky),
        Self::Biome(Biome::Spires),
        Self::Biome(Biome::Farmland),
        Self::Biome(Biome::Swamp),
        Self::Biome(Biome::Reefs),
        Self::Place(SiteKind::Warehouse),
        Self::Place(SiteKind::Town),
        Self::Town(TownKind::RiverCity),
        Self::Town(TownKind::MarketTown),
        Self::Sight(Sight::Square),
        Self::Sight(Sight::Park),
        Self::Sight(Sight::Trade(Trade::Gunsmith)),
        Self::Sight(Sight::Trade(Trade::Outfitter)),
        Self::Sight(Sight::Trade(Trade::Garage)),
        Self::Place(SiteKind::GasStation),
        Self::Place(SiteKind::Farm),
        Self::Place(SiteKind::Station),
        Self::River,
        Self::BigRiver,
        Self::Lake,
        Self::Pier,
        Self::Ships,
        Self::Lighthouse,
        Self::Harpoon,
        Self::Road,
        Self::Ramp,
        Self::Rest,
        Self::Tunnel,
        Self::Railway,
        Self::Junction,
        Self::Climb,
        Self::Mud,
        Self::Landmark(LandmarkKind::Lodge),
        Self::Landmark(LandmarkKind::RadioMast),
        Self::Landmark(LandmarkKind::HuntingStand),
        Self::Landmark(LandmarkKind::Lookout),
    ];

    /// The word typed after `tp`.
    pub const fn id(self) -> &'static str {
        match self {
            Self::Biome(Biome::Meadow) => "meadow",
            Self::Biome(Biome::Forest) => "forest",
            Self::Biome(Biome::Rocky) => "rocky",
            Self::Biome(Biome::Spires) => "spires",
            Self::Biome(Biome::Farmland) => "farmland",
            Self::Biome(Biome::Swamp) => "swamp",
            Self::Biome(Biome::Reefs) => "reefs",
            Self::Place(SiteKind::Warehouse) => "warehouse",
            Self::Place(SiteKind::Town) => "town",
            Self::Town(TownKind::RiverCity) => "rivercity",
            Self::Town(TownKind::MarketTown) => "market",
            Self::Sight(Sight::Square) => "square",
            Self::Sight(Sight::Park) => "park",
            Self::Sight(Sight::Trade(Trade::Gunsmith)) => "gunsmith",
            Self::Sight(Sight::Trade(Trade::Outfitter)) => "outfitter",
            Self::Sight(Sight::Trade(Trade::Garage)) => "garage",
            Self::Place(SiteKind::GasStation) => "gas",
            Self::Place(SiteKind::Farm) => "farm",
            Self::Place(SiteKind::Station) => "station",
            Self::River => "river",
            Self::BigRiver => "bigriver",
            Self::Lake => "lake",
            Self::Pier => "pier",
            Self::Ships => "ships",
            Self::Lighthouse => "lighthouse",
            Self::Harpoon => "harpoon",
            Self::Road => "road",
            Self::Ramp => "ramp",
            Self::Rest => "rest",
            Self::Tunnel => "tunnel",
            Self::Railway => "railway",
            Self::Junction => "junction",
            Self::Climb => "climb",
            Self::Mud => "mud",
            Self::Landmark(LandmarkKind::Lodge) => "lodge",
            Self::Landmark(LandmarkKind::RadioMast) => "mast",
            Self::Landmark(LandmarkKind::HuntingStand) => "stand",
            Self::Landmark(LandmarkKind::Lookout) => "lookout",
        }
    }
}

/// What `hear` plays: a sound, or a movement of the score.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Heard {
    Sound(Sfx),
    Score(Movement),
}

/// A parsed line.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Command {
    Help(Option<CommandName>),
    Teleport(TeleportTarget),
    TeleportTo(Vec2),
    Position,
    /// Side of the square to export, in metres.
    Map(f32),
    /// Start a new drive in this world, or show this world's seed.
    Seed(Option<u32>),
    /// In km/h.
    Speed(f32),
    Time(f32),
    /// Set the durability to this share.
    Repair(f32),
    /// Swap the car driven for a stock one of this model.
    Car(VehicleModel),
    /// Fit another part or paint.
    Refit(Refit),
    /// `None` switches it over.
    God(Option<bool>),
    Enemies(Option<bool>),
    Give(Vec<Upgrade>, usize),
    /// One utility, or all of them.
    Util(Option<Utility>),
    Scrap(u32),
    Spawn(usize),
    /// Send a tank, or a helicopter.
    SpawnTank,
    SpawnHeli(Caller),
    /// Raiders attack the town the car is in.
    Siege,
    /// Wrecks every enemy, or only does each this much damage.
    Kill(Option<f32>),
    /// This weather from now on, or the usual changes again.
    Weather(Option<WeatherKind>),
    /// The day stands still at this hour, or goes by again.
    Hour(Option<f32>),
    Hear(Heard),
    /// Shows an effect ahead of the car.
    Fx(Show),
    /// Has fireflies gather near the car.
    Fireflies,
    /// Move the ghost of the swamp on.
    Ghost(GhostOrder),
    /// Sends out the raft of the nearest ship that has one, or calls it back.
    Raft(RaftTask),
    /// `None` switches it over.
    Freecam(Option<bool>),
    /// Renderer numbers to set (`tuning.rs`), or none to list them.
    Tune(Vec<(String, f32)>),
    /// Stop what runs in the background.
    Stop,
    Clear,
}

/// Why a line could not be run.
#[derive(Clone, Debug, PartialEq)]
pub enum ParseError {
    UnknownCommand(String),
    /// `tp` without a known target; holds what was typed.
    UnknownTarget(String),
    /// `give` without a single match: what was typed, and the upgrades
    /// whose names contain it.
    UnknownUpgrade(String, Vec<Upgrade>),
    UnknownUtility(String),
    /// `part` without such a part for that slot; holds what was typed.
    UnknownPart(String, PartSlot),
    /// The command needs something else after it.
    Usage(CommandName),
}

pub(super) fn parse(line: &str) -> Result<Command, ParseError> {
    let words: Vec<String> = line
        .split([' ', '\t', ','])
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect();
    let Some((command, rest)) = words.split_first() else {
        return Err(ParseError::UnknownCommand(String::new()));
    };
    let name = match command.as_str() {
        "?" => CommandName::Help,
        "teleport" => CommandName::Tp,
        word => CommandName::ALL
            .into_iter()
            .find(|name| name.id() == word)
            .ok_or_else(|| ParseError::UnknownCommand(word.to_owned()))?,
    };
    let usage = || ParseError::Usage(name);
    let first = rest.first().map(String::as_str);
    let switch = || match first {
        None => Ok(None),
        Some("on") => Ok(Some(true)),
        Some("off") => Ok(Some(false)),
        Some(_) => Err(usage()),
    };
    let count = |word: Option<&str>, most: usize| match word {
        None => Ok(1),
        Some(word) => word
            .parse::<usize>()
            .map(|count| count.clamp(1, most))
            .map_err(|_| usage()),
    };
    Ok(match name {
        CommandName::Help => Command::Help(
            first.and_then(|word| CommandName::ALL.into_iter().find(|name| name.id() == word)),
        ),
        CommandName::Tp => {
            let word = first.ok_or_else(usage)?;
            if let Some(target) = TeleportTarget::ALL.into_iter().find(|t| t.id() == word) {
                Command::Teleport(target)
            } else if let Some(x) = number(word) {
                let z = rest
                    .get(1)
                    .and_then(|word| number(word))
                    .ok_or_else(usage)?;
                Command::TeleportTo(Vec2::new(x, z))
            } else {
                return Err(ParseError::UnknownTarget(word.to_owned()));
            }
        }
        CommandName::Pos => Command::Position,
        CommandName::Map => {
            let span = match first {
                None => MAP_DEFAULT,
                Some(word) => number(word).ok_or_else(usage)?,
            };
            Command::Map(span.clamp(MAP_SPAN.0, MAP_SPAN.1))
        }
        CommandName::Seed => Command::Seed(match first {
            None => None,
            Some(word) => Some(word.parse().map_err(|_| usage())?),
        }),
        CommandName::Speed => {
            let speed = first.and_then(number).ok_or_else(usage)?;
            Command::Speed(speed.clamp(0.0, MAX_SPEED))
        }
        CommandName::Time => {
            let scale = match first {
                None => 1.0,
                Some(word) => number(word).ok_or_else(usage)?,
            };
            Command::Time(scale.clamp(TIME_SCALE.0, TIME_SCALE.1))
        }
        CommandName::Repair => Command::Repair(match first {
            None => 1.0,
            Some(word) => word
                .parse()
                .ok()
                .filter(|percent| (1.0..=100.0).contains(percent))
                .map(|percent: f32| percent / 100.0)
                .ok_or_else(usage)?,
        }),
        CommandName::Car => Command::Car(first.and_then(VehicleModel::from_key).ok_or_else(usage)?),
        CommandName::Part => Command::Refit(parse_part(rest)?.ok_or_else(usage)?),
        CommandName::Paint => Command::Refit(parse_paint(rest).ok_or_else(usage)?),
        CommandName::God => Command::God(switch()?),
        CommandName::Enemies => Command::Enemies(switch()?),
        CommandName::Give => {
            // Names have dashes, but "give heavy rounds 3" works too.
            let (names, copies) = match rest.split_last() {
                Some((last, names)) if !names.is_empty() && last.parse::<usize>().is_ok() => {
                    (names, Some(last.as_str()))
                }
                _ => (rest, None),
            };
            let word = names.join("-");
            if word.is_empty() {
                return Err(usage());
            }
            Command::Give(upgrades(&word)?, count(copies, MAX_GIVE)?)
        }
        CommandName::Util => {
            let word = rest.join("-");
            match word.as_str() {
                "" => return Err(usage()),
                "all" => Command::Util(None),
                _ => Command::Util(Some(
                    Utility::from_key(&word)
                        .or_else(|| {
                            Utility::ALL
                                .into_iter()
                                .find(|utility| utility.key().contains(&word))
                        })
                        .ok_or(ParseError::UnknownUtility(word))?,
                )),
            }
        }
        CommandName::Scrap => Command::Scrap(match first {
            None => SCRAP_DEFAULT,
            Some(_) => count(first, MAX_SCRAP)?,
        } as u32),
        CommandName::Spawn => match first {
            Some("tank") => Command::SpawnTank,
            Some("heli") => Command::SpawnHeli(Caller::Boss),
            Some("ally") => Command::SpawnHeli(Caller::Friend),
            _ => Command::Spawn(count(first, MAX_SPAWN)?),
        },
        CommandName::Siege => Command::Siege,
        CommandName::Kill => Command::Kill(match first {
            None => None,
            Some(word) => Some(
                (word.parse().ok())
                    .filter(|damage| (0.0..=1.0e6).contains(damage))
                    .ok_or_else(usage)?,
            ),
        }),
        CommandName::Raft => Command::Raft(match first {
            None => RaftTask::Out(None),
            Some("gun") => RaftTask::Out(Some(Fitting::MachineGun)),
            Some("mine") => RaftTask::Out(Some(Fitting::Mine)),
            Some("back") => RaftTask::Home,
            Some(_) => return Err(usage()),
        }),
        CommandName::Weather => Command::Weather(match first {
            Some("auto") => None,
            word => Some(
                WeatherKind::ALL
                    .into_iter()
                    .find(|kind| Some(kind.key()) == word)
                    .ok_or_else(usage)?,
            ),
        }),
        CommandName::Hour => Command::Hour(match first {
            Some("auto") => None,
            word => Some(
                word.and_then(|word| word.parse().ok())
                    .filter(|hour| (0.0..=24.0).contains(hour))
                    .ok_or_else(usage)?,
            ),
        }),
        CommandName::Hear => {
            let word = first.ok_or_else(usage)?;
            let movement = Movement::ALL.into_iter().find(|other| other.id() == word);
            Command::Hear(match movement {
                Some(movement) => Heard::Score(movement),
                None => Heard::Sound(Sfx::named(word).ok_or_else(usage)?),
            })
        }
        CommandName::Fx => Command::Fx((first.as_deref()).and_then(Show::named).ok_or_else(usage)?),
        CommandName::Fireflies => Command::Fireflies,
        CommandName::Ghost => Command::Ghost(match first {
            Some("forget") => GhostOrder::Forget,
            Some("hook") => GhostOrder::Hook,
            Some("free") => GhostOrder::Free,
            Some("parts") => GhostOrder::Parts,
            Some("engine") => GhostOrder::Engine,
            Some("bless") => GhostOrder::Bless,
            _ => return Err(usage()),
        }),
        CommandName::Freecam => Command::Freecam(switch()?),
        CommandName::Tune => Command::Tune(
            rest.chunks(2)
                .map(|pair| match pair {
                    [name, value] => Some((name.clone(), number(value)?)),
                    _ => None,
                })
                .collect::<Option<_>>()
                .ok_or_else(usage)?,
        ),
        CommandName::Stop => Command::Stop,
        CommandName::Clear => Command::Clear,
    })
}

fn number(word: &str) -> Option<f32> {
    word.parse().ok().filter(|value: &f32| value.is_finite())
}

/// The upgrades `word` names: all of them, the one called that, or the only
/// one whose name contains it.
fn upgrades(word: &str) -> Result<Vec<Upgrade>, ParseError> {
    if word == "all" {
        return Ok(Upgrade::ALL.to_vec());
    }
    if let Some(upgrade) = Upgrade::from_key(word) {
        return Ok(vec![upgrade]);
    }
    let matches: Vec<Upgrade> = Upgrade::ALL
        .into_iter()
        .filter(|upgrade| upgrade.key().contains(word))
        .collect();
    if matches.len() == 1 {
        Ok(matches)
    } else {
        Err(ParseError::UnknownUpgrade(word.to_owned(), matches))
    }
}
