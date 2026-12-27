//! How a race's gates look: an arch over the course, lit while it is the
//! next one, with a beam over it that shows from afar, and a chequered
//! banner on the finish. Only the next two gates are shown. The arch is put
//! together from the parts in `props/race-gate.glb`, or from plain blocks
//! without it. Shots and the player's car break it; the beam and the race go
//! on without it.

use std::f32::consts::PI;

use avian3d::prelude::*;
use bevy::{light::NotShadowCaster, prelude::*};
use mrow_core::state::AppState;

use super::{Gate, Race, RacePart};
use crate::{
    assets::{asset_exists, model_material, model_mesh},
    layers::GameLayer,
    terrain::Structure,
};

/// Its meshes are in the order of `GateModel`'s fields.
const MODEL: &str = "props/race-gate.glb";
/// Length of the model's spans and banners, in metres; they are stretched a
/// little to fill a gate.
const SPAN: f32 = 2.7;

/// Height of an arch, and the beam over the next gate, in metres.
const HEIGHT: f32 = 5.6;
const BEAM: f32 = 160.0;
/// How far the posts stand from the middle of the course.
const ROAD_REACH: f32 = 5.4;
const OPEN_REACH: f32 = 8.0;
/// Squares along the finish banner.
const SQUARES: usize = 12;

/// The parts of the arch's model (`tools/blender_stunts.py`): what lights up
/// is drawn with the materials of `GateAssets`.
struct GateModel {
    /// Stands on its foot, the course towards +X.
    post: Handle<Mesh>,
    post_light: Handle<Mesh>,
    /// A stretch of the beam at its height, and the board lit under it or
    /// the banner that hangs there on the finish.
    span: Handle<Mesh>,
    span_light: Handle<Mesh>,
    banner: Handle<Mesh>,
    material: Handle<StandardMaterial>,
}

#[derive(Resource)]
pub(super) struct GateAssets {
    model: Option<GateModel>,
    block: Handle<Mesh>,
    beam: Handle<Mesh>,
    next: Handle<StandardMaterial>,
    later: Handle<StandardMaterial>,
    light: Handle<StandardMaterial>,
    squares: [Handle<StandardMaterial>; 2],
}

/// A gate by its number.
#[derive(Component)]
pub(super) struct GateArch(usize);

/// A part of a gate that lights up while it is the next one.
#[derive(Component)]
pub(super) struct GateLight(usize);

/// The beam over a gate, shown while it is the next one.
#[derive(Component)]
pub(super) struct GateBeam(usize);

pub(super) fn setup_gate_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    server: Res<AssetServer>,
) {
    let mut paint = |color: Color, glow: f32| {
        materials.add(StandardMaterial {
            base_color: color,
            emissive: LinearRgba::from(color) * glow,
            perceptual_roughness: 0.6,
            ..default()
        })
    };
    let orange = Color::srgb(1.0, 0.5, 0.08);
    let next = paint(orange, 9.0);
    let later = paint(Color::srgb(0.3, 0.38, 0.48), 0.0);
    let squares = [
        paint(Color::srgb(0.95, 0.95, 0.95), 0.0),
        paint(Color::srgb(0.03, 0.03, 0.03), 0.0),
    ];
    let light = materials.add(StandardMaterial {
        base_color: orange.with_alpha(0.3),
        alpha_mode: AlphaMode::Add,
        unlit: true,
        fog_enabled: false,
        ..default()
    });
    let part = |mesh| model_mesh(&server, MODEL, mesh);
    commands.insert_resource(GateAssets {
        model: asset_exists(MODEL).then(|| GateModel {
            post: part(0),
            post_light: part(1),
            span: part(2),
            span_light: part(3),
            banner: part(4),
            material: model_material(&server, MODEL),
        }),
        block: meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
        beam: meshes.add(Cylinder::new(0.5, BEAM)),
        next,
        later,
        light,
        squares,
    });
}

pub(super) fn spawn_gates(commands: &mut Commands, race: &Race, assets: &GateAssets) {
    let last = race.gates().len().saturating_sub(1);
    let reach = if race.course.on_road && !race.course.on_rails {
        ROAD_REACH
    } else {
        OPEN_REACH
    };
    for (number, gate) in race.gates().iter().enumerate() {
        // Nobody has to pass it.
        if gate.radius <= 0.0 {
            continue;
        }
        spawn_gate(commands, assets, gate, number, number == last, reach);
    }
}

fn spawn_gate(
    commands: &mut Commands,
    assets: &GateAssets,
    gate: &Gate,
    number: usize,
    finish: bool,
    reach: f32,
) {
    let place = Transform::from_translation(gate.at).looking_to(gate.forward, Vec3::Y);
    let arch = commands
        .spawn((
            Name::new("Gate"),
            GateArch(number),
            RacePart,
            place,
            Visibility::Hidden,
            DespawnOnExit::<AppState>(AppState::InGame),
        ))
        .insert((
            Structure::RaceGate.standing(),
            Structure::RaceGate.sturdy(),
            RigidBody::Static,
            arch_shape(reach),
            // Rivals keep to their line through it.
            CollisionLayers::new(GameLayer::Prop, [GameLayer::Car]),
            ColliderDisabled,
        ))
        .id();
    let lights = match &assets.model {
        Some(model) => raise_model(commands, model, &assets.later, arch, finish, reach),
        None => raise_blocks(commands, assets, arch, finish, reach),
    };
    for light in lights {
        commands.entity(light).insert(GateLight(number));
    }
    commands.spawn((
        GateBeam(number),
        Mesh3d(assets.beam.clone()),
        MeshMaterial3d(assets.light.clone()),
        place * Transform::from_xyz(0.0, HEIGHT + BEAM * 0.5, 0.0),
        Visibility::Hidden,
        NotShadowCaster,
        RacePart,
        DespawnOnExit::<AppState>(AppState::InGame),
    ));
}

