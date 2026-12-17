//! How a race's gates look: an arch over the course, lit while it is the
//! next one, with a beam over it that shows from afar, and a chequered
//! banner on the finish. Only the next two gates are shown.

use bevy::{light::NotShadowCaster, prelude::*};
use mrow_core::state::AppState;

use super::{Gate, Race, RacePart};

/// Height of an arch, and the beam over the next gate, in metres.
const HEIGHT: f32 = 5.6;
const BEAM: f32 = 160.0;
/// How far the posts stand from the middle of the course.
const ROAD_REACH: f32 = 5.4;
const OPEN_REACH: f32 = 8.0;
/// Squares along the finish banner.
const SQUARES: usize = 12;

#[derive(Resource)]
pub(super) struct GateAssets {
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
    commands.insert_resource(GateAssets {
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
    let reach = if race.course.on_road {
        ROAD_REACH
    } else {
        OPEN_REACH
    };
    for (number, gate) in race.gates().iter().enumerate() {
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
    let arch = commands
        .spawn((
            Name::new("Gate"),
            GateArch(number),
            RacePart,
            Transform::from_translation(gate.at).looking_to(gate.forward, Vec3::Y),
            Visibility::Hidden,
            DespawnOnExit::<AppState>(AppState::InGame),
        ))
        .id();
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
    for light in lights {
        commands.entity(light).insert(GateLight(number));
    }
    commands.spawn((
        GateBeam(number),
        Mesh3d(assets.beam.clone()),
        MeshMaterial3d(assets.light.clone()),
        Transform::from_xyz(0.0, HEIGHT + BEAM * 0.5, 0.0),
        Visibility::Hidden,
        NotShadowCaster,
        ChildOf(arch),
    ));
}

/// Shows the next two gates and lights the first of them.
#[allow(clippy::type_complexity)]
pub(super) fn show_gates(
    race: Res<Race>,
    assets: Res<GateAssets>,
    added: Query<(), Added<GateArch>>,
    mut shown: Local<usize>,
    mut arches: Query<(&GateArch, &mut Visibility), Without<GateBeam>>,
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
    for (arch, mut visibility) in &mut arches {
        visibility.set_if_neq(visible((race.next..race.next + 2).contains(&arch.0)));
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
