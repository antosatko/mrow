//! The ground material: the ground kinds (grass, dirt, rock, sand, snow,
//! asphalt, field soil, mud, and the paving of towns) blended per pixel from the weights each mesh vertex
//! carries, sharpened by each texture's height map, with world-space texturing (triplanar for dirt
//! and rock, so cliffs do not stretch). The textures are optional: without
//! them each kind is a flat colour, through the same shader.

use bevy::{
    asset::{RenderAssetUsages, embedded_asset},
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::{AsBindGroup, Extent3d, ShaderType, TextureDimension, TextureFormat},
    shader::ShaderRef,
};

use crate::{
    assets::asset_exists,
    textures::{add_mips, load_tiled},
};

const SHADER: &str = "embedded://mrow_gameplay/terrain/ground.wesl";
const PREPASS_SHADER: &str = "embedded://mrow_gameplay/terrain/ground_prepass.wesl";
const ALBEDO_PATH: &str = "textures/ground_albedo.webp";
const NORMAL_PATH: &str = "textures/ground_normal.webp";
/// Ground kinds, in texture-layer order.
const LAYERS: u32 = 10;
/// Average colour of each kind's texture (sRGB): the colours used when the
/// textures are missing, and what biome tints are measured against.
pub(super) const LAYER_COLORS: [[f32; 3]; LAYERS as usize] = [
    [0.611, 0.590, 0.366],
    [0.351, 0.265, 0.220],
    [0.320, 0.311, 0.284],
    [0.708, 0.622, 0.442],
    [0.783, 0.788, 0.789],
    [0.471, 0.471, 0.471],
    [0.343, 0.248, 0.156],
    [0.290, 0.288, 0.270],
    [0.548, 0.542, 0.509],
    [0.627, 0.609, 0.556],
];
/// Metres of ground one texture tile covers: flat kinds, then cliff kinds.
/// Twice life size, to read from a moving car. `spires/rock.wesl` repeats it.
const TILE: Vec2 = Vec2::new(7.0, 12.0);

pub type GroundMaterial = ExtendedMaterial<StandardMaterial, GroundExtension>;

#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub struct GroundExtension {
    #[uniform(100)]
    ground: GroundUniform,
    #[texture(101, dimension = "2d_array")]
    #[sampler(102)]
    albedo: Handle<Image>,
    #[texture(103, dimension = "2d_array")]
    #[sampler(104)]
    normal: Handle<Image>,
}

#[derive(Clone, Copy, ShaderType)]
struct GroundUniform {
    /// Metres per tile for flat and cliff kinds, then the distances where
    /// the ground starts to fade into the sky and where it is gone.
    tile: Vec4,
    /// How wet the ground is, 0 to 1, in `x`.
    wet: Vec4,
    /// Where this level of detail fades in and out (`lod::band`).
    lod: Vec4,
}

/// Fades the ground out between `range.x` and `range.y` metres from the
/// camera (`super::visible_range`).
pub(super) fn set_fade(
    materials: &mut Assets<GroundMaterial>,
    levels: &[Handle<GroundMaterial>],
    range: Vec2,
) {
    for level in levels {
        if let Some(mut material) = materials.get_mut(level) {
            material.extension.ground.tile = TILE.extend(range.x).extend(range.y);
        }
    }
}

impl MaterialExtension for GroundExtension {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn prepass_fragment_shader() -> ShaderRef {
        PREPASS_SHADER.into()
    }

    fn deferred_fragment_shader() -> ShaderRef {
        SHADER.into()
    }
}

/// The ground material, one per level of detail (alike but for where each
/// draws), and the textures still waiting to be turned into mipmapped arrays.
#[derive(Resource)]
pub struct TerrainMaterial {
    pub(super) levels: Vec<Handle<GroundMaterial>>,
    pending: Vec<Handle<Image>>,
}

impl TerrainMaterial {
    /// Whether the ground textures are loaded and turned into arrays.
    pub fn textures_ready(&self) -> bool {
        self.pending.is_empty()
    }

