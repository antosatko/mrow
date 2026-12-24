//! Places of interest built in the world: warehouses, gas stations, farms,
//! forecast stations, railway stations, and rest sites beside roads.
//! Where they stand comes from the terrain's site map
//! (`terrain/sites.rs`); this builds each one from primitive pieces and
//! building models (`places/layout.rs`) when the chunk under its centre loads, as a child
//! of that chunk, so it streams out with it.

mod clock;
mod fuse;
mod layout;
mod pieces;
mod pumps;

use avian3d::prelude::*;
use bevy::{
    gltf::{Gltf, GltfMesh},
    prelude::*,
};
use mrow_core::state::AppState;

use crate::{
    lamps::{BEACON, BEACON_COLOR, LAMP_COLOR, LAMPLIGHT, Lamp, LampGlass, lamp_light},
    mode::GameMode,
    terrain::{
        ChunkCoord, DistanceFade, PropModels, Site, SiteKind, SiteMap, SummitMap, Terrain,
        TerrainChunk,
    },
    visits::Visits,
    weather::Weather,
};
pub(crate) use clock::{ClockBroken, StationClock, key as clock_key};
use layout::{layout, rail_station, rest_site};
use pieces::{Building, Paint, Piece, Shape};

pub struct PlacesPlugin;

impl Plugin for PlacesPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<ClockBroken>()
            .add_systems(Startup, setup_place_assets)
            .add_systems(
                Update,
                (
                    spawn_places,
                    draw_buildings,
                    pumps::draw,
                    pumps::note_blown,
                    clock::draw,
                    clock::tell,
                    clock::smash,
                    fuse::tick,
                )
                    .chain()
                    .run_if(|state: Res<State<AppState>>| {
                        matches!(state.get(), AppState::Loading | AppState::InGame)
                    }),
            );
    }
}

/// Unit meshes for each `Shape` and a material for each `Paint`.
#[derive(Resource)]
struct PlaceAssets {
    block: Handle<Mesh>,
    roof: Handle<Mesh>,
    column: Handle<Mesh>,
    dome: Handle<Mesh>,
    paints: Vec<Handle<StandardMaterial>>,
    /// The buildings' models, in `Building::ALL` order.
    buildings: [PropModels; Building::ALL.len()],
    /// A fuel pump, once cut out of the gas station.
    pump: Option<pumps::PumpModel>,
}

/// A building whose model is yet to be drawn, once its file has loaded.
#[derive(Component, Debug)]
struct Undrawn(Building, u8);

impl PlaceAssets {
    fn building(&self, building: Building) -> &PropModels {
        &self.buildings[building as usize]
    }

    /// The unit mesh of a primitive shape.
    fn mesh(&self, shape: Shape) -> Option<Handle<Mesh>> {
        Some(match shape {
            Shape::Block => self.block.clone(),
            Shape::Roof => self.roof.clone(),
            Shape::Column => self.column.clone(),
            Shape::Dome => self.dome.clone(),
            Shape::Model(..) => return None,
        })
    }
}

fn setup_place_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    server: Res<AssetServer>,
) {
    let gable = Triangle2d::new(
        Vec2::new(-0.5, -0.5),
        Vec2::new(0.5, -0.5),
        Vec2::new(0.0, 0.5),
    );
    let paints = Paint::ALL
        .iter()
        .map(|paint| {
            let ([r, g, b], roughness) = paint.look();
            materials.add(StandardMaterial {
                base_color: Color::srgb(r, g, b),
                perceptual_roughness: roughness,
                emissive: LinearRgba::rgb(r, g, b) * paint.glow(),
                ..default()
            })
        })
        .collect();
    commands.insert_resource(PlaceAssets {
        block: meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
        roof: meshes.add(Extrusion::new(gable, 1.0)),
        column: meshes.add(Cylinder::new(0.5, 1.0)),
        dome: meshes.add(Sphere::new(0.5)),
        paints,
        buildings: Building::ALL
            .map(|building| PropModels::load(Some(building.model_name()), &server)),
        pump: None,
    });
}

