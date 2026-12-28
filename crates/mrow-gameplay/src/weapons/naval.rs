//! Shells of ships' and armoured trains' guns: each is thrown at a point
//! picked when it is fired and takes a few seconds to get there, while a mark
//! (`mark.rs`) shows where it will burst, so that the player can drive out of
//! it. One about to hit them beeps, faster the closer the shell is.

mod mark;

use avian3d::prelude::*;
use bevy::prelude::*;
use mrow_core::state::AppState;

use super::{
    effects::{self, WeaponAssets},
    projectile::ShotRng,
};
use crate::{
    audio::{Sfx, SoundCue},
    car::{Car, CarHit},
    layers::GameLayer,
    particles::{self, Burst as _},
    terrain::{Terrain, WATER_LEVEL},
};

/// How fast shells fall (m/s²): a flat arc.
const FALL: f32 = 18.0;
/// Seconds before it bursts that a shell is heard coming.
const HEARD: f32 = 1.2;
/// A mark blinks each time this share of the time it had at the last blink is
/// left, down to so many seconds.
const BLINKS: f32 = 0.74;
const LAST: f32 = 0.1;
/// Metres outside a mark at which it is heard, how loud, and the least seconds
/// between two beeps, of whichever marks.
const THREATENS: f32 = 9.0;
const BEEP: f32 = 0.6;
const BEEPS: f32 = 0.09;
/// Size of the burst as it is drawn: smaller than its reach, so that the smoke
/// of salvo after salvo does not blind the player.
const LOOK: f32 = 1.6;
/// How far over the sea one throws up water.
const WET: f32 = 5.0;

/// What a gun throws.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Caliber {
    /// How far its burst reaches (m), and the blow to the car (`CarHit`).
    pub reach: f32,
    pub impact: f32,
    /// Seconds it flies.
    pub flight: f32,
}

#[derive(Component)]
pub(super) struct NavalShell {
    caliber: Caliber,
    velocity: Vec3,
    left: f32,
    heard: bool,
    /// Its mark and where that is, and the time left at the next blink.
    ring: Entity,
    to: Vec3,
    blink: f32,
}

pub(super) fn setup(mut commands: Commands, mut materials: ResMut<Assets<StandardMaterial>>) {
    commands.insert_resource(mark::look(&mut materials));
}

impl Caliber {
    /// The speed that takes a shell from `from` to `to` in its time.
    pub(crate) fn lob(&self, from: Vec3, to: Vec3) -> Vec3 {
        (to - from) / self.flight + Vec3::Y * 0.5 * FALL * self.flight
    }
}

/// A shell on its way.
#[derive(Message, Clone, Copy, Debug)]
pub(crate) struct Bombard {
    pub from: Vec3,
    pub to: Vec3,
    pub caliber: Caliber,
}

pub(super) fn launch(
    mut commands: Commands,
    mut fired: MessageReader<Bombard>,
    terrain: Res<Terrain>,
    spatial: SpatialQuery,
    assets: Res<WeaponAssets>,
    look: Res<mark::MarkLook>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    for &Bombard { from, to, caliber } in fired.read() {
        let floor = terrain.height.floor(to).max(WATER_LEVEL);
        // Or the bridge it is aimed at.
        let over = to + Vec3::Y * 2.0;
        let deck = SpatialQueryFilter::from_mask(GameLayer::Ground);
        let ground = (spatial.cast_ray(over, Dir3::NEG_Y, 6.0, true, &deck))
            .map_or(floor, |hit| (over.y - hit.distance).max(floor));
        let bridged = ground > floor + 0.6;
        let to = to.with_y(ground);
        let velocity = caliber.lob(from, to);
        let ring = mark::lay(&mut commands, &mut meshes, &look, to, caliber.reach, |at| {
            if bridged {
                ground
            } else {
                let at = Vec3::new(at.x, to.y, at.y);
                terrain.height.floor(at).max(WATER_LEVEL)
            }
        });
        commands
            .entity(ring)
            .insert(DespawnOnExit::<AppState>(AppState::InGame));
        commands.spawn((
            Name::new("Naval shell"),
            NavalShell {
                caliber,
                velocity,
                left: caliber.flight,
                heard: false,
                ring,
                to,
                blink: caliber.flight,
            },
            Mesh3d(assets.sphere.clone()),
            MeshMaterial3d(assets.shell_glow.clone()),
            Transform::from_translation(from)
                .looking_to(velocity, Vec3::Y)
                .with_scale(Vec3::new(0.14, 0.14, 1.2)),
            DespawnOnExit::<AppState>(AppState::InGame),
        ));
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn fly(
    mut commands: Commands,
    time: Res<Time>,
    assets: Res<WeaponAssets>,
    spatial: SpatialQuery,
    mut rng: ResMut<ShotRng>,
    mut hits: MessageWriter<CarHit>,
    mut cues: MessageWriter<SoundCue>,
    mut shells: Query<(Entity, &mut NavalShell, &mut Transform)>,
    cars: Query<&Transform, (With<Car>, Without<NavalShell>)>,
    marks: Query<&Children>,
    mut discs: Query<&mut Visibility, With<mark::Disc>>,
    mut quiet: Local<f32>,
) {
    let dt = time.delta_secs();
    *quiet -= dt;
    let car = cars.single().ok().map(|car| car.translation);
    for (entity, mut shell, mut place) in &mut shells {
        shell.left -= dt;
        shell.velocity.y -= FALL * dt;
        place.translation += shell.velocity * dt;
        place.look_to(shell.velocity, Vec3::Y);
        if shell.left <= shell.blink && shell.left > LAST {
            shell.blink = shell.left * BLINKS;
            for disc in marks.get(shell.ring).into_iter().flatten() {
                if let Ok(mut disc) = discs.get_mut(*disc) {
                    disc.toggle_inherited_hidden();
                }
            }
            let reach = shell.caliber.reach + THREATENS;
            if *quiet <= 0.0 && car.is_some_and(|car| car.distance(shell.to) < reach) {
                *quiet = BEEPS;
                cues.write(SoundCue::flat(Sfx::Countdown).gain(BEEP));
            }
        }
        if !shell.heard && shell.left < HEARD {
            shell.heard = true;
            let coming = place.translation + shell.velocity * shell.left;
            cues.write(SoundCue::at(Sfx::Incoming, coming).gain(0.8));
        }
        if shell.left > 0.0 {
            continue;
        }
        commands.entity(entity).despawn();
        commands.entity(shell.ring).try_despawn();
        let at = place.translation;
        let Caliber { reach, impact, .. } = shell.caliber;
        let filter = SpatialQueryFilter::from_mask(GameLayer::Car);
        let ball = Collider::sphere(reach);
        let near = spatial.shape_intersections(&ball, at, Quat::IDENTITY, &filter);
        if !near.is_empty() {
            hits.write(CarHit::enemy(impact).blast().toward(-shell.velocity));
        }
        effects::explosion(&mut commands, &assets, &mut rng, at, Vec3::Y, LOOK);
        if at.y < WATER_LEVEL + WET {
            commands.burst(move |p| particles::splash(p, at, reach * 0.55));
            cues.write(SoundCue::at(Sfx::Splash, at));
        }
    }
}
