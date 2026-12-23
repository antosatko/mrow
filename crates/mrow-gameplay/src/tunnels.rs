//! Tunnels where roads and railways run deep under a hill: a wide vaulted tube with lamps
//! along its walls and a stone headwall at each portal (`tunnels/shape.rs`).
//! Where they run comes from the terrain's roads (`terrain/roads/tunnels.rs`) and railways;
//! each stands while the chunk under its middle or either portal is loaded.

mod shape;

use avian3d::prelude::*;
use bevy::{
    platform::collections::{HashMap, HashSet},
    prelude::*,
};
use mrow_core::state::AppState;

use crate::{
    lamps::{LAMP_COLOR, LAMP_GLOW, LAMPLIGHT},
    sheet::{Sheet, light_ramp, sheltered},
    terrain::{DistanceFade, Terrain, TerrainChunk, Tunnel},
    textures::Unfinished,
};

pub struct TunnelsPlugin;

impl Plugin for TunnelsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Standing>()
            .add_systems(Startup, setup_tunnel_assets)
            .add_systems(
                Update,
                (
                    drop_tunnels,
                    spawn_tunnels.run_if(|state: Res<State<AppState>>| {
                        matches!(state.get(), AppState::Loading | AppState::InGame)
                    }),
                )
                    .chain(),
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
    let ramp = light_ramp(&mut images);
    commands.insert_resource(TunnelAssets {
        lining: materials.add(sheltered(concrete.clone(), &ramp)),
        road: materials.add(sheltered(asphalt, &ramp)),
        concrete: materials.add(concrete),
        stones: materials.add(stones),
        lamps: materials.add(StandardMaterial {
            base_color: Color::BLACK,
            emissive: LAMP_GLOW,
            // As bright on screen by day as under clouds.
            emissive_exposure_weight: 0.0,
            ..default()
        }),
    });
}

/// The tunnels that stand, by their middle in whole metres, each with the
/// cells it stands for (`Tunnel::cells`).
#[derive(Resource, Default)]
struct Standing(HashMap<IVec3, (Entity, Vec<IVec2>)>);

/// Builds the tunnels that reach each newly loaded chunk.
fn spawn_tunnels(
    chunks: Query<&TerrainChunk, Added<TerrainChunk>>,
    terrain: Res<Terrain>,
    assets: Res<TunnelAssets>,
    mut standing: ResMut<Standing>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut commands: Commands,
) {
    for chunk in &chunks {
        let height = &terrain.height;
        let roads = height.roads.tunnels(chunk.0.0, height);
        let rails = height.railways.on(chunk.0.0, height);
        let rails = rails.iter().flat_map(|cell| &cell.tunnels);
        for tunnel in roads.iter().chain(rails) {
            // The same whichever way the road is listed.
            let key = tunnel.middle().round().as_ivec3();
            standing.0.entry(key).or_insert_with(|| {
                // At sea level, as the lips' heights count from there.
                let origin = key.with_y(0).as_vec3();
                let root = spawn_tunnel(&mut commands, &mut meshes, &assets, origin, tunnel);
                (root, tunnel.cells())
            });
        }
    }
}

/// Takes away the tunnels none of whose cells is loaded any more, also once
/// the world is left.
fn drop_tunnels(
    chunks: Query<&TerrainChunk>,
    mut standing: ResMut<Standing>,
    mut commands: Commands,
) {
    if standing.0.is_empty() {
        return;
    }
    let loaded: HashSet<IVec2> = chunks.iter().map(|chunk| chunk.0.0).collect();
    standing.0.retain(|_, (root, cells)| {
        let stands = cells.iter().any(|cell| loaded.contains(cell));
        if !stands {
            commands.entity(*root).try_despawn();
        }
        stands
    });
}

fn spawn_tunnel(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    assets: &TunnelAssets,
    origin: Vec3,
    tunnel: &Tunnel,
) -> Entity {
    let pieces = shape::parts(tunnel, origin);
    let root = commands
        .spawn((
            Name::new("Tunnel"),
            Transform::from_translation(origin),
            Visibility::default(),
            RigidBody::Static,
        ))
        .id();
    // Smooth over the seams between faces, as the ground is.
    let solid = |sheets: &[&Sheet]| {
        let (vertices, indices) = Sheet::triangles(sheets);
        Collider::try_trimesh_with_config(vertices, indices, TrimeshFlags::FIX_INTERNAL_EDGES)
    };
    let tube: Vec<&Sheet> = pieces.iter().flat_map(|p| [&p.road, &p.lining]).collect();
    let stones: Vec<&Sheet> = pieces.iter().map(|p| &p.stones).collect();
    for sheets in [&tube, &stones] {
        match solid(sheets) {
            Ok(collider) => {
                commands.spawn((Transform::default(), collider, ChildOf(root)));
            }
            Err(error) => warn!("A tunnel has no collider: {error:?}"),
        }
    }
    for parts in pieces {
        for light in parts.lights {
            commands.spawn((
                PointLight {
                    color: LAMP_COLOR,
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
            // Only the end pieces have headwalls.
            if sheet.positions.is_empty() {
                continue;
            }
            commands.spawn((
                Mesh3d(meshes.add(sheet.mesh())),
                MeshMaterial3d(material.clone()),
                DistanceFade,
                Transform::default(),
                ChildOf(root),
            ));
        }
    }
    root
}
