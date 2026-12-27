//! How the ghost looks: its pieces, its light, how it fades in and out, and
//! the wheels it sheds.

use avian3d::prelude::*;
use bevy::prelude::*;
use mrow_core::state::AppState;

use super::{
    FLOATS, Ghost, HEALTH, Mood,
    spectre::{Glow, SpectreMaterial},
    surface,
};
use crate::{
    assets::{model_mesh, model_paint},
    audio::{GhostMotor, Sfx, SoundCue},
    bosses::{Plated, Truce},
    environment::MistLamp,
    layers::GameLayer,
    particles::{self, Burst as _, Particles},
    swamp::{
        Act, Event, Staged,
        story::{Errand, Fate, LostPart, Story},
    },
    terrain::TerrainHeight,
    tuning::tune,
};

const MODEL: &str = "vehicles/ghost.glb";
const PARTS: &str = "props/ghost-parts.glb";
/// Its wheels: half the track and wheelbase, their radius, and how far below
/// its origin their middles are.
const AXLE: Vec2 = Vec2::new(0.72, 1.32);
pub(super) const RADIUS: f32 = 0.34;
pub(super) const HANGS: f32 = 0.52;
/// Seconds it takes to appear or go.
const FADE: f32 = 1.6;
/// How much it covers of what is behind it.
const SOLID: f32 = 0.72;
/// How strong its outline is.
const OUTLINE: f32 = 1.5;
/// Its light as it stands by or circles, and as it charges.
const COLD: Vec3 = Vec3::new(0.22, 0.72, 1.0);
const HOT: Vec3 = Vec3::new(1.0, 0.20, 0.10);
/// How hot it stays between charges while it rages, which looks white.
const SEETHES: f32 = 0.35;
/// How fast its light turns, per second.
const TURNS: f32 = 6.0;
/// Lumens and reach of its light on the land, and its strength in the fog.
const LUMENS: f32 = 5.0e6;
const REACH: f32 = 26.0;
const IN_FOG: f32 = 14.0;

/// Its materials and meshes, kept loaded so that it can come at once.
#[derive(Resource)]
pub(in crate::swamp) struct Look {
    paint: Handle<StandardMaterial>,
    meshes: [Handle<Mesh>; 8],
}

pub(in crate::swamp) fn load_look(mut commands: Commands, server: Res<AssetServer>) {
    commands.insert_resource(Look {
        paint: model_paint(&server, MODEL, 1),
        meshes: std::array::from_fn(|index| model_mesh(&server, MODEL, index)),
    });
}

/// What it takes to bring it forth.
#[derive(bevy::ecs::system::SystemParam)]
pub(in crate::swamp) struct SpectreAssets<'w> {
    look: Res<'w, Look>,
    paints: Res<'w, Assets<StandardMaterial>>,
    materials: ResMut<'w, Assets<SpectreMaterial>>,
}

impl SpectreAssets<'_> {
    pub(super) fn summon(
        &mut self,
        commands: &mut Commands,
        height: &TerrainHeight,
        places: (Vec2, Vec2),
        mood: Mood,
    ) -> bool {
        let assets = (&*self.paints, &mut *self.materials);
        summon(commands, &self.look, assets, height, places, mood)
    }
}

/// A piece of it that may be missing.
#[derive(Component, Clone, Copy)]
pub(in crate::swamp) enum Piece {
    Wheel(usize),
    Part(LostPart),
    Engine,
}

#[derive(Component)]
pub(in crate::swamp) struct GhostLamp;