/// Draws the buildings that stand, once their models have loaded.
fn draw_buildings(
    undrawn: Query<(Entity, &Undrawn)>,
    mut assets: ResMut<PlaceAssets>,
    gltfs: Res<Assets<Gltf>>,
    gltf_meshes: Res<Assets<GltfMesh>>,
    mut meshes: ResMut<Assets<Mesh>>,
    server: Res<AssetServer>,
    mut commands: Commands,
) {
    if undrawn.is_empty() {
        return;
    }
    for models in &mut assets.buildings {
        if !models.ready() {
            models.resolve(&gltfs, &gltf_meshes, &server);
        }
    }
    let assets = &mut *assets;
    let station = &mut assets.buildings[Building::GasStation as usize];
    if assets.pump.is_none() && station.ready() {
        let glass = Building::GasStation.lamps().map(|(_, glass)| glass);
        assets.pump = Some(pumps::cut_out(station, glass, &mut meshes));
    }
    for (entity, &Undrawn(building, variant)) in &undrawn {
        let models = assets.building(building);
        if !models.ready() {
            continue;
        }
        let look = models.variants.iter().cycle().nth(variant.into());
        let lamps = building.lamps();
        for (index, (mesh, material, at)) in look.into_iter().flatten().enumerate() {
            let mut part = commands.spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material.clone()),
                *at,
                DistanceFade,
                ChildOf(entity),
            ));
            if lamps.is_some_and(|(_, glass)| glass == index) {
                part.insert(LampGlass::WARM);
            }
        }
        for &at in lamps.iter().flat_map(|(places, _)| *places) {
            let lamp = Lamp {
                lumens: LAMPLIGHT * 5.0,
                always: false,
                reach: crate::lamps::REACH,
            };
            commands.spawn((
                lamp_light(lamp, LAMP_COLOR, 28.0),
                Transform::from_translation(at),
                ChildOf(entity),
            ));
        }
        commands.entity(entity).remove::<Undrawn>();
    }
}

/// Builds the place whose centre is on each newly loaded chunk.
fn spawn_places(
    chunks: Query<(Entity, &TerrainChunk), Added<TerrainChunk>>,
    terrain: Res<Terrain>,
    assets: Res<PlaceAssets>,
    visits: Res<Visits>,
    weather: Res<Weather>,
    mode: Res<GameMode>,
    mut commands: Commands,
) {
    for (entity, chunk) in &chunks {
        let coord = chunk.0;
        for rest in terrain.height.roads.rests(coord.0, &terrain.height).iter() {
            if ChunkCoord::containing(rest.middle).0 != coord.0 {
                continue;
            }
            let ground = |at: Vec2| {
                let at = rest.world(at.x, -at.y);
                terrain.height.height(at.x, at.y) - rest.middle.y
            };
            let root = Transform::from_translation(rest.middle - coord.center().extend(0.0).xzy())
                .with_rotation(Quat::from_rotation_y(rest.yaw()));
            build(
                &mut commands,
                &assets,
                entity,
                "Rest site".into(),
                root,
                rest_site(&ground),
            );
        }
        let rails = terrain.height.railways.on(coord.0, &terrain.height);
        for stop in rails.iter().flat_map(|cell| &cell.stops) {
            if ChunkCoord::containing(stop.middle).0 != coord.0 {
                continue;
            }
            let along = stop.town.perp();
            let root = Transform::from_translation(stop.middle - coord.center().extend(0.0).xzy())
                .with_rotation(Quat::from_rotation_y((-along.y).atan2(along.x)));
            let name = "Railway station".into();
            build(&mut commands, &assets, entity, name, root, rail_station());
            clock::hang(
                &mut commands,
                entity,
                root,
                *stop,
                (&visits, &weather, *mode),
            );
        }
        // A chunk is far smaller than a region, so it overlaps at most the
        // regions of its four corners.
        let low = coord.0.as_vec2() * crate::terrain::CHUNK_SIZE;
        let high = low + Vec2::splat(crate::terrain::CHUNK_SIZE - 0.01);
        let mut regions = [
            low,
            Vec2::new(low.x, high.y),
            Vec2::new(high.x, low.y),
            high,
        ]
        .map(SiteMap::region_of)
        .to_vec();
        regions.sort_by_key(|region| (region.x, region.y));
        regions.dedup();
        let mut cells = [
            low,
            high,
            Vec2::new(low.x, high.y),
            Vec2::new(high.x, low.y),
        ]
        .map(SummitMap::cell_of)
        .to_vec();
        cells.sort_by_key(|cell| (cell.x, cell.y));
        cells.dedup();
        let sites = regions
            .into_iter()
            .filter_map(|region| terrain.height.site_in_region(region))
            .chain(
                cells
                    .into_iter()
                    .filter_map(|cell| terrain.height.station_in_cell(cell)),
            );
        for site in sites {
            let center = Vec3::new(site.center.x, 0.0, site.center.y);
            if ChunkCoord::containing(center).0 == coord.0 {
                let place = spawn_place(&mut commands, &assets, entity, coord, &site);
                if site.kind == SiteKind::GasStation && !pumps::blown(&site, &visits, &weather) {
                    pumps::stand(&mut commands, entity, place);
                }
            }
        }
    }
}

