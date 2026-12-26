//! What the big fights share: hulls that weapons can hurt part by part
//! (`Plated`), and how the fight going on stands, for the HUD. The fights
//! themselves are `ships/wake.rs`, `railways/armoured.rs` and
//! `hunters/heli.rs`.

use bevy::prelude::*;

/// Something big with health of its own: a ship's hull or a wagon. It is
/// the body its colliders belong to, and is only there during its fight. The
/// clock that calls the train is one too (`places/clock.rs`).
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct Plated {
    pub health: f32,
}

/// On one whose armour holds off blasts: the share of their damage that gets
/// through. Direct hits do all of theirs.
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct BlastArmour(pub f32);

/// On one the friendly helicopter leaves alone for now.
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct Truce;

/// Weapon damage to one of them, and which collider it struck.
#[derive(Message, Clone, Copy, Debug)]
pub(crate) struct PlatedDamage {
    pub body: Entity,
    pub part: Entity,
    pub amount: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Boss {
    /// The wrecks off the lighthouse.
    Wrecks,
    /// The Legion's armoured train.
    Legion,
    /// The helicopter the transmitter calls the first time.
    Helicopter,
    /// The ghost of the swamp (`swamp.rs`).
    Ghost,
}

impl Boss {
    /// Its id in the strings, `boss.<key>`.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Wrecks => "wrecks",
            Self::Legion => "legion",
            Self::Helicopter => "helicopter",
            Self::Ghost => "ghost",
        }
    }
}

/// The fight going on, and the share of its health the boss has left.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct BossFight(pub Option<(Boss, f32)>);

pub(crate) fn plugin(app: &mut App) {
    app.init_resource::<BossFight>()
        .add_message::<PlatedDamage>()
        .add_systems(
            OnEnter(mrow_core::state::AppState::InGame),
            |mut fight: ResMut<BossFight>| *fight = default(),
        );
}
