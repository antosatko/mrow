//! Each turret model's firing behaviour. The machine gun alternates barrels,
//! heats up, and jams in a cloud of steam when overheated; the cannon fires
//! one heavy shell with a big recoil; the scattergun pumps a cone of pellets
//! and reloads its tube a shell at a time; the railgun crackles as it
//! charges and fires a piercing beam on release; the mortar picks its charge
//! to drop a shell on its locked enemy, or on the crosshair without one. Firing also writes the HUD's
//! `GunGauge`.

use std::sync::Arc;

use avian3d::prelude::*;
use bevy::prelude::*;

use super::{
    EnemyGunner, GaugeKind, GunGauge, Turret, TurretGauge, TurretGun, TurretKind, TurretSpec,
    WeaponControls, WeaponEnergy,
    effects::{self, CasingKind, WeaponAssets},
    hostile,
    mortar::{MortarLock, Track},
    payload::RoundEffects,
    projectile::{self, Round, RoundLook, ShotRng, Targets},
    rail::{self, RailShot},
};
use crate::{
    audio::{Sfx, SoundCue},
    camera::CameraShake,
    car::{AiCar, Car, CarHit},
    particles::{self, Burst as _},
    vehicle::WeaponTuning,
};

/// The machine gun beside a cannon: rounds with each shell, seconds from the
/// shell to the first and between them, their damage as a multiple of the
/// machine gun's, and its muzzle in the frame of the cannon's gun.
pub(super) const COAX_ROUNDS: u8 = 6;
const COAX_LAG: f32 = 0.18;
const COAX_GAP: f32 = 0.075;
const COAX_PUNCH: f32 = 1.5;
const COAX_MUZZLE: Vec3 = Vec3::new(0.0, 0.17, -1.2);
/// Shells the scattergun's tube holds.
pub(super) const TUBE_SHELLS: u8 = 6;
/// Seconds to load one shell into the tube.
const SHELL_LOAD: f32 = 0.4;
/// Heat one machine gun round adds, and heat lost per second: about three
/// seconds of fire jams the guns.
const HEAT_PER_ROUND: f32 = 0.034;
const COOLING: f32 = 0.18;
/// Jammed guns clear once they have cooled below this.
const UNJAM_HEAT: f32 = 0.3;
/// The railgun fires only from this much charge.
const MIN_CHARGE: f32 = 0.2;
/// How far the railgun's beam reaches, in metres.
pub(super) const BEAM_RANGE: f32 = 350.0;
/// The mortar tube's fixed elevation above the horizon, in radians: nearly
/// vertical, so shells climb out of sight and drop almost straight down.
pub(super) const MORTAR_ELEVATION: f32 = 1.4;

/// The share of its spread a gun keeps while the player aims.
const STEADY: f32 = 0.55;
/// How far a Splitter spreads a tracking mortar's shells, in metres.
const SPLITTER_SCATTER: f32 = 8.0;

/// Barrel elevation on the flat arc that lands a shell `distance` away and
/// `height` up, at `speed` m/s under `gravity` × g. Out of range, the angle
/// of the farthest shot.
pub(super) fn elevation(distance: f32, height: f32, speed: f32, gravity: f32) -> f32 {
    let g = 9.81 * gravity;
    if distance < 0.01 {
        return std::f32::consts::FRAC_PI_2.copysign(height);
    }
    let v2 = speed * speed;
    let disc = v2 * v2 - g * (g * distance * distance + 2.0 * height * v2);
    if disc < 0.0 {
        return std::f32::consts::FRAC_PI_4;
    }
    ((v2 - disc.sqrt()) / (g * distance)).atan()
}

/// One shot's rounds: `spec.pellets` of them, spread around the barrel.
#[derive(Clone, Copy)]
struct Volley<'a> {
    spec: TurretSpec,
    carried: &'a Arc<RoundEffects>,
    aim: Option<Vec3>,
    /// The enemy a mortar's shells come down on.
    track: Option<Track>,
    origin: Vec3,
    forward: Vec3,
    spread: f32,
    /// Fired by an enemy: the rounds are `Hostile`.
    hostile: bool,
}

