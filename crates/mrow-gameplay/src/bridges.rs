//! Bridges where roads and town streets cross rivers: a deck with low
//! rails, on piers down to the river bed; timber for roads, stone in towns. Where they stand comes from the terrain's roads
//! (`terrain/roads/`); each is built when the chunk under its middle loads,
//! as a child of that chunk, so it streams out with it.

use avian3d::prelude::*;
use bevy::prelude::*;
use mrow_core::state::AppState;

use crate::terrain::{Bridge, ChunkCoord, DistanceFade, Terrain, TerrainChunk};

/// Thickness of a deck.
const DECK: f32 = 0.7;
/// Height and width of the rails along a deck's edges.
const RAIL: (f32, f32) = (0.9, 0.3);
/// Most span between piers, in metres.
const PIER_SPACING: f32 = 12.0;

pub struct BridgesPlugin;

impl Plugin for BridgesPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup_bridge_assets).add_systems(
            Update,
            spawn_bridges.run_if(|state: Res<State<AppState>>| {
                matches!(state.get(), AppState::Loading | AppState::InGame)
            }),
        );
    }
}

#[derive(Resource)]
struct BridgeAssets {
    block: Handle<Mesh>,
    deck: Handle<StandardMaterial>,
    stone: Handle<StandardMaterial>,
}

fn setup_bridge_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.insert_resource(BridgeAssets {
        block: meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
        deck: materials.add(StandardMaterial {
            base_color: Color::srgb(0.36, 0.27, 0.19),
            perceptual_roughness: 0.9,
            ..default()
        }),
        stone: materials.add(StandardMaterial {
            base_color: Color::srgb(0.5, 0.49, 0.46),
            perceptual_roughness: 0.95,
            ..default()
        }),
    });
}

/// Builds the bridges whose middle is on each newly loaded chunk.
fn spawn_bridges(
    chunks: Query<(Entity, &TerrainChunk), Added<TerrainChunk>>,
    terrain: Res<Terrain>,
    assets: Res<BridgeAssets>,
    mut commands: Commands,
) {
    for (entity, chunk) in &chunks {
        let cell = chunk.0.0;
        let roads = terrain.height.roads.bridges(cell, &terrain.height);
        let towns = terrain.height.town_bridges(cell);
        for bridge in roads.iter().chain(&towns) {
            spawn_bridge(&mut commands, &assets, &terrain, entity, chunk.0, bridge);
        }
    }
}

fn spawn_bridge(
    commands: &mut Commands,
    assets: &BridgeAssets,
    terrain: &Terrain,
    chunk: Entity,
    coord: ChunkCoord,
    bridge: &Bridge,
) {
    let along = bridge.end - bridge.start;
    let length = along.length();
    if length < 1.0 {
        return;
    }
    let middle = (bridge.start + bridge.end) / 2.0;
    let origin = coord.center();
    // Local -Z runs along the deck, from start to end.
    let frame = Transform::from_translation(middle - Vec3::new(origin.x, 0.0, origin.y))
        .looking_to(along, Vec3::Y);
    let root = commands
        .spawn((
            Name::new("Bridge"),
            frame,
            Visibility::default(),
            RigidBody::Static,
            ChildOf(chunk),
        ))
        .id();
    let width = bridge.half_width * 2.0 + 1.0;
    let deck = if bridge.stone {
        &assets.stone
    } else {
        &assets.deck
    };
    let mut solid = |size: Vec3, center: Vec3, material: &Handle<StandardMaterial>| {
        let body = commands
            .spawn((
                Transform::from_translation(center),
                Visibility::default(),
                Collider::cuboid(size.x, size.y, size.z),
                ChildOf(root),
            ))
            .id();
        commands.spawn((
            Mesh3d(assets.block.clone()),
            MeshMaterial3d(material.clone()),
            DistanceFade,
            Transform::from_scale(size),
            ChildOf(body),
        ));
    };
    // The deck's top is the road surface, a hair above the ground it rests
    // on at each end.
    solid(
        Vec3::new(width, DECK, length),
        Vec3::new(0.0, 0.05 - DECK / 2.0, 0.0),
        deck,
    );
    for side in [-1.0, 1.0] {
        solid(
            Vec3::new(RAIL.1, RAIL.0, length),
            Vec3::new(side * (width - RAIL.1) / 2.0, RAIL.0 / 2.0, 0.0),
            deck,
        );
    }
    // Stone abutments under each end, down into the bank.
    for (end, local_z) in [(bridge.start, length / 2.0), (bridge.end, -length / 2.0)] {
        let bank = terrain.height.height(end.x, end.z);
        let tall = (end.y - DECK - bank).max(0.0) + 1.5;
        solid(
            Vec3::new(width, tall, 2.4),
            Vec3::new(0.0, -DECK - tall / 2.0 + 0.05, local_z),
            &assets.stone,
        );
    }
    // Piers, evenly spaced, down to the river bed.
    let spans = (length / PIER_SPACING).ceil().max(1.0) as usize;
    for pier in 1..spans {
        let t = pier as f32 / spans as f32;
        let at = bridge.start + along * t;
        let bed = terrain.height.height(at.x, at.z);
        let tall = at.y - DECK - bed + 1.0;
        if tall < 0.5 {
            continue;
        }
        let local_z = -length * (t - 0.5);
        // The deck may slope a little; piers stay upright, so measure them
        // in the bridge's frame from the deck's underside.
        solid(
            Vec3::new(width * 0.7, tall, 1.2),
            Vec3::new(0.0, -DECK - tall / 2.0 + 0.05, local_z),
            &assets.stone,
        );
    }
}
