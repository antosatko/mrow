//! Shells of ships' and armoured trains' guns: each is thrown at a point
//! picked when it is fired and takes a few seconds to get there, while a red
//! ring shows where it will burst, so that the player can drive out of it.

use avian3d::prelude::*;
use bevy::prelude::*;
use mrow_core::state::AppState;

use super::{
    effects::{self, WeaponAssets},
    projectile::ShotRng,
};
use crate::{
    audio::{Sfx, SoundCue},
    car::CarHit,
    layers::GameLayer,
    particles::{self, Burst as _},
    terrain::{Terrain, WATER_LEVEL},
};

/// How fast shells fall (m/s²): a flat arc.
const FALL: f32 = 18.0;
/// Seconds before it bursts that a shell is heard coming.
const HEARD: f32 = 1.2;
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
    ring: Entity,
}

#[derive(Resource)]
pub(super) struct RingLook(Handle<Mesh>, Handle<StandardMaterial>);

pub(super) fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.insert_resource(RingLook(
        meshes.add(Torus::new(0.93, 1.0)),
        materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.2, 0.1),
            emissive: LinearRgba::rgb(3.0, 0.4, 0.2),
            unlit: true,
            ..default()
        }),
    ));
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
    look: Res<RingLook>,
) {
    for &Bombard { from, to, caliber } in fired.read() {
        let ground = terrain.height.floor(to).max(WATER_LEVEL);
        // Or the bridge it is aimed at.
        let over = to + Vec3::Y * 2.0;
        let deck = SpatialQueryFilter::from_mask(GameLayer::Ground);
        let ground = (spatial.cast_ray(over, Dir3::NEG_Y, 6.0, true, &deck))
            .map_or(ground, |hit| (over.y - hit.distance).max(ground));
        let to = to.with_y(ground);
        let velocity = caliber.lob(from, to);
        let ring = commands
            .spawn((
                Name::new("Shell's mark"),
                Mesh3d(look.0.clone()),
                MeshMaterial3d(look.1.clone()),
                Transform::from_translation(to + Vec3::Y * 0.12).with_scale(Vec3::new(
                    caliber.reach,
                    1.0,
                    caliber.reach,
                )),
                bevy::light::NotShadowCaster,
                DespawnOnExit::<AppState>(AppState::InGame),
            ))
            .id();
        commands.spawn((
            Name::new("Naval shell"),
            NavalShell {
                caliber,
                velocity,
                left: caliber.flight,
                heard: false,
                ring,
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
) {
    let dt = time.delta_secs();
    for (entity, mut shell, mut place) in &mut shells {
        shell.left -= dt;
        shell.velocity.y -= FALL * dt;
        place.translation += shell.velocity * dt;
        place.look_to(shell.velocity, Vec3::Y);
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