    /// The colour and normal arrays of the ground kinds.
    pub(crate) fn textures(
        &self,
        materials: &Assets<GroundMaterial>,
    ) -> Option<[Handle<Image>; 2]> {
        let ground = &materials.get(self.levels.first()?)?.extension;
        Some([ground.albedo.clone(), ground.normal.clone()])
    }

    /// Darkens and polishes the ground by how wet it is, from 0 to 1.
    pub(crate) fn set_wet(&self, materials: &mut Assets<GroundMaterial>, wet: f32) {
        for level in &self.levels {
            if let Some(mut material) = materials.get_mut(level) {
                material.extension.ground.wet.x = wet;
            }
        }
    }
}

pub(super) fn plugin(app: &mut App) {
    embedded_asset!(app, "ground.wesl");
    embedded_asset!(app, "ground_prepass.wesl");
    app.add_plugins(MaterialPlugin::<GroundMaterial>::default())
        .add_systems(Startup, setup_ground_material)
        .add_systems(
            Update,
            prepare_ground_textures
                .run_if(|terrain: Res<TerrainMaterial>| !terrain.textures_ready()),
        );
}

fn setup_ground_material(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<GroundMaterial>>,
) {
    let textured = asset_exists(ALBEDO_PATH) && asset_exists(NORMAL_PATH);
    let (albedo, normal) = if textured {
        (
            load_tiled(&assets, ALBEDO_PATH, true),
            load_tiled(&assets, NORMAL_PATH, false),
        )
    } else {
        let albedo = LAYER_COLORS.map(|[r, g, b]| {
            let srgb = |c: f32| (c * 255.0).round() as u8;
            [srgb(r), srgb(g), srgb(b), 128]
        });
        // Flat normal, rough.
        let normal = [[128, 128, 240, 255]; LAYERS as usize];
        (
            images.add(flat_layers(albedo, TextureFormat::Rgba8UnormSrgb)),
            images.add(flat_layers(normal, TextureFormat::Rgba8Unorm)),
        )
    };
    let material = GroundMaterial {
        base: StandardMaterial {
            perceptual_roughness: 0.9,
            // Soil and rock reflect little: about 1% at normal incidence.
            reflectance: 0.25,
            ..default()
        },
        extension: GroundExtension {
            ground: GroundUniform {
                tile: TILE.extend(0.0).extend(0.0),
                wet: Vec4::ZERO,
                lod: Vec4::ZERO,
            },
            albedo: albedo.clone(),
            normal: normal.clone(),
        },
    };
    let levels = (0..super::lod::LEVELS)
        .map(|level| {
            let mut material = material.clone();
            material.extension.ground.lod = super::lod::band(level);
            materials.add(material)
        })
        .collect();
    commands.insert_resource(TerrainMaterial {
        levels,
        pending: if textured {
            vec![albedo, normal]
        } else {
            Vec::new()
        },
    });
}

/// A 1 x 1 texel array with one colour per layer.
fn flat_layers(texels: [[u8; 4]; LAYERS as usize], format: TextureFormat) -> Image {
    Image::new(
        Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: LAYERS,
        },
        TextureDimension::D2,
        texels.concat(),
        format,
        RenderAssetUsages::RENDER_WORLD,
    )
}

/// Turns each loaded layer strip into an array texture with mipmaps. Image
/// files carry no mipmaps, and tiled ground without them shimmers.
fn prepare_ground_textures(
    mut terrain: ResMut<TerrainMaterial>,
    mut images: ResMut<Assets<Image>>,
) {
    terrain.pending.retain(|handle| {
        let Some(mut image) = images.get_mut(handle) else {
            return true;
        };
        if let Err(error) = image.reinterpret_stacked_2d_as_array(LAYERS) {
            error!("Ground texture is not {LAYERS} stacked layers: {error:?}");
            return false;
        }
        add_mips(&mut image, LAYERS);
        false
    });
}
