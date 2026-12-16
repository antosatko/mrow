//! Lightning in storms: now and then a bolt from the clouds to the land
//! around the player, one soft flash of light, and thunder that arrives as
//! much later as the bolt is far. It harms nothing.

use std::f32::consts::{PI, TAU};

use avian3d::prelude::{Physics, PhysicsTime};
use bevy::{light::NotShadowCaster, prelude::*};
use mrow_core::state::AppState;

use crate::{
    audio::{Sfx, SoundCue},
    camera::GameplayCamera,
    terrain::{SplitMix, Terrain, TerrainChunks},
    weather::Weather,
};

/// Shortest and longest wait between bolts, in seconds.
const WAIT: (f32, f32) = (5.0, 16.0);
/// How far away bolts strike, in metres.
const DISTANCE: (f32, f32) = (220.0, 750.0);
/// Height bolts come from, above where they strike.
const HEIGHT: f32 = 420.0;
const PIECES: usize = 14;
/// Seconds a bolt stays, and its flash takes to fade.
const BOLT_TIME: f32 = 0.22;
const FLASH_TIME: f32 = 0.45;
const SOUND_SPEED: f32 = 340.0;

#[derive(Resource, Debug, Default)]
pub(crate) struct Lightning {
    wait: f32,
    /// Seconds left of the flash, and how bright it was for its distance.
    flash: f32,
    strength: f32,
    /// Thunder on its way: seconds until it is heard, and how loud.
    thunder: Vec<(f32, f32)>,
    strikes: i32,
}

impl Lightning {
    /// Light of the flash right now, from 0 to 1.
    pub(super) fn flash(&self) -> f32 {
        (self.flash / FLASH_TIME).max(0.0).powi(2) * self.strength
    }
}

#[derive(Component)]
pub(super) struct Bolt(f32);

#[derive(Resource)]
pub(super) struct BoltMaterial(Handle<StandardMaterial>);

pub(super) fn setup_bolts(mut commands: Commands, mut materials: ResMut<Assets<StandardMaterial>>) {
    commands.insert_resource(BoltMaterial(materials.add(StandardMaterial {
        base_color: Color::linear_rgb(14.0, 16.0, 24.0),
        unlit: true,
        fog_enabled: false,
        ..default()
    })));
}

pub(super) fn reset_lightning(mut lightning: ResMut<Lightning>) {
    *lightning = Lightning {
        wait: WAIT.0,
        ..default()
    };
}

#[allow(clippy::too_many_arguments)]
pub(super) fn strike(
    mut commands: Commands,
    time: Res<Time>,
    physics: Res<Time<Physics>>,
    weather: Res<Weather>,
    terrain: Res<Terrain>,
    chunks: Res<TerrainChunks>,
    material: Res<BoltMaterial>,
    cameras: Query<&GlobalTransform, With<GameplayCamera>>,
    mut lightning: ResMut<Lightning>,
    mut bolts: Query<(Entity, &mut Bolt)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut cues: MessageWriter<SoundCue>,
) {
    if physics.is_paused() {
        return;
    }
    let dt = time.delta_secs();
    for (entity, mut bolt) in &mut bolts {
        bolt.0 -= dt;
        if bolt.0 <= 0.0 {
            commands.entity(entity).despawn();
        }
    }
    lightning.flash = (lightning.flash - dt).max(0.0);
    lightning.thunder.retain_mut(|(wait, gain)| {
        *wait -= dt;
        if *wait <= 0.0 {
            cues.write(SoundCue::flat(Sfx::Thunder).gain(*gain));
        }
        *wait > 0.0
    });
    if weather.look().storm < 0.6 {
        return;
    }
    lightning.wait -= dt;
    let Ok(camera) = cameras.single() else {
        return;
    };
    if lightning.wait > 0.0 {
        return;
    }
    lightning.strikes += 1;
    let mut rng = SplitMix::new(terrain.seed, IVec2::new(lightning.strikes, 0x0B01));
    lightning.wait = WAIT.0 + rng.unit() * (WAIT.1 - WAIT.0);

    // Mostly where the player looks.
    let ahead = camera.forward().xz().normalize_or(Vec2::NEG_Y);
    let turn = (rng.unit() - 0.5) * if rng.unit() < 0.7 { PI * 0.4 } else { TAU };
    let distance = DISTANCE.0 + rng.unit() * (DISTANCE.1 - DISTANCE.0);
    let at = camera.translation().xz() + ahead.rotate(Vec2::from_angle(turn)) * distance;
    let near = 1.0 - (distance - DISTANCE.0) / (DISTANCE.1 - DISTANCE.0);
    lightning.flash = FLASH_TIME;
    lightning.strength = 0.35 + 0.65 * near;
    lightning
        .thunder
        .push((distance / SOUND_SPEED, 0.45 + 0.5 * near));

    let Some(mesh) = bolt_mesh(&mut rng) else {
        return;
    };
    // Land that is not loaded may take long to work out: there the bolt
    // simply goes on down out of sight.
    let ground = if chunks.ready_around(at.extend(0.0).xzy(), 0) {
        terrain.height.height(at.x, at.y)
    } else {
        camera.translation().y - 60.0
    };
    commands.spawn((
        Name::new("Lightning"),
        Bolt(BOLT_TIME),
        Mesh3d(meshes.add(mesh)),
        MeshMaterial3d(material.0.clone()),
        Transform::from_xyz(at.x, ground, at.y),
        NotShadowCaster,
        DespawnOnExit::<AppState>(AppState::InGame),
    ));
}

/// A jagged line from `HEIGHT` down to the origin, with a fork or two that
/// end in the air.
fn bolt_mesh(rng: &mut SplitMix) -> Option<Mesh> {
    let step = HEIGHT / PIECES as f32;
    let mut lines = Vec::new();
    let mut from = Vec3::new(0.0, HEIGHT, 0.0);
    for piece in (0..PIECES).rev() {
        // The zigzag narrows toward the strike.
        let sway = 34.0 * piece as f32 / PIECES as f32;
        let to = Vec3::new(
            (rng.unit() - 0.5) * 2.0 * sway,
            step * piece as f32,
            (rng.unit() - 0.5) * 2.0 * sway,
        );
        lines.push((from, to, 1.1));
        if rng.unit() < 0.2 {
            let mut branch = to;
            let out = Vec3::new(rng.unit() - 0.5, -0.5, rng.unit() - 0.5) * 50.0;
            for _ in 0..3 {
                let kink = Vec3::new(rng.unit() - 0.5, 0.0, rng.unit() - 0.5) * 24.0;
                let next = branch + out + kink;
                lines.push((branch, next, 0.5));
                branch = next;
            }
        }
        from = to;
    }
    let mut bolt: Option<Mesh> = None;
    for (from, to, radius) in lines {
        let along = to - from;
        let piece = Cylinder::new(radius, along.length())
            .mesh()
            .resolution(5)
            .build()
            .transformed_by(
                Transform::from_translation((from + to) / 2.0).with_rotation(
                    Quat::from_rotation_arc(Vec3::Y, along.normalize_or(Vec3::Y)),
                ),
            );
        match &mut bolt {
            Some(bolt) => bolt.merge(&piece).ok()?,
            None => bolt = Some(piece),
        }
    }
    bolt
}
