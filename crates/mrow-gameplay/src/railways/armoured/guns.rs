//! What moves on the armoured train besides its wheels: turrets, machine
//! guns and the mortar, which aim at the player and fire, the machine guns
//! first at a friend of theirs in the air close by; its searchlights;
//! and the flaps over the mortar and the engine's vents.

use std::f32::consts::{PI, TAU};

use bevy::{prelude::*, world_serialization::WorldInstanceReady};

use super::{Kind, Raid, Stage, Wagon};
use crate::{
    audio::{Sfx, SoundCue},
    car::Car,
    environment::MistBeam,
    particles::{self, Burst as _},
    weapons::{Bombard, Caliber, Shootable, ShotRng, WeaponAssets, shoot as shoot_round},
    weather::Weather,
};

use avian3d::prelude::LinearVelocity;

/// How far turrets, machine guns and the mortar shoot (m).
const FAR: f32 = 260.0;
const CLOSE: f32 = 125.0;
/// How near the player's helicopter draws their fire (m), and how fast their
/// rounds are taken to fly when they lead it (m/s).
const AIR: f32 = 115.0;
const ROUND: f32 = 300.0;
/// Seconds between two shots of a turret, and of the mortar.
const EVERY: (f32, f32) = (3.0, 8.0);
/// How far ahead of its pivot a turret's muzzle is (`tools/blender_soviet.py`).
const MUZZLE: f32 = 2.5;
/// How fast the train's shells fly (m/s), and how far off they may fall.
const SPEED: f32 = 85.0;
const SCATTER: f32 = 5.0;
/// How much of the way the player will have gone they aim for.
const LEAD: f32 = 0.6;
/// Machine guns take turns of so many seconds, one of so many at a time.
const TURN: f32 = 2.6;
const TURNS: usize = 3;
/// How fast mounts turn and barrels tilt (radians a second), how far these
/// go down and up, and how well a mount must point before it fires.
const TRAVERSE: f32 = 0.9;
const TILTING: f32 = 0.9;
const TILT: (f32, f32) = (-0.3, 0.6);
/// How far up machine guns go.
const STEEP: f32 = 1.2;
const TRUE: f32 = 0.12;
/// The engine's vents stand shut and then open for so many seconds.
const VENTS: (f32, f32) = (9.0, 6.0);
/// How far vents and hatches swing.
const SWING: (f32, f32) = (1.83, 2.06);
const LAMPLIGHT: f32 = 9.0e7;
const SPREAD: f32 = 0.12;

/// The model of a wagon.
#[derive(Component)]
pub(super) struct Look;

/// A turret, a machine gun's mount or a searchlight, turning on a wagon.
#[derive(Component)]
pub(super) struct Mount {
    wagon: Entity,
    /// Of machine guns, which also shoot at what flies.
    small: bool,
    at: f32,
    off: f32,
}

/// What a machine gun at `from` shoots at: the player's helicopter, led, if
/// it is near, or else the player.
fn mark(
    from: Vec3,
    player: Vec3,
    flyers: &Query<(&GlobalTransform, &LinearVelocity), With<Shootable>>,
) -> Vec3 {
    (flyers.iter())
        .map(|(at, drive)| (at.translation(), drive.0))
        .find(|(at, _)| at.distance(from) < AIR)
        .map_or(player, |(at, drive)| at + drive * at.distance(from) / ROUND)
}

