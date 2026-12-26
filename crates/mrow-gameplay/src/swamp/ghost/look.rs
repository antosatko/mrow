//! How the ghost looks: its pieces, its light, how it fades in and out, and
//! the wheels it sheds.

use avian3d::prelude::*;
use bevy::prelude::*;
use mrow_core::state::AppState;

use super::{FLOATS, Ghost, HEALTH, Mood, surface};
use crate::{
    assets::{model_mesh, model_paint},
    audio::{GhostMotor, Sfx, SoundCue},
    bosses::{Plated, Truce},
    layers::GameLayer,
    particles::{self, Burst as _},
    swamp::{
        Staged,
        story::{Errand, Fate, LostPart, Story},
    },
    terrain::TerrainHeight,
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
/// How solid it looks.
const SOLID: f32 = 0.86;

/// Its materials and meshes, kept loaded so that it can come at once.
#[derive(Resource)]
pub(in crate::swamp) struct Look {
    paint: Handle<StandardMaterial>,
    glow: Handle<StandardMaterial>,
    meshes: [Handle<Mesh>; 8],
}

pub(in crate::swamp) fn load_look(mut commands: Commands, server: Res<AssetServer>) {
    commands.insert_resource(Look {
        paint: model_paint(&server, MODEL, 1),
        glow: model_paint(&server, MODEL, 2),
        meshes: std::array::from_fn(|index| model_mesh(&server, MODEL, index)),
    });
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
    materials: &mut Assets<StandardMaterial>,
    height: &TerrainHeight,
    (at, toward): (Vec2, Vec2),
    mood: Mood,
) -> bool {
    let (Some(paint), Some(glow)) = (materials.get(&look.paint), materials.get(&look.glow)) else {
        return false;
    };
    let paint = StandardMaterial {
        alpha_mode: AlphaMode::Blend,
        base_color: paint.base_color.with_alpha(0.0),
        ..paint.clone()
    };
    let glow = StandardMaterial {
        alpha_mode: AlphaMode::Add,
        ..glow.clone()
    };
    let (paint, glow) = (materials.add(paint), materials.add(glow));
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
                paint: paint.clone(),
                glow: glow.clone(),
            },
        ))
        .id();
    if !matches!(mood, Mood::Guarding(_)) {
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
            color: Color::srgb(0.45, 0.78, 1.0),
            intensity: 0.0,
            range: 18.0,
            ..default()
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
#[allow(clippy::type_complexity)]
pub(in crate::swamp) fn show(
    mut commands: Commands,
    time: Res<Time>,
    story: Res<Story>,
    look: Res<Look>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut ghosts: Query<(Entity, &mut Ghost, &Children)>,
    mut pieces: Query<(&Piece, &mut Visibility)>,
    mut lamps: Query<&mut PointLight, With<GhostLamp>>,
) {
    let dt = time.delta_secs();
    let base = |handle| {
        materials
            .get(handle)
            .map(|look: &StandardMaterial| look.emissive)
    };
    let (Some(paint), Some(glow)) = (base(&look.paint), base(&look.glow)) else {
        return;
    };
    for (entity, mut ghost, children) in &mut ghosts {
        let step = if ghost.leaves() { -dt } else { dt } / FADE;
        ghost.shown = (ghost.shown + step).clamp(0.0, 1.0);
        if ghost.leaves() && ghost.shown <= 0.0 {
            commands.entity(entity).try_despawn();
            continue;
        }
        if ghost.leaves() {}
        // Its light falters when it does.
        let falters = match ghost.mood {
            Mood::Stalled(_) => 0.35 + 0.3 * (ghost.clock * 31.0).sin(),
            _ => 0.92 + 0.08 * (ghost.clock * 5.3).sin(),
        };
        let bright = ghost.shown * falters;
        if let Some(mut material) = materials.get_mut(&ghost.paint) {
            material.base_color.set_alpha(SOLID * ghost.shown);
            material.emissive = paint * bright;
        }
        if let Some(mut material) = materials.get_mut(&ghost.glow) {
            material.emissive = glow * bright;
        }
        let errand = story.errand.as_ref();
        let has = |part: LostPart| {
            story.blessed()
                || errand
                    .is_some_and(|errand: &Errand| errand.parts[part as usize] == Fate::Returned)
        };
        for child in children.iter() {
            if let Ok(mut lamp) = lamps.get_mut(child) {
                lamp.intensity = 1.6e5 * bright;
            }
            let Ok((piece, mut visibility)) = pieces.get_mut(child) else {
                continue;
            };
            let shown = match *piece {
                Piece::Wheel(0) => has(LostPart::Wheel),
                Piece::Wheel(index) => index > ghost.shed,
                Piece::Part(part) => has(part),
                Piece::Engine => story.blessed(),
            };
            visibility.set_if_neq(if shown {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            });
        }
    }
}
