//! What the journal has entries for: subjects, by category.

/// A page of the journal.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Category {
    /// Landmarks, places of interest and towns.
    #[default]
    Places,
    /// What there is on roads and railways.
    Ways,
    Sky,
    Land,
    /// The Spires and the Reefs.
    Coast,
}

impl Category {
    /// Every category, in the order the journal shows them.
    pub const ALL: [Self; 5] = [Self::Places, Self::Ways, Self::Sky, Self::Land, Self::Coast];

    /// Its subjects, in the order the journal shows them.
    pub fn subjects(self) -> impl Iterator<Item = Subject> {
        (Subject::ALL.into_iter()).filter(move |subject| subject.category() == self)
    }
}

/// Something worth a photo, with one entry in the journal.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Subject {
    #[default]
    Lodge,
    RadioMast,
    HuntingStand,
    Lookout,
    ForecastStation,
    Farm,
    GasStation,
    Warehouse,
    RiverCity,
    MarketTown,
    Train,
    RailStation,
    LevelCrossing,
    RampTruck,
    RestSite,
    LowSun,
    Moon,
    Fog,
    Rain,
    Storm,
    Snow,
    Forest,
    Scrubland,
    Farmland,
    Swamp,
    River,
    Lake,
    Peaks,
    Spires,
    Waterfall,
    Ships,
    Reefs,
    Lighthouse,
    Wrecks,
}

impl Subject {
    pub const ALL: [Self; 34] = [
        Self::Lodge,
        Self::RadioMast,
        Self::HuntingStand,
        Self::Lookout,
        Self::ForecastStation,
        Self::Farm,
        Self::GasStation,
        Self::Warehouse,
        Self::RiverCity,
        Self::MarketTown,
        Self::Train,
        Self::RailStation,
        Self::LevelCrossing,
        Self::RampTruck,
        Self::RestSite,
        Self::LowSun,
        Self::Moon,
        Self::Fog,
        Self::Rain,
        Self::Storm,
        Self::Snow,
        Self::Forest,
        Self::Scrubland,
        Self::Farmland,
        Self::Swamp,
        Self::River,
        Self::Lake,
        Self::Peaks,
        Self::Spires,
        Self::Waterfall,
        Self::Ships,
        Self::Reefs,
        Self::Lighthouse,
        Self::Wrecks,
    ];

    /// Stable id for strings, `journal.txt` and the picture's file.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Lodge => "lodge",
            Self::RadioMast => "radio-mast",
            Self::HuntingStand => "hunting-stand",
            Self::Lookout => "lookout",
            Self::ForecastStation => "forecast-station",
            Self::Farm => "farm",
            Self::GasStation => "gas-station",
            Self::Warehouse => "warehouse",
            Self::RiverCity => "river-city",
            Self::MarketTown => "market-town",
            Self::Train => "train",
            Self::RailStation => "rail-station",
            Self::LevelCrossing => "level-crossing",
            Self::RampTruck => "ramp-truck",
            Self::RestSite => "rest-site",
            Self::LowSun => "low-sun",
            Self::Moon => "moon",
            Self::Fog => "fog",
            Self::Rain => "rain",
            Self::Storm => "storm",
            Self::Snow => "snow",
            Self::Forest => "forest",
            Self::Scrubland => "scrubland",
            Self::Farmland => "farmland",
            Self::Swamp => "swamp",
            Self::River => "river",
            Self::Lake => "lake",
            Self::Peaks => "peaks",
            Self::Spires => "spires",
            Self::Waterfall => "waterfall",
            Self::Ships => "ships",
            Self::Reefs => "reefs",
            Self::Lighthouse => "lighthouse",
            Self::Wrecks => "wrecks",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|subject| subject.key() == key)
    }

    pub const fn category(self) -> Category {
        match self {
            Self::Lodge
            | Self::RadioMast
            | Self::HuntingStand
            | Self::Lookout
            | Self::ForecastStation
            | Self::Farm
            | Self::GasStation
            | Self::Warehouse
            | Self::RiverCity
            | Self::MarketTown => Category::Places,
            Self::Train
            | Self::RailStation
            | Self::LevelCrossing
            | Self::RampTruck
            | Self::RestSite => Category::Ways,
            Self::LowSun | Self::Moon | Self::Fog | Self::Rain | Self::Storm | Self::Snow => {
                Category::Sky
            }
            Self::Forest
            | Self::Scrubland
            | Self::Farmland
            | Self::Swamp
            | Self::River
            | Self::Lake
            | Self::Peaks => Category::Land,
            Self::Spires
            | Self::Waterfall
            | Self::Ships
            | Self::Reefs
            | Self::Lighthouse
            | Self::Wrecks => Category::Coast,
        }
    }
}
