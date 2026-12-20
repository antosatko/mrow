//! Grass on the land, through bevy_grass: every chunk keeps grass maps, and
//! the chunks near the car get a field from them, rooted on the chunk's
//! surface, as dense as the ground there is grassy (none on
//! rock, sand, snow, or bare soil). Blades share one colour everywhere: a
//! field takes only one tint, which would step at chunk borders, so the
//! biome shows in the ground between blades instead. Wheat and low greens
//! stand on farmland's fields, as further fields on the same chunks. The car's wheels press
//! it flat (`car`), so its tracks show where it went.

use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use bevy_grass::prelude::*;

use mrow_core::state::AppState;

use crate::{graphics::GraphicsSettings, settings::PlayerSettings};

use super::{CHUNK_SIZE, ChunkCoord, TerrainChunk, TerrainFocus, mesh::ChunkData};

/// How far from the camera grass is drawn as designed, in metres. bevy_grass
/// thins it and lowers its detail toward the edge, so the far part is cheap.
const GRASS_RADIUS: f32 = 250.0;
/// Share of the grass's distance crops are drawn out to: every kind of plant
/// in every field counts towards the 256 fields bevy_grass draws.
const CROPS_SHARE: f32 = 0.82;
/// Squared chunk distance a field is kept past where it is added, which
/// keeps a car on a chunk border from adding and removing the same row.
const KEEP: f32 = 2.0;

/// Grass map texels per chunk side: half a metre each.
const TEXELS: usize = 128;

/// The styles every chunk shares: the grass, and the crops in the order
/// `ChunkData::crop_density` gives them.
#[derive(Resource)]
pub(super) struct GrassLook {
    grass: Handle<GrassStyle>,
    crops: [Handle<GrassStyle>; 2],
}

/// A chunk's grass, built with the chunk on a task thread.
pub(super) struct ChunkGrass {
    heights: Image,
    grass: Option<Image>,
    crops: [Option<Image>; 2],
}

pub(super) fn plugin(app: &mut App) {
    app.add_plugins(GrassPlugins)
        .insert_resource(grass_settings(&GraphicsSettings::default()))
        .add_systems(Startup, setup_grass_look)
        .add_systems(
            Update,
            stream_grass.run_if(|state: Res<State<AppState>>| {
                matches!(state.get(), AppState::Loading | AppState::InGame)
            }),
        );
}

fn grass_settings(graphics: &GraphicsSettings) -> GrassSettings {
    let radius = graphics.grass_distance;
    let density = graphics.grass_density / 100.0;
    // Room for the blades of a dense meadow out to the radius.
    let room = 2_000_000.0 * (radius / GRASS_RADIUS).max(0.5) * density.max(0.5);
    GrassSettings {
        radius,
        density_scale: density,
        shadows: if graphics.grass_shadows {
            GrassShadows::Near
        } else {
            GrassShadows::Off
        },
        instance_capacity: (room as u32).min(GrassSettings::MAX_INSTANCE_CAPACITY),
        // Detail falls off at the same distances whatever the radius (these
        // are shares of it), so a longer reach adds only thin far blades.
        mid_range_start: (18.0 / radius).min(0.3),
        lod1_start: (36.0 / radius).min(0.5),
        lod2_start: (90.0 / radius).min(0.8),
        fade_density: 0.1,
        // Far blades widen less than the preset's 2.5x as they thin
        // out, so flower heads among them stay small in the distance;
        // the grass-coloured ground fills what the thinner blades leave.
        max_widening: 1.6,
        ..GrassSettings::HIGH
    }
}

/// Follows the graphics settings.
pub(crate) fn set_grass(settings: Res<PlayerSettings>, mut grass: ResMut<GrassSettings>) {
    if settings.is_changed() {
        grass.set_if_neq(grass_settings(&settings.graphics));
    }
}