impl Volley<'_> {
    fn fire(
        &self,
        commands: &mut Commands,
        assets: &WeaponAssets,
        rng: &mut ShotRng,
        look: RoundLook,
        speed: Option<f32>,
    ) {
        for index in 0..self.spec.pellets.max(1) {
            let mut round = Round::from_spec(self.spec, rng.spread(self.forward, self.spread))
                .looking(look)
                .carrying(self.carried)
                .aimed_at(self.aim);
            if let Some(speed) = speed {
                round = round.at_speed(speed);
            }
            // A Splitter's extra shells come down around the first.
            round.track = self.track.map(|mut track| {
                if index > 0 {
                    track.offset += rng.jitter() * Vec3::new(1.0, 0.0, 1.0) * SPLITTER_SCATTER;
                }
                track
            });
            if self.hostile {
                hostile::launch(commands, assets, round, self.origin);
            } else {
                projectile::launch(commands, assets, round, self.origin);
            }
        }
    }
}

/// Muzzle speed that carries a shell fired at `angle` onto a point
/// `distance` away and `height` up, under `gravity` × g; `None` if no speed
/// reaches it.
fn charge_speed(distance: f32, height: f32, angle: f32, gravity: f32) -> Option<f32> {
    let g = 9.81 * gravity;
    let cos = angle.cos();
    let drop = distance * angle.tan() - height;
    if distance < 0.5 || drop <= 0.0 || cos <= 0.01 {
        return None;
    }
    Some((g * distance * distance / (2.0 * cos * cos * drop)).sqrt())
}

/// Fires what is left of the burst of the machine gun beside a cannon.
fn fire_coax(
    commands: &mut Commands,
    assets: &WeaponAssets,
    rng: &mut ShotRng,
    turret: &mut Turret,
    gun: &GlobalTransform,
    aim: Option<Vec3>,
    dt: f32,
) {
    let Some(coax) = turret.coax.clone().filter(|_| turret.coax_left > 0) else {
        return;
    };
    turret.coax_timer -= dt;
    if turret.coax_timer > 0.0 {
        return;
    }
    turret.coax_timer += COAX_GAP;
    turret.coax_left -= 1;
    let spec = coax.spec;
    let from = gun.transform_point(COAX_MUZZLE);
    let way = rng.spread(gun.forward().as_vec3(), spec.spread * 0.6);
    let round = Round::from_spec(spec, way)
        .carrying(&coax.effects)
        .aimed_at(aim)
        .looking(RoundLook::Tracer { bright: true });
    projectile::launch(
        commands,
        assets,
        Round {
            damage: spec.damage * COAX_PUNCH,
            ..round
        },
        from,
    );
    commands.burst(move |p| particles::muzzle_flash(p, from, way, 0.5));
    commands.write_message(SoundCue::at(Sfx::MachineGun, from).gain(0.8));
}

/// The player's turret fired from here, for whoever listens.
#[derive(Message, Clone, Copy, Debug)]
pub(crate) struct PlayerShot(pub Vec3);

