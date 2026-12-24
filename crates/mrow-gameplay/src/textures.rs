//! Repeating textures from image files, which carry no mipmaps: loads them
//! and makes the mipmaps, without which tiled surfaces shimmer.

use bevy::{
    image::{
        ImageAddressMode, ImageFilterMode, ImageLoaderSettings, ImageSampler,
        ImageSamplerDescriptor,
    },
    prelude::*,
    render::render_resource::TextureDataOrder,
};

use crate::assets::asset_exists;

/// Depth of the deepest hollows of a relief, in metres.
const RELIEF: f32 = 0.08;

pub(crate) struct TexturesPlugin;

impl Plugin for TexturesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Unfinished>().add_systems(
            Update,
            finish_textures.run_if(|unfinished: Res<Unfinished>| !unfinished.0.is_empty()),
        );
    }
}

/// Textures loading that get their mipmaps as soon as they are in, before
/// they are first drawn.
#[derive(Resource, Default)]
pub(crate) struct Unfinished(Vec<Handle<Image>>);

impl Unfinished {
    /// Loads a repeating texture.
    pub(crate) fn load(
        &mut self,
        assets: &AssetServer,
        path: &'static str,
        srgb: bool,
    ) -> Handle<Image> {
        let image = load_tiled(assets, path, srgb);
        if !self.0.contains(&image) {
            self.0.push(image.clone());
        }
        image
    }

    /// A surface with the colour, normal and roughness textures at `paths`,
    /// or just `plain` where the files are missing.
    pub(crate) fn surface(
        &mut self,
        assets: &AssetServer,
        paths: [&'static str; 3],
        plain: Color,
    ) -> StandardMaterial {
        if !paths.into_iter().all(asset_exists) {
            return StandardMaterial {
                base_color: plain,
                perceptual_roughness: 0.95,
                ..default()
            };
        }
        let [color, normal, surface] = paths;
        StandardMaterial {
            base_color_texture: Some(self.load(assets, color, true)),
            normal_map_texture: Some(self.load(assets, normal, false)),
            metallic_roughness_texture: Some(self.load(assets, surface, false)),
            perceptual_roughness: 1.0,
            reflectance: 0.3,
            ..default()
        }
    }

    /// `surface` with its hollows sunk in by the texture at `depth`, white
    /// being the deepest, on tiles of `tile` metres. The mesh needs tangents.
    pub(crate) fn relief(
        &mut self,
        assets: &AssetServer,
        paths: [&'static str; 3],
        depth: &'static str,
        tile: f32,
        plain: Color,
    ) -> StandardMaterial {
        let surface = self.surface(assets, paths, plain);
        if surface.normal_map_texture.is_none() || !asset_exists(depth) {
            return surface;
        }
        StandardMaterial {
            depth_map: Some(self.load(assets, depth, false)),
            parallax_depth_scale: RELIEF / tile,
            max_parallax_layer_count: 12.0,
            ..surface
        }
    }
}

fn finish_textures(
    mut unfinished: ResMut<Unfinished>,
    assets: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
) {
    unfinished.0.retain(|handle| {
        if let Some(mut image) = images.get_mut(handle) {
            add_mips(&mut image, 1);
            return false;
        }
        !assets.load_state(handle).is_failed()
    });
}

/// Loads a texture that repeats. Its mipmaps are still to be made.
pub(crate) fn load_tiled(assets: &AssetServer, path: &'static str, srgb: bool) -> Handle<Image> {
    assets
        .load_builder()
        .with_settings(move |settings: &mut ImageLoaderSettings| {
            settings.is_srgb = srgb;
            settings.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                address_mode_u: ImageAddressMode::Repeat,
                address_mode_v: ImageAddressMode::Repeat,
                mag_filter: ImageFilterMode::Linear,
                min_filter: ImageFilterMode::Linear,
                mipmap_filter: ImageFilterMode::Linear,
                anisotropy_clamp: 16,
                ..default()
            });
        })
        .load(path)
}

/// Gives an RGBA8 image of `layers` layers its mipmaps.
pub(crate) fn add_mips(image: &mut Image, layers: u32) {
    let srgb = image.texture_descriptor.format.is_srgb();
    if let Some(data) = image.data.take() {
        let size = image.texture_descriptor.size;
        let (mipped, levels) = mip_chain(&data, size.width, size.height, layers, srgb);
        image.data = Some(mipped);
        image.texture_descriptor.mip_level_count = levels;
        image.data_order = TextureDataOrder::LayerMajor;
    }
}

/// Every layer's full mip chain, layer by layer, made by averaging 2 x 2
/// texels (in linear light for sRGB colour). Returns the data and the
/// number of levels.
fn mip_chain(data: &[u8], width: u32, height: u32, layers: u32, srgb: bool) -> (Vec<u8>, u32) {
    let levels = 32 - width.max(height).leading_zeros();
    let to_linear: Vec<f32> = (0..=255)
        .map(|value| {
            let c = value as f32 / 255.0;
            if srgb {
                if c <= 0.04045 {
                    c / 12.92
                } else {
                    ((c + 0.055) / 1.055).powf(2.4)
                }
            } else {
                c
            }
        })
        .collect();
    let to_byte = |c: f32| {
        let c = if srgb {
            if c <= 0.003_130_8 {
                c * 12.92
            } else {
                1.055 * c.powf(1.0 / 2.4) - 0.055
            }
        } else {
            c
        };
        (c.clamp(0.0, 1.0) * 255.0).round() as u8
    };
    let layer_bytes = (width * height * 4) as usize;
    let mut out = Vec::with_capacity(data.len() * 4 / 3 + 64);
    for layer in data.chunks_exact(layer_bytes).take(layers as usize) {
        let mut level = layer.to_vec();
        let (mut w, mut h) = (width, height);
        out.extend_from_slice(&level);
        for _ in 1..levels {
            let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
            let mut next = vec![0; (nw * nh * 4) as usize];
            for y in 0..nh {
                for x in 0..nw {
                    for c in 0..4 {
                        let texel = |tx: u32, ty: u32| {
                            let value =
                                level[((ty.min(h - 1) * w + tx.min(w - 1)) * 4 + c) as usize];
                            // Alpha is never sRGB-encoded.
                            if c == 3 {
                                value as f32 / 255.0
                            } else {
                                to_linear[value as usize]
                            }
                        };
                        let sum = texel(2 * x, 2 * y)
                            + texel(2 * x + 1, 2 * y)
                            + texel(2 * x, 2 * y + 1)
                            + texel(2 * x + 1, 2 * y + 1);
                        let average = sum * 0.25;
                        next[((y * nw + x) * 4 + c) as usize] = if c == 3 {
                            (average * 255.0).round() as u8
                        } else {
                            to_byte(average)
                        };
                    }
                }
            }
            out.extend_from_slice(&next);
            level = next;
            (w, h) = (nw, nh);
        }
    }
    (out, levels)
}
