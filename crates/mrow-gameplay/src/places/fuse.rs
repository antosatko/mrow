//! The box a station's clock is wired to in Adventure, the hint that shooting
//! the clock sets something off: a red lamp on it blinks with every tick of
//! the clock, and goes dark for good once that is broken.

use avian3d::prelude::*;
use bevy::{gltf::GltfAssetLabel, prelude::*, world_serialization::WorldAssetRoot};

use super::clock::StationClock;
use crate::audio::{Sfx, SoundCue};

/// The lamp in the clock's frame, over its glass.
const LAMP: Vec3 = Vec3::new(2.04, -3.53, 0.22);
/// Share of each second it is lit.
const LIT: f32 = 0.35;
const LUMENS: f32 = 160_000.0;

/// The lamp of the box, a sibling of the clock's look.
#[derive(Component)]
pub(super) struct Lamp;

/// Seconds the wired clocks have ticked, which stop with the game.
pub(super) fn beat(time: &Time<Physics>) -> f32 {
    time.elapsed_secs_wrapped()
}

/// Puts the box up below `clock`. With the clock broken its lamp stays dark.
pub(super) fn wire(commands: &mut Commands, server: &AssetServer, clock: Entity, broken: bool) {
    let part = GltfAssetLabel::Scene(0).from_asset("props/station-clock-fuse.glb");
    commands.spawn((
        WorldAssetRoot(server.load(part)),
        Transform::default(),
        ChildOf(clock),
    ));
    if !broken {
        commands.spawn((
            Lamp,
            PointLight {
                color: Color::srgb(1.0, 0.08, 0.04),
                intensity: 0.0,
                range: 9.0,
                radius: 0.08,
                ..default()
            },
            Mesh3d(server.add(Sphere::new(0.095).mesh().uv(16, 8))),
            MeshMaterial3d(server.add(StandardMaterial {
                base_color: Color::srgb(1.0, 0.1, 0.05),
                emissive: LinearRgba::rgb(2.6, 0.03, 0.01),
                emissive_exposure_weight: 0.0,
                ..default()
            })),
            Transform::from_translation(LAMP),
            Visibility::Hidden,
            ChildOf(clock),
        ));
    }
}

/// Ticks once a second, and blinks along.
pub(super) fn tick(
    time: Res<Time<Physics>>,
    clocks: Query<(&StationClock, &GlobalTransform)>,
    mut lamps: Query<(&mut PointLight, &mut Visibility), With<Lamp>>,
    mut cues: MessageWriter<SoundCue>,
    mut last: Local<f32>,
) {
    let now = beat(&time);
    if now.floor() != last.floor() {
        for (_, at) in clocks.iter().filter(|(clock, _)| clock.wired) {
            cues.write(SoundCue::at(Sfx::ClockTick, at.translation()));
        }
    }
    *last = now;
    let lit = now.fract() < LIT;
    for (mut light, mut shown) in &mut lamps {
        light.intensity = if lit { LUMENS } else { 0.0 };
        shown.set_if_neq(if lit {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}