fn setup_grass_look(mut commands: Commands, mut styles: ResMut<Assets<GrassStyle>>) {
    let meadow = GrassStyle::MEADOW;
    // A full meadow: dense and knee-high, so the blades form a mass rather
    // than stubble, with colours whose average is the biome's grass colour,
    // which the ground under them shares (`TerrainHeight::ground`). Light
    // root shading, as a dark root over lighter ground reads as stubble.
    let style = GrassStyle {
        blade: GrassBlade {
            height: Vec2::new(0.4, 0.8),
            width: 0.025,
            root_color: Color::srgb(0.17, 0.26, 0.09),
            tip_color: Color::srgb(0.50, 0.66, 0.26),
            root_occlusion: 0.3,
            ..meadow.blade
        },
        density: 150.0,
        variation: GrassVariation {
            patch_amount: 0.2,
            dry_tips: 0.12,
            ..meadow.variation
        },
        ..meadow.clone()
    }
    // Wild flowers standing just above the grass, a few in a hundred
    // blades, each kind in clumps, in muted colours that do not pull the
    // eye from the road. The ground shader adds more along verges and over
    // meadows, and past the grass's edge.
    .with_species(vec![
        flower(Color::srgb(0.86, 0.85, 0.78), 0.012),
        flower(Color::srgb(0.86, 0.73, 0.30), 0.01),
        flower(Color::srgb(0.48, 0.47, 0.72), 0.006),
        flower(Color::srgb(0.72, 0.26, 0.20), 0.005),
    ]);
    // Ripe wheat, about as high as the car's bonnet and windows.
    let wheat = GrassStyle {
        blade: GrassBlade {
            height: Vec2::new(0.95, 1.3),
            width: 0.024,
            root_color: Color::srgb(0.47, 0.41, 0.23),
            tip_color: Color::srgb(0.82, 0.73, 0.46),
            translucency: 0.3,
            root_occlusion: 0.35,
            head_length: 0.14,
            head_width: 0.032,
            head_color: Color::srgb(0.84, 0.73, 0.45),
            ..GrassStyle::WHEAT.blade
        },
        density: 80.0,
        ..GrassStyle::WHEAT
    };
    // Broad, low leaves, such as young beet or maize.
    let greens = GrassStyle {
        blade: GrassBlade {
            height: Vec2::new(0.38, 0.68),
            width: 0.085,
            lean: 0.45,
            droop: 0.5,
            root_color: Color::srgb(0.13, 0.25, 0.07),
            tip_color: Color::srgb(0.34, 0.53, 0.17),
            root_occlusion: 0.45,
            ..meadow.blade
        },
        density: 38.0,
        variation: GrassVariation {
            patch_amount: 0.15,
            dry_tips: 0.0,
            dead_share: 0.0,
            bare_share: 0.0,
            ..meadow.variation
        },
        ..meadow
    };
    commands.insert_resource(GrassLook {
        grass: styles.add(style),
        crops: [wheat, greens].map(|crop| styles.add(crop)),
    });
}

/// A wild flower among the grass: `share` of the blades, with heads of
/// `color`.
fn flower(color: Color, share: f32) -> GrassSpecies {
    GrassSpecies {
        share,
        clustering: 0.75,
        blade: GrassBlade {
            height: Vec2::new(0.6, 0.95),
            head_length: 0.07,
            head_width: 0.055,
            head_color: color,
            ..GrassBlade::WHITE_FLOWERS
        },
    }
}

/// The grass maps for a chunk, or `None` where nothing grows.
pub(super) fn chunk_grass(data: &ChunkData) -> Option<ChunkGrass> {
    let grown = |density: Vec<f32>| {
        density
            .iter()
            .any(|&d| d >= 0.01)
            .then(|| density_map(&density))
    };
    let grass = grown(data.grass_density(TEXELS));
    let crops = data.crop_density(TEXELS).map(grown);
    if grass.is_none() && crops.iter().all(Option::is_none) {
        return None;
    }
    let heights = data.grass_heights(TEXELS);
    Some(ChunkGrass {
        heights: map(
            heights.iter().flat_map(|h| h.to_le_bytes()).collect(),
            TextureFormat::R32Float,
        ),
        grass,
        crops,
    })
}

/// A density map from values 0 to 1.
fn density_map(density: &[f32]) -> Image {
    map(
        density
            .iter()
            .flat_map(|d| [(d.clamp(0.0, 1.0) * 255.0).round() as u8, u8::MAX])
            .collect(),
        TextureFormat::Rg8Unorm,
    )
}

