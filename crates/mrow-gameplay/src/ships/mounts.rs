//! What turns on ships and their boats, for any code to use: turntables,
//! which follow their ship's `Trained`, and machine guns, which aim and
//! shoot at the target they are given.

use std::f32::consts::{PI, TAU};

use avian3d::prelude::{Physics, PhysicsTime};
use bevy::prelude::*;

use super::{RAISED, Trained, Wrecked, guns::Gun, hitboxes::End};
use crate::weapons::{ShotRng, WeaponAssets, shoot as shoot_round};

/// How fast turrets and machine guns turn, and machine guns tilt, in radians
/// per second.
const TURNING: f32 = 0.5;
const SWIVELS: f32 = 1.4;
const TILTING: f32 = 1.2;
/// How far down and up machine guns tilt.
const TILT: (f32, f32) = (-0.35, 1.1);
/// How far off (radians) one may still point to shoot.
const CLOSE: f32 = 0.05;
/// Seconds a burst lasts, and the wait after it.
const BURST: (f32, f32) = (1.4, 1.6);

/// A part that turns about its upright axis: a gun turret, or a machine
/// gun's mount.
#[derive(Component)]
pub(super) struct Turntable {
    pub ship: Entity,
    pub end: End,
    /// Where it should point, and points.
    pub wanted: f32,
    at: f32,
    /// Whether it carries a machine gun, which turns it itself and faster.
    pub light: bool,
}

impl Turntable {
    pub(super) fn new(ship: Entity, at: f32, aft: bool) -> Self {
        Self {
            ship,
            end: if aft { End::Aft } else { End::Fore },
            wanted: at,
            at,
            light: false,
        }
    }
}

/// The barrels of machine guns, a child of the `Turntable` they turn with.
/// They point along -Z.
#[derive(Component)]
pub(super) struct MachineGun {
    /// The point it shoots at, if any.
    pub target: Option<Vec3>,
    muzzles: &'static [Vec3],
    tilt: f32,
    /// Seconds since its burst began, and until its next round.
    burst: f32,
    due: f32,
    next: usize,
}

impl MachineGun {
    pub(super) fn new(muzzles: &'static [Vec3]) -> Self {
        Self {
            target: None,
            muzzles,
            tilt: 0.0,
            burst: 0.0,
            due: 0.0,
            next: 0,
        }
    }
}

/// Points everything on a ship where it is newly trained.
pub(super) fn train(
    ships: Query<(Entity, &Trained), (Changed<Trained>, Without<Wrecked>)>,
    mut tables: Query<&mut Turntable>,
    mut guns: Query<(&Gun, &mut Transform)>,
) {
    for (ship, trained) in &ships {
        for mut table in tables.iter_mut().filter(|table| table.ship == ship) {
            table.wanted = trained.0;
        }
        for (_, mut place) in guns.iter_mut().filter(|(gun, _)| gun.ship == ship) {
            place.rotation = Quat::from_rotation_x(RAISED);
        }
    }
}

pub(super) fn turn(time: Res<Time>, mut tables: Query<(&mut Turntable, &mut Transform)>) {
    for (mut table, mut place) in &mut tables {
        let speed = if table.light { SWIVELS } else { TURNING };
        let step = speed * time.delta_secs();
        let off = (table.wanted - table.at + PI).rem_euclid(TAU) - PI;
        if off.abs() < 1e-4 {
            continue;
        }
        table.at += off.clamp(-step, step);
        place.rotation = Quat::from_rotation_y(table.at);
    }
}

/// Aims machine guns that have a target, and shoots in bursts.
pub(super) fn shoot(
    time: Res<Time>,
    physics: Res<Time<Physics>>,
    assets: Res<WeaponAssets>,
    mut rng: ResMut<ShotRng>,
    mut guns: Query<(&mut MachineGun, &mut Transform, &GlobalTransform, &ChildOf)>,
    mut tables: Query<(&mut Turntable, &GlobalTransform)>,
    mut commands: Commands,
) {
    if physics.is_paused() {
        return;
    }
    let dt = time.delta_secs();
    for (mut gun, mut place, global, parent) in &mut guns {
        let Some(target) = gun.target else {
            continue;
        };
        let Ok((mut table, mount)) = tables.get_mut(parent.parent()) else {
            continue;
        };
        let base = mount.rotation() * Quat::from_rotation_y(-table.at);
        let to = base.inverse() * (target - global.translation());
        table.wanted = (-to.x).atan2(-to.z);
        let up = to.y.atan2(to.xz().length()).clamp(TILT.0, TILT.1);
        gun.tilt += (up - gun.tilt).clamp(-TILTING * dt, TILTING * dt);
        place.rotation = Quat::from_rotation_x(gun.tilt);

        gun.burst += dt;
        if gun.burst > BURST.0 + BURST.1 {
            gun.burst = 0.0;
        }
        gun.due -= dt;
        let way = global.forward().as_vec3();
        let close = way.angle_between(target - global.translation()) < CLOSE;
        if gun.burst < BURST.0 && gun.due <= 0.0 && close {
            let from = global.transform_point(gun.muzzles[gun.next % gun.muzzles.len()]);
            gun.next += 1;
            gun.due = shoot_round(&mut commands, &assets, &mut rng, from, way);
        }
    }
}
