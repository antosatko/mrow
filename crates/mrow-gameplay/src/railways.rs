//! What stands on the railways the terrain lays (`terrain/railways/`): track
//! on ballast, built chunk by chunk (`railways/track.rs`), and the trains
//! that run along it (`railways/trains.rs`). Bridges and tunnels come from
//! `bridges.rs` and `tunnels.rs`, stations from `places.rs`, and signs at
//! crossings from the terrain's fixtures.

mod track;
mod trains;

use std::sync::Arc;

use avian3d::prelude::*;
use bevy::prelude::*;
use mrow_core::state::AppState;

use crate::{
    sheet::{Sheet, light_ramp, sheltered},
    terrain::{DistanceFade, Line, Terrain, TerrainChunk},
    textures::Unfinished,
};
pub(crate) use trains::Carriage;

pub struct RailwaysPlugin;

impl Plugin for RailwaysPlugin {
    fn build(&self, app: &mut App) {
        let playing = |state: Res<State<AppState>>| {
            matches!(state.get(), AppState::Loading | AppState::InGame)
        };
        app.init_resource::<trains::Clock>()
            .add_systems(Startup, (setup_track_assets, trains::load))
            .add_systems(
                Update,
                (spawn_track, trains::stream).chain().run_if(playing),
            )
            .add_systems(FixedUpdate, trains::run.run_if(in_state(AppState::InGame)));
    }
}

/// Track on a chunk, and the line it belongs to.
#[derive(Component)]
struct Track(Arc<Line>);

#[derive(Resource)]
struct TrackAssets {
    ballast: Handle<StandardMaterial>,
    sleepers: Handle<StandardMaterial>,
    rust: Handle<StandardMaterial>,
    /// The tops of the rails, polished by wheels.
    steel: Handle<StandardMaterial>,
}

fn setup_track_assets(
    mut commands: Commands,
    server: Res<AssetServer>,
    mut textures: ResMut<Unfinished>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let ramp = light_ramp(&mut images);
    let mut add = |paths, plain, tint| {
        let mut surface = textures.surface(&server, paths, plain);
        if surface.base_color_texture.is_some() {
            surface.base_color = tint;
        }
        materials.add(sheltered(surface, &ramp))
    };
    let ballast = add(
        [
            "textures/railways/ballast_color.webp",
            "textures/railways/ballast_normal.webp",
            "textures/railways/ballast_surface.webp",
        ],
        Color::srgb(0.4, 0.38, 0.36),
        // Fresh gravel, browned by years of brake dust.
        Color::srgb(0.72, 0.66, 0.6),
    );
    let sleepers = add(
        [
            "textures/tunnels/concrete_color.webp",
            "textures/tunnels/concrete_normal.webp",
            "textures/tunnels/concrete_surface.webp",
        ],
        Color::srgb(0.5, 0.48, 0.45),
        Color::srgb(0.86, 0.82, 0.76),
    );
    let rust = add(
        [
            "textures/railways/rust_color.webp",
            "textures/railways/rust_normal.webp",
            "textures/railways/rust_surface.webp",
        ],
        Color::srgb(0.3, 0.2, 0.15),
        Color::srgb(0.7, 0.66, 0.64),
    );
    let steel = materials.add(sheltered(
        StandardMaterial {
            base_color: Color::srgb(0.62, 0.62, 0.63),
            metallic: 0.95,
            perceptual_roughness: 0.32,
            ..default()
        },
        &ramp,
    ));
    commands.insert_resource(TrackAssets {
        ballast,
        sleepers,
        rust,
        steel,
    });
}

/// Lays the track on each newly loaded chunk.
fn spawn_track(
    chunks: Query<(Entity, &TerrainChunk), Added<TerrainChunk>>,
    terrain: Res<Terrain>,
    assets: Res<TrackAssets>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut commands: Commands,
) {
    for (entity, chunk) in &chunks {
        let Some(cell) = terrain.height.railways.on(chunk.0.0, &terrain.height) else {
            continue;
        };
        let origin = chunk.0.center();
        let origin = Vec3::new(origin.x, 0.0, origin.y);
        for (line, first, last) in &cell.track {
            let parts = track::lay(line, *first, *last, origin);
            let root = commands
                .spawn((
                    Name::new("Track"),
                    Track(line.clone()),
                    Transform::default(),
                    Visibility::default(),
                    RigidBody::Static,
                    ChildOf(entity),
                ))
                .id();
            let (vertices, indices) = Sheet::triangles(&[&parts.ballast, &parts.buffers]);
            // Smooth over the seams between faces, as the ground is.
            let flags = TrimeshFlags::FIX_INTERNAL_EDGES;
            match Collider::try_trimesh_with_config(vertices, indices, flags) {
                Ok(collider) => {
                    commands.entity(root).insert(collider);
                }
                Err(error) => warn!("Track has no collider: {error:?}"),
            }
            for (sheet, material) in [
                (parts.ballast, &assets.ballast),
                (parts.sleepers, &assets.sleepers),
                (parts.rails, &assets.rust),
                (parts.buffers, &assets.rust),
                (parts.heads, &assets.steel),
            ] {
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
    }
}