#[allow(clippy::too_many_arguments)]
pub(super) fn fire_turrets(
    mut commands: Commands,
    time: Res<Time>,
    controls: Res<WeaponControls>,
    lock: Res<MortarLock>,
    tuning: Res<WeaponTuning>,
    mut energy: ResMut<WeaponEnergy>,
    mut rng: ResMut<ShotRng>,
    assets: Res<WeaponAssets>,
    mut shake: ResMut<CameraShake>,
    mut gun_gauge: ResMut<GunGauge>,
    mut turrets: Query<(&mut Turret, &Children, &ChildOf)>,
    guns: Query<(&TurretGun, &GlobalTransform)>,
    gunners: Query<&EnemyGunner>,
    mut cars: Query<Forces, Or<(With<Car>, With<AiCar>)>>,
    mut targets: Targets,
    mut car_hits: MessageWriter<CarHit>,
) {
    let dt = time.delta_secs();
    let mut next_gauge = GunGauge::default();
    // Enemy fire shakes nothing: it goes to this instead.
    let mut quiet = CameraShake::default();
    for (mut turret, children, parent) in &mut turrets {
        let spec = turret.spec;
        let carried = Arc::clone(&turret.effects);
        let hostile = turret.hostile;
        let gunner = gunners.get(parent.parent()).ok();
        let (held, aim) = if hostile {
            gunner.map_or((false, None), |gunner| (gunner.fire, gunner.aim))
        } else {
            (controls.fire, controls.aim)
        };
        // Enemies are not limited by a reactor; their nerfs pace them.
        let mut free = WeaponEnergy {
            current: f32::MAX,
            max: f32::MAX,
        };
        let energy: &mut WeaponEnergy = if hostile { &mut free } else { &mut energy };
        let shake: &mut CameraShake = if hostile { &mut quiet } else { &mut shake };
        let released = turret.held && !held;
        turret.held = held;
        turret.cooldown = (turret.cooldown - dt).max(0.0);
        turret.recoil = (turret.recoil - dt * 2.5).max(0.0);
        turret.pump = (turret.pump - dt * 2.2).max(0.0);
        turret.flash = (turret.flash - dt * 14.0).max(0.0);
        turret.puff -= dt;
        let Some((gun, muzzle)) = children.iter().find_map(|child| guns.get(child).ok()) else {
            continue;
        };
        let forward = muzzle.forward().as_vec3();
        let barrel = usize::from(turret.barrel) % gun.muzzles.len().max(1);
        let origin = muzzle.transform_point(gun.muzzles.get(barrel).copied().unwrap_or_default());
        let spread = if hostile {
            spec.spread
        } else {
            let steady = if controls.steady { STEADY } else { 1.0 };
            spec.spread * tuning.accuracy * steady
        };

        // What this turret fires this frame, as a share of its full shot.
        let shot = match turret.kind {
            TurretKind::MachineGun => {
                turret.heat = (turret.heat - COOLING * dt).max(0.0);
                if turret.jammed && turret.heat < UNJAM_HEAT {
                    turret.jammed = false;
                }
                if turret.jammed && turret.puff <= 0.0 {
                    turret.puff = 0.06;
                    for muzzle_point in &gun.muzzles {
                        let point = muzzle.transform_point(*muzzle_point * 0.7);
                        commands.burst(move |p| particles::steam(p, point));
                    }
                }
                let ready = held && !turret.jammed && turret.cooldown <= 0.0;
                (ready && energy.spend(spec.energy)).then_some(1.0)
            }
            TurretKind::Scattergun => {
                if (!held || turret.shells == 0) && turret.shells < turret.extras.tube {
                    turret.loading += dt;
                    if turret.loading >= SHELL_LOAD {
                        turret.loading = 0.0;
                        turret.shells += 1;
                    }
                }
                let ready = held && turret.shells > 0 && turret.cooldown <= 0.0;
                (ready && energy.spend(spec.energy)).then_some(1.0)
            }
            TurretKind::Railgun => {
                // A Sweep beam lingers after the shot and follows the aim.
                if turret.sweep > 0.0 {
                    turret.sweep -= dt;
                    let power = turret.sweep_power;
                    let full = turret.sweep_full;
                    rail::sweep(
                        &mut commands,
                        &mut targets,
                        &assets,
                        &mut rng,
                        shake,
                        origin,
                        forward,
                        spec,
                        power,
                        &carried,
                        full,
                        dt,
                    );
                }
                let max_charge = turret.extras.max_charge;
                if held && turret.cooldown <= 0.0 && turret.charge < max_charge {
                    let step = (dt / spec.interval).min(max_charge - turret.charge);
                    if energy.spend(spec.energy * step) {
                        turret.charge += step;
                    }
                }
                // Arcs crackle along the rails, faster as the charge builds.
                if held && turret.charge > 0.0 && turret.puff <= 0.0 {
                    turret.puff = 0.12 - 0.09 * turret.charge;
                    let along = -0.3 - rng.next() * 1.4;
                    let point = muzzle.transform_point(Vec3::new(
                        (rng.next() - 0.5) * 0.35,
                        (rng.next() - 0.5) * 0.3,
                        along,
                    ));
                    let size = 0.04 + 0.08 * turret.charge;
                    commands.burst(move |p| particles::arc_spark(p, point, size));
                    shake.add(0.01 * turret.charge);
                }
                // A Repeater fires by itself once fully charged.
                let full = turret.charge >= max_charge - 1e-3;
                let fire = (released && turret.charge >= MIN_CHARGE)
                    || (turret.extras.repeater && held && full);
                let charge = turret.charge;
                if released || fire {
                    turret.charge = 0.0;
                }
                fire.then_some(charge)
            }
            TurretKind::Cannon | TurretKind::Mortar => {
                // An Autoloader or Barrage fires its salvo a shell at a time,
                // each paid for as it goes; the salvo stops if the reactor
                // runs dry.
                turret.burst_timer -= dt;
                let salvo = turret.extras.burst.max(1);
                if turret.burst_left > 0 {
                    if turret.burst_timer > 0.0 {
                        None
                    } else if energy.spend(spec.energy) {
                        turret.burst_left -= 1;
                        turret.burst_timer = turret.extras.burst_gap;
                        Some(1.0)
                    } else {
                        turret.burst_left = 0;
                        None
                    }
                } else if held && turret.cooldown <= 0.0 && energy.spend(spec.energy) {
                    turret.burst_left = salvo - 1;
                    turret.burst_timer = turret.extras.burst_gap;
                    turret.cooldown = spec.interval;
                    Some(1.0)
                } else {
                    None
                }
            }
        };
        if !hostile {
            next_gauge.0 = Some(gauge(&turret));
        }
        fire_coax(
            &mut commands,
            &assets,
            &mut rng,
            &mut turret,
            muzzle,
            aim,
            dt,
        );
        let Some(power) = shot else {
            continue;
        };
        shot_sounds(&mut commands, turret.kind, origin, power, hostile);
        if !hostile {
            commands.write_message(PlayerShot(origin));
        }

        turret.recoil = 1.0;
        turret.flash = 1.0;
        if let Ok(mut forces) = cars.get_mut(parent.parent()) {
            forces.apply_linear_impulse_at_point(-forward * spec.recoil * power, origin);
        }
        // Shake follows recoil, so upgrades that soak it up calm the view.
        let jolt = (spec.recoil / turret.kind.spec().recoil.max(1.0)).min(1.0);
        let volley = Volley {
            spec,
            carried: &carried,
            aim,
            track: None,
            origin,
            forward,
            spread,
            hostile,
        };
        match turret.kind {
            TurretKind::MachineGun => {
                // Spun-up barrels fire faster the hotter they get.
                let spin = if turret.extras.spin_up {
                    1.0 + turret.heat * 1.5
                } else {
                    1.0
                };
                turret.cooldown = spec.interval / spin;
                turret.barrel = turret.barrel.wrapping_add(1);
                turret.heat += HEAT_PER_ROUND * turret.extras.heat;
                if turret.heat >= 1.0 {
                    turret.heat = 1.0;
                    turret.jammed = true;
                    commands.write_message(SoundCue::at(Sfx::Steam, origin).gain(0.6));
                }
                // Hot barrels wander.
                let hot = Volley {
                    spread: spread * (1.0 + turret.heat * 2.0),
                    ..volley
                };
                let bright = turret.barrel % 3 == 0;
                hot.fire(
                    &mut commands,
                    &assets,
                    &mut rng,
                    RoundLook::Tracer { bright },
                    None,
                );
                commands.burst(move |p| particles::muzzle_flash(p, origin, forward, 0.5));
                if turret.barrel % 4 == 0 {
                    commands.burst(move |p| particles::gun_smoke(p, origin, forward, 0.4));
                }
                let side = muzzle.right().as_vec3();
                effects::casing(
                    &mut commands,
                    &assets,
                    CasingKind::Brass,
                    origin - forward * 0.9,
                    side * 3.0 + Vec3::Y * 2.0 + rng.jitter() * 0.8,
                );
                shake.add(0.03);
                shake.kick(0.06);
            }
            TurretKind::Cannon => {
                if turret.coax.is_some() {
                    turret.coax_left = COAX_ROUNDS;
                    turret.coax_timer = COAX_LAG;
                }
                // Canister shot flies as pellets.
                let look = if spec.blast > 0.0 {
                    RoundLook::Shell
                } else {
                    RoundLook::Pellet
                };
                volley.fire(&mut commands, &assets, &mut rng, look, None);
                commands.burst(move |p| particles::muzzle_flash(p, origin, forward, 2.2));
                commands.burst(move |p| particles::gun_smoke(p, origin, forward, 1.8));
                shake.add(0.35 * jolt);
                shake.kick(0.6 * jolt);
            }
            TurretKind::Scattergun => {
                turret.cooldown = spec.interval;
                turret.shells -= 1;
                turret.loading = 0.0;
                turret.pump = 1.0;
                volley.fire(&mut commands, &assets, &mut rng, RoundLook::Pellet, None);
                commands.burst(move |p| particles::muzzle_flash(p, origin, forward, 1.3));
                commands.burst(move |p| particles::gun_smoke(p, origin, forward, 1.0));
                effects::casing(
                    &mut commands,
                    &assets,
                    CasingKind::Hull,
                    origin - forward * 0.5,
                    muzzle.right().as_vec3() * 2.5 + Vec3::Y * 2.5,
                );
                shake.add(0.2 * jolt);
                shake.kick(0.35 * jolt);
            }
            TurretKind::Railgun => {
                turret.cooldown = if turret.extras.repeater { 0.05 } else { 0.6 };
                if turret.extras.sweep {
                    turret.sweep = rail::SWEEP_TIME;
                    turret.sweep_power = power;
                    turret.sweep_full = power >= turret.extras.max_charge - 1e-3;
                }
                let shot = RailShot {
                    origin,
                    forward,
                    spec,
                    spread,
                    power,
                    carried: &carried,
                    prism: turret.extras.prism,
                };
                if hostile {
                    hostile::rail(
                        &mut commands,
                        &targets.spatial,
                        &assets,
                        &mut rng,
                        &mut car_hits,
                        shot,
                    );
                } else {
                    rail::fire(&mut commands, &mut targets, &assets, &mut rng, shake, shot);
                }
                commands.burst(move |p| particles::rail_flash(p, origin, forward, power));
                shake.add(0.4 * power * jolt);
                shake.kick(0.7 * power * jolt);
            }
            TurretKind::Mortar => {
                // A Barrage scatters its salvo around the target.
                let scatter = turret.extras.scatter;
                let locked = lock.0.filter(|_| !hostile);
                let target = locked.map(|lock| lock.point).or(aim);
                let aim = target.map(|aim| {
                    if scatter <= 0.0 {
                        return aim;
                    }
                    let angle = rng.next() * std::f32::consts::TAU;
                    let reach = rng.next().sqrt() * scatter;
                    aim + Vec3::new(angle.cos(), 0.0, angle.sin()) * reach
                });
                let forward = match (aim, target) {
                    (Some(scattered), Some(aim)) if scatter > 0.0 => {
                        // Turn the tube's bearing onto the scattered point.
                        let from = (aim - origin).xz();
                        let to = (scattered - origin).xz();
                        let turn = from.angle_to(to);
                        Quat::from_rotation_y(-turn) * forward
                    }
                    _ => forward,
                };
                let track = locked.map(|lock| Track {
                    enemy: lock.enemy,
                    offset: aim.map_or(Vec3::ZERO, |aim| aim - lock.point),
                });
                let volley = Volley {
                    forward,
                    track,
                    ..volley
                };
                // Fewer or more charges for the distance, like a real
                // mortar crew.
                let angle = forward.y.clamp(-1.0, 1.0).asin();
                let speed = aim
                    .and_then(|aim| {
                        let offset = aim - origin;
                        let flat = Vec2::new(offset.x, offset.z).length();
                        charge_speed(flat, offset.y, angle, spec.gravity)
                    })
                    .unwrap_or(spec.muzzle_speed)
                    .min(spec.muzzle_speed);
                volley.fire(
                    &mut commands,
                    &assets,
                    &mut rng,
                    RoundLook::MortarShell,
                    Some(speed),
                );
                commands.burst(move |p| particles::muzzle_flash(p, origin, forward, 1.0));
                commands.burst(move |p| particles::gun_smoke(p, origin, forward, 1.2));
                shake.add(0.15 * jolt);
                shake.kick(0.3 * jolt);
            }
        }
        if !hostile {
            next_gauge.0 = Some(gauge(&turret));
        }
    }
    gun_gauge.set_if_neq(next_gauge);
}

