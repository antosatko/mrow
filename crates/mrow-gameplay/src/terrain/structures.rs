//! What other modules put up that stands solid until something breaks it to
//! pieces (`shatter.rs`): how much each takes, and what it is made of.

use avian3d::prelude::*;
use bevy::prelude::{Message, Vec3};

use super::{PropKind, debris::StandingProp};
use crate::{audio::Sfx, layers::GameLayer};

/// A structure has just been broken to pieces, standing here.
#[derive(Message, Clone, Copy, Debug)]
pub(crate) struct Collapsed {
    pub structure: Structure,
    pub at: Vec3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Structure {
    /// The shed and the gateway of the camp at the start (`camp.rs`).
    Shed,
    Gateway,
    /// A ramp truck, whole (`ramp_trucks.rs`).
    RampTruck,
    /// At a gas station (`places/pumps.rs`).
    FuelPump,
    /// The arch over a race's course (`race/gates.rs`).
    RaceGate,
}

impl Structure {
    /// The weapon damage and the momentum of a car (N·s) that break it.
    pub(super) const fn sturdiness(self) -> (f32, f32) {
        match self {
            Self::Shed => (60.0, 14_000.0),
            Self::Gateway => (45.0, 12_000.0),
            Self::FuelPump => (25.0, 9_000.0),
            Self::RampTruck => (220.0, 36_000.0),
            // Clipping a post must not end a race.
            Self::RaceGate => (30.0, 2_500.0),
        }
    }

    pub(crate) const fn wooden(self) -> bool {
        matches!(self, Self::Shed | Self::Gateway)
    }

    pub(super) const fn sound(self) -> (Sfx, f32) {
        if self.wooden() {
            (Sfx::HitWood, 1.0)
        } else {
            (Sfx::HitMetal, 1.0)
        }
    }

    /// What makes a static body this structure.
    pub(crate) fn standing(self) -> StandingProp {
        StandingProp {
            kind: PropKind::Structure(self),
            scale: 1.0,
        }
    }

    /// What lets a car break it by driving into a collider of it.
    pub(crate) fn sturdy(self) -> super::Sturdy {
        super::Sturdy(self.sturdiness().1)
    }

    /// The layers of its colliders: solid like the ground, but found by
    /// weapons as a prop is.
    pub(crate) fn layers() -> CollisionLayers {
        CollisionLayers::new([GameLayer::Ground, GameLayer::Prop], LayerMask::ALL)
    }
}
