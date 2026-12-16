//! Places of interest built in the world: towns, gas stations, farms,
//! and forecast stations.
//! Where they stand comes from the terrain's site map
//! (`terrain/sites.rs`); this builds each one from primitive pieces
//! (`places/layout.rs`) when the chunk under its centre loads, as a child
//! of that chunk, so it streams out with it.

mod layout;

use std::f32::consts::{FRAC_PI_4, SQRT_2};

use avian3d::prelude::*;
use bevy::prelude::*;
use mrow_core::state::AppState;

use crate::terrain::{ChunkCoord, DistanceFade, Site, SiteMap, SummitMap, Terrain, TerrainChunk};
use layout::{Paint, Shape, layout};

/// A solid piece of a place (a wall, a pump, a silo). Zen mode's car drives
/// through these: neither its body nor its wheels touch them.
#[derive(Component, Debug)]
pub(crate) struct Structure;

pub struct PlacesPlugin;

impl Plugin for PlacesPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup_place_assets).add_systems(
            Update,
            spawn_places.run_if(|state: Res<State<AppState>>| {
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
    spire: Handle<Mesh>,
    dome: Handle<Mesh>,
    paints: Vec<Handle<StandardMaterial>>,
}

impl PlaceAssets {
    fn mesh(&self, shape: Shape) -> Handle<Mesh> {
        match shape {
            Shape::Block => self.block.clone(),
            Shape::Roof => self.roof.clone(),
            Shape::Column => self.column.clone(),
            Shape::Spire => self.spire.clone(),
            Shape::Dome => self.dome.clone(),
        }
    }
}

fn setup_place_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let gable = Triangle2d::new(
        Vec2::new(-0.5, -0.5),
        Vec2::new(0.5, -0.5),
        Vec2::new(0.0, 0.5),
    );
    // A four-segment cone has its corners at the radius; turn and widen it
    // so its base is a unit square aligned with the axes.
    let spire = Cone {
        radius: 0.5,
        height: 1.0,
    }
    .mesh()
    .resolution(4)
    .build()
    .rotated_by(Quat::from_rotation_y(FRAC_PI_4))
    .scaled_by(Vec3::new(SQRT_2, 1.0, SQRT_2));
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
        spire: meshes.add(spire),
        dome: meshes.add(Sphere::new(0.5)),
        paints,
    });
}

/// Builds the place whose centre is on each newly loaded chunk.
fn spawn_places(
    chunks: Query<(Entity, &TerrainChunk), Added<TerrainChunk>>,
    terrain: Res<Terrain>,
    assets: Res<PlaceAssets>,
    mut commands: Commands,
) {
    for (entity, chunk) in &chunks {
        let coord = chunk.0;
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
                spawn_place(&mut commands, &assets, entity, coord, &site);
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
) {
    let local = site.center - coord.center();
    let root = commands
        .spawn((
            Name::new(format!("{:?}", site.kind)),
            Transform::from_xyz(local.x, site.ground, local.y)
                .with_rotation(Quat::from_rotation_y(site.yaw)),
            Visibility::default(),
            RigidBody::Static,
            ChildOf(chunk),
        ))
        .id();
    for piece in layout(site) {
        let mesh = (
            Mesh3d(assets.mesh(piece.shape)),
            MeshMaterial3d(assets.paints[piece.paint.index()].clone()),
            DistanceFade,
        );
        let placed = Transform::from_translation(piece.center)
            .with_rotation(Quat::from_rotation_y(piece.yaw));
        if !piece.solid {
            commands.spawn((mesh, placed.with_scale(piece.size), ChildOf(root)));
            continue;
        }
        // Colliders are sized, not scaled, so a solid piece's collider sits
        // on an unscaled parent of its mesh.
        let collider = match piece.shape {
            Shape::Column => Collider::cylinder(piece.size.x / 2.0, piece.size.y),
            _ => Collider::cuboid(piece.size.x, piece.size.y, piece.size.z),
        };
        let body = commands
            .spawn((
                placed,
                Visibility::default(),
                collider,
                Structure,
                ChildOf(root),
            ))
            .id();
        commands.spawn((mesh, Transform::from_scale(piece.size), ChildOf(body)));
    }
}