/// Brings it forth at `at`, or returns false while its model still loads.
pub(super) fn summon(
    commands: &mut Commands,
    look: &Look,
    (paints, materials): (&Assets<StandardMaterial>, &mut Assets<SpectreMaterial>),
    height: &TerrainHeight,
    (at, toward): (Vec2, Vec2),
    mood: Mood,
) -> bool {
    let Some(paint) = paints.get(&look.paint) else {
        return false;
    };
    let paint = materials.add(SpectreMaterial {
        glow: Glow::default(),
        paint: paint.base_color_texture.clone(),
    });
    let glow = materials.add(SpectreMaterial {
        glow: Glow::default(),
        paint: None,
    });
    let at = at
        .extend(surface(height, at) + RADIUS + HANGS + FLOATS)
        .xzy();
    let way = toward - at.xz();
    let yaw = (-way.x).atan2(-way.y);
    let ghost = commands
        .spawn((
            Name::new("Ghost"),
            Transform::from_translation(at).with_rotation(Quat::from_rotation_y(yaw)),
            Visibility::default(),
            RigidBody::Kinematic,
            TransformInterpolation,
            Truce,
            GhostMotor {
                speed: 0.0,
                throttle: 0.0,
                wear: 0.0,
                running: true,
            },
            DespawnOnExit::<AppState>(AppState::InGame),
            Ghost {
                at,
                yaw,
                velocity: Vec2::ZERO,
                mood,
                shown: 0.0,
                apart: 0.0,
                clock: 0.0,
                charges: 0,
                shed: 0,
                heat: 0.0,
                warned: false,
                paint: paint.clone(),
                glow: glow.clone(),
            },
        ))
        .id();
    if !matches!(mood, Mood::Guarding(_) | Mood::Racing) {
        commands.entity(ghost).insert((
            Plated { health: HEALTH },
            // Nothing but shots finds it: cars go right through.
            Collider::cuboid(1.8, 1.3, 4.3),
            CollisionLayers::new(GameLayer::Prop, [GameLayer::Debris]),
        ));
    }
    let mut hang = |mesh: usize, glows: bool, piece: Option<Piece>, place: Transform| {
        let paint = if glows { &glow } else { &paint };
        let mut part = commands.spawn((
            Mesh3d(look.meshes[mesh].clone()),
            MeshMaterial3d(paint.clone()),
            bevy::light::NotShadowCaster,
            place,
            ChildOf(ghost),
        ));
        if let Some(piece) = piece {
            part.insert(piece);
        }
    };
    let part = |part| Some(Piece::Part(part));
    hang(0, false, None, Transform::default());
    hang(2, false, part(LostPart::Door), Transform::default());
    hang(3, false, part(LostPart::Bonnet), Transform::default());
    hang(4, false, part(LostPart::Headlight), Transform::default());
    hang(5, false, Some(Piece::Engine), Transform::default());
    hang(6, true, None, Transform::default());
    hang(7, true, part(LostPart::Headlight), Transform::default());
    for (index, (x, z)) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)]
        .into_iter()
        .enumerate()
    {
        let outward = Quat::from_rotation_y(if x < 0.0 { std::f32::consts::PI } else { 0.0 });
        let place = Transform::from_xyz(x * AXLE.x, -HANGS, z * AXLE.y)
            .with_rotation(outward)
            .with_scale(Vec3::splat(RADIUS));
        hang(1, false, Some(Piece::Wheel(index)), place);
    }
    commands.spawn((
        GhostLamp,
        PointLight {
            intensity: 0.0,
            range: REACH,
            ..default()
        },
        MistLamp {
            tint: LinearRgba::BLACK,
            strength: 0.0,
        },
        Transform::from_xyz(0.0, 1.1, 0.0),
        ChildOf(ghost),
    ));
    true
}

pub(super) fn shed_wheel(commands: &mut Commands, server: &AssetServer, at: Vec3, velocity: Vec2) {
    commands.write_message(SoundCue::at(Sfx::GhostShed, at));
    commands.burst(move |p| particles::metal_sparks(p, at, Vec3::ZERO, 1.4));
    commands.spawn((
        Name::new("Ghost's wheel"),
        Staged,
        Mesh3d(model_mesh(server, PARTS, 0)),
        MeshMaterial3d(model_paint(server, PARTS, 0)),
        Transform::from_translation(at + Vec3::Y * 0.4),
        RigidBody::Dynamic,
        Collider::sphere(0.3),
        Mass(18.0),
        CollisionLayers::new(GameLayer::Debris, [GameLayer::Ground]),
        LinearVelocity(Vec3::new(velocity.x * 0.7, 5.0, velocity.y * 0.7)),
        AngularVelocity(Vec3::new(7.0, 2.0, 5.0)),
        DespawnOnExit::<AppState>(AppState::InGame),
    ));
}