/// The bang of a shot; enemy guns sound a little quieter than the
/// player's own.
fn shot_sounds(commands: &mut Commands, kind: TurretKind, origin: Vec3, power: f32, hostile: bool) {
    let gain = if hostile { 0.7 } else { 1.0 };
    let (sfx, loud) = match kind {
        TurretKind::MachineGun => (Sfx::MachineGun, 0.55),
        TurretKind::Cannon => (Sfx::Cannon, 1.0),
        TurretKind::Scattergun => (Sfx::Scattergun, 0.9),
        TurretKind::Railgun => (Sfx::RailFire, 0.4 + 0.6 * power),
        TurretKind::Mortar => (Sfx::Mortar, 0.8),
    };
    commands.write_message(SoundCue::at(sfx, origin).gain(loud * gain));
    if kind == TurretKind::Scattergun {
        commands.write_message(SoundCue::at(Sfx::Rack, origin).gain(0.5 * gain));
    }
}

/// What the HUD shows for a turret.
fn gauge(turret: &Turret) -> TurretGauge {
    let spec = turret.spec;
    match turret.kind {
        TurretKind::MachineGun => TurretGauge {
            kind: if turret.jammed {
                GaugeKind::Jammed
            } else {
                GaugeKind::Heat
            },
            fill: turret.heat,
        },
        TurretKind::Scattergun => TurretGauge {
            kind: GaugeKind::Shells,
            fill: f32::from(turret.shells) / f32::from(turret.extras.tube.max(1)),
        },
        TurretKind::Railgun => TurretGauge {
            kind: GaugeKind::Charge,
            fill: turret.charge / turret.extras.max_charge,
        },
        TurretKind::Cannon | TurretKind::Mortar => TurretGauge {
            kind: GaugeKind::Reload,
            fill: 1.0 - turret.cooldown / spec.interval,
        },
    }
}

/// How the turret's moving parts stand, for the model: recoil and pump
/// travel (0 at rest, 1 at full), machine gun heat, railgun charge, and the
/// muzzle light.
pub(super) struct PartState {
    pub recoil: f32,
    pub pump: f32,
    pub heat: f32,
    pub charge: f32,
    pub flash: f32,
}

pub(super) fn part_state(turret: &Turret) -> PartState {
    PartState {
        // Recoil snaps back at once and returns slowly; the pump goes back,
        // then forward.
        recoil: turret.recoil * turret.recoil,
        pump: (turret.pump * std::f32::consts::PI).sin(),
        heat: turret.heat,
        charge: turret.charge,
        flash: turret.flash,
    }
}
