//! Packs textures as they load, so that they take little memory: models'
//! and tiled ones are compressed on the task pool, get mipmaps if they need
//! them, and are kept on the graphics card alone. A material shows once its
//! textures are packed.

use std::collections::VecDeque;

use bevy::{
    asset::RenderAssetUsages,
    image::{
        CompressedImageFormatSupport, CompressedImageFormats, ImageFilterMode, ImageSampler,
        ImageSamplerDescriptor,
    },
    platform::collections::HashSet,
    prelude::*,
    render::render_resource::{TextureDataOrder, TextureDimension, TextureFormat},
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
};
use mrow_core::state::AppState;
use mrow_texture::{Codec, compress};

use super::{cutout::leaf_chain, mip_chain};

/// Bytes handed to the graphics card in a frame of play, so that a ship
/// coming into view does not hold the picture up. At least one texture is.
const UPLOAD: usize = 4 << 20;

/// What a texture is given.
#[derive(Clone, Copy)]
pub(crate) struct Packed {
    /// None leaves its texels as they are.
    pub codec: Option<Codec>,
    /// Mipmaps, and the filtering that goes with them.
    pub smooth: bool,
    /// The alpha that leaves are cut out at: their mipmaps keep the share of
    /// the picture they cover.
    pub cutoff: Option<f32>,
}

/// Textures being packed, and those done but not yet on the card.
#[derive(Resource, Default)]
pub(crate) struct Packing {
    tasks: Vec<(AssetId<Image>, Task<Image>)>,
    done: VecDeque<(AssetId<Image>, Image)>,
}

impl Packing {
    pub(crate) fn idle(&self) -> bool {
        self.tasks.is_empty() && self.done.is_empty()
    }

    /// Takes the texels out of `image`, whose id this is, and puts them back
    /// packed some frames later. Until then it is kept from the card.
    pub(crate) fn start(&mut self, id: AssetId<Image>, image: &mut Image, packed: Packed) {
        let mut taken = Image {
            data: image.data.take(),
            ..image.clone()
        };
        image.asset_usage = RenderAssetUsages::MAIN_WORLD;
        let task = AsyncComputeTaskPool::get().spawn(async move {
            pack(&mut taken, packed);
            taken.asset_usage = RenderAssetUsages::RENDER_WORLD;
            taken
        });
        self.tasks.push((id, task));
    }
}

/// Whether a model's texture is packed and on its way to the graphics card.
/// One just loaded still has the loader's usage, which names both worlds.
pub(crate) fn on_card(texture: &Image) -> bool {
    texture.asset_usage == RenderAssetUsages::RENDER_WORLD
}

/// Models whose textures cover large faces seen from afar: without mipmaps
/// they shimmer. So do plants, small as their leaves and twigs are.
fn smooth(path: &str) -> bool {
    path.starts_with("ships/")
        || path.starts_with("props/tree")
        || path.starts_with("props/bush")
        || path == "props/lighthouse.glb"
        || path == "props/harpoon.glb"
}

/// Has the textures of every model that has just loaded packed. Runs between
/// the events of the frame it loaded in and their way to the render world.
pub(super) fn take_model_textures(
    mut events: MessageReader<AssetEvent<Image>>,
    server: Res<AssetServer>,
    support: Option<Res<CompressedImageFormatSupport>>,
    materials: Res<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut packing: ResMut<Packing>,
) {
    let mut normal_maps: Option<HashSet<AssetId<Image>>> = None;
    for event in events.read() {
        let (AssetEvent::Added { id } | AssetEvent::Modified { id }) = event else {
            continue;
        };
        let Some(path) = server.get_path(*id) else {
            continue;
        };
        if path.path().extension().is_none_or(|kind| kind != "glb") {
            continue;
        }
        // Those already packed have left the main world.
        let Some(image) = images
            .get_mut_untracked(*id)
            .filter(|image| image.data.is_some() && image.asset_usage == default())
        else {
            continue;
        };
        let normal_maps = normal_maps.get_or_insert_with(|| {
            materials
                .iter()
                .filter_map(|(_, material)| material.normal_map_texture.as_ref())
                .map(Handle::id)
                .collect()
        });
        let codec = if normal_maps.contains(id) {
            Codec::Bc5
        } else {
            Codec::Bc7
        };
        let packed = Packed {
            codec: compresses(support.as_deref()).then_some(codec),
            smooth: path.path().to_str().is_some_and(smooth),
            cutoff: materials.iter().find_map(|(_, material)| {
                let AlphaMode::Mask(cutoff) = material.alpha_mode else {
                    return None;
                };
                let leaves = material.base_color_texture.as_ref()?;
                (leaves.id() == *id).then_some(cutoff)
            }),
        };
        packing.start(*id, image, packed);
    }
}

