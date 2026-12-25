//! The kinds of fixture and what each is like: its models' name, weight,
//! toughness, sound, how far it is drawn, and its lamp.

use bevy::prelude::*;

use crate::{audio::Sfx, terrain::glow::Glows};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Fixture {
    // Roads.
    Pole,
    UtilityBox,
    Barrier,
    Tyre,
    CrossingSign,
    CrossingPost,
    // Railway stations.
    StationLamp,
    StationFence,
    StationBoard,
    // Farms.
    Tractor,
    Trailer,
    HayWagon,
    Silo,
    Windmill,
    FarmStand,
    Barrel,
    Crate,
    Sacks,
    GasBottle,
    Generator,
    Jerrycan,
    // Landmarks (`landmarks.rs`).
    Lodge,
    FirePit,
    Stump,
    Log,
    RadioMast,
    HuntingStand,
    Lookout,
    // Ground cover (`cover.rs`).
    Fern,
    Weeds,
    Flowers,
    Branches,
    MossRock,
    // Towns (`towns/streetscape.rs`, `parks.rs`, `gardens.rs`).
    StreetLamp,
    TownBench,
    LitterBin,
    Bollard,
    Planter,
    FlowerBed,
    GardenFence,
    ParkFence,
    Hedge,
    GatePost,
    Bandstand,
    Statue,
    Swings,
    Slide,
    BusShelter,
    PhoneBox,
    PostBox,
    CafeTable,
    BikeRack,
    Signpost,
    Topiary,
    ParkedCar,
    // The sea road over the Spires (`spires/wayside.rs`).
    SeaLantern,
    ParapetLantern,
    RuneStone,
    Cairn,
    WayShrine,
    Rowboat,
    SerpentPillar,
    SeaJaws,
    Pier,
    PierHead,
    // The Reefs' headland (`reefs/layout.rs`).
    OilStore,
    FogHorn,
    SignalMast,
    OldBuoy,
    SeaWall,
    // The swamps (`marsh_cover.rs`).
    LilyPads,
    Sedge,
    MarshPlants,
    GlowMushrooms,
    GlowPlants,
    MossyLog,
}

impl Fixture {
    pub(super) const ALL: [Self; 76] = [
        Self::Pole,
        Self::UtilityBox,
        Self::Barrier,
        Self::Tyre,
        Self::CrossingSign,
        Self::CrossingPost,
        Self::StationLamp,
        Self::StationFence,
        Self::StationBoard,
        Self::Tractor,
        Self::Trailer,
        Self::HayWagon,
        Self::Silo,
        Self::Windmill,
        Self::FarmStand,
        Self::Barrel,
        Self::Crate,
        Self::Sacks,
        Self::GasBottle,
        Self::Generator,
        Self::Jerrycan,
        Self::Lodge,
        Self::FirePit,
        Self::Stump,
        Self::Log,
        Self::RadioMast,
        Self::HuntingStand,
        Self::Lookout,
        Self::Fern,
        Self::Weeds,
        Self::Flowers,
        Self::Branches,
        Self::MossRock,
        Self::StreetLamp,
        Self::TownBench,
        Self::LitterBin,
        Self::Bollard,
        Self::Planter,
        Self::FlowerBed,
        Self::GardenFence,
        Self::ParkFence,
        Self::Hedge,
        Self::GatePost,
        Self::Bandstand,
        Self::Statue,
        Self::Swings,
        Self::Slide,
        Self::BusShelter,
        Self::PhoneBox,
        Self::PostBox,
        Self::CafeTable,
        Self::BikeRack,
        Self::Signpost,
        Self::Topiary,
        Self::ParkedCar,
        Self::SeaLantern,
        Self::ParapetLantern,
        Self::RuneStone,
        Self::Cairn,
        Self::WayShrine,
        Self::Rowboat,
        Self::SerpentPillar,
        Self::SeaJaws,
        Self::Pier,
        Self::PierHead,
        Self::OilStore,
        Self::FogHorn,
        Self::SignalMast,
        Self::OldBuoy,
        Self::SeaWall,
        Self::LilyPads,
        Self::Sedge,
        Self::MarshPlants,
        Self::GlowMushrooms,
        Self::GlowPlants,
        Self::MossyLog,
    ];

