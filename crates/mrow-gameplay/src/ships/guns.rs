//! The guns of the ships off the pier, which fire now and then for show:
//! flash, smoke, a bang, the barrels' kick, and a shell that falls into the
//! water well short of the pier. Nothing is hurt by it.

use avian3d::prelude::{Physics, PhysicsTime};
use bevy::prelude::*;
use mrow_core::state::AppState;

use super::{Ship, Trained};
use crate::{
    audio::{Sfx, SoundCue},
    environment::MistLamp,
    terrain::WATER_LEVEL,
    tuning::tune,
    weapons::{ShotRng, WeaponAssets, muzzle_flash, puff, smoke},
};

/// Seconds between a ship's salvos: at least, and at most this much more.
const EVERY: (f32, f32) = (22.0, 40.0);
/// The aft gun fires this long after the fore gun, at least, and at most
/// this much more.
const AFTER: (f32, f32) = (0.5, 0.9);
/// A shell's speed (m/s), at least and at most this much more, and its fall
/// (m/s²). Guns raised by `super::RAISED` throw it 40 to 70 m, short of the
/// pier (`super::OFFING`).
const SPEED: (f32, f32) = (90.0, 30.0);
const FALL: f32 = 61.0;
/// How fast the barrels run out again after the kick, per second.
const RUN_OUT: f32 = 3.5;
/// Lumens of a flash of size 1, how far it lights, and how fast it dies, per
/// second.
const FLASH: f32 = 2.5e8;
const LIGHTS: f32 = 70.0;
const DIES: f32 = 9.0;
const GLOW: LinearRgba = LinearRgba::rgb(1.0, 0.6, 0.28);

/// Seconds until a ship's next salvo.
#[derive(Component)]
pub(super) struct Battery(f32);

/// The barrels of one mount, which point along their node's -Z.
#[derive(Component)]
pub(super) struct Gun {
    ship: Entity,
    aft: bool,
    muzzles: &'static [Vec3],
    /// Size of its flash, and how far (m) the barrels kick back.
    size: f32,
    kick: f32,
    /// Where the barrels rest, and how far back they are, 0 to 1.
    home: Vec3,
    back: f32,
    /// Seconds until it fires, once its ship opens fire.
    due: Option<f32>,
}

impl Gun {
    pub(super) fn new(ship: Entity, kind: Ship, aft: bool, home: Vec3) -> Self {
        const PAIR: [Vec3; 2] = [Vec3::new(-0.27, 0.0, -2.8), Vec3::new(0.27, 0.0, -2.8)];
        const ONE: [Vec3; 1] = [Vec3::new(0.0, 0.0, -1.0)];
        let (muzzles, size, kick): (&[Vec3], _, _) = match kind {
            Ship::Masaryk => (&PAIR, 2.6, 0.45),
            Ship::Omd(_) => (&ONE, 1.5, 0.22),
        };
        Self {
            ship,
            aft,
            muzzles,
            size,
            kick,
            home,
            back: 0.0,
            due: None,
        }
    }
}

/// The light of a shot, on the ship and in the mist.
#[derive(Component)]
pub(super) struct Flash(f32);

#[derive(Component)]
pub(super) struct Shell {
    velocity: Vec3,
    size: f32,
}

fn between((least, more): (f32, f32), rng: &mut ShotRng) -> f32 {
    least + more * rng.next()
}

/// Lets each ship whose guns are trained open fire when it is time.
pub(super) fn command(
    time: Res<Time>,
    physics: Res<Time<Physics>>,
    new: Query<Entity, (With<Ship>, With<Trained>, Without<Battery>)>,
    mut ships: Query<(Entity, &mut Battery)>,
    mut guns: Query<&mut Gun>,
    mut rng: ResMut<ShotRng>,
    mut commands: Commands,
) {
    if physics.is_paused() {
        return;
    }
    for ship in &new {
        // Not all at once, nor long after they come into sight.
        let first = 4.0 + EVERY.1 * rng.next();
        commands.entity(ship).insert(Battery(first));
    }
    for (ship, mut battery) in &mut ships {
        battery.0 -= time.delta_secs() * tune("salvos", 1.0);
        if battery.0 > 0.0 {
            continue;
        }
        battery.0 = between(EVERY, &mut rng);
        for mut gun in guns.iter_mut().filter(|gun| gun.ship == ship) {
            let wait = if gun.aft {
                between(AFTER, &mut rng)
            } else {
                0.0
            };
            gun.due = Some(wait);
        }
    }
}

