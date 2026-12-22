//! Tunnels where roads run deep under a hill: a wide vaulted tube with lamps
//! along its walls and a stone headwall at each portal (`tunnels/shape.rs`).
//! Where they run comes from the terrain's roads (`terrain/roads/tunnels.rs`);
//! each is built when the chunk under its middle loads, as a child of that
//! chunk, so it streams out with it.

mod shape;

use avian3d::prelude::*;
use bevy::{
    asset::RenderAssetUsages,
    mesh::UvChannel,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use mrow_core::state::AppState;

use crate::{
    terrain::{DistanceFade, Terrain, TerrainChunk, Tunnel},
    textures::Unfinished,
};
use shape::Sheet;

/// Lumens of each pair of lamps: enough to see by with eyes, and an
/// exposure, set for daylight.
const LAMPLIGHT: f32 = 4.5e6;

pub struct TunnelsPlugin;

impl Plugin for TunnelsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup_tunnel_assets).add_systems(
            Update,
            spawn_tunnels.run_if(|state: Res<State<AppState>>| {
                matches!(state.get(), AppState::Loading | AppState::InGame)
            }),
        );
    }
}

#[derive(Resource)]
struct TunnelAssets {
    /// The lining and the road, which the sky's light hardly reaches.
    lining: Handle<StandardMaterial>,
    road: Handle<StandardMaterial>,
    concrete: Handle<StandardMaterial>,
    stones: Handle<StandardMaterial>,
    lamps: Handle<StandardMaterial>,
}

fn setup_tunnel_assets(
    mut commands: Commands,
    server: Res<AssetServer>,
    mut textures: ResMut<Unfinished>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let concrete = textures.surface(
        &server,
        [
            "textures/tunnels/concrete_color.webp",
            "textures/tunnels/concrete_normal.webp",
            "textures/tunnels/concrete_surface.webp",
        ],
        Color::srgb(0.52, 0.52, 0.5),
    );
    let asphalt = textures.surface(
        &server,
        [
            "textures/tunnels/asphalt_color.webp",
            "textures/tunnels/asphalt_normal.webp",
            "textures/tunnels/asphalt_surface.webp",
        ],
        Color::srgb(0.2, 0.2, 0.2),
    );
    let stones = textures.surface(
        &server,
        [
            "textures/bridges/stones_color.webp",
            "textures/bridges/stones_normal.webp",
            "textures/bridges/stones_surface.webp",
        ],
        Color::srgb(0.5, 0.49, 0.46),
    );
    // Occlusion spares the lamps' light, unlike a darker colour. It is read
    // straight from the second UV, off a ramp from black to white.
    let ramp = images.add(Image::new(
        Extent3d {
            width: 256,
            ..default()
        },
        TextureDimension::D2,
        (0..=255).collect(),
        TextureFormat::R8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    ));
    let sheltered = |material: StandardMaterial| StandardMaterial {
        occlusion_texture: Some(ramp.clone()),
        occlusion_channel: UvChannel::Uv1,
        ..material
    };
    commands.insert_resource(TunnelAssets {
        lining: materials.add(sheltered(concrete.clone())),
        road: materials.add(sheltered(asphalt)),
        concrete: materials.add(concrete),
        stones: materials.add(stones),
        lamps: materials.add(StandardMaterial {
            base_color: Color::BLACK,
            emissive: LinearRgba::rgb(3.2, 2.5, 1.6),
            // As bright on screen by day as under clouds.
            emissive_exposure_weight: 0.0,
            ..default()
        }),
    });
}

/// Builds the tunnels whose middle is on each newly loaded chunk.
fn spawn_tunnels(
    chunks: Query<(Entity, &TerrainChunk), Added<TerrainChunk>>,
    terrain: Res<Terrain>,
    assets: Res<TunnelAssets>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut commands: Commands,
) {
    for (entity, chunk) in &chunks {
        let origin = chunk.0.center();
        let origin = Vec3::new(origin.x, 0.0, origin.y);
        for tunnel in &*terrain.height.roads.tunnels(chunk.0.0, &terrain.height) {
            spawn_tunnel(&mut commands, &mut meshes, &assets, entity, origin, tunnel);
        }
    }
}

fn spawn_tunnel(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    assets: &TunnelAssets,
    chunk: Entity,
    origin: Vec3,
    tunnel: &Tunnel,
) {
    let parts = shape::parts(tunnel, origin);
    let root = commands
        .spawn((
            Name::new("Tunnel"),
            Transform::default(),
            Visibility::default(),
            RigidBody::Static,
            ChildOf(chunk),
        ))
        .id();
    // Smooth over the seams between faces, as the ground is.
    let solid = |sheets: &[&Sheet]| {
        let (vertices, indices) = Sheet::triangles(sheets);
        Collider::try_trimesh_with_config(vertices, indices, TrimeshFlags::FIX_INTERNAL_EDGES)
    };
    for sheets in [&[&parts.road, &parts.lining][..], &[&parts.stones]] {
        match solid(sheets) {
            Ok(collider) => {
                commands.spawn((Transform::default(), collider, ChildOf(root)));
            }
            Err(error) => warn!("A tunnel has no collider: {error:?}"),
        }
    }
    for light in parts.lights {
        commands.spawn((
            PointLight {
                color: Color::srgb(1.0, 0.87, 0.68),
                intensity: LAMPLIGHT,
                range: 20.0,
                ..default()
            },
            Transform::from_translation(light),
            ChildOf(root),
        ));
    }
    for (sheet, material) in [
        (parts.lining, &assets.lining),
        (parts.road, &assets.road),
        (parts.concrete, &assets.concrete),
        (parts.stones, &assets.stones),
        (parts.lamps, &assets.lamps),
    ] {
        commands.spawn((
            Mesh3d(meshes.add(sheet.mesh())),
            MeshMaterial3d(material.clone()),
            DistanceFade,
            Transform::default(),
            ChildOf(root),
        ));
    }
}
