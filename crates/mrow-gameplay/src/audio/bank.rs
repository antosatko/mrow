//! The bank of sound files (`assets/audio/`, built by `tools/make_sounds.py`)
//! and how each sound behaves. Missing files are skipped, so the game runs
//! without them.

use bevy::{platform::collections::HashMap, prelude::*};

use super::clip::Clip;

/// Every sound the game plays from a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sfx {
    // Weapons and gadgets.
    MachineGun,
    Cannon,
    Scattergun,
    Mortar,
    RailFire,
    /// The scattergun's pump.
    Rack,
    /// A jammed machine gun venting.
    Steam,
    Explosion,
    /// Explosions and big guns, and small arms, from far off.
    FarBoom,
    FarGun,
    /// The shock pulse and the dash.
    Pulse,
    Springs,
    /// Dropping a mine.
    Deploy,
    /// A gadget switching on.
    PowerUp,
    // Impacts.
    HitWood,
    HitRock,
    HitMetal,
    HitDirt,
    /// A tree or pole meeting the ground.
    TreeFall,
    Foliage,
    Splash,
    /// The car taking a blow.
    Crash,
    /// Touching down after a jump.
    Land,
    /// The suspension taking up a bump.
    Bump,
    /// A gear change.
    Shift,
    // The world.
    Thunder,
    /// A train's horn.
    Horn,
    // The Spires.
    /// A wave striking rock.
    Breaker,
    /// Hints of what is below: a far call, a groan, a swell close by.
    Call,
    Groan,
    Swell,
    /// What is below, when it comes: its breath and growls, its roar, its
    /// leap out of the water, the bite, and its strikes.
    Growl,
    Roar,
    Breach,
    Bite,
    Lunge,
    ShipHorn,
    // The fights with the wrecks and the armoured train.
    /// A gun of either, and its shell on the way.
    NavalGun,
    Incoming,
    /// A wreck coming up off the bottom, and going back down.
    WreckWake,
    WreckSink,
    /// The bells of the captain, of the loyal and of the reckless gunboat.
    BellDeep,
    BellHigh,
    BellCracked,
    /// The slats of a signal lamp, a ship's horn for its dead, and a star
    /// shell opening.
    LampShutter,
    ShipLament,
    Flare,
    ChestOpen,
    TrainWhistle,
    TrainBrake,
    /// A carriage blowing up.
    TrainBlown,
    /// A station's clock shot to pieces.
    ClockBreak,
    /// The beat of one that is wired.
    ClockTick,
    /// A fuel pump going up.
    PumpBlast,
    /// The end of either fight.
    ScoreWon,
    // The hunters: a tank and a helicopter.
    TankGun,
    RocketFire,
    // The ghost car of the swamps.
    /// Its turrets: a hook fired, one that has caught the car, a turret shot
    /// to pieces, and a cable parting.
    HookLaunch,
    HookCaught,
    HookBreak,
    CableSnap,
    GhostArrive,
    /// Its horn, with which it speaks: it pleads, asks, mourns, or hums.
    GhostPlea,
    GhostAsk,
    GhostMourn,
    GhostHum,
    GhostAnger,
    /// Scared off.
    GhostFlee,
    /// Its engine backfiring, dying, and cranked up again. It catches 1.8 s
    /// in.
    GhostMisfire,
    GhostStall,
    GhostStart,
    /// A panel falling off it.
    GhostShed,
    GhostDefeat,
    GhostPeace,
    /// It takes a blow meant for the player.
    GhostRescue,
    /// One of its parts found, and fitted.
    PartFound,
    PartFitted,
    /// Its wreck looted.
    BodyLoot,
    /// Its blessing coming at dusk, and leaving at dawn.
    BlessingDusk,
    BlessingDawn,
    // Interface and rewards.
    UiClick,
    /// A round found an enemy, and an enemy wrecked.
    HitMarker,
    Kill,
    Countdown,
    Go,
    Checkpoint,
    Finish,
    Pickup,
    Praise,
    Repair,
    Purchase,
    // Loops.
    Charge,
    Rocket,
    Fan,
    Shield,
    RollAsphalt,
    RollGravel,
    RollGrass,
    RollMud,
    Squeal,
    Slide,
    Wind,
    Rain,
    Leaves,
    Birds,
    Insects,
    Frogs,
    Water,
    Rails,
    // Loops of the Spires; all but the falls and hulls are in stereo.
    Falls,
    /// Water and creaks at the side of a ship.
    Hull,
    Surf,
    Howl,
    Seabirds,
    Drips,
    Pier,
    ScoreBed,
    ScorePulse,
    ScoreDrums,
    ScoreStrings,
    ScoreVoices,
    ScoreDeep,
    /// The harpoon's winch, and a steam engine at work.
    Winch,
    EngineSteam,
    ScoreWrecks,
    ScoreLegion,
    ScoreAmbush,
    ScoreTank,
    ScoreHeli,
    ScoreRest,
    TankEngine,
    TankTracks,
    Helicopter,
    // Loops of the swamps; the last two are in stereo.
    /// The cables of the ghost's hooks, pulled taut.
    CableStrain,
    MushroomGlow,
    SwampNight,
    FireflyShimmer,
    ScoreGhost,
    ScoreGhostFight,
    ScoreGhostBroken,
    ScoreGhostHunt,
    ScoreGhostPeace,
}