/// Whether the graphics card reads the formats of `mrow_texture`.
pub(super) fn compresses(support: Option<&CompressedImageFormatSupport>) -> bool {
    support.is_some_and(|support| support.0.contains(CompressedImageFormats::BC))
}

/// Puts finished textures back, which sends them to the card.
pub(super) fn put_back(
    mut packing: ResMut<Packing>,
    mut images: ResMut<Assets<Image>>,
    state: Res<State<AppState>>,
) {
    if packing.idle() {
        return;
    }
    let Packing { tasks, done } = &mut *packing;
    tasks.retain_mut(|(id, task)| match block_on(poll_once(task)) {
        Some(image) => {
            done.push_back((*id, image));
            false
        }
        None => true,
    });
    let mut sent = 0;
    while (sent < UPLOAD || *state.get() != AppState::InGame)
        && let Some((id, packed)) = done.pop_front()
    {
        // It may have been let go of meanwhile.
        if let Some(mut image) = images.get_mut(id) {
            sent += packed.data.as_ref().map_or(0, Vec::len);
            *image = packed;
        }
    }
}

fn pack(image: &mut Image, packed: Packed) {
    let texture = &image.texture_descriptor;
    let (format, size) = (texture.format, texture.size);
    let plain = matches!(
        format,
        TextureFormat::Rgba8Unorm | TextureFormat::Rgba8UnormSrgb
    ) && texture.dimension == TextureDimension::D2
        && size.depth_or_array_layers == 1
        && texture.mip_level_count == 1;
    if !plain {
        return;
    }
    let Some(mut texels) = image.data.take() else {
        return;
    };
    let mut levels = 1;
    if packed.smooth {
        (texels, levels) = match packed.cutoff {
            Some(cutoff) => leaf_chain(&texels, size.width, size.height, cutoff),
            None => mip_chain(&texels, size.width, size.height, 1, format.is_srgb()),
        };
        let mut sampler = match &image.sampler {
            ImageSampler::Descriptor(sampler) => sampler.clone(),
            ImageSampler::Default => ImageSamplerDescriptor::linear(),
        };
        sampler.min_filter = ImageFilterMode::Linear;
        sampler.mag_filter = ImageFilterMode::Linear;
        sampler.mipmap_filter = ImageFilterMode::Linear;
        sampler.anisotropy_clamp = 16;
        image.sampler = ImageSampler::Descriptor(sampler);
        image.texture_descriptor.mip_level_count = levels;
        image.data_order = TextureDataOrder::LayerMajor;
    }
    // Compressed textures consist of whole blocks.
    let whole = size.width.is_multiple_of(4) && size.height.is_multiple_of(4);
    if let Some(codec) = packed.codec.filter(|_| whole) {
        let mut blocks = Vec::with_capacity(texels.len() / 4 + 64);
        let mut rest = texels.as_slice();
        for level in 0..levels {
            let wide = (size.width >> level).max(1) as usize;
            let high = (size.height >> level).max(1) as usize;
            let (level, smaller) = rest.split_at(wide * high * 4);
            blocks.extend(compress(codec, level, wide, high));
            rest = smaller;
        }
        texels = blocks;
        image.texture_descriptor.format = match codec {
            Codec::Bc5 => TextureFormat::Bc5RgUnorm,
            Codec::Bc7 if format.is_srgb() => TextureFormat::Bc7RgbaUnormSrgb,
            Codec::Bc7 => TextureFormat::Bc7RgbaUnorm,
        };
    }
    image.data = Some(texels);
}