/// Its two posts and what they carry.
fn arch_shape(reach: f32) -> Collider {
    let post = Collider::cuboid(0.4, HEIGHT + 1.0, 0.4);
    let up = HEIGHT * 0.5 - 0.5;
    Collider::compound(vec![
        (Vec3::new(-reach, up, 0.0), Quat::IDENTITY, post.clone()),
        (Vec3::new(reach, up, 0.0), Quat::IDENTITY, post),
        (
            Vec3::new(0.0, HEIGHT - 0.1, 0.0),
            Quat::IDENTITY,
            Collider::cuboid(reach * 2.0, 0.8, 0.3),
        ),
    ])
}

/// Puts the model's parts together as `arch`, and gives those that light up.
fn raise_model(
    commands: &mut Commands,
    model: &GateModel,
    unlit: &Handle<StandardMaterial>,
    arch: Entity,
    finish: bool,
    reach: f32,
) -> Vec<Entity> {
    let mut part = |mesh: &Handle<Mesh>, material: &Handle<StandardMaterial>, at: Transform| {
        commands
            .spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material.clone()),
                at,
                ChildOf(arch),
            ))
            .id()
    };
    let mut lights = Vec::new();
    for (side, turn) in [(-reach, 0.0), (reach, PI)] {
        let at = Transform::from_xyz(side, 0.0, 0.0).with_rotation(Quat::from_rotation_y(turn));
        part(&model.post, &model.material, at);
        lights.push(part(&model.post_light, unlit, at));
    }
    let count = (reach * 2.0 / SPAN).round();
    let length = reach * 2.0 / count;
    for index in 0..count as usize {
        let at = Transform::from_xyz(length * (index as f32 + 0.5) - reach, 0.0, 0.0)
            .with_scale(Vec3::new(length / SPAN, 1.0, 1.0));
        part(&model.span, &model.material, at);
        if finish {
            part(&model.banner, &model.material, at);
        } else {
            lights.push(part(&model.span_light, unlit, at));
        }
    }
    lights
}

/// The same from plain blocks.
fn raise_blocks(
    commands: &mut Commands,
    assets: &GateAssets,
    arch: Entity,
    finish: bool,
    reach: f32,
) -> Vec<Entity> {
    let mut block = |material: &Handle<StandardMaterial>, at: Vec3, size: Vec3| {
        commands
            .spawn((
                Mesh3d(assets.block.clone()),
                MeshMaterial3d(material.clone()),
                Transform::from_translation(at).with_scale(size),
                ChildOf(arch),
            ))
            .id()
    };
    let mut lights = Vec::new();
    for side in [-reach, reach] {
        // The posts reach down into uneven ground.
        let at = Vec3::new(side, HEIGHT * 0.5 - 1.0, 0.0);
        let size = Vec3::new(0.35, HEIGHT + 2.0, 0.35);
        lights.push(block(&assets.later, at, size));
    }
    if finish {
        let width = reach * 2.0 / SQUARES as f32;
        for index in 0..SQUARES * 2 {
            let (column, row) = (index % SQUARES, index / SQUARES);
            let at = Vec3::new(
                -reach + width * (column as f32 + 0.5),
                HEIGHT - 0.35 - row as f32 * 0.7,
                0.0,
            );
            let material = &assets.squares[(column + row) % 2];
            block(material, at, Vec3::new(width, 0.7, 0.15));
        }
    } else {
        let at = Vec3::new(0.0, HEIGHT - 0.3, 0.0);
        let size = Vec3::new(reach * 2.0, 0.6, 0.15);
        lights.push(block(&assets.later, at, size));
    }
    lights
}

/// Shows the next two gates, which can be hit only then, and lights the first
/// of them.
#[allow(clippy::type_complexity)]
pub(super) fn show_gates(
    mut commands: Commands,
    race: Res<Race>,
    assets: Res<GateAssets>,
    added: Query<(), Added<GateArch>>,
    mut shown: Local<usize>,
    mut arches: Query<(Entity, &GateArch, &mut Visibility), Without<GateBeam>>,
    mut beams: Query<(&GateBeam, &mut Visibility), Without<GateArch>>,
    mut lights: Query<(&GateLight, &mut MeshMaterial3d<StandardMaterial>)>,
) {
    if *shown == race.next && added.is_empty() {
        return;
    }
    *shown = race.next;
    let visible = |yes: bool| {
        if yes {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        }
    };
    for (entity, arch, mut visibility) in &mut arches {
        let near = (race.next..race.next + 2).contains(&arch.0);
        visibility.set_if_neq(visible(near));
        if near {
            commands.entity(entity).try_remove::<ColliderDisabled>();
        } else {
            commands.entity(entity).try_insert(ColliderDisabled);
        }
    }
    for (beam, mut visibility) in &mut beams {
        visibility.set_if_neq(visible(beam.0 == race.next));
    }
    for (light, mut material) in &mut lights {
        let wanted = if light.0 == race.next {
            &assets.next
        } else {
            &assets.later
        };
        if material.0 != *wanted {
            material.0 = wanted.clone();
        }
    }
}
