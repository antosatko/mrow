//! Endless terrain: square chunks stream in around `TerrainFocus` and out
//! again behind it. Each chunk's mesh, collider heights, grass maps, and
//! props are generated on the async task pool and attached when ready. The
//! far edge dithers away into the sky (`DistanceFade`); the ground does so
//! per pixel in its shader, so no chunk edge shows.

mod biome;
mod breakables;
mod cover;
mod debris;
mod erosion;
mod export;
mod falling;
mod farmland;
mod fixtures;
mod footing;
mod furnishings;
mod glow;
mod grass;
mod ground;
mod height;
mod imposters;
mod landmarks;
mod leaf_normals;
mod lod;
mod marsh_cover;
mod mesh;
mod once_map;
mod openings;
mod parked;
mod patch;
mod plants;
mod prop_models;
mod railways;
#[cfg(feature = "raytracing")]
mod ray_ground;
mod reefs;
mod rivers;
mod roads;
mod rocks;
mod scatter;
mod shatter;
mod shores;
mod sites;
mod solids;
mod spires;
mod structures;
mod summits;
mod survey;
mod swamp;
mod towns;
mod treelines;
mod vegetation;

use std::{collections::HashMap, sync::Arc};

use avian3d::prelude::*;
use bevy::{
    camera::visibility::VisibilityRange,
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
};

pub use biome::{Biome, BiomeMap, BiomeParams};
pub(crate) use breakables::Fragment;
pub(crate) use debris::Debris;
pub(crate) use debris::{PropWear, StandingProp, prop_toughness, sturdy, topple};
pub use export::{MapRequest, SPAN as MAP_SPAN, export as export_map};
pub(crate) use fixtures::Fixture;
pub(crate) use footing::Going;
pub use footing::{ChunkFooting, Footing};
pub use ground::{GroundMaterial, TerrainMaterial};
pub(crate) use height::SNOW_LINE;
pub use height::{MUD, TerrainHeight, WATER_LEVEL, smoothstep};
#[cfg(feature = "raytracing")]
pub(crate) use imposters::ImposterMaterial;
pub use imposters::Imposters;
pub use landmarks::LandmarkKind;
pub(crate) use prop_models::{PropModels, model_paths};
pub(crate) use railways::Crossing;
pub use railways::{
    Line, PLATFORM, PLATFORM_TOP, RAIL_TOP, RailwayMap, SIDE as TRACK_SIDE, Stop as RailStop,
};
pub use rivers::{
    BIG_WIDTH as BIG_RIVER_WIDTH, Feature, Lake, Reach, RiverMap, RiverPoint, TILE as RIVER_TILE,
};
pub use roads::{
    Bore, Bridge, HALF_WIDTH as ROAD_HALF_WIDTH, Rail, Ramp, Road, RoadPoint, RoadSample,
    TRUCK_WIDTH, TUNNEL_CROWN, TUNNEL_HALF_WIDTH, TUNNEL_SPRING, Tunnel, vault,
};
pub(crate) use roads::{HEADWALL, LINING};
pub(crate) use scatter::SplitMix;
pub use scatter::{PropKind, PropPlacement, placements};
pub use sites::{REGION, Site, SiteKind, SiteMap};
pub(crate) use structures::Collapsed;
pub use structures::Structure;
pub use summits::SummitMap;
pub use survey::{Survey, SurveyStage};
pub use towns::{Sight, Town, TownKind, TownMap, Trade};
pub(crate) use vegetation::woodiness;

use towns::{TownChunk, TownKit, TownMaterials, town_chunk};

pub(crate) use grass::set_grass;
use grass::{ChunkGrass, chunk_grass, store_grass};
use imposters::Detail;
use lod::GroundLevel;
use mesh::ChunkData;
use mrow_core::state::AppState;
pub(crate) use reefs::{Part as ReefPart, Reef, Wreck as ReefWreck, size as wave_size, wave_at};
pub(crate) use scatter::{PropAssets, body_collider, spawn_prop};
pub(crate) use shatter::{Smashed, Sturdy, Triangle, mesh_of, sturdiness, triangles};
pub(crate) use spires::{
    Crossing as Spires, Part as SpiresPart, Piece as SpiresPiece, Shape as SpiresShape,
};

use crate::settings::PlayerSettings;