pub(super) fn fire(
    time: Res<Time>,
    physics: Res<Time<Physics>>,
    assets: Res<WeaponAssets>,
    mut guns: Query<(&mut Gun, &mut Transform, &GlobalTransform)>,
    mut rng: ResMut<ShotRng>,
    mut cues: MessageWriter<SoundCue>,
    mut commands: Commands,
) {
    if physics.is_paused() {
        return;
    }
    let dt = time.delta_secs();
    for (mut gun, mut place, global) in &mut guns {
        if gun.back > 0.0 {
            gun.back = (gun.back - RUN_OUT * dt * gun.back.max(0.15)).max(0.0);
            place.translation = gun.home + place.rotation * Vec3::Z * gun.kick * gun.back;
        }
        let Some(due) = &mut gun.due else {
            continue;
        };
        *due -= dt;
        if *due > 0.0 {
            continue;
        }
        gun.due = None;
        gun.back = 1.0;
        let way = global.forward().as_vec3();
        let mut middle = Vec3::ZERO;
        for muzzle in gun.muzzles {
            let at = global.transform_point(*muzzle);
            middle += at / gun.muzzles.len() as f32;
            muzzle_flash(&mut commands, &assets, at, way, gun.size);
            // Many small puffs, as a large one looks like a bubble.
            for i in 0..12 {
                let thrown = way * (12.0 - 0.9 * i as f32) + rng.jitter() * 4.5 + Vec3::Y;
                let from = at + way * 0.4 + rng.jitter() * 0.5 * gun.size;
                let size = gun.size * (0.14 + 0.16 * rng.next());
                let life = 1.6 + 1.4 * rng.next();
                smoke(&mut commands, &assets, from, thrown, size, life);
            }
            let velocity = (way + rng.jitter() * 0.03) * between(SPEED, &mut rng);
            commands.spawn((
                Name::new("Ship's shell"),
                Shell {
                    velocity,
                    size: gun.size,
                },
                Mesh3d(assets.sphere.clone()),
                MeshMaterial3d(assets.shell_glow.clone()),
                Transform::from_translation(at)
                    .looking_to(way, Vec3::Y)
                    .with_scale(Vec3::new(0.09, 0.09, 0.8)),
                DespawnOnExit::<AppState>(AppState::InGame),
            ));
        }
        commands.spawn((
            Name::new("Gun flash"),
            Flash(gun.size),
            PointLight {
                color: GLOW.into(),
                intensity: FLASH * gun.size,
                range: LIGHTS,
                ..default()
            },
            MistLamp {
                tint: GLOW,
                strength: gun.size,
            },
            Transform::from_translation(middle + way * 1.5),
            DespawnOnExit::<AppState>(AppState::InGame),
        ));
        cues.write(SoundCue::at(Sfx::Cannon, middle).gain((0.4 + 0.25 * gun.size).min(1.0)));
    }
}

pub(super) fn fade(
    time: Res<Time>,
    mut flashes: Query<(Entity, &mut Flash, &mut PointLight, &mut MistLamp)>,
    mut commands: Commands,
) {
    for (entity, mut flash, mut light, mut glow) in &mut flashes {
        flash.0 *= (-DIES * time.delta_secs()).exp();
        light.intensity = FLASH * flash.0;
        glow.strength = flash.0;
        if flash.0 < 0.02 {
            commands.entity(entity).despawn();
        }
    }
}

/// Moves the shells, and throws up a column of water where one falls.
pub(super) fn fly(
    time: Res<Time>,
    physics: Res<Time<Physics>>,
    assets: Res<WeaponAssets>,
    mut shells: Query<(Entity, &mut Shell, &mut Transform)>,
    mut rng: ResMut<ShotRng>,
    mut cues: MessageWriter<SoundCue>,
    mut commands: Commands,
) {
    if physics.is_paused() {
        return;
    }
    let dt = time.delta_secs();
    for (entity, mut shell, mut place) in &mut shells {
        shell.velocity.y -= FALL * dt;
        place.translation += shell.velocity * dt;
        place.look_to(shell.velocity, Vec3::Y);
        if place.translation.y > WATER_LEVEL {
            continue;
        }
        commands.entity(entity).despawn();
        let at = place.translation.with_y(WATER_LEVEL);
        for i in 0..22 {
            let high = i as f32 / 21.0;
            let wide = 5.0 - 3.6 * high;
            let up = Vec3::Y * (1.0 + 15.0 * high) + rng.jitter() * Vec3::new(wide, 1.0, wide);
            let size = shell.size * (0.22 - 0.1 * high);
            let life = 0.8 + 0.5 * rng.next();
            puff(&mut commands, &assets.spray, &assets, at, up, size, life);
        }
        cues.write(SoundCue::at(Sfx::Splash, at).gain(0.9));
    }
}