    /// The name of its model files (see `assets/props/CREDITS.md`).
    pub(super) fn model_name(self) -> &'static str {
        match self {
            Self::Pole => "pole",
            Self::UtilityBox => "utility-box",
            Self::Barrier => "barrier",
            Self::Tyre => "tyre",
            Self::CrossingSign => "crossing-sign",
            Self::CrossingPost => "crossing-post",
            Self::StationLamp => "station-lamp",
            Self::StationFence => "station-fence",
            Self::StationBoard => "station-board",
            Self::Tractor => "tractor",
            Self::Trailer => "trailer",
            Self::HayWagon => "hay-wagon",
            Self::Silo => "silo",
            Self::Windmill => "windmill",
            Self::FarmStand => "farm-stand",
            Self::Barrel => "barrel",
            Self::Crate => "crate",
            Self::Sacks => "sacks",
            Self::GasBottle => "gas-bottle",
            Self::Generator => "generator",
            Self::Jerrycan => "jerrycan",
            Self::Lodge => "lodge",
            Self::FirePit => "fire-pit",
            Self::Stump => "stump",
            Self::Log => "log",
            Self::RadioMast => "radio-mast",
            Self::HuntingStand => "hunting-stand",
            Self::Lookout => "lookout",
            Self::Fern => "fern",
            Self::Weeds => "weeds",
            Self::Flowers => "flowers",
            Self::Branches => "branches",
            Self::MossRock => "moss-rock",
            Self::StreetLamp => "street-lamp",
            Self::TownBench => "town-bench",
            Self::LitterBin => "litter-bin",
            Self::Bollard => "bollard",
            Self::Planter => "planter",
            Self::FlowerBed => "flower-bed",
            Self::GardenFence => "garden-fence",
            Self::ParkFence => "park-fence",
            Self::Hedge => "hedge",
            Self::GatePost => "gate-post",
            Self::Bandstand => "bandstand",
            Self::Statue => "statue",
            Self::Swings => "swings",
            Self::Slide => "slide",
            Self::BusShelter => "bus-shelter",
            Self::PhoneBox => "phone-box",
            Self::PostBox => "post-box",
            Self::CafeTable => "cafe-table",
            Self::BikeRack => "bike-rack",
            Self::Signpost => "signpost",
            Self::Topiary => "topiary",
            Self::ParkedCar => "parked-car",
            Self::SeaLantern => "sea-lantern",
            Self::ParapetLantern => "parapet-lantern",
            Self::RuneStone => "rune-stone",
            Self::Cairn => "cairn",
            Self::WayShrine => "way-shrine",
            Self::Rowboat => "rowboat",
            Self::SerpentPillar => "serpent-pillar",
            Self::SeaJaws => "sea-jaws",
            Self::Pier => "pier",
            Self::PierHead => "pier-head",
            Self::OilStore => "oil-store",
            Self::FogHorn => "fog-horn",
            Self::SignalMast => "signal-mast",
            Self::OldBuoy => "old-buoy",
            Self::SeaWall => "sea-wall",
            Self::LilyPads => "lily-pads",
            Self::Sedge => "sedge",
            Self::MarshPlants => "marsh-plants",
            Self::GlowMushrooms => "glow-mushrooms",
            Self::GlowPlants => "glow-plants",
            Self::MossyLog => "mossy-log",
        }
    }

    /// Whether it stands solid like a building instead of being knocked
    /// over.
    pub(super) fn solid(self) -> bool {
        matches!(
            self,
            Self::UtilityBox
                | Self::Barrier
                | Self::Tractor
                | Self::Trailer
                | Self::HayWagon
                | Self::Silo
                | Self::Windmill
                | Self::FarmStand
                | Self::Lodge
                | Self::FirePit
                | Self::RadioMast
                | Self::HuntingStand
                | Self::Lookout
                | Self::Bandstand
                | Self::Statue
                | Self::GatePost
                | Self::RuneStone
                | Self::WayShrine
                | Self::Rowboat
                | Self::SerpentPillar
                | Self::SeaJaws
                | Self::Pier
                | Self::PierHead
                | Self::OilStore
                | Self::FogHorn
                | Self::SignalMast
                | Self::OldBuoy
                | Self::SeaWall
        )
    }

    /// Mass of a light fixture, and the share of the car's speed hitting it
    /// costs.
    pub(in crate::terrain) fn impact(self) -> (f32, f32) {
        match self {
            Self::Pole => (300.0, 0.1),
            Self::Tyre => (12.0, 0.008),
            Self::CrossingSign => (90.0, 0.04),
            Self::CrossingPost => (12.0, 0.006),
            Self::StationLamp => (90.0, 0.04),
            Self::StationFence => (35.0, 0.015),
            Self::StationBoard => (50.0, 0.025),
            Self::Barrel => (60.0, 0.03),
            Self::Crate => (25.0, 0.012),
            Self::Sacks => (120.0, 0.03),
            Self::GasBottle => (30.0, 0.01),
            Self::Generator => (70.0, 0.025),
            Self::Jerrycan => (10.0, 0.004),
            Self::Stump => (150.0, 0.05),
            Self::Log | Self::MossyLog => (90.0, 0.03),
            Self::MossRock => (400.0, 0.15),
            Self::StreetLamp => (110.0, 0.04),
            Self::TownBench => (45.0, 0.015),
            Self::LitterBin | Self::Bollard => (30.0, 0.01),
            Self::Planter | Self::FlowerBed => (160.0, 0.04),
            Self::GardenFence => (35.0, 0.012),
            Self::ParkFence => (60.0, 0.02),
            Self::Hedge => (60.0, 0.02),
            Self::Swings | Self::Slide => (130.0, 0.05),
            Self::BusShelter => (260.0, 0.09),
            Self::PhoneBox => (220.0, 0.07),
            Self::PostBox => (90.0, 0.03),
            Self::CafeTable => (25.0, 0.008),
            Self::BikeRack | Self::Topiary | Self::Signpost => (45.0, 0.018),
            Self::SeaLantern => (90.0, 0.03),
            Self::ParapetLantern => (40.0, 0.01),
            Self::Cairn => (400.0, 0.12),
            _ => (1000.0, 0.0),
        }
    }

    /// Weapon damage a light fixture takes before it falls.
    pub(in crate::terrain) fn toughness(self) -> f32 {
        if let Some((damage, _)) = self.sturdiness() {
            return damage;
        }
        match self {
            Self::Barrel | Self::Generator | Self::Sacks => 10.0,
            Self::MossRock | Self::Cairn => 60.0,
            Self::Pole => 25.0,
            Self::CrossingSign | Self::StationLamp | Self::StreetLamp => 15.0,
            Self::ParkedCar => 60.0,
            Self::BusShelter | Self::PhoneBox => 25.0,
            Self::StationFence | Self::StationBoard => 8.0,
            _ => 5.0,
        }
    }

    /// The sound of knocking it over, and its loudness.
    pub(in crate::terrain) fn sound(self) -> (Sfx, f32) {
        match self {
            Self::Crate
            | Self::Stump
            | Self::Log
            | Self::MossyLog
            | Self::TownBench
            | Self::GardenFence => (Sfx::HitWood, 0.5),
            Self::Hedge | Self::Topiary | Self::FlowerBed => (Sfx::Foliage, 0.8),
            Self::ParkedCar | Self::BusShelter => (Sfx::HitMetal, 1.0),
            Self::Pole => (Sfx::HitWood, 0.9),
            Self::Sacks | Self::Tyre => (Sfx::HitDirt, 0.8),
            Self::MossRock | Self::Cairn => (Sfx::HitRock, 0.6),
            Self::RuneStone | Self::SerpentPillar | Self::Statue => (Sfx::HitRock, 1.0),
            Self::GatePost | Self::Barrier | Self::FirePit => (Sfx::HitRock, 1.0),
            Self::OilStore | Self::SeaWall => (Sfx::HitRock, 1.0),
            Self::WayShrine | Self::Rowboat | Self::FarmStand => (Sfx::HitWood, 1.0),
            Self::HuntingStand | Self::HayWagon | Self::Bandstand => (Sfx::HitWood, 1.0),
            Self::SeaLantern => (Sfx::HitWood, 0.7),
            _ => (Sfx::HitMetal, 0.5),
        }
    }

    /// Whether it is made of wood, for what shots throw up.
    pub(crate) fn wooden(self) -> bool {
        matches!(
            self,
            Self::Pole
                | Self::Crate
                | Self::FarmStand
                | Self::Lodge
                | Self::Stump
                | Self::Log
                | Self::MossyLog
                | Self::HuntingStand
                | Self::Lookout
                | Self::TownBench
                | Self::GardenFence
                | Self::SeaLantern
                | Self::WayShrine
                | Self::Rowboat
        )
    }

    /// Whether it is ground cover the car passes through: no body at all.
    pub(super) fn cover(self) -> bool {
        matches!(
            self,
            Self::Fern
                | Self::Weeds
                | Self::Flowers
                | Self::Branches
                | Self::LilyPads
                | Self::Sedge
                | Self::MarshPlants
                | Self::GlowMushrooms
                | Self::GlowPlants
        )
    }

    /// How far from the camera it is drawn, if not as far as the land.
    pub(super) fn reach(self) -> Option<f32> {
        match self {
            Self::MossRock | Self::Sedge => Some(70.0),
            // Seen glowing from afar.
            Self::GlowMushrooms | Self::GlowPlants | Self::MossyLog => Some(90.0),
            _ if self.cover() => Some(45.0),
            Self::Bollard | Self::LitterBin | Self::CafeTable | Self::BikeRack => Some(90.0),
            Self::PostBox | Self::Signpost | Self::Planter | Self::Topiary => Some(110.0),
            Self::TownBench | Self::FlowerBed | Self::Swings | Self::Slide => Some(130.0),
            Self::GardenFence | Self::ParkFence | Self::Hedge => Some(150.0),
            Self::StreetLamp | Self::ParkedCar | Self::BusShelter | Self::PhoneBox => Some(220.0),
            _ => None,
        }
    }

    /// The light its look `variant` gives by night of itself.
    pub(super) fn glow(self, variant: usize) -> Option<Glows> {
        let (tint, strength) = match self {
            Self::GlowMushrooms => (Vec3::new(0.2, 0.95, 0.72), 1.0),
            Self::GlowPlants => (Vec3::new(0.42, 0.6, 1.0), 0.6),
            // Its fungi.
            Self::MossyLog if variant == 1 => (Vec3::new(0.2, 0.95, 0.72), 0.5),
            _ => return None,
        };
        Some(Glows { tint, strength })
    }

    /// Whether its lamp lights the sea road, in mist day and night.
    pub(super) fn by_the_sea_road(self) -> bool {
        matches!(
            self,
            Self::SeaLantern | Self::ParapetLantern | Self::WayShrine | Self::PierHead
        )
    }

    pub(super) fn index(self) -> usize {
        self as usize
    }

    /// Where its lamp shines from, just clear of the glass, and which part
    /// of its models the glass is.
    pub(super) const fn lamp(self) -> Option<(Vec3, usize)> {
        match self {
            Self::StationLamp => Some((Vec3::new(0.0, 3.2, 0.68), 0)),
            Self::StreetLamp => Some((Vec3::new(0.0, 4.1, 0.0), 2)),
            Self::RadioMast => Some((Vec3::new(0.0, 24.1, 0.0), 5)),
            Self::SeaLantern => Some((Vec3::new(0.62, 2.52, 0.0), 0)),
            Self::ParapetLantern => Some((Vec3::new(0.0, 0.62, 0.0), 0)),
            Self::WayShrine => Some((Vec3::new(0.75, 1.25, 0.0), 0)),
            Self::PierHead => Some((Vec3::new(38.8, 3.9, 6.6), 0)),
            _ => None,
        }
    }
}