/// Barrels in a mount, or the mortar.
#[derive(Component)]
pub(super) struct Barrel {
    wagon: Entity,
    mount: Option<Entity>,
    kind: BarrelKind,
    tilt: f32,
    wanted: f32,
    due: f32,
    next: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BarrelKind {
    Cannon,
    MachineGuns,
    Mortar,
}

/// A vent of the engine or a hatch over the mortar.
#[derive(Component)]
pub(super) struct Flap {
    wagon: Entity,
    vent: bool,
    /// Which way it swings.
    side: f32,
    /// How open it is, 0 to 1.
    open: f32,
}

impl Flap {
    pub(super) fn bares(&self) -> bool {
        self.vent && self.open > 0.5
    }
}

pub(super) fn fit(
    ready: On<WorldInstanceReady>,
    looks: Query<&ChildOf, With<Look>>,
    children: Query<&Children>,
    parents: Query<&ChildOf>,
    names: Query<(&Name, &Transform)>,
    mut commands: Commands,
) {
    let Ok(wagon) = looks.get(ready.entity).map(ChildOf::parent) else {
        return;
    };
    for part in children.iter_descendants(ready.entity) {
        let Ok((name, place)) = names.get(part) else {
            continue;
        };
        let name = name.as_str();
        let side = if name.ends_with("-left") { 1.0 } else { -1.0 };
        let barrel = |kind| Barrel {
            wagon,
            mount: parents.get(part).ok().map(ChildOf::parent),
            kind,
            tilt: 0.0,
            wanted: 0.0,
            due: 2.0,
            next: 0,
        };
        let mut part = commands.entity(part);
        match name {
            "guns" => {
                part.insert(barrel(BarrelKind::Cannon));
            }
            "mortar" => {
                part.insert(Barrel {
                    mount: None,
                    ..barrel(BarrelKind::Mortar)
                });
            }
            "mgs-fore" | "mgs-aft" => {
                part.insert(barrel(BarrelKind::MachineGuns));
            }
            "turret" | "mg-fore" | "mg-aft" | "searchlight" => {
                let ahead = place.rotation * Vec3::NEG_Z;
                part.insert(Mount {
                    wagon,
                    small: name.starts_with("mg-"),
                    at: (-ahead.x).atan2(-ahead.z),
                    off: PI,
                });
                if name == "searchlight" {
                    part.with_child((
                        SpotLight {
                            color: Color::srgb(1.0, 0.95, 0.82),
                            intensity: 0.0,
                            range: 170.0,
                            inner_angle: SPREAD * 0.5,
                            outer_angle: SPREAD,
                            ..default()
                        },
                        MistBeam {
                            tint: LinearRgba::BLACK,
                            spread: SPREAD,
                            length: 170.0,
                        },
                        Transform::from_xyz(0.0, 0.42, -0.3)
                            .with_rotation(Quat::from_rotation_x(-0.02)),
                    ));
                }
            }
            "vent-left" | "vent-right" | "hatch-left" | "hatch-right" => {
                part.insert(Flap {
                    wagon,
                    vent: name.starts_with("vent"),
                    side,
                    open: 0.0,
                });
            }
            _ => {}
        }
    }
}

/// Turns every mount to its mark, and lights the searchlights by night.
pub(super) fn aim(
    time: Res<Time>,
    weather: Res<Weather>,
    cars: Query<&Transform, (With<Car>, Without<Mount>)>,
    flyers: Query<(&GlobalTransform, &LinearVelocity), With<Shootable>>,
    wagons: Query<(&Wagon, &GlobalTransform)>,
    mut mounts: Query<(&mut Mount, &mut Transform)>,
    mut lamps: Query<(&mut SpotLight, &mut MistBeam, &ChildOf)>,
) {
    let Ok(car) = cars.single() else {
        return;
    };
    let step = TRAVERSE * time.delta_secs();
    for (mut mount, mut place) in &mut mounts {
        let Ok((wagon, frame)) = wagons.get(mount.wagon) else {
            continue;
        };
        if wagon.broken {
            continue;
        }
        let to = if mount.small {
            let from = frame.transform_point(place.translation);
            mark(from, car.translation, &flyers)
        } else {
            car.translation
        };
        let to = frame.affine().inverse().transform_point3(to) - place.translation;
        let off = ((-to.x).atan2(-to.z) - mount.at + PI).rem_euclid(TAU) - PI;
        mount.off = off;
        mount.at += off.clamp(-step, step);
        place.rotation = Quat::from_rotation_y(mount.at);
    }
    let night = weather.day().night;
    for (mut lamp, mut beam, mount) in &mut lamps {
        let Ok((mount, _)) = mounts.get(mount.parent()) else {
            continue;
        };
        let works = wagons
            .get(mount.wagon)
            .is_ok_and(|(wagon, _)| !wagon.broken);
        let lit = if works { night } else { 0.0 };
        lamp.intensity = LAMPLIGHT * lit;
        beam.tint = lamp.color.to_linear() * lit;
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn shoot(
    time: Res<Time>,
    raid: Res<Raid>,
    assets: Res<WeaponAssets>,
    cars: Query<(&Transform, &LinearVelocity), (With<Car>, Without<Barrel>)>,
    flyers: Query<(&GlobalTransform, &LinearVelocity), With<Shootable>>,
    wagons: Query<&Wagon>,
    mounts: Query<&Mount>,
    flaps: Query<&Flap>,
    mut barrels: Query<(&mut Barrel, &mut Transform, &GlobalTransform)>,
    mut rng: ResMut<ShotRng>,
    mut bombard: MessageWriter<Bombard>,
    mut cues: MessageWriter<SoundCue>,
    mut commands: Commands,
) {
    let (Some(run), Ok((car, velocity))) = (&raid.0, cars.single()) else {
        return;
    };
    if run.stage != Stage::Running || !run.roused {
        return;
    }
    let dt = time.delta_secs();
    let turn = (run.clock / TURN) as usize % TURNS;
    let player = car.translation;
    for (mut barrel, mut place, global) in &mut barrels {
        let Ok(wagon) = wagons.get(barrel.wagon) else {
            continue;
        };
        if wagon.broken {
            continue;
        }
        let from = global.translation();
        let to = match barrel.kind {
            BarrelKind::MachineGuns => mark(from, player, &flyers),
            _ => player,
        } - from;
        let far = to.length();
        let aligned = (barrel.mount.and_then(|mount| mounts.get(mount).ok()))
            .is_none_or(|mount| mount.off.abs() < TRUE);
        barrel.due -= dt;
        barrel.tilt += (barrel.wanted - barrel.tilt).clamp(-TILTING * dt, TILTING * dt);
        if barrel.kind != BarrelKind::Mortar {
            place.rotation = Quat::from_rotation_x(barrel.tilt);
        }
        match barrel.kind {
            BarrelKind::MachineGuns => {
                barrel.wanted = to.y.atan2(to.xz().length()).clamp(TILT.0, STEEP);
                if far > CLOSE || !aligned || barrel.due > 0.0 || wagon.index % TURNS != turn {
                    continue;
                }
                let x = if barrel.next.is_multiple_of(2) {
                    0.14
                } else {
                    -0.14
                };
                barrel.next += 1;
                let from = global.transform_point(Vec3::new(x, 0.0, -0.72));
                let way = global.forward().as_vec3();
                barrel.due = shoot_round(&mut commands, &assets, &mut rng, from, way);
            }
            BarrelKind::Cannon | BarrelKind::Mortar => {
                let mortar = barrel.kind == BarrelKind::Mortar;
                let caliber = if mortar {
                    Caliber {
                        reach: 6.0,
                        impact: 4.6,
                        flight: 3.4,
                    }
                } else {
                    Caliber {
                        reach: 4.4,
                        impact: 3.4,
                        flight: (far / SPEED).clamp(0.9, 2.6),
                    }
                };
                let off = rng.jitter() * Vec3::new(1.0, 0.0, 1.0) * SCATTER;
                let ahead = velocity.0.with_y(0.0) * caliber.flight * LEAD;
                let from = global.transform_point(if mortar {
                    Vec3::Y * 0.9
                } else {
                    Vec3::NEG_Z * MUZZLE
                });
                let throw = caliber.lob(from, player + ahead);
                barrel.wanted = throw.y.atan2(throw.xz().length()).clamp(TILT.0, TILT.1);
                let shut = mortar
                    && !(flaps.iter()).any(|flap| flap.wagon == barrel.wagon && flap.open > 0.9);
                if far > FAR || !aligned || barrel.due > 0.0 || shut {
                    continue;
                }
                let every = if mortar { EVERY.1 } else { EVERY.0 };
                barrel.due = every * (0.85 + 0.3 * rng.next());
                bombard.write(Bombard {
                    from,
                    to: player + ahead + off,
                    caliber,
                });
                let way = throw.normalize_or(Vec3::Y);
                cues.write(SoundCue::at(Sfx::Cannon, from));
                commands.burst(move |p| {
                    particles::muzzle_flash(p, from, way, 2.2);
                    particles::gun_smoke(p, from, way, 1.6);
                });
            }
        }
    }
}

/// Swings the hatches open as the mortar gets ready, and the vents when the
/// engine must breathe.
pub(super) fn flap(
    time: Res<Time>,
    raid: Res<Raid>,
    wagons: Query<&Wagon>,
    barrels: Query<&Barrel>,
    mut flaps: Query<(&mut Flap, &mut Transform)>,
) {
    let Some(run) = &raid.0 else {
        return;
    };
    let breathing = run.clock % (VENTS.0 + VENTS.1) > VENTS.0;
    for (mut flap, mut place) in &mut flaps {
        let Ok(wagon) = wagons.get(flap.wagon) else {
            continue;
        };
        let open = if flap.vent {
            breathing || wagon.broken
        } else {
            wagon.broken
                || (barrels.iter()).any(|barrel| {
                    barrel.wagon == flap.wagon
                        && barrel.kind == BarrelKind::Mortar
                        && (barrel.due < 1.2 || barrel.due > EVERY.1 * 0.85 - 0.8)
                })
        };
        let step = 1.6 * time.delta_secs();
        let wanted = if open { 1.0 } else { 0.0 };
        flap.open += (wanted - flap.open).clamp(-step, step);
        let swing = if flap.vent { -SWING.0 } else { SWING.1 };
        place.rotation = Quat::from_rotation_z(swing * flap.side * flap.open);
        debug_assert!(!flap.vent || wagon.kind == Kind::Engine);
    }
}
