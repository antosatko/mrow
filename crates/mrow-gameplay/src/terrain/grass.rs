//! Grass on the land, through bevy_grass: every chunk keeps grass maps, and
//! the chunks near the car get a field from them, rooted on the chunk's
//! surface, as dense as the ground there is grassy (none on
//! rock, sand, snow, or bare soil). Blades share one colour everywhere: a
//! field takes only one tint, which would step at chunk borders, so the
//! biome shows in the ground between blades instead. Wheat and low greens
//! stand on farmland's fields, mown lawns in towns, and tall grass on shores, as further fields on
//! the same chunks. The car's wheels press
//! it flat (`car`), so its tracks show where it went.

use bevy::{
    asset::RenderAssetUsages,
    platform::collections::HashMap,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use bevy_grass::prelude::*;

use mrow_core::state::AppState;

use crate::{graphics::GraphicsSettings, settings::PlayerSettings};

use super::{CHUNK_SIZE, TerrainChunk, TerrainFocus, mesh::ChunkData};

/// How far from the camera grass is drawn as designed, in metres. bevy_grass
/// thins it and lowers its detail toward the edge, so the far part is cheap.
const GRASS_RADIUS: f32 = 250.0;
/// Share of the grass's distance crops are drawn out to.
const CROPS_SHARE: f32 = 0.82;
/// Metres past the grass's distance a field is kept once added, so a car
/// on the edge of its reach does not add and remove the same chunk.
const KEEP: f32 = 24.0;
/// Entries in bevy_grass's field table: a field takes one, and one more for
/// each species of its style. It draws no field past them, so fields are
/// handed out nearest first until they are used up.
const MAX_ENTRIES: usize = 256;
/// Entries a new field leaves free, so that small changes in what is near do
/// not add and remove the last field over and over.
const SPARE: usize = 16;
/// How far from the car grass has its flowers, in metres. They take four
/// entries a field, and further away the ground's own specks stand in.
const FLOWERS: f32 = 100.0;

/// Grass map texels per chunk side: half a metre each.
const TEXELS: usize = 128;

/// Kinds of plant a chunk may have: the grass, two crops, lawns, shore grass.
const LAYERS: usize = 5;

/// The styles every chunk shares: the grass, and the crops, lawns and shore grass in the order
/// `ChunkData::crop_density` gives them.
#[derive(Resource)]
pub(super) struct GrassLook {
    grass: Handle<GrassStyle>,
    /// The grass without its flowers.
    plain: Handle<GrassStyle>,
    crops: [Handle<GrassStyle>; 4],
    /// Table entries a field of grass with flowers takes; others take one.
    flowering: usize,
}

impl GrassLook {
    /// The style of layer `slot`: 0 the grass, then the crops, lawns and shore grass.
    fn style(&self, slot: usize, flowers: bool) -> &Handle<GrassStyle> {
        match slot {
            0 if flowers => &self.grass,
            0 => &self.plain,
            _ => &self.crops[slot - 1],
        }
    }

    /// Table entries a field takes.
    fn entries(&self, flowers: bool) -> usize {
        if flowers { self.flowering } else { 1 }
    }
}

/// A chunk's grass, built with the chunk on a task thread.
pub(super) struct ChunkGrass {
    heights: Image,
    grass: Option<Image>,
    crops: [Option<Image>; 4],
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
        // Past this limit whole patches go missing, others each frame. A
        // slice takes 16 bytes, so there is no reason to set it lower.
        max_chunk_slices: GrassSettings::MAX_CHUNK_SLICES,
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
            root_color: Color::srgb(0.16, 0.26, 0.05),
            tip_color: Color::srgb(0.40, 0.56, 0.13),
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
        ..meadow.clone()
    };
    // A lawn mown short: many fine blades of one even green.
    let lawn = GrassStyle {
        blade: GrassBlade {
            height: Vec2::new(0.07, 0.12),
            width: 0.016,
            root_color: Color::srgb(0.21, 0.33, 0.11),
            tip_color: Color::srgb(0.42, 0.60, 0.22),
            root_occlusion: 0.2,
            ..meadow.blade
        },
        density: 260.0,
        variation: GrassVariation {
            patch_amount: 0.1,
            dry_tips: 0.0,
            dead_share: 0.0,
            bare_share: 0.0,
            ..meadow.variation
        },
        ..meadow.clone()
    };
    // Sedge and canary grass on shores: head-high, coarse, bending over, in
    // clumps with gaps between them.
    let sedge = GrassStyle {
        blade: GrassBlade {
            height: Vec2::new(0.8, 1.65),
            width: 0.036,
            lean: 0.35,
            droop: 0.45,
            root_color: Color::srgb(0.15, 0.23, 0.08),
            tip_color: Color::srgb(0.52, 0.60, 0.27),
            root_occlusion: 0.45,
            ..meadow.blade
        },
        density: 130.0,
        variation: GrassVariation {
            patch_amount: 0.45,
            dry_tips: 0.3,
            bare_share: 0.05,
            ..meadow.variation
        },
        ..meadow
    };
    let flowering = 1 + style.species.len();
    let plain = GrassStyle {
        species: default(),
        ..style.clone()
    };
    commands.insert_resource(GrassLook {
        grass: styles.add(style),
        plain: styles.add(plain),
        crops: [wheat, greens, lawn, sedge].map(|crop| styles.add(crop)),
        flowering,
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
    crops: [Option<Layer>; 4],
}

/// One kind of plant on a chunk: where it grows, and its field while the
/// car is near.
struct Layer {
    density: Handle<Image>,
    field: Option<Entity>,
    /// The field is grass with its flowers.
    flowers: bool,
}

impl GrassMaps {
    /// Layer `slot`: 0 the grass, then the crops, lawns and shore grass.
    fn layer(&self, slot: usize) -> Option<&Layer> {
        match slot {
            0 => self.grass.as_ref(),
            _ => self.crops[slot - 1].as_ref(),
        }
    }

    fn layer_mut(&mut self, slot: usize) -> Option<&mut Layer> {
        match slot {
            0 => self.grass.as_mut(),
            _ => self.crops[slot - 1].as_mut(),
        }
    }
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
        flowers: false,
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

/// Gives fields to the layers nearest the car, as far as the grass reaches
/// and the field table holds, and takes them from the rest. Whatever a layer
/// has it keeps for `KEEP` metres longer, so that no two keep swapping.
fn stream_grass(
    mut commands: Commands,
    focus: Res<TerrainFocus>,
    look: Res<GrassLook>,
    settings: Res<PlayerSettings>,
    mut chunks: Query<(Entity, &TerrainChunk, &mut GrassMaps)>,
) {
    let focus = focus.0.xz();
    let reach = settings.graphics.grass_reach();
    // Every layer that may draw, by the gap from the car to its chunk: one
    // with a field until past the reach and `KEEP`, a new one within it.
    let mut wanted = Vec::new();
    if reach > 0.0 {
        for (chunk, coord, maps) in &chunks {
            let gap = ((focus - coord.0.center()).abs() - CHUNK_SIZE / 2.0)
                .max(Vec2::ZERO)
                .length();
            for slot in 0..LAYERS {
                let Some(layer) = maps.layer(slot) else {
                    continue;
                };
                let near = if slot == 0 {
                    reach
                } else {
                    reach * CROPS_SHARE
                };
                let limit = if layer.field.is_some() {
                    near + KEEP
                } else {
                    near
                };
                if gap > limit {
                    continue;
                }
                let kept = |has: bool| if has { gap - KEEP } else { gap };
                let has = layer.field.is_some();
                let flowers = slot == 0 && kept(layer.flowers) <= FLOWERS;
                wanted.push((kept(has), chunk, slot, has, flowers));
            }
        }
    }
    wanted.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut left = MAX_ENTRIES;
    let mut shown = HashMap::new();
    for (_, chunk, slot, has, flowers) in wanted {
        let entries = look.entries(flowers);
        if left < entries + if has { 0 } else { SPARE } {
            continue;
        }
        left -= entries;
        shown.insert((chunk, slot), flowers);
    }

    for (chunk, _, mut maps) in &mut chunks {
        for slot in 0..LAYERS {
            let show = shown.get(&(chunk, slot)).copied();
            // Look first, so only chunks that change are marked changed.
            if maps
                .layer(slot)
                .is_none_or(|layer| layer.field.map(|_| layer.flowers) == show)
            {
                continue;
            }
            let field = show.map(|flowers| {
                let density = maps.layer(slot).expect("checked above").density.clone();
                spawn_field(
                    &mut commands,
                    chunk,
                    &maps.heights,
                    look.style(slot, flowers),
                    density,
                )
            });
            let layer = maps.layer_mut(slot).expect("checked above");
            layer.flowers = show.unwrap_or_default();
            if let Some(old) = std::mem::replace(&mut layer.field, field) {
                commands.entity(old).try_despawn();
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
            },
            Transform::default(),
            ChildOf(chunk),
        ))
        .id()
}
