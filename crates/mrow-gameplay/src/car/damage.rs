//! Durability: hitting trees and rocks and long falls cost durability
//! (`CarHit`); the ground itself never does, so rough terrain cannot wear
//! the car down. Damage saps engine power; at zero the car is wrecked and
//! `CarWrecked` is sent for the UI to show the game-over screen.

use bevy::prelude::*;

use super::CarTuning;
use crate::{
    GameMode,
    console::Cheats,
    swamp::blessing::{Blessing, LEAVES, Spared},
    utilities::{Utility, UtilitySlots},
};

/// Damage per unit of `CarHit::impact`, from the world and from enemies.
const WORLD_DAMAGE: f32 = 1.8;
const ENEMY_DAMAGE: f32 = 4.5;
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
    pub from: Blow,
}

/// What struck the car: trees, rocks, falls and barrels, or enemy fire.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blow {
    World,
    Enemy,
}

impl CarHit {
    pub fn world(impact: f32) -> Self {
        Self {
            impact,
            from: Blow::World,
        }
    }

    pub fn enemy(impact: f32) -> Self {
        Self {
            impact,
            from: Blow::Enemy,
        }
    }

    /// Durability it takes from a car of plain toughness.
    fn damage(&self) -> f32 {
        self.impact
            * match self.from {
                Blow::World => WORLD_DAMAGE,
                Blow::Enemy => ENEMY_DAMAGE,
            }
    }
}

pub(super) fn apply_hits(
    tuning: Res<CarTuning>,
    mut hits: MessageReader<CarHit>,
    mut damage: ResMut<CarDamage>,
    mut wrecked: MessageWriter<CarWrecked>,
    mode: Res<GameMode>,
    cheats: Res<Cheats>,
    slots: Res<UtilitySlots>,
    (mut blessing, mut spared): (ResMut<Blessing>, MessageWriter<Spared>),
) {
    // Nothing hurts the car behind a shield, just after the ghost saved it, or
    // with the console's `god` on.
    if !mode.takes_damage() || cheats.god || slots.working(Utility::Shield) || blessing.shields() {
        hits.clear();
        return;
    }
    // Several wheels landing at once are one blow: take the worst.
    let blow = hits.read().map(CarHit::damage).fold(0.0, f32::max);
    if blow <= 0.0 || damage.wrecked() {
        return;
    }
    // Tougher cars shrug off a share of every hit, not only have more of it.
    let toughness = (tuning.durability / 100.0).sqrt() * blessing.boon();
    damage.current = (damage.current - blow / toughness).max(0.0);
    if damage.wrecked() && blessing.rescue() {
        damage.current = damage.max * LEAVES;
        spared.write(Spared);
        return;
    }
    if damage.wrecked() {
        info!("The car is wrecked");
        wrecked.write(CarWrecked);
    }
}
