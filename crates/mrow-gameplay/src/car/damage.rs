//! Durability: hitting trees and rocks and long falls cost durability
//! (`CarHit`); the ground itself never does, so rough terrain cannot wear
//! the car down. Damage saps engine power; at zero the car is wrecked and
//! `CarWrecked` is sent for the UI to show the game-over screen.

use bevy::prelude::*;

use super::CarTuning;
use crate::{
    GameMode,
    console::Cheats,
    utilities::{Utility, UtilitySlots},
};

/// Damage per unit of `CarHit::impact`.
const DAMAGE_PER_IMPACT: f32 = 3.0;
/// Engine power left at zero durability before the car is wrecked.
const WORN_ENGINE: f32 = 0.55;

/// The car's durability. `current` starts at the tuning's `durability`.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct CarDamage {
    pub current: f32,
    pub max: f32,
}

impl Default for CarDamage {
    fn default() -> Self {
        Self::new(100.0)
    }
}

impl CarDamage {
    pub fn new(max: f32) -> Self {
        Self { current: max, max }
    }

    /// Durability left, from 0 to 1.
    pub fn fraction(&self) -> f32 {
        if self.max <= 0.0 {
            0.0
        } else {
            (self.current / self.max).clamp(0.0, 1.0)
        }
    }

    pub fn wrecked(&self) -> bool {
        self.current <= 0.0
    }

    /// Engine force share: falls with damage, none once wrecked.
    pub fn engine_share(&self) -> f32 {
        if self.wrecked() {
            0.0
        } else {
            WORN_ENGINE + (1.0 - WORN_ENGINE) * self.fraction()
        }
    }
}

/// The car's durability reached zero.
#[derive(Message, Clone, Copy, Debug)]
pub struct CarWrecked;

/// A blow to the car, as the speed (m/s) it took beyond what the car
/// shrugs off. Senders apply their own safe threshold.
#[derive(Message, Clone, Copy, Debug)]
pub struct CarHit {
    pub impact: f32,
}

pub(super) fn apply_hits(
    tuning: Res<CarTuning>,
    mut hits: MessageReader<CarHit>,
    mut damage: ResMut<CarDamage>,
    mut wrecked: MessageWriter<CarWrecked>,
    mode: Res<GameMode>,
    cheats: Res<Cheats>,
    slots: Res<UtilitySlots>,
) {
    // Nothing hurts the car in zen mode, behind a shield, or with the
    // console's `god` on.
    if mode.is_zen() || cheats.god || slots.working(Utility::Shield) {
        hits.clear();
        return;
    }
    // Several wheels landing at once are one blow: take the worst.
    let impact = hits.read().map(|hit| hit.impact).fold(0.0, f32::max);
    if impact <= 0.0 || damage.wrecked() {
        return;
    }
    // Tougher cars shrug off a share of every hit, not only have more of it.
    let toughness = (tuning.durability / 100.0).sqrt();
    damage.current = (damage.current - impact * DAMAGE_PER_IMPACT / toughness).max(0.0);
    if damage.wrecked() {
        info!("The car is wrecked");
        wrecked.write(CarWrecked);
    }
}