/// Side length of a chunk, in metres.
pub const CHUNK_SIZE: f32 = 64.0;
/// Grid cells along each side of a chunk.
pub const CHUNK_CELLS: usize = 64;
/// Chunk generation tasks running at once.
const MAX_TASKS: usize = 6;
/// How far ahead of a moving car chunks are built: for where it will be in
/// this many seconds, up to a distance in metres.
const LEAD_TIME: f32 = 2.0;
const LEAD: f32 = 5.0 * CHUNK_SIZE;
/// Chunks kept around `TerrainAnchor`.
const ANCHOR_RADIUS: i32 = 5;
/// Chunks this close (in chunks) to the focus must exist before play.
pub const READY_RADIUS: i32 = 1;

/// Distances from the camera where the land starts to fade into the sky
/// and where it is gone, for a view distance in chunks. It ends inside the
/// loaded square, so its corners and streaming never show.
pub fn visible_range(view_distance: u32) -> Vec2 {
    let end = (view_distance as f32 - 0.5).max(1.0) * CHUNK_SIZE;
    Vec2::new((end - 1.5 * CHUNK_SIZE).max(0.0), end)
}

/// Marks a mesh that dithers out between the two `visible_range` distances.
/// Props dither as a whole; a terrain chunk is too big for that, so its
/// shader dithers each pixel by its own distance and the chunk is only
/// culled once all of it is past the end.
#[derive(Component)]
pub struct DistanceFade;

/// Integer chunk coordinates on the XZ plane.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ChunkCoord(pub IVec2);

impl ChunkCoord {
    pub fn containing(position: Vec3) -> Self {
        Self(IVec2::new(
            (position.x / CHUNK_SIZE).floor() as i32,
            (position.z / CHUNK_SIZE).floor() as i32,
        ))
    }

    /// The chunk centre on the XZ plane.
    pub fn center(self) -> Vec2 {
        (self.0.as_vec2() + 0.5) * CHUNK_SIZE
    }
}

/// The world seed and its height field; replaced whenever a game starts.
#[derive(Resource, Clone)]
pub struct Terrain {
    pub seed: u32,
    pub height: Arc<TerrainHeight>,
}

impl Terrain {
    pub fn new(seed: u32) -> Self {
        Self {
            seed,
            height: Arc::new(TerrainHeight::new(seed)),
        }
    }
}

/// Where chunks are streamed around: the start point while loading, then
/// the car.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct TerrainFocus(pub Vec3);

/// The chunks under the focus and ahead of it, the view radius, and the
/// chunk of `TerrainAnchor`: what decides which chunks are loaded.
type ChunkKey = (ChunkCoord, ChunkCoord, i32, Option<ChunkCoord>);

/// Where else land is kept, `ANCHOR_RADIUS` chunks around: the car, while the
/// focus is elsewhere.
#[derive(Resource, Debug, Default)]
pub(crate) struct TerrainAnchor(pub Option<Vec3>);

/// How fast the focus moves, in m/s: chunks are also loaded ahead of it.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct TerrainHeading(pub Vec3);

#[derive(Component)]
pub struct TerrainChunk(pub ChunkCoord);

/// A chunk built by its task, ready to spawn.
struct ChunkResult {
    /// The ground's levels of detail, finest first.
    meshes: Vec<(Mesh, GroundLevel)>,
    #[cfg(feature = "raytracing")]
    ray_ground: Option<std::sync::Arc<Mesh>>,
    collider: Collider,
    footing: ChunkFooting,
    water: Option<Mesh>,
    grass: Option<ChunkGrass>,
    props: Vec<PropPlacement>,
    /// The wires between the chunk's electricity poles.
    wires: Vec<(Mesh, fixtures::Span)>,
    town: Option<TownChunk>,
}

/// Loaded chunks and chunk generation in flight.
#[derive(Resource, Default)]
pub struct TerrainChunks {
    loaded: HashMap<ChunkCoord, Entity>,
    pending: HashMap<ChunkCoord, Task<ChunkResult>>,
    /// The focus chunk, the one ahead, and the view radius whose every
    /// chunk has been asked
    /// for, so there is nothing to look for until one of them changes.
    complete: Option<ChunkKey>,
    /// Chunks out of range, for `drop_chunks`.
    dropped: Vec<Entity>,
}

impl TerrainChunks {
    /// Whether every chunk within `radius` chunks of `focus` is loaded.
    pub fn ready_around(&self, focus: Vec3, radius: i32) -> bool {
        let center = ChunkCoord::containing(focus).0;
        (-radius..=radius).all(|dx| {
            (-radius..=radius).all(|dz| {
                self.loaded
                    .contains_key(&ChunkCoord(center + IVec2::new(dx, dz)))
            })
        })
    }

