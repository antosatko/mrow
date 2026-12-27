//! The guns of the ships off the pier, which fire now and then for show:
//! flash, smoke, a bang, the barrels' kick, and a shell that falls into the
//! water well short of the pier. Given a target they shoot in earnest
//! (`weapons/naval.rs`).

use avian3d::prelude::{Physics, PhysicsTime};
use bevy::prelude::*;
use mrow_core::state::AppState;

use super::{Ship, Trained, Wrecked};
use crate::{
    audio::{Sfx, SoundCue},
    environment::MistLamp,
    particles::{self, Burst as _},
    terrain::WATER_LEVEL,
    tuning::tune,
    weapons::{Bombard, Caliber, ShotRng, WeaponAssets},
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

/// Tells a ship to shoot at a place in earnest with everything it has.
#[derive(Message, Clone, Copy, Debug)]
pub(crate) struct Salvo {
    /// The look of the ship.
    pub ship: Entity,
    pub to: Vec3,
    pub caliber: Caliber,
    /// One shell that lands just there; the ship's other guns fire for show.
    pub exact: bool,
}

/// Seconds until a ship's next salvo.
#[derive(Component)]
pub(super) struct Battery(f32);

/// The barrels of one mount, which point along their node's -Z.
#[derive(Component)]
pub(super) struct Gun {
    pub ship: Entity,
    pub aft: bool,
    /// Where its next shells go in earnest; without it they are for show.
    pub target: Option<Vec3>,
    /// What it throws there, if not its own shells.
    throws: Option<Caliber>,
    exact: bool,
    muzzles: &'static [Vec3],
    /// Size of its flash, and how far (m) the barrels kick back.
    size: f32,
    kick: f32,
    /// Where the barrels rest, and how far back they are, 0 to 1.
    home: Vec3,
    back: f32,
    /// Seconds until it fires, once its ship opens fire.
    pub due: Option<f32>,
}

impl Gun {
    pub(super) fn caliber(&self) -> Caliber {
        if self.size > 2.0 {
            Caliber {
                reach: 6.5,
                impact: 5.6,
                flight: 2.7,
            }
        } else {
            Caliber {
                reach: 4.6,
                impact: 3.6,
                flight: 2.3,
            }
        }
    }

    pub(super) fn new(ship: Entity, kind: Ship, aft: bool, home: Vec3) -> Self {
        const PAIR: [Vec3; 2] = [Vec3::new(-0.27, 0.0, -2.8), Vec3::new(0.27, 0.0, -2.8)];
        const SHORT: [Vec3; 2] = [Vec3::new(-0.24, 0.0, -1.65), Vec3::new(0.24, 0.0, -1.65)];
        const ONE: [Vec3; 1] = [Vec3::new(0.0, 0.0, -1.0)];
        let (muzzles, size, kick): (&[Vec3], _, _) = match kind {
            Ship::Masaryk => (&SHORT, 2.6, 0.45),
            Ship::Monitor => (&PAIR, 2.6, 0.45),
            Ship::Omd(_) => (&ONE, 1.5, 0.22),
        };
        Self {
            ship,
            aft,
            target: None,
            throws: None,
            exact: false,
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
    new: Query<
        Entity,
        (
            With<Ship>,
            With<Trained>,
            Without<Battery>,
            Without<Wrecked>,
        ),
    >,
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

/// Has guns shoot as a `Salvo` says.
pub(super) fn obey(mut salvos: MessageReader<Salvo>, mut guns: Query<&mut Gun>) {
    for salvo in salvos.read() {
        for mut gun in guns.iter_mut().filter(|gun| gun.ship == salvo.ship) {
            gun.target = (!salvo.exact || !gun.aft).then_some(salvo.to);
            gun.exact = salvo.exact;
            gun.throws = Some(salvo.caliber);
            gun.due = Some(if gun.aft { 0.35 } else { 0.0 });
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
    mut bombard: MessageWriter<Bombard>,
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
        let caliber = gun.throws.take().unwrap_or(gun.caliber());
        let target = gun.target.take();
        let exact = std::mem::take(&mut gun.exact);
        let mut middle = Vec3::ZERO;
        for (index, muzzle) in gun.muzzles.iter().enumerate() {
            let at = global.transform_point(*muzzle);
            middle += at / gun.muzzles.len() as f32;
            let size = gun.size;
            commands.burst(move |p| {
                particles::muzzle_flash(p, at, way, size * 1.3);
                particles::gun_smoke(p, at, way, size * 1.5);
            });
            if let Some(to) = target {
                if exact && index > 0 {
                    continue;
                }
                let off = if exact {
                    Vec3::ZERO
                } else {
                    rng.jitter() * Vec3::new(4.0, 0.0, 4.0)
                };
                bombard.write(Bombard {
                    from: at,
                    to: to + off,
                    caliber,
                });
                continue;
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
        let sfx = if target.is_some() {
            Sfx::NavalGun
        } else {
            Sfx::Cannon
        };
        cues.write(SoundCue::at(sfx, middle).gain((0.4 + 0.25 * gun.size).min(1.0)));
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
    mut shells: Query<(Entity, &mut Shell, &mut Transform)>,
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
        let size = shell.size;
        commands.burst(move |p| particles::splash(p, at, size * 1.3));
        cues.write(SoundCue::at(Sfx::Splash, at).gain(0.9));
    }
}
