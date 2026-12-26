//! Lamps for rays, which know no point lights: each lamp that shines gets a
//! small glowing ball as a child, which only rays can hit. Every other light
//! is added without rays (`finish.wesl`).

use bevy::{
    asset::RenderAssetUsages, mesh::Indices, platform::collections::HashMap, prelude::*,
    solari::prelude::RaytracingMesh3d,
};

use super::{Raytracing, scene::RayCopy};
use crate::{lamps::Lamp, terrain::TerrainFocus, tuning::tune};

/// Metres.
const RADIUS: f32 = 0.12;
/// Lumens are set in steps of this share of a lamp's brightest, as each
/// brightness is a material of its own.
const STEPS: f32 = 8.0;

/// Lamps nearest the car that shine for rays. Solari picks lights to try
/// evenly from all there are, so with many the sun is seldom among them, and
/// the picture turns to noise.
const MOST: usize = 16;

/// The ball of a lamp, and its material's key.
#[derive(Component)]
pub(super) struct Ball(Entity, Key);

/// Lumens and colour.
type Key = (u32, [u8; 4]);

#[derive(Resource, Default)]
struct Balls {
    mesh: Handle<Mesh>,
    paints: HashMap<Key, Handle<StandardMaterial>>,
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Balls>()
        .add_systems(Startup, shape)
        .add_systems(Update, light);
}

fn shape(mut balls: ResMut<Balls>, mut meshes: ResMut<Assets<Mesh>>) {
    let mut ball = Sphere::new(RADIUS).mesh().uv(8, 6);
    let count = ball.count_vertices();
    ball.insert_attribute(Mesh::ATTRIBUTE_TANGENT, vec![[1.0, 0.0, 0.0, 1.0]; count]);
    if let Some(Indices::U16(indices)) = ball.indices() {
        let wide = indices.iter().map(|at| u32::from(*at)).collect();
        ball.insert_indices(Indices::U32(wide));
    }
    ball.asset_usage = RenderAssetUsages::RENDER_WORLD;
    balls.mesh = meshes.add(ball);
}

fn light(
    raytracing: Res<Raytracing>,
    focus: Res<TerrainFocus>,
    mut lamps: Query<(Entity, &mut PointLight, &GlobalTransform, Option<&Ball>), With<Lamp>>,
    gone: Query<(Entity, &Ball), Without<Lamp>>,
    mut balls: ResMut<Balls>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut commands: Commands,
) {
    for (lamp, ball) in &gone {
        commands.entity(ball.0).try_despawn();
        commands.entity(lamp).try_remove::<Ball>();
    }
    let mut near: Vec<_> = lamps
        .iter()
        .filter(|(_, light, ..)| raytracing.0 && light.intensity > 1.0)
        .map(|(lamp, _, place, _)| (place.translation().distance_squared(focus.0), lamp))
        .collect();
    let most = tune("lamps", MOST as f32) as usize;
    if near.len() > most {
        near.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        near.truncate(most);
    }
    for (lamp, mut light, _, ball) in &mut lamps {
        let step = 10_f32.powf((light.intensity.max(1.0).log10() * STEPS).round() / STEPS);
        let key = (step as u32, light.color.to_srgba().to_u8_array());
        let lit = near.iter().any(|(_, at)| *at == lamp);
        // Nothing here is lightmapped, so this is free to tell `finish.wesl`
        // which lamps are not rays' own.
        if light.affects_lightmapped_mesh_diffuse == lit {
            light.affects_lightmapped_mesh_diffuse = !lit;
        }
        if ball.is_some_and(|ball| lit && ball.1 == key) || (ball.is_none() && !lit) {
            continue;
        }
        if let Some(ball) = ball {
            commands.entity(ball.0).try_despawn();
        }
        if !lit {
            commands.entity(lamp).try_remove::<Ball>();
            continue;
        }
        let paint = balls.paints.entry(key).or_insert_with(|| {
            // A ball that gives `step` lumens is this bright, in nits.
            let nits = step / (4.0 * std::f32::consts::PI.powi(2) * RADIUS * RADIUS);
            materials.add(StandardMaterial {
                base_color: Color::BLACK,
                emissive: light.color.to_linear() * nits,
                ..default()
            })
        });
        let paint = paint.clone();
        let mesh = balls.mesh.clone();
        let ball = commands
            .spawn((
                RayCopy,
                RaytracingMesh3d(mesh),
                MeshMaterial3d(paint),
                Transform::default(),
                ChildOf(lamp),
            ))
            .id();
        commands.entity(lamp).try_insert(Ball(ball, key));
    }
}
