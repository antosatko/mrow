//! The reactor surcharge for a build: a rough count of the rounds, bursts
//! and strikes one shot sets off, each costing energy, so a build cannot
//! out-fire what the game can simulate.

use super::{
    TurretKind, TurretSpec, flight, impact,
    payload::{FRAGMENTS, HitEffects, HitStep, RoundEffects, TurretExtras},
    rail,
};

/// Energy per unit of load beyond the bare gun's. A burst is one unit; at
/// the best reactor's recharge this holds the sustained rate to about a
/// hundred bursts a second.
const ENERGY_PER_LOAD: f32 = 0.6;
/// Load of a round in flight, of a burst, of a fire, of a ring or zap.
const ROUND: f32 = 0.25;
const BURST: f32 = 1.0;
const FIRE: f32 = 0.3;
const LIGHT: f32 = 0.5;
/// Blasts in a Rolling thunder line (see `thunder.rs`).
const THUNDER: f32 = super::thunder::BLASTS as f32;

/// Extra energy a shot costs over the bare gun's.
pub(super) fn surcharge(
    kind: TurretKind,
    spec: &TurretSpec,
    extras: &TurretExtras,
    effects: &RoundEffects,
) -> f32 {
    let bare = kind.spec();
    let bare_load = pellets(&bare) * round(&RoundEffects::default(), bare.blast > 0.0);
    let mut load = pellets(spec) * round(effects, spec.blast > 0.0);
    if extras.prism {
        load += pellets(spec) * rail::PRISM_BEAMS as f32 * round(effects, true);
    }
    if extras.sweep {
        let strikes = rail::SWEEP_STRIKES * rail::SWEEP_TIME;
        load += strikes * (effects.hit.load() + effects.blast.load() + trail(effects));
    }
    ENERGY_PER_LOAD * (load - bare_load).max(0.0)
}

/// Energy a burst of `count` small rounds costs that carry `effects`.
pub(super) fn burst(count: u8, effects: &RoundEffects) -> f32 {
    ENERGY_PER_LOAD * f32::from(count) * round(effects, false)
}

fn pellets(spec: &TurretSpec) -> f32 {
    f32::from(spec.pellets.max(1))
}

/// Load of one round: its flight, its hits, its burst and what it sheds.
fn round(effects: &RoundEffects, bursts: bool) -> f32 {
    let hits = 1.0 + f32::from(effects.pierce) + f32::from(effects.bounces);
    let mut load = ROUND + hits * effects.hit.load() + trail(effects);
    if bursts {
        load += BURST + effects.blast.load();
        if effects.quake {
            load += LIGHT;
        }
        if effects.napalm {
            load += 10.0 * FIRE;
        }
        if effects.thunder {
            load += THUNDER * (BURST + effects.blast.load());
        }
    }
    if let Some(split) = &effects.split {
        load += flight::SPLIT_SHELLS as f32 * round(split, bursts);
    }
    load
}

/// Load of what a round sheds along its flight.
fn trail(effects: &RoundEffects) -> f32 {
    let drops = f32::from(flight::MAX_DROPPED);
    let mut load = 0.0;
    if let Some(bomblets) = &effects.bomblets {
        load += drops * round(&bomblets.carried, true);
    }
    if effects.static_field {
        load += drops * LIGHT;
    }
    if effects.embers > 0.0 {
        load += FIRE;
    }
    load
}

impl HitEffects {
    /// Load the steps make each time they run.
    pub(super) fn load(&self) -> f32 {
        self.0
            .iter()
            .map(|step| match step {
                HitStep::Ignite => FIRE,
                HitStep::Burst { steps, .. } => BURST + steps.load(),
                HitStep::Delay(steps) => BURST + steps.load(),
                HitStep::Shrapnel(carried) => f32::from(FRAGMENTS) * round(carried, false),
                HitStep::Cluster(bomblets) => {
                    impact::CLUSTER_BOMBLETS as f32 * round(&bomblets.carried, true)
                }
                HitStep::Chain(steps) => impact::CHAIN_TARGETS as f32 * (LIGHT + steps.load()),
                HitStep::Shockwave { .. } => LIGHT,
            })
            .sum()
    }
}