/// Each sound's file stem and number of variations: one file is
/// `<stem>.ogg`, several are `<stem>-0.ogg`, `<stem>-1.ogg`, ...
const FILES: [(Sfx, &str, usize); 142] = [
    (Sfx::MachineGun, "machine-gun", 5),
    (Sfx::Cannon, "cannon", 3),
    (Sfx::Scattergun, "scattergun", 3),
    (Sfx::Mortar, "mortar", 3),
    (Sfx::RailFire, "rail-fire", 3),
    (Sfx::Rack, "rack", 3),
    (Sfx::Steam, "steam", 2),
    (Sfx::Explosion, "explosion", 5),
    (Sfx::FarBoom, "far-boom", 3),
    (Sfx::FarGun, "far-gun", 3),
    (Sfx::Pulse, "pulse", 2),
    (Sfx::Springs, "springs", 2),
    (Sfx::Deploy, "deploy", 2),
    (Sfx::PowerUp, "power-up", 2),
    (Sfx::HitWood, "hit-wood", 5),
    (Sfx::HitRock, "hit-rock", 4),
    (Sfx::HitMetal, "hit-metal", 5),
    (Sfx::HitDirt, "hit-dirt", 4),
    (Sfx::TreeFall, "tree-fall", 3),
    (Sfx::Foliage, "foliage", 4),
    (Sfx::Splash, "splash", 3),
    (Sfx::Crash, "crash", 4),
    (Sfx::Land, "land", 3),
    (Sfx::Bump, "bump", 4),
    (Sfx::Shift, "shift", 3),
    (Sfx::Thunder, "thunder", 4),
    (Sfx::Horn, "horn", 2),
    (Sfx::UiClick, "ui-click", 3),
    (Sfx::HitMarker, "hit-marker", 3),
    (Sfx::Kill, "kill", 2),
    (Sfx::Countdown, "countdown", 1),
    (Sfx::Go, "go", 1),
    (Sfx::Checkpoint, "checkpoint", 1),
    (Sfx::Finish, "finish", 1),
    (Sfx::Pickup, "pickup", 1),
    (Sfx::Praise, "praise", 1),
    (Sfx::Repair, "repair", 1),
    (Sfx::Purchase, "purchase", 2),
    (Sfx::Charge, "charge", 1),
    (Sfx::Rocket, "rocket", 1),
    (Sfx::Fan, "fan", 1),
    (Sfx::Shield, "shield", 1),
    (Sfx::RollAsphalt, "roll-asphalt", 1),
    (Sfx::RollGravel, "roll-gravel", 1),
    (Sfx::RollGrass, "roll-grass", 1),
    (Sfx::RollMud, "roll-mud", 1),
    (Sfx::Squeal, "squeal", 1),
    (Sfx::Slide, "slide", 1),
    (Sfx::Wind, "wind", 1),
    (Sfx::Rain, "rain", 1),
    (Sfx::Leaves, "leaves", 1),
    (Sfx::Birds, "birds", 1),
    (Sfx::Insects, "insects", 1),
    (Sfx::Frogs, "frogs", 1),
    (Sfx::Water, "water", 1),
    (Sfx::Rails, "rails", 1),
    (Sfx::Breaker, "breaker", 5),
    (Sfx::Call, "call", 4),
    (Sfx::Groan, "groan", 3),
    (Sfx::Swell, "swell", 2),
    (Sfx::Growl, "growl", 4),
    (Sfx::Roar, "roar", 3),
    (Sfx::Breach, "breach", 2),
    (Sfx::Bite, "bite", 1),
    (Sfx::Lunge, "lunge", 3),
    (Sfx::ShipHorn, "ship-horn", 1),
    (Sfx::Falls, "falls", 1),
    (Sfx::Hull, "hull", 1),
    (Sfx::Surf, "surf", 1),
    (Sfx::Howl, "howl", 1),
    (Sfx::Seabirds, "seabirds", 1),
    (Sfx::Drips, "drips", 1),
    (Sfx::Pier, "pier", 1),
    (Sfx::ScoreBed, "score-bed", 1),
    (Sfx::ScorePulse, "score-pulse", 1),
    (Sfx::ScoreDrums, "score-drums", 1),
    (Sfx::ScoreStrings, "score-strings", 1),
    (Sfx::ScoreVoices, "score-voices", 1),
    (Sfx::ScoreDeep, "score-deep", 1),
    (Sfx::NavalGun, "naval-gun", 3),
    (Sfx::Incoming, "incoming", 2),
    (Sfx::WreckWake, "wreck-wake", 2),
    (Sfx::WreckSink, "wreck-sink", 1),
    (Sfx::ChestOpen, "chest-open", 1),
    (Sfx::BellDeep, "bell-deep", 1),
    (Sfx::BellHigh, "bell-high", 1),
    (Sfx::BellCracked, "bell-cracked", 1),
    (Sfx::LampShutter, "lamp-shutter", 2),
    (Sfx::ShipLament, "ship-lament", 1),
    (Sfx::Flare, "flare", 2),
    (Sfx::ScoreRest, "score-rest", 1),
    (Sfx::TrainWhistle, "train-whistle", 2),
    (Sfx::TrainBrake, "train-brake", 1),
    (Sfx::TrainBlown, "train-blown", 2),
    (Sfx::ClockBreak, "clock-break", 2),
    (Sfx::ClockTick, "clock-tick", 1),
    (Sfx::PumpBlast, "pump-blast", 3),
    (Sfx::ScoreWon, "score-won", 1),
    (Sfx::Winch, "winch", 1),
    (Sfx::EngineSteam, "engine-steam", 1),
    (Sfx::ScoreWrecks, "score-wrecks", 1),
    (Sfx::ScoreLegion, "score-legion", 1),
    (Sfx::ScoreAmbush, "score-ambush", 1),
    (Sfx::ScoreTank, "score-ambush-tank", 1),
    (Sfx::ScoreHeli, "score-ambush-heli", 1),
    (Sfx::TankGun, "tank-gun", 3),
    (Sfx::RocketFire, "rocket-fire", 3),
    (Sfx::TankEngine, "tank-engine", 1),
    (Sfx::TankTracks, "tank-tracks", 1),
    (Sfx::Helicopter, "helicopter", 1),
    (Sfx::HookLaunch, "hook-launch", 3),
    (Sfx::HookCaught, "hook-caught", 2),
    (Sfx::HookBreak, "hook-turret-break", 2),
    (Sfx::CableSnap, "cable-snap", 2),
    (Sfx::GhostArrive, "ghost-arrive", 1),
    (Sfx::GhostPlea, "ghost-plea", 1),
    (Sfx::GhostAsk, "ghost-ask", 1),
    (Sfx::GhostMourn, "ghost-mourn", 1),
    (Sfx::GhostHum, "ghost-hum", 1),
    (Sfx::GhostAnger, "ghost-anger", 2),
    (Sfx::GhostFlee, "ghost-flee", 1),
    (Sfx::GhostMisfire, "ghost-misfire", 3),
    (Sfx::GhostStall, "ghost-stall", 1),
    (Sfx::GhostStart, "ghost-start", 1),
    (Sfx::GhostShed, "ghost-shed", 2),
    (Sfx::GhostDefeat, "ghost-defeat", 1),
    (Sfx::GhostPeace, "ghost-peace", 1),
    (Sfx::GhostRescue, "ghost-rescue", 1),
    (Sfx::PartFound, "part-found", 1),
    (Sfx::PartFitted, "part-fitted", 1),
    (Sfx::BodyLoot, "body-loot", 1),
    (Sfx::BlessingDusk, "blessing-dusk", 1),
    (Sfx::BlessingDawn, "blessing-dawn", 1),
    (Sfx::CableStrain, "cable-strain", 1),
    (Sfx::MushroomGlow, "mushroom-glow", 1),
    (Sfx::SwampNight, "swamp-night", 1),
    (Sfx::FireflyShimmer, "firefly-shimmer", 1),
    (Sfx::ScoreGhost, "score-ghost", 1),
    (Sfx::ScoreGhostFight, "score-ghost-fight", 1),
    (Sfx::ScoreGhostBroken, "score-ghost-broken", 1),
    (Sfx::ScoreGhostHunt, "score-ghost-hunt", 1),
    (Sfx::ScoreGhostPeace, "score-ghost-peace", 1),
];

