//! Mipmaps for the textures of ships and other baked models, which come
//! without them.

use std::collections::HashMap;

use bevy::{
    image::{ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
};

use crate::textures::add_mips;

/// Each texture is given its mipmaps on the task pool, as they are large.
#[derive(Resource, Default)]
pub(crate) struct Smoothing(HashMap<AssetId<Image>, Texture>);

pub(crate) struct Texture {
    /// The materials that show it.
    users: Vec<AssetId<StandardMaterial>>,
    task: Option<Task<Image>>,
    done: bool,
}

impl Smoothing {
    pub(super) fn clear(&mut self) {
        self.0.clear();
    }

    /// Has the textures of `material`, whose id this is, smoothed.
    pub(crate) fn want(&mut self, id: AssetId<StandardMaterial>, material: &StandardMaterial) {
        let textures = [
            &material.base_color_texture,
            &material.normal_map_texture,
            &material.metallic_roughness_texture,
            &material.occlusion_texture,
        ];
        for texture in textures.into_iter().flatten() {
            let texture = self.0.entry(texture.id()).or_insert_with(|| Texture {
                users: Vec::new(),
                task: None,
                done: false,
            });
            if !texture.users.contains(&id) {
                texture.users.push(id);
            }
        }
    }
}

pub(super) fn smooth_textures(
    mut smoothing: ResMut<Smoothing>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut busy = 0;
    let mut shown = false;
    for (id, texture) in &mut smoothing.0 {
        if texture.done {
            continue;
        }
        if let Some(task) = &mut texture.task {
            busy += 1;
            // One upload a frame.
            if !shown && let Some(image) = block_on(poll_once(task)) {
                shown = true;
                texture.done = true;
                texture.task = None;
                if images.insert(*id, image).is_ok() {
                    for user in &texture.users {
                        // Marks it changed, so that it takes the new image.
                        let _ = materials.get_mut(*user).as_deref_mut();
                    }
                }
            }
        } else if busy < 2
            && let Some(image) = images.get(*id)
        {
            busy += 1;
            if image.texture_descriptor.mip_level_count > 1 {
                texture.done = true;
                continue;
            }
            let mut image = image.clone();
            texture.task = Some(AsyncComputeTaskPool::get().spawn(async move {
                add_mips(&mut image, 1);
                let mut sampler = match &image.sampler {
                    ImageSampler::Descriptor(sampler) => sampler.clone(),
                    ImageSampler::Default => ImageSamplerDescriptor::linear(),
                };
                sampler.min_filter = ImageFilterMode::Linear;
                sampler.mag_filter = ImageFilterMode::Linear;
                sampler.mipmap_filter = ImageFilterMode::Linear;
                sampler.anisotropy_clamp = 16;
                image.sampler = ImageSampler::Descriptor(sampler);
                image
            }));
        }
    }
}