    /// How many of the chunks within `radius` chunks of `focus` are loaded,
    /// from 0 to 1.
    pub fn share_around(&self, focus: Vec3, radius: i32) -> f32 {
        let center = ChunkCoord::containing(focus).0;
        let side = 2 * radius + 1;
        let loaded = (0..side * side)
            .map(|index| center + IVec2::new(index % side - radius, index / side - radius))
            .filter(|chunk| self.loaded.contains_key(&ChunkCoord(*chunk)))
            .count();
        loaded as f32 / (side * side) as f32
    }

    pub fn loaded_count(&self) -> usize {
        self.loaded.len()
    }
}

pub struct TerrainPlugin;

impl Plugin for TerrainPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<structures::Collapsed>();
        app.add_plugins((
            ground::plugin,
            grass::plugin,
            imposters::plugin,
            parked::plugin,
            survey::plugin,
            towns::plugin,
        ))
        .init_resource::<TerrainChunks>()
        .init_resource::<TerrainFocus>()
        .init_resource::<TerrainAnchor>()
        .init_resource::<TerrainHeading>()
        .insert_resource(Terrain::new(0))
        .add_systems(Startup, scatter::setup_prop_assets)
        .add_systems(
            OnEnter(AppState::Loading),
            (reset_chunks, glow::spawn_lamps),
        )
        .add_systems(
            Update,
            (
                (debris::knock_props, shatter::smash).chain(),
                falling::fall,
                fixtures::drag_wires,
                debris::expire_debris,
                (glow::shine, glow::fade_by_day),
            )
                .chain()
                .in_set(crate::GameplaySet::Simulation)
                .run_if(in_state(AppState::InGame)),
        )
        .add_systems(OnExit(AppState::InGame), reset_chunks)
        .add_observer(fade_new_mesh)
        .add_observer(fade_new_detail)
        .add_systems(
            Update,
            (
                update_fades.run_if(resource_changed::<PlayerSettings>),
                scatter::resolve_prop_models,
            ),
        )
        .add_systems(
            Update,
            (request_chunks, finish_chunks).chain().run_if(
                |state: Res<State<AppState>>, survey: Res<Survey>| match state.get() {
                    AppState::Loading => survey.done(),
                    state => *state == AppState::InGame,
                },
            ),
        )
        .add_systems(Last, drop_chunks)
        .add_systems(
            Update,
            survey::run_survey
                .before(request_chunks)
                .run_if(in_state(AppState::Loading)),
        );
    }
}

/// Forgets chunks from the previous game. Their entities despawn with
/// `AppState::InGame`; tasks in flight are dropped, which cancels them.
fn reset_chunks(
    mut chunks: ResMut<TerrainChunks>,
    mut heading: ResMut<TerrainHeading>,
    mut commands: Commands,
) {
    heading.0 = Vec3::ZERO;
    for (_, entity) in chunks.loaded.drain() {
        commands.entity(entity).try_despawn();
    }
    chunks.pending.clear();
    chunks.complete = None;
}

/// Despawns the chunks unloaded this frame. Not until `Last`, since others
/// give a chunk bridges, rails and railings in `Update`, the frame after it
/// is spawned, and Avian panics if that chunk is gone by then.
fn drop_chunks(mut chunks: ResMut<TerrainChunks>, mut commands: Commands) {
    // Not marked as changed when there is nothing to do.
    if chunks.dropped.is_empty() {
        return;
    }
    for entity in chunks.dropped.drain(..) {
        commands.entity(entity).try_despawn();
    }
}

/// The chunks to keep for a focus chunk and view radius, nearest first.
pub fn wanted_chunks(center: ChunkCoord, radius: i32) -> Vec<ChunkCoord> {
    let mut wanted: Vec<ChunkCoord> = (-radius..=radius)
        .flat_map(|dx| (-radius..=radius).map(move |dz| IVec2::new(dx, dz)))
        .filter(|offset| offset.length_squared() <= radius * radius + radius)
        .map(|offset| ChunkCoord(center.0 + offset))
        .collect();
    wanted.sort_by_key(|coord| (coord.0 - center.0).length_squared());
    wanted
}

