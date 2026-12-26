//! Gameplay outcomes the player should hear about. Gameplay systems write a
//! `GameNotice` message; the UI decides how to word and present it. Notices
//! are typed rather than text so gameplay stays independent of presentation.

use bevy::prelude::*;

use crate::{SaveSlot, settings::Pronouns};

#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameNotice {
    /// Outcome of saving to a slot from the game menu.
    Save(SaveOutcome),
    /// The car was put back on its wheels.
    CarReset,
    /// An upgrade came from a crate or a wreck.
    Found(crate::weapons::Upgrade),
    /// The last raider at a place is dead, which pays `scrap`.
    Cleared {
        scrap: u32,
    },
    /// What a fight's loot held in scrap.
    Salvaged {
        scrap: u32,
    },
    /// A station's clock is broken, and an armoured train on its way.
    Alarm,
    /// The engineers of that train got a broken wagon going again.
    WagonMended,
    /// Nothing on it can fight any more, and their repair kit is to be had.
    Disarmed,
    /// The player has taken it.
    RepairKit,
    /// The light was put out by night, with the wrecks still out there.
    Dark,
    /// The captain of the wrecks gave up the hunt and makes for the light.
    LastRun,
    /// The wrecks were sunk, until the next night.
    Laid,
    /// They found home, and left their captain's lamp.
    Rested,
    /// Cargo came to its place, `whole` percent of it, which pays `scrap`.
    Delivered {
        scrap: u32,
        whole: u32,
    },
    /// Nothing is left of the cargo.
    CargoLost(crate::deliveries::Cargo),
    /// Raiders are after the cargo.
    CargoAmbush,
    /// Raiders are about to attack the town the player is in.
    Besieged,
    /// They are beaten, which pays `scrap`.
    TownSaved {
        scrap: u32,
    },
    /// They took the town.
    TownLost,
    /// A radio mast gave up a piece of the transmitter, the `found`th.
    Piece {
        found: u32,
        of: u32,
    },
    /// The last piece: the transmitter is whole.
    Transmitter,
    /// Someone unfriendly heard the transmitter.
    Answered,
    /// They are shot down, so the next to hear it is a friend.
    SkyWon,
    /// The friendly one was shot up and had to leave.
    DrivenOff,
    /// The friend is on the way.
    FriendCalled,
    /// The turrets are gone, and the ghost scared off for tonight.
    GhostFled,
    GhostBeaten,
    /// The hook out of the ghost's wreck.
    GhostHook,
    /// A part of the ghost is in the car.
    LostPart(crate::swamp::LostPart),
    /// The raider with the ghost's engine is dead.
    VranaDown,
    /// The ghost has told who has its engine, and the hunt is on.
    VranaHunt,
    /// The engine is in the car.
    StolenEngine,
    /// The ghost has all of it back, and looks after the player by night.
    GhostFreed,
    /// It took a blow that would have wrecked the car.
    Spared,
    /// A gas station repaired the car.
    Repaired,
    /// A fitted upgrade made a turret's shot cost more than the reactor
    /// holds.
    OverBudget {
        energy: u32,
        budget: u32,
    },
    /// What a photo brought the journal.
    Photo(crate::journal::PhotoOutcome),
    /// Occasional praise for something done well. `line` picks one of the
    /// feat's wordings.
    Praise {
        feat: Feat,
        line: u8,
        pronouns: Pronouns,
        /// Kilometres driven, for `Feat::Distance`.
        distance: u32,
    },
}

/// Something the player did well.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Feat {
    /// A long jump that landed on its wheels.
    Air,
    /// A long, fast slide.
    Drift,
    /// Near the car's top speed.
    Speed,
    /// A distance milestone.
    Distance,
    /// Several trees and rocks knocked over in quick succession.
    Plough,
    /// The same, in a town.
    Rampage,
}

impl Feat {
    pub const fn key(self) -> &'static str {
        match self {
            Self::Air => "air",
            Self::Drift => "drift",
            Self::Speed => "speed",
            Self::Distance => "distance",
            Self::Plough => "plough",
            Self::Rampage => "rampage",
        }
    }
}

/// Wordings per feat.
pub const PRAISE_LINES: u8 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveOutcome {
    Saved(SaveSlot),
    Failed,
}
