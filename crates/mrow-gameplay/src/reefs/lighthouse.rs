//! A lighthouse of the Reefs: its tower, the reflector that turns in the
//! lantern, and its two beams, which show in the dark and light up what they
//! sweep over.

use std::f32::consts::{PI, TAU};

use avian3d::prelude::*;
use bevy::{
    gltf::GltfAssetLabel,
    light::NotShadowCaster,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    world_serialization::{WorldAssetRoot, WorldInstanceReady},
};
use mrow_core::state::AppState;

use crate::lamps::LampLevel;

const MODEL: &str = "props/lighthouse.glb";
/// Seconds the reflector takes to turn once, how fast it gets up to speed
/// and how fast the lamp comes on, per second.
const TURN: f32 = 14.0;
const SPIN_UP: f32 = 0.5;
const WARM_UP: f32 = 1.6;
/// The beams: how long they show, half their angle, how far they dip, and
/// how strong their light is and how far it reaches.
const SHOWN: f32 = 520.0;
const SPREAD: f32 = 0.032;
const DIP: f32 = 0.035;
const BEAM: f32 = 1.6e9;
const REACH: f32 = 420.0;
const COLOR: Color = Color::srgb(1.0, 0.9, 0.7);
/// How bright the beams' air is, by day and in the dark.
const AIR: (f32, f32) = (0.008, 0.12);
/// How brightly the lens glows.
const GLOW: LinearRgba = LinearRgba::rgb(11.0, 9.0, 5.6);
/// Layers a beam is drawn in, one within the other, so its edge is soft.
const LAYERS: usize = 10;

#[derive(Component)]
pub(super) struct Lighthouse {
    pub lit: bool,
    /// How far the lamp is on, 0 to 1, and how fast the reflector turns, as
    /// a share of its full speed.
    warmth: f32,
    speed: f32,
    angle: f32,
    /// The angle one of its beams is held at.
    pub held: Option<f32>,
    /// What turns, and the lens' own material, once the model is there.
    parts: Option<(Entity, Handle<StandardMaterial>)>,
}

/// The look of one lighthouse's beams.
#[derive(Component)]
pub(super) struct Beam(Entity);

#[derive(Resource)]
pub(super) struct BeamMesh(Handle<Mesh>);

pub(super) fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    commands.insert_resource(BeamMesh(meshes.add(cone(SHOWN, SPREAD))));
}