fn spawn_place(
    commands: &mut Commands,
    assets: &PlaceAssets,
    chunk: Entity,
    coord: ChunkCoord,
    site: &Site,
) -> Transform {
    let local = site.center - coord.center();
    let root = Transform::from_xyz(local.x, site.ground, local.y)
        .with_rotation(Quat::from_rotation_y(site.yaw));
    let name = format!("{:?}", site.kind);
    build(commands, assets, chunk, name, root, layout(site));
    root
}

/// Builds `pieces` in the frame `place`, as a child of `chunk`.
fn build(
    commands: &mut Commands,
    assets: &PlaceAssets,
    chunk: Entity,
    name: String,
    place: Transform,
    pieces: Vec<Piece>,
) {
    let root = commands
        .spawn((
            Name::new(name),
            place,
            Visibility::default(),
            RigidBody::Static,
            ChildOf(chunk),
        ))
        .id();
    for piece in pieces {
        let placed = Transform::from_translation(piece.center).with_rotation(piece.rotation);
        if let Shape::Model(building, variant) = piece.shape {
            if assets.building(building).found() {
                commands.spawn((
                    Undrawn(building, variant),
                    placed,
                    Visibility::default(),
                    ChildOf(root),
                ));
            }
            continue;
        }
        let hidden = piece
            .stands_for
            .is_some_and(|building| assets.building(building).found());
        let look = assets.mesh(piece.shape).filter(|_| !hidden).map(|mesh| {
            (
                Mesh3d(mesh),
                MeshMaterial3d(assets.paints[piece.paint.index()].clone()),
                DistanceFade,
            )
        });
        if piece.paint == Paint::Beacon {
            let above = piece.center + Vec3::Y * piece.size.y;
            commands.spawn((
                lamp_light(BEACON, BEACON_COLOR, 18.0),
                Transform::from_translation(above),
                ChildOf(root),
            ));
        }
        if !piece.solid {
            if let Some(look) = look {
                commands.spawn((look, placed.with_scale(piece.size), ChildOf(root)));
            }
            continue;
        }
        // Colliders are sized, not scaled, so a solid piece's collider sits
        // on an unscaled parent of its mesh.
        let collider = match piece.shape {
            Shape::Column => Collider::cylinder(piece.size.x / 2.0, piece.size.y),
            _ => Collider::cuboid(piece.size.x, piece.size.y, piece.size.z),
        };
        let body = commands
            .spawn((placed, Visibility::default(), collider, ChildOf(root)))
            .id();
        if let Some(look) = look {
            commands.spawn((look, Transform::from_scale(piece.size), ChildOf(body)));
        }
    }
}