fn request_chunks(
    focus: Res<TerrainFocus>,
    heading: Res<TerrainHeading>,
    anchor: Res<TerrainAnchor>,
    terrain: Res<Terrain>,
    settings: Res<PlayerSettings>,
    town_kit: Res<TownKit>,
    mut chunks: ResMut<TerrainChunks>,
    mut last: Local<Option<ChunkKey>>,
) {
    // Town buildings are put together from it.
    let Some(town_kit) = &town_kit.kit else {
        return;
    };
    let center = ChunkCoord::containing(focus.0);
    let lead = (heading.0.with_y(0.0) * LEAD_TIME).clamp_length_max(LEAD);
    let ahead = ChunkCoord::containing(focus.0 + lead);
    let radius = settings.graphics.view_chunks() as i32;
    let anchor = anchor.0.map(ChunkCoord::containing);
    let key = (center, ahead, radius, anchor);
    if chunks.complete == Some(key) {
        return;
    }
    // Every task is busy and nothing moved since the last look: nothing to
    // unload, and no room to ask for more.
    if chunks.pending.len() >= MAX_TASKS && last.replace(key) == Some(key) {
        return;
    }
    let chunks = chunks.as_mut();

    // Unload beyond the view radius, with a one-chunk margin so a car on a
    // chunk border does not load and unload the same row repeatedly.
    let keep = (radius + 1) * (radius + 1) + radius + 1;
    let kept = |coord: &ChunkCoord| {
        [center, ahead]
            .iter()
            .any(|around| (coord.0 - around.0).length_squared() <= keep)
            || anchor.is_some_and(|around| {
                (coord.0 - around.0).length_squared() <= (ANCHOR_RADIUS + 1).pow(2)
            })
    };
    let dropped = &mut chunks.dropped;
    chunks.loaded.retain(|coord, entity| {
        let inside = kept(coord);
        if !inside {
            dropped.push(*entity);
        }
        inside
    });
    chunks.pending.retain(|coord, _| kept(coord));

    let pool = AsyncComputeTaskPool::get();
    let mut wanted = wanted_chunks(center, radius);
    if ahead != center {
        wanted.extend(wanted_chunks(ahead, radius));
    }
    if let Some(anchor) = anchor {
        wanted.extend(wanted_chunks(anchor, ANCHOR_RADIUS));
    }
    for coord in wanted {
        if chunks.loaded.contains_key(&coord) || chunks.pending.contains_key(&coord) {
            continue;
        }
        if chunks.pending.len() >= MAX_TASKS {
            return;
        }
        let height = terrain.height.clone();
        let seed = terrain.seed;
        let kit = town_kit.clone();
        let task = pool.spawn(async move {
            let data = ChunkData::generate(&height, coord);
            let grass = chunk_grass(&data);
            let footing = ChunkFooting::new(coord.center(), &data.footing);
            let (meshes, collider) = data.build();
            ChunkResult {
                #[cfg(feature = "raytracing")]
                ray_ground: ray_ground::copy(&meshes[ray_ground::LEVEL].0).map(Into::into),
                meshes,
                collider,
                footing,
                water: rivers::water::WaterData::build(
                    &height.water_features(coord.0),
                    &height.roads.channels(coord.0, &height),
                    coord,
                )
                .map(rivers::water::WaterData::mesh),
                grass,
                props: placements(&height, seed, coord),
                wires: fixtures::wires(&height, coord),
                town: height
                    .town_in_cell(TownMap::cell_of(coord.center()))
                    .and_then(|town| town_chunk(&town, coord, &kit)),
            }
        });
        chunks.pending.insert(coord, task);
    }
    chunks.complete = Some(key);
}

fn finish_chunks(
    mut chunks: ResMut<TerrainChunks>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    material: Res<TerrainMaterial>,
    props: Res<PropAssets>,
    imposters: Res<Imposters>,
    mut images: ResMut<Assets<Image>>,
    water: Option<Res<crate::environment::RiverWater>>,
    town_materials: Res<TownMaterials>,
) {
    // Hold finished chunks until the prop models load and their imposters
    // are baked, so none falls back to primitive props or goes without.
    if chunks.pending.is_empty() || !props.ready() || !imposters.ready() {
        return;
    }
    let mut done = Vec::new();
    for (coord, task) in &mut chunks.pending {
        if let Some(result) = block_on(poll_once(task)) {
            done.push((*coord, result));
        }
    }
    for (coord, result) in done {
        chunks.pending.remove(&coord);
        let center = coord.center();
        let entity = commands
            .spawn((
                Name::new(format!("Chunk {} {}", coord.0.x, coord.0.y)),
                TerrainChunk(coord),
                Transform::from_xyz(center.x, 0.0, center.y),
                Visibility::default(),
                RigidBody::Static,
                result.collider,
                result.footing,
                DespawnOnExit::<AppState>(AppState::InGame),
            ))
            .id();
        for (mesh, level) in result.meshes {
            commands.spawn((
                Name::new(format!("Ground level {}", level.level)),
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(material.levels[level.level].clone()),
                level,
                DistanceFade,
                Transform::default(),
                ChildOf(entity),
            ));
        }
        #[cfg(feature = "raytracing")]
        if let Some(mesh) = result.ray_ground {
            commands.spawn((
                Name::new("Ground for rays"),
                crate::graphics::RaySource { mesh, ground: true },
                Transform::default(),
                ChildOf(entity),
            ));
        }
        if let (Some(surface), Some(water)) = (result.water, &water) {
            commands.spawn((
                Name::new("River water"),
                Mesh3d(meshes.add(surface)),
                MeshMaterial3d(water.0.clone()),
                Transform::default(),
                ChildOf(entity),
            ));
        }
        if let Some(grass) = result.grass {
            store_grass(&mut commands, &mut images, entity, grass);
        }
        if let Some(town) = result.town {
            towns::spawn(&mut commands, &mut meshes, &town_materials, entity, town);
        }
        let wired = props.fixtures.has(fixtures::Fixture::Pole);
        for (wires, span) in result.wires.into_iter().filter(|_| wired) {
            commands.spawn((
                Name::new("Wires"),
                span,
                Mesh3d(meshes.add(wires)),
                MeshMaterial3d(props.fixtures.wire.clone()),
                DistanceFade,
                Transform::default(),
                ChildOf(entity),
            ));
        }
        for prop in result.props {
            spawn_prop(&mut commands, &props, &imposters, entity, prop);
        }
        chunks.loaded.insert(coord, entity);
    }
}

