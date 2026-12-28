//! The light over a town by night: a faint warm haze that rises from its
//! rooftops and thins out upwards and to the sides, seen from far away.

use bevy::{
    asset::RenderAssetUsages, light::NotShadowCaster, mesh::PrimitiveTopology,
    platform::collections::HashMap, prelude::*,
};

use super::{Town, TownMap};
use crate::{
    camera::GameplayCamera,
    lamps::LampLevel,
    terrain::{Terrain, smoothstep},
};

/// Its colour where it is densest, added to what is behind.
const COLOR: Vec3 = Vec3::new(1.0, 0.52, 0.2);
const DENSEST: f32 = 0.028;
/// How far it reaches: to each side as a share of the town's radius, over the
/// ground, and under it so that no edge shows on slopes. Little over the roofs,
/// so that it does not give the town away before the houses are in sight.
const WIDE: f32 = 1.05;
const HIGH: f32 = 65.0;
const DEEP: f32 = 25.0;
/// Sheets of it, one behind the other, and how far apart, as a share of the
/// radius: houses stand out from the haze behind them.
const SHEETS: [f32; 3] = [-0.55, 0.0, 0.55];
/// Cells of a sheet.
const ACROSS: usize = 20;
const UP: usize = 10;
/// Distances from the middle, as shares of the radius, between which it comes
/// up; those in the town are inside it and see little of it.
const NEAR: (f32, f32) = (0.7, 1.4);
const WITHIN: f32 = 0.25;
/// Metres from the middle between which it is lost again in the distance.
const FAR: (f32, f32) = (700.0, 1200.0);

/// On every chunk's part of a town.
#[derive(Component)]
pub(super) struct TownPart;

#[derive(Component)]
pub(super) struct Shine {
    radius: f32,
    material: Handle<StandardMaterial>,
}

/// Puts one over each town of which something stands.
pub(super) fn raise(
    mut commands: Commands,
    terrain: Res<Terrain>,
    parts: Query<&GlobalTransform, With<TownPart>>,
    changed: Query<(), Added<TownPart>>,
    mut gone: RemovedComponents<TownPart>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut shines: Local<HashMap<IVec2, Entity>>,
) {
    if changed.is_empty() && gone.read().count() == 0 {
        return;
    }
    let half = crate::terrain::CHUNK_SIZE / 2.0;
    let mut standing: HashMap<IVec2, ()> = HashMap::default();
    for part in &parts {
        standing.insert(TownMap::cell_of(part.translation().xz() + half), ());
    }
    shines.retain(|cell, shine| {
        let stays = standing.contains_key(cell);
        if !stays {
            commands.entity(*shine).try_despawn();
        }
        stays
    });
    for cell in standing.into_keys() {
        if shines.contains_key(&cell) {
            continue;
        }
        // Worked out when its chunk was.
        let Some(town) = terrain.height.town_in_cell(cell) else {
            continue;
        };
        let shine = spawn(&mut commands, &mut meshes, &mut materials, &terrain, &town);
        shines.insert(cell, shine);
    }
}

fn spawn(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    terrain: &Terrain,
    town: &Town,
) -> Entity {
    let (middle, radius) = (town.center(), town.radius());
    let material = materials.add(StandardMaterial {
        base_color: Color::BLACK,
        unlit: true,
        alpha_mode: AlphaMode::Add,
        cull_mode: None,
        fog_enabled: false,
        ..default()
    });
    let ground = terrain.height.height(middle.x, middle.y);
    commands
        .spawn((
            Name::new("Town's light"),
            Shine {
                radius,
                material: material.clone(),
            },
            Mesh3d(meshes.add(haze(radius))),
            MeshMaterial3d(material),
            NotShadowCaster,
            Transform::from_xyz(middle.x, ground, middle.y),
            Visibility::Hidden,
        ))
        .id()
}

/// Turns them to the camera, and lights them with the lamps.
pub(super) fn turn(
    level: Res<LampLevel>,
    cameras: Query<&GlobalTransform, With<GameplayCamera>>,
    mut shines: Query<(&Shine, &mut Transform, &mut Visibility)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let Ok(camera) = cameras.single() else {
        return;
    };
    for (shine, mut place, mut visibility) in &mut shines {
        if level.0 <= 0.0 {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        }
        visibility.set_if_neq(Visibility::Inherited);
        let to = (camera.translation() - place.translation).xz();
        place.rotation = Quat::from_rotation_y(to.x.atan2(to.y));
        let away = smoothstep(NEAR.0, NEAR.1, to.length() / shine.radius);
        let lost = smoothstep(FAR.0, FAR.1, to.length());
        let bright = level.0 * WITHIN.lerp(1.0, away) * (1.0 - lost);
        // In steps, so that the material is not sent to the GPU every frame.
        let bright = (bright * 40.0).round() / 40.0;
        let color = Color::linear_rgb(bright, bright, bright);
        let known = materials.get(&shine.material);
        if known.is_some_and(|known| known.base_color != color)
            && let Some(mut material) = materials.get_mut(&shine.material)
        {
            material.base_color = color;
        }
    }
}

/// The sheets, facing +Z, densest at the foot of the middle.
fn haze(radius: f32) -> Mesh {
    let (mut positions, mut colors) = (Vec::new(), Vec::new());
    let mut corner = |x: usize, y: usize, z: f32| {
        let across = x as f32 / ACROSS as f32 * 2.0 - 1.0;
        let up = (y as f32 / UP as f32).powi(2);
        let height = if y == 0 { -DEEP } else { up * HIGH };
        // A dome: lower towards the sides.
        let side = (1.0 - across * across).max(0.0);
        let left = (1.0 - up / side.max(0.001)).clamp(0.0, 1.0);
        let dense = side.powf(1.5) * left * left * DENSEST;
        positions.push(Vec3::new(across * radius * WIDE, height, z * radius));
        colors.push((COLOR * dense).extend(1.0).to_array());
    };
    for z in SHEETS {
        for x in 0..ACROSS {
            for y in 0..UP {
                for (dx, dy) in [(0, 0), (1, 0), (1, 1), (0, 0), (1, 1), (0, 1)] {
                    corner(x + dx, y + dy, z);
                }
            }
        }
    }
    let normals = vec![Vec3::Z; positions.len()];
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
}