impl Sfx {
    /// The sound whose files are named `stem`.
    pub fn named(stem: &str) -> Option<Self> {
        (FILES.iter())
            .find(|(_, other, _)| *other == stem)
            .map(|(sfx, ..)| *sfx)
    }

    /// Most copies of this sound playing at once; more are dropped, so
    /// rapid fire does not pile up into noise.
    pub(super) const fn max_voices(self) -> usize {
        match self {
            Self::MachineGun => 10,
            Self::HitWood | Self::HitRock | Self::HitMetal | Self::HitDirt => 7,
            Self::Explosion | Self::FarBoom | Self::FarGun => 5,
            Self::Horn | Self::ShipHorn | Self::Bite | Self::Call | Self::ScoreWon => 1,
            Self::GhostArrive | Self::GhostFlee | Self::GhostDefeat | Self::GhostPeace => 1,
            _ => 3,
        }
    }

    /// Distance (m) within which it plays at full volume; beyond it, it
    /// falls off with the square of the distance.
    pub(super) const fn reach(self) -> f32 {
        match self {
            Self::Call | Self::WreckWake => 220.0,
            Self::NavalGun
            | Self::TrainWhistle
            | Self::WreckSink
            | Self::ShipLament
            | Self::BellDeep
            | Self::BellHigh
            | Self::BellCracked
            | Self::Roar
            | Self::Bite
            | Self::ShipHorn => 140.0,
            Self::Groan => 130.0,
            Self::Breach | Self::FarBoom | Self::TrainBlown => 95.0,
            Self::TankGun => 75.0,
            Self::FarGun | Self::Horn | Self::PumpBlast | Self::TrainBrake => 65.0,
            Self::Swell | Self::Flare => 60.0,
            Self::GhostArrive | Self::GhostFlee | Self::GhostDefeat | Self::GhostPeace => 60.0,
            Self::LampShutter => 90.0,
            Self::Breaker => 48.0,
            Self::Explosion | Self::Growl | Self::Lunge | Self::ClockBreak | Self::RocketFire => {
                42.0
            }
            Self::Cannon | Self::RailFire | Self::Mortar | Self::Scattergun => 30.0,
            Self::HookLaunch
            | Self::HookBreak
            | Self::GhostPlea
            | Self::GhostAsk
            | Self::GhostMourn
            | Self::GhostHum
            | Self::GhostAnger
            | Self::GhostMisfire
            | Self::GhostStall
            | Self::GhostStart
            | Self::GhostShed => 36.0,
            Self::MachineGun | Self::TreeFall | Self::ClockTick => 24.0,
            _ => 18.0,
        }
    }

