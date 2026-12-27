//! The race with guns (`RaceKind::Armed`): the player's own on the roof, and
//! machine guns on the rivals. Nobody is wrecked: whoever is hit too often in
//! a short time spins, and their engine is out for a moment.

use avian3d::prelude::*;
use bevy::prelude::*;

use super::{Race, RaceEntry, RaceKind, RaceNote, RacePhase};
use crate::{
    audio::{Sfx, SoundCue},
    bosses::{Plated, PlatedDamage},
    camera::CameraShake,
    car::{AiCar, Blow, Car, CarControls, CarHit, EngineCut},
    particles::{self, Burst as _},
    weapons::{EnemyArmament, EnemyGunner, MountedTurret, TurretKind},
};

/// Weapon damage that throws a rival off, blows (`CarHit::impact`) that throw
/// the player off, and the share of either that is forgotten in a second.
const RIVAL: f32 = 55.0;
const PLAYER: f32 = 0.7;
const FORGETS: f32 = 0.22;
/// Seconds the engine is out for a rival and for the player, and seconds after
/// that in which nothing more happens to them.
const OUT: (f32, f32) = (2.4, 1.3);
const SPARED: f32 = 4.0;
/// How it throws them round (radians/s) and what is left of their speed.
const SPIN: f32 = 4.2;
const KEPT: f32 = 0.75;
/// How near the player must be for a rival to shoot (m), how many do at once,
/// and the seconds of its bursts and between them.
const NEAR: f32 = 85.0;
const GUNS: usize = 2;
const BURST: (f32, f32) = (1.1, 2.6);
/// How fast its rounds fly, about, and the share of the lead it takes.
const FLIES: f32 = 130.0;
const LEAD: f32 = 0.6;

/// How hard a car has been hit of late, and what that did to it.
#[derive(Component, Debug, Default)]
pub(super) struct Shaken {
    hurt: f32,
    out: f32,
    spared: f32,
}

impl Shaken {
    /// Adds `blows`, of which `most` throw it off. Gives whether they just did.
    fn take(&mut self, blows: f32, most: f32, out: f32, dt: f32) -> bool {
        self.out = (self.out - dt).max(0.0);
        self.spared = (self.spared - dt).max(0.0);
        if self.spared > 0.0 {
            self.hurt = 0.0;
            return false;
        }
        self.hurt = (self.hurt - most * FORGETS * dt).max(0.0) + blows;
        if self.hurt < most {
            return false;
        }
        *self = Self {
            hurt: 0.0,
            out,
            spared: out + SPARED,
        };
        true
    }
}

type RivalCar = (
    Entity,
    &'static mut AiCar,
    &'static Transform,
    &'static mut LinearVelocity,
    &'static mut AngularVelocity,
    Option<&'static mut Shaken>,
    Option<&'static mut EnemyGunner>,
);

#[allow(clippy::too_many_arguments)]
pub(super) fn run(
    mut commands: Commands,
    time: Res<Time>,
    entry: Res<RaceEntry>,
    mut race: ResMut<Race>,
    mut cut: ResMut<EngineCut>,
    mut shake: ResMut<CameraShake>,
    mut hits: MessageReader<CarHit>,
    mut shots: MessageReader<PlatedDamage>,
    mut own: Local<Shaken>,
    mut players: Query<(&Transform, &mut LinearVelocity, &mut AngularVelocity), With<Car>>,
    mut rivals: Query<RivalCar, Without<Car>>,
) {
    if entry.0.kind != RaceKind::Armed {
        hits.clear();
        shots.clear();
        return;
    }
    let running = race.phase == RacePhase::Running;
    let Ok((player, mut velocity, mut spin)) = players.single_mut() else {
        return;
    };
    let dt = time.delta_secs();
    let at = player.translation;
    let side = |at: Vec3| {
        if at.x.rem_euclid(2.0) < 1.0 {
            1.0
        } else {
            -1.0
        }
    };

    let blows: f32 = (hits.read())
        .filter(|hit| hit.from == Blow::Enemy)
        .map(|hit| hit.impact)
        .sum();
    if !running {
        *own = default();
    } else if own.take(blows, PLAYER, OUT.1, dt) {
        velocity.0 *= KEPT;
        spin.0 += Vec3::Y * side(at) * SPIN * 0.7;
        shake.add(0.5);
        commands.write_message(SoundCue::at(Sfx::HitMetal, at));
        commands.burst(move |p| particles::metal_sparks(p, at, Vec3::Y * 3.0, 1.6));
    }
    race.note = (own.out > 0.0).then_some(RaceNote::Stalled(own.out));
    cut.set_if_neq(EngineCut(own.out > 0.0));

    let shots: Vec<PlatedDamage> = shots.read().copied().collect();
    let mut near: Vec<(f32, Entity)> = (rivals.iter())
        .map(|(car, _, place, ..)| (place.translation.distance(at), car))
        .filter(|(far, _)| *far < NEAR)
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    near.truncate(GUNS);
    for (car, mut ai, place, mut speed, mut turning, shaken, gunner) in &mut rivals {
        let (Some(mut shaken), Some(mut gunner)) = (shaken, gunner) else {
            commands.entity(car).insert((
                Shaken::default(),
                Plated { health: 1.0e6 },
                EnemyArmament(MountedTurret::new(TurretKind::MachineGun)),
                EnemyGunner::default(),
            ));
            continue;
        };
        let here = place.translation;
        let hurt: f32 = (shots.iter())
            .filter(|shot| shot.body == car)
            .map(|shot| shot.amount)
            .sum();
        if shaken.take(hurt, RIVAL, OUT.0, dt) {
            speed.0 *= KEPT;
            turning.0 += Vec3::Y * side(here) * SPIN;
            commands.write_message(SoundCue::at(Sfx::HitMetal, here));
            commands.burst(move |p| particles::metal_sparks(p, here, Vec3::Y * 4.0, 2.0));
        }
        if shaken.out > 0.0 {
            ai.shoved = 1.0;
            ai.controls = CarControls::default();
        }
        // Each in a rhythm of its own.
        let beat = (race.clock + car.index_u32() as f32 * 0.37) % (BURST.0 + BURST.1);
        let target = near.iter().find(|(_, other)| *other == car);
        let next = EnemyGunner {
            aim: target.map(|(far, _)| at + velocity.0 * (far / FLIES) * LEAD),
            fire: running && target.is_some() && beat < BURST.0 && shaken.out <= 0.0,
        };
        if *gunner != next {
            *gunner = next;
        }
    }
}