/// A grass map image as bevy_grass reads them: first row at the field's -Z
/// edge, kept on the CPU.
fn map(data: Vec<u8>, format: TextureFormat) -> Image {
    Image::new(
        Extent3d {
            width: TEXELS as u32,
            height: TEXELS as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        format,
        RenderAssetUsages::MAIN_WORLD,
    )
}

/// A chunk's grass maps, ready for fields when the car comes near.
#[derive(Component)]
pub(super) struct GrassMaps {
    heights: Handle<Image>,
    grass: Option<Layer>,
    crops: [Option<Layer>; 2],
}

/// One kind of plant on a chunk: where it grows, and its field while the
/// car is near.
struct Layer {
    density: Handle<Image>,
    field: Option<Entity>,
}

/// Keeps a chunk's grass maps on the chunk.
pub(super) fn store_grass(
    commands: &mut Commands,
    images: &mut Assets<Image>,
    chunk: Entity,
    grass: ChunkGrass,
) {
    let mut layer = |density: Image| Layer {
        density: images.add(density),
        field: None,
    };
    let layers = (
        grass.grass.map(&mut layer),
        grass.crops.map(|crop| crop.map(&mut layer)),
    );
    commands.entity(chunk).insert(GrassMaps {
        heights: images.add(grass.heights),
        grass: layers.0,
        crops: layers.1,
    });
}

/// Gives the chunks near the focus their fields and takes them from those
/// that fell behind.
fn stream_grass(
    mut commands: Commands,
    focus: Res<TerrainFocus>,
    look: Res<GrassLook>,
    settings: Res<PlayerSettings>,
    mut chunks: Query<(Entity, &TerrainChunk, &mut GrassMaps)>,
) {
    let center = ChunkCoord::containing(focus.0).0;
    // Every chunk the grass reaches into with the car anywhere on its own,
    // save the corners, where it has thinned out.
    let reach = settings.graphics.grass_reach() / CHUNK_SIZE - 0.44;
    // Below zero nothing is near, not even the car's own chunk.
    let (grass_near, crops_near) = if reach > 0.0 {
        (reach * reach, (reach * CROPS_SHARE).powi(2))
    } else {
        (-KEEP - 1.0, -KEEP - 1.0)
    };
    for (chunk, coord, mut maps) in &mut chunks {
        let distance = (coord.0.0 - center).length_squared() as f32;
        // Most chunks stay as they are: look first, so only those that
        // change are marked changed.
        let changes = |layer: &Layer, near: f32| match layer.field {
            None => distance <= near,
            Some(_) => distance > near + KEEP,
        };
        let crops_change =
            (maps.crops.iter()).any(|crop| crop.as_ref().is_some_and(|c| changes(c, crops_near)));
        if !crops_change
            && !maps
                .grass
                .as_ref()
                .is_some_and(|grass| changes(grass, grass_near))
        {
            continue;
        }
        let GrassMaps {
            heights,
            grass,
            crops,
        } = &mut *maps;
        let grass = grass
            .iter_mut()
            .map(|layer| (layer, &look.grass, grass_near));
        let crops = crops
            .iter_mut()
            .zip(&look.crops)
            .filter_map(|(layer, style)| Some((layer.as_mut()?, style, crops_near)));
        for (layer, style, near) in grass.chain(crops) {
            if layer.field.is_none() && distance <= near {
                let density = layer.density.clone();
                layer.field = Some(spawn_field(&mut commands, chunk, heights, style, density));
            } else if distance > near + KEEP
                && let Some(field) = layer.field.take()
            {
                commands.entity(field).try_despawn();
            }
        }
    }
}

/// A field over `chunk` in `style`, rooted on the chunk's surface.
fn spawn_field(
    commands: &mut Commands,
    chunk: Entity,
    heights: &Handle<Image>,
    style: &Handle<GrassStyle>,
    density: Handle<Image>,
) -> Entity {
    commands
        .spawn((
            Name::new("Grass"),
            GrassField {
                size: Vec2::splat(CHUNK_SIZE),
                style: style.clone(),
                // Heights are metres already, over a field at the chunk's
                // y = 0.
                ground: GrassGround::Heightmap {
                    image: heights.clone(),
                    height_scale: 1.0,
                },
                density_map: Some(density),
                ..default()
            },
            Transform::default(),
            ChildOf(chunk),
        ))
        .id()
}