/// Shows as much of it as has come, with the parts it has.
#[allow(clippy::too_many_arguments)]
pub(in crate::swamp) fn show(
    mut commands: Commands,
    time: Res<Time>,
    (story, event): (Res<Story>, Res<Event>),
    mut particles: ResMut<Particles>,
    mut materials: ResMut<Assets<SpectreMaterial>>,
    mut ghosts: Query<(Entity, &mut Ghost, &Children)>,
    mut pieces: Query<(&Piece, &mut Visibility)>,
    mut lamps: Query<(&mut PointLight, &mut MistLamp), With<GhostLamp>>,
) {
    let dt = time.delta_secs();
    let angry = event.act == Act::Fighting { angry: true };
    for (entity, mut ghost, children) in &mut ghosts {
        let step = if ghost.leaves() { -dt } else { dt } / FADE;
        ghost.shown = (ghost.shown + step).clamp(0.0, 1.0);
        if ghost.leaves() && ghost.shown <= 0.0 {
            commands.entity(entity).try_despawn();
            continue;
        }
        let threatens = ghost.threatens();
        let heat = if threatens {
            1.0
        } else if angry && !matches!(ghost.mood, Mood::Stalled(_)) {
            SEETHES
        } else {
            0.0
        };
        ghost.heat += (heat - ghost.heat) * (TURNS * dt).min(1.0);
        let light = COLD.lerp(HOT, ghost.heat);
        // Its light falters when it does.
        let falters = match ghost.mood {
            Mood::Stalled(_) => 0.6 + 0.3 * (ghost.clock * 31.0).sin(),
            _ => 0.94 + 0.06 * (ghost.clock * 5.3).sin(),
        };
        let bright = falters * (1.0 + 0.5 * ghost.heat) * tune("ghost", 1.0);
        for (handle, lamps) in [(&ghost.paint, 0.0), (&ghost.glow, 1.0)] {
            if let Some(mut material) = materials.get_mut(handle) {
                material.glow = Glow {
                    light: light.extend(ghost.shown),
                    look: Vec4::new(
                        bright,
                        lamps,
                        tune("ghost-outline", OUTLINE),
                        tune("ghost-solid", SOLID),
                    ),
                };
            }
        }
        let velocity = ghost.velocity.extend(0.0).xzy();
        if ghost.shown > 0.3 && particles.seen_within(ghost.at, 150.0) {
            particles::wisps(&mut particles, ghost.at, velocity, light, dt);
        }
        if threatens && !ghost.warned {
            let ahead = Quat::from_rotation_y(ghost.yaw) * Vec3::NEG_Z;
            particles::glare(&mut particles, ghost.at + ahead * 2.1, ahead, HOT);
        }
        ghost.warned = threatens;
        let errand = story.errand.as_ref();
        let whole = story.blessed() || ghost.mood == Mood::Racing;
        let has = |part: LostPart| {
            whole
                || errand
                    .is_some_and(|errand: &Errand| errand.parts[part as usize] == Fate::Returned)
        };
        for child in children.iter() {
            if let Ok((mut lamp, mut mist)) = lamps.get_mut(child) {
                let bright = bright * ghost.shown;
                lamp.color = Color::linear_rgb(light.x, light.y, light.z);
                lamp.intensity = tune("ghost-light", LUMENS) * bright;
                mist.tint = LinearRgba::rgb(light.x, light.y, light.z);
                mist.strength = tune("ghost-fog", IN_FOG) * bright;
            }
            let Ok((piece, mut visibility)) = pieces.get_mut(child) else {
                continue;
            };
            let shown = match *piece {
                Piece::Wheel(0) => has(LostPart::Wheel),
                Piece::Wheel(index) => index > ghost.shed,
                Piece::Part(part) => has(part),
                Piece::Engine => whole,
            };
            visibility.set_if_neq(if shown {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            });
        }
    }
}
