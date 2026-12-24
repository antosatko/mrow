//! Bridges where roads, town streets and railways cross rivers, and the
//! railways' viaducts: a deck with low rails, on piers down to the ground;
//! timber for roads, stone for the rest (`shape.rs`). Where they stand comes
//! from the terrain's roads and railways; each is built when the chunk under its middle loads,
//! as a child of that chunk, so it streams out with it.

mod shape;

use avian3d::prelude::*;
use bevy::prelude::*;
use mrow_core::state::AppState;

use crate::{
    terrain::{Bridge, ChunkCoord, DistanceFade, Terrain, TerrainChunk},
    textures::Unfinished,
};
use shape::Blocks;
pub(crate) use shape::{COBBLES_TILE, STONES_TILE};

/// Thickness of a deck.
const DECK: f32 = 0.7;
/// Height and width of the rails along a deck's edges.
const RAIL: (f32, f32) = (0.9, 0.3);
/// Most span between piers, in metres.
const PIER_SPACING: f32 = 12.5;
/// No pier stands this close to the middle of a road under a viaduct.
const ROAD_CLEARANCE: f32 = 6.5;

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
pub(crate) struct BridgeAssets {
    planks: Handle<StandardMaterial>,
    pub(crate) stones: Handle<StandardMaterial>,
    pub(crate) cobbles: Handle<StandardMaterial>,
}

fn setup_bridge_assets(
    mut commands: Commands,
    server: Res<AssetServer>,
    mut textures: ResMut<Unfinished>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let stone = Color::srgb(0.5, 0.49, 0.46);
    commands.insert_resource(BridgeAssets {
        planks: materials.add(textures.surface(
            &server,
            [
                "textures/bridges/planks_color.webp",
                "textures/bridges/planks_normal.webp",
                "textures/bridges/planks_surface.webp",
            ],
            Color::srgb(0.36, 0.27, 0.19),
        )),
        stones: materials.add(textures.relief(
            &server,
            [
                "textures/bridges/stones_color.webp",
                "textures/bridges/stones_normal.webp",
                "textures/bridges/stones_surface.webp",
            ],
            "textures/bridges/stones_depth.webp",
            STONES_TILE,
            stone,
        )),
        cobbles: materials.add(textures.relief(
            &server,
            [
                "textures/bridges/cobbles_color.webp",
                "textures/bridges/cobbles_normal.webp",
                "textures/bridges/cobbles_surface.webp",
            ],
            "textures/bridges/cobbles_depth.webp",
            COBBLES_TILE,
            stone,
        )),
    });
}

/// Builds the bridges whose middle is on each newly loaded chunk.
fn spawn_bridges(
    chunks: Query<(Entity, &TerrainChunk), Added<TerrainChunk>>,
    terrain: Res<Terrain>,
    assets: Res<BridgeAssets>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut commands: Commands,
) {
    for (entity, chunk) in &chunks {
        let cell = chunk.0.0;
        let roads = terrain.height.roads.bridges(cell, &terrain.height);
        let towns = terrain.height.town_bridges(cell);
        let rails = terrain.height.railways.on(cell, &terrain.height);
        let rails = rails.iter().flat_map(|cell| &cell.bridges);
        for bridge in roads.iter().chain(&towns).chain(rails) {
            spawn_bridge(
                &mut commands,
                &mut meshes,
                &assets,
                &terrain,
                entity,
                chunk.0,
                bridge,
            );
        }
    }
}

fn spawn_bridge(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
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
    let mut solid = |size: Vec3, center: Vec3| {
        commands.spawn((
            Transform::from_translation(center),
            Collider::cuboid(size.x, size.y, size.z),
            ChildOf(root),
        ));
    };
    let mut wood = Blocks::default();
    let mut stone = Blocks::default();
    let mut paving = Blocks::default();
    // The deck's top is the road surface, a hair above the ground it rests
    // on at each end.
    solid(
        Vec3::new(width, DECK, length),
        Vec3::new(0.0, 0.05 - DECK / 2.0, 0.0),
    );
    for side in [-1.0, 1.0] {
        solid(
            Vec3::new(RAIL.1, RAIL.0, length),
            Vec3::new(side * (width - RAIL.1) / 2.0, RAIL.0 / 2.0, 0.0),
        );
    }
    if bridge.stone {
        shape::stone_deck(&mut stone, &mut paving, width, length);
    } else {
        shape::timber_deck(&mut wood, width, length);
    }
    // Stone abutments under each end, down into the bank.
    let ends = [(bridge.start, length / 2.0), (bridge.end, -length / 2.0)];
    for (end, local_z) in ends.into_iter().take(if bridge.goes_on { 1 } else { 2 }) {
        let bank = terrain.height.height(end.x, end.z);
        let road = terrain.height.roads.sample(end.xz(), &terrain.height);
        if road.is_some_and(|road| !road.bridge && road.distance < ROAD_CLEARANCE)
            && end.y - bank > ROAD_CLEARANCE - 1.0
        {
            continue;
        }
        let tall = (end.y - DECK - bank).max(0.0) + 1.5;
        let size = Vec3::new(width, tall, 2.4);
        let center = Vec3::new(0.0, -DECK - tall / 2.0 + 0.05, local_z);
        solid(size, center);
        stone.masonry(size, center);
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
        let size = Vec3::new(width * 0.7, tall, 1.2);
        let center = Vec3::new(0.0, -DECK - tall / 2.0 + 0.05, local_z);
        solid(size, center);
        stone.masonry(size, center);
    }
    for (blocks, material) in [
        (wood, &assets.planks),
        (stone, &assets.stones),
        (paving, &assets.cobbles),
    ] {
        if let Some(mesh) = blocks.mesh() {
            commands.spawn((
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(material.clone()),
                DistanceFade,
                Transform::default(),
                ChildOf(root),
            ));
        }
    }
}