    /// What it sounds like from far off, where the air has taken its edge.
    pub(super) const fn far(self) -> Option<Self> {
        match self {
            Self::Explosion | Self::Cannon | Self::RailFire | Self::Mortar | Self::TankGun => {
                Some(Self::FarBoom)
            }
            Self::MachineGun | Self::Scattergun => Some(Self::FarGun),
            _ => None,
        }
    }

    /// How far the pitch strays each time. Tuned sounds stay in tune.
    pub(super) const fn pitch_spread(self) -> f32 {
        match self {
            Self::Kill
            | Self::Countdown
            | Self::Go
            | Self::Checkpoint
            | Self::Finish
            | Self::Pickup
            | Self::Praise
            | Self::Repair
            | Self::Purchase
            | Self::Horn
            | Self::ClockTick
            | Self::BellDeep
            | Self::BellHigh
            | Self::BellCracked
            | Self::ShipLament
            | Self::TrainWhistle
            | Self::ScoreWon
            | Self::GhostArrive
            | Self::GhostPlea
            | Self::GhostAsk
            | Self::GhostMourn
            | Self::GhostHum
            | Self::GhostFlee
            | Self::GhostDefeat
            | Self::GhostPeace
            | Self::GhostRescue
            | Self::PartFound
            | Self::PartFitted
            | Self::BlessingDusk
            | Self::BlessingDawn
            | Self::ShipHorn => 0.0,
            Self::UiClick | Self::HitMarker | Self::MachineGun => 0.04,
            _ => 0.08,
        }
    }