/// A beam's air: cones within cones along -Z, `long` and `spread` to each
/// side (radians), brightest at the lamp and gone at the end.
pub(crate) fn cone(long: f32, spread: f32) -> Mesh {
    const SIDES: u32 = 24;
    const RINGS: u32 = 10;
    let (mut positions, mut normals, mut colors, mut indices) = (vec![], vec![], vec![], vec![]);
    for layer in 1..=LAYERS {
        let wide = spread * layer as f32 / LAYERS as f32;
        let first = positions.len() as u32;
        for ring in 0..=RINGS {
            let t = (ring as f32 / RINGS as f32).powi(2);
            let bright = (1.0 - t).powi(2) / LAYERS as f32;
            for side in 0..=SIDES {
                let (sin, cos) = (side as f32 / SIDES as f32 * TAU).sin_cos();
                let radius = 0.5 + t * long * wide;
                positions.push([cos * radius, sin * radius, -0.8 - t * long]);
                normals.push([cos, sin, 0.0]);
                colors.push([bright, bright, bright, 1.0]);
                if ring < RINGS && side < SIDES {
                    let here = first + ring * (SIDES + 1) + side;
                    let on = here + SIDES + 1;
                    indices.extend([here, on, here + 1, here + 1, on, on + 1]);
                }
            }
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, crate::graphics::BUILT_MESH)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_indices(Indices::U32(indices))
}

pub(super) fn build(
    commands: &mut Commands,
    server: &AssetServer,
    place: Transform,
    lit: bool,
) -> Entity {
    let steady = f32::from(u8::from(lit));
    let root = commands
        .spawn((
            Name::new("Lighthouse"),
            Lighthouse {
                lit,
                warmth: steady,
                speed: steady,
                angle: 0.0,
                held: None,
                parts: None,
            },
            place,
            Visibility::default(),
            RigidBody::Static,
            // The tower, and the steps before its door.
            Collider::compound(vec![
                (Vec3::Y * 9.0, Quat::IDENTITY, Collider::cylinder(3.3, 20.0)),
                (
                    Vec3::new(0.0, 0.3, 4.4),
                    Quat::IDENTITY,
                    Collider::cuboid(2.9, 1.2, 2.2),
                ),
            ]),
            DespawnOnExit::<AppState>(AppState::InGame),
        ))
        .id();
    commands
        .spawn((
            WorldAssetRoot(server.load(GltfAssetLabel::Scene(0).from_asset(MODEL))),
            Transform::default(),
            ChildOf(root),
        ))
        .observe(fit_out);
    root
}

/// Finds the reflector once the model is there, and hangs the beams on it.
#[allow(clippy::too_many_arguments)]
fn fit_out(
    ready: On<WorldInstanceReady>,
    parents: Query<&ChildOf>,
    children: Query<&Children>,
    names: Query<&Name>,
    looks: Query<&MeshMaterial3d<StandardMaterial>>,
    mut lighthouses: Query<&mut Lighthouse>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    beam: Res<BeamMesh>,
    mut commands: Commands,
) {
    let Ok(root) = parents.get(ready.entity).map(ChildOf::parent) else {
        return;
    };
    let reflector = (children.iter_descendants(ready.entity)).find(|part| {
        names
            .get(*part)
            .is_ok_and(|name| name.as_str() == "reflector")
    });
    let Some(reflector) = reflector else {
        warn!("{MODEL} has no reflector");
        return;
    };
    // The lens is its first material; this one glows by itself.
    let lens = (children.iter_descendants(reflector)).find(|part| looks.contains(*part));
    let Some((lens, look)) = lens.and_then(|lens| Some((lens, looks.get(lens).ok()?))) else {
        return;
    };
    let mut glowing = materials.get(&look.0).cloned().unwrap_or_default();
    glowing.emissive_exposure_weight = 0.0;
    let glowing = materials.add(glowing);
    commands
        .entity(lens)
        .insert(MeshMaterial3d(glowing.clone()));
    if let Ok(mut lighthouse) = lighthouses.get_mut(root) {
        lighthouse.parts = Some((reflector, glowing));
    }
    let air = materials.add(StandardMaterial {
        base_color: Color::BLACK,
        unlit: true,
        alpha_mode: AlphaMode::Add,
        cull_mode: None,
        fog_enabled: false,
        ..default()
    });
    for turn in [0.0, PI] {
        let ahead =
            Transform::from_rotation(Quat::from_rotation_y(turn) * Quat::from_rotation_x(-DIP));
        commands.spawn((
            Beam(root),
            Mesh3d(beam.0.clone()),
            MeshMaterial3d(air.clone()),
            NotShadowCaster,
            ahead,
            Visibility::Hidden,
            ChildOf(reflector),
        ));
        commands.spawn((
            Beam(root),
            SpotLight {
                color: COLOR,
                intensity: 0.0,
                range: REACH,
                inner_angle: SPREAD,
                outer_angle: SPREAD * 2.2,
                ..default()
            },
            // Clear of the lens.
            ahead * Transform::from_xyz(0.0, 0.0, -2.2),
            Visibility::Hidden,
            ChildOf(reflector),
        ));
    }
}

/// Turns the reflectors and brings their lamps up and down.
pub(super) fn burn(
    time: Res<Time>,
    dark: Res<LampLevel>,
    mut lighthouses: Query<&mut Lighthouse>,
    mut places: Query<&mut Transform>,
    mut beams: Query<(
        &Beam,
        &mut Visibility,
        Option<&mut SpotLight>,
        Option<&MeshMaterial3d<StandardMaterial>>,
    )>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    let toward = |now: f32, goal: f32, rate: f32| {
        let next = now + (goal - now) * (1.0 - (-rate * dt).exp());
        if (next - goal).abs() < 0.004 {
            goal
        } else {
            next
        }
    };
    for mut lighthouse in &mut lighthouses {
        let goal = f32::from(u8::from(lighthouse.lit));
        lighthouse.speed = toward(lighthouse.speed, goal, SPIN_UP);
        lighthouse.warmth = toward(lighthouse.warmth, goal, WARM_UP);
        match lighthouse.held {
            // The nearer of the two beams, at the speed they have.
            Some(held) => {
                let off = (held - lighthouse.angle + PI / 2.0).rem_euclid(PI) - PI / 2.0;
                let step = lighthouse.speed * dt * TAU / TURN;
                lighthouse.angle += off.clamp(-step, step);
            }
            None => {
                lighthouse.angle = (lighthouse.angle + lighthouse.speed * dt * TAU / TURN) % TAU;
            }
        }
        let Some((reflector, lens)) = &lighthouse.parts else {
            continue;
        };
        if let Ok(mut place) = places.get_mut(*reflector) {
            place.set_if_neq(place.with_rotation(Quat::from_rotation_y(lighthouse.angle)));
        }
        let glow = GLOW * lighthouse.warmth;
        if materials
            .get(lens)
            .is_some_and(|lens| lens.emissive != glow)
            && let Some(mut lens) = materials.get_mut(lens)
        {
            lens.emissive = glow;
        }
    }
    for (beam, mut shown, light, look) in &mut beams {
        let Ok(lighthouse) = lighthouses.get(beam.0) else {
            continue;
        };
        shown.set_if_neq(if lighthouse.warmth > 0.0 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        if let Some(mut light) = light {
            let intensity = BEAM * lighthouse.warmth;
            if light.intensity != intensity {
                light.intensity = intensity;
            }
        }
        if let Some(look) = look {
            let bright = AIR.0.lerp(AIR.1, dark.0) * lighthouse.warmth;
            let color = Color::from(COLOR.to_linear() * bright).with_alpha(1.0);
            if materials
                .get(&look.0)
                .is_some_and(|air| air.base_color != color)
                && let Some(mut air) = materials.get_mut(&look.0)
            {
                air.base_color = color;
            }
        }
    }
}