/// The range a `DistanceFade` mesh is drawn in at `view_distance`; a prop
/// mesh with a `Detail` draws only its side of the imposter handoff, and a
/// ground mesh only its level's distances.
fn fade_range(
    view_distance: u32,
    level: Option<&GroundLevel>,
    detail: Option<&Detail>,
) -> VisibilityRange {
    let range = visible_range(view_distance);
    if let Some(range) = detail.and_then(|detail| detail.range(range)) {
        return range;
    }
    if let Some(level) = level {
        // A chunk's centre is at most half a diagonal (~45 m) from its
        // nearest point, so past this it has no pixel left inside the fade.
        return level.range(range.y + CHUNK_SIZE * 0.75);
    }
    VisibilityRange {
        start_margin: 0.0..0.0,
        end_margin: range.x..range.y,
        use_aabb: true,
    }
}

/// Gives a `DistanceFade` mesh its range as it spawns. A system would do so
/// a frame late, and everything on a new chunk past the fade would flash up
/// at full strength for that frame.
fn fade_new_mesh(
    added: On<Add<DistanceFade>>,
    settings: Res<PlayerSettings>,
    levels: Query<&GroundLevel>,
    details: Query<&Detail>,
    mut commands: Commands,
) {
    let range = fade_range(
        settings.graphics.view_chunks(),
        levels.get(added.entity).ok(),
        details.get(added.entity).ok(),
    );
    commands.entity(added.entity).try_insert(range);
}

/// Gives a mesh its handoff range when its `Detail` comes after its
/// `DistanceFade`, as it does when spawning adds it in a second command:
/// left at the plain fade, models and imposters would both draw out to the
/// view distance.
fn fade_new_detail(
    added: On<Add<Detail>>,
    settings: Res<PlayerSettings>,
    faded: Query<Option<&GroundLevel>, With<DistanceFade>>,
    details: Query<&Detail>,
    mut commands: Commands,
) {
    let Ok(level) = faded.get(added.entity) else {
        return;
    };
    let range = fade_range(
        settings.graphics.view_chunks(),
        level,
        details.get(added.entity).ok(),
    );
    commands.entity(added.entity).try_insert(range);
}

/// Moves every fade, and the ground and river shaders' own, to a changed
/// view distance.
fn update_fades(
    settings: Res<PlayerSettings>,
    mut shown: Local<Option<u32>>,
    mut commands: Commands,
    ground: Option<Res<TerrainMaterial>>,
    mut grounds: ResMut<Assets<GroundMaterial>>,
    water: Option<Res<crate::environment::RiverWater>>,
    mut waters: ResMut<Assets<crate::environment::SeaMaterial>>,
    all: Query<(Entity, Option<&GroundLevel>, Option<&Detail>), With<DistanceFade>>,
) {
    // Other settings change far more often, while a slider is dragged.
    let view = settings.graphics.view_chunks();
    if shown.replace(view) == Some(view) {
        return;
    }
    let range = visible_range(view);
    if let Some(ground) = &ground {
        ground::set_fade(&mut grounds, &ground.levels, range);
    }
    if let Some(water) = &water {
        water.set_fade(&mut waters, range);
    }
    for (entity, level, detail) in &all {
        // A shorter view distance unloads chunks in this same frame, so some
        // may be gone by the time this is carried out.
        commands.entity(entity).try_insert(fade_range(
            settings.graphics.view_chunks(),
            level,
            detail,
        ));
    }
}

#[cfg(test)]
mod tests;