    /// Whether it happens in the world, and so rings in a tunnel.
    pub(super) const fn echoes(self) -> bool {
        !self.interface() && !matches!(self, Self::Thunder)
    }

    /// Whether it belongs to the interface and its rewards, which have a
    /// volume of their own, and not to the world.
    pub(super) const fn interface(self) -> bool {
        matches!(
            self,
            Self::UiClick
                | Self::HitMarker
                | Self::Kill
                | Self::Countdown
                | Self::Go
                | Self::Checkpoint
                | Self::Finish
                | Self::Pickup
                | Self::Praise
                | Self::Repair
                | Self::Purchase
                | Self::ScoreWon
                | Self::PartFound
                | Self::BlessingDusk
                | Self::BlessingDawn
        )
    }

    /// Whether the loops make room for it.
    pub(super) const fn ducks(self) -> bool {
        matches!(
            self,
            Self::Explosion
                | Self::Cannon
                | Self::Scattergun
                | Self::RailFire
                | Self::Pulse
                | Self::Crash
                | Self::Thunder
                | Self::Roar
                | Self::Breach
                | Self::Bite
                | Self::NavalGun
                | Self::TankGun
                | Self::TrainBlown
                | Self::PumpBlast
                | Self::HookCaught
                | Self::GhostRescue
        )
    }
}

/// Loaded sounds.
#[derive(Resource)]
pub(super) struct SoundBank(HashMap<Sfx, Vec<Handle<Clip>>>);

impl SoundBank {
    pub fn variants(&self, sfx: Sfx) -> &[Handle<Clip>] {
        self.0.get(&sfx).map_or(&[], Vec::as_slice)
    }

    /// A loop's clip, once it is loaded.
    pub fn looping(&self, sfx: Sfx, clips: &Assets<Clip>) -> Option<Clip> {
        clips.get(self.variants(sfx).first()?).cloned()
    }
}

pub(super) fn load_sounds(mut commands: Commands, server: Res<AssetServer>) {
    let load = |stem: &str, count: usize| {
        let paths = (0..count).map(|i| match count {
            1 => format!("audio/{stem}.ogg"),
            _ => format!("audio/{stem}-{i}.ogg"),
        });
        paths
            .filter(|path| crate::assets::asset_exists(path))
            .map(|path| server.load(path))
            .collect()
    };
    let bank = FILES.map(|(sfx, stem, count)| (sfx, load(stem, count)));
    commands.insert_resource(SoundBank(bank.into_iter().collect()));
}
