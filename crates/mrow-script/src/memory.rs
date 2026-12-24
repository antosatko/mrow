//! What the game's memory holds: `mrow.memory` sums images and meshes kept
//! in main memory by file, and what is allocated on the graphics card by name.

use bevy::{
    asset::UntypedAssetId,
    platform::collections::HashMap,
    prelude::*,
    render::{render_resource::TextureFormat, renderer::RenderDevice},
};
use serde_json::{Value, json};

use crate::api::Answer;

/// Groups listed for each kind, the largest first, unless `limit` says.
const LISTED: usize = 20;

/// How many things a group has and their bytes.
#[derive(Default, Clone, Copy)]
struct Sum {
    count: usize,
    main: u64,
    gpu: u64,
}

/// Sums by name.
#[derive(Default)]
struct Groups(HashMap<String, Sum>);

impl Groups {
    fn add(&mut self, name: String, main: u64, gpu: u64) {
        let sum = self.0.entry(name).or_default();
        sum.count += 1;
        sum.main += main;
        sum.gpu += gpu;
    }

    fn json(self, limit: usize) -> Value {
        let mut all = Sum::default();
        for sum in self.0.values() {
            all.count += sum.count;
            all.main += sum.main;
            all.gpu += sum.gpu;
        }
        let mut groups: Vec<_> = self.0.into_iter().collect();
        groups.sort_by_key(|(_, sum)| std::cmp::Reverse(sum.main + sum.gpu));
        let largest: Vec<Value> = groups
            .into_iter()
            .take(limit)
            .map(|(name, sum)| {
                json!({"name": name, "count": sum.count, "main_mb": mb(sum.main), "gpu_mb": mb(sum.gpu)})
            })
            .collect();
        json!({"count": all.count, "main_mb": mb(all.main), "gpu_mb": mb(all.gpu), "largest": largest})
    }
}

fn mb(bytes: u64) -> f64 {
    (bytes as f64 / 1024.0 / 1024.0 * 10.0).round() / 10.0
}

pub fn memory(world: &mut World, params: &Value) -> Answer {
    let limit = params
        .get("limit")
        .and_then(Value::as_u64)
        .map_or(LISTED, |limit| limit as usize);
    let server = world.resource::<AssetServer>();
    let file = |id: UntypedAssetId| {
        server
            .get_path(id)
            .map_or("made in code".to_owned(), |path| {
                path.path().display().to_string()
            })
    };
    let (mut images, mut formats) = (Groups::default(), Groups::default());
    for (id, image) in world.resource::<Assets<Image>>().iter() {
        let main = image.data.as_ref().map_or(0, |data| data.capacity() as u64);
        let texture = &image.texture_descriptor;
        let gpu = texture_bytes(
            texture.format,
            texture.size.width,
            texture.size.height,
            texture.size.depth_or_array_layers,
            texture.mip_level_count,
        );
        images.add(file(id.untyped()), main, gpu);
        formats.add(
            format!(
                "{:?} {}x{}",
                texture.format, texture.size.width, texture.size.height
            ),
            main,
            gpu,
        );
    }
    // Those only on the graphics card have nothing left to count here.
    let mut meshes = Groups::default();
    for (id, mesh) in world.resource::<Assets<Mesh>>().iter() {
        let vertices: usize = mesh.try_attributes().map_or(0, |attributes| {
            attributes.map(|(_, values)| values.get_bytes().len()).sum()
        });
        let indices = mesh
            .try_indices()
            .map_or(0, |indices| indices.iter().count() * index_bytes(indices));
        meshes.add(file(id.untyped()), (vertices + indices) as u64, 0);
    }
    let card = world
        .resource::<RenderDevice>()
        .wgpu_device()
        .generate_allocator_report();
    let card = card.map(|report| {
        let mut names = Groups::default();
        for allocation in &report.allocations {
            names.add(allocation.name.clone(), 0, allocation.size);
        }
        let mut answer = names.json(limit);
        answer["reserved_mb"] = json!(mb(report.total_reserved_bytes));
        answer
    });
    Ok(json!({
        "images": images.json(limit),
        "formats": formats.json(limit),
        "meshes": meshes.json(limit),
        "card": card,
    }))
}

fn index_bytes(indices: &bevy::mesh::Indices) -> usize {
    match indices {
        bevy::mesh::Indices::U16(_) => 2,
        bevy::mesh::Indices::U32(_) => 4,
    }
}

/// The bytes of a texture with its mipmaps, without the card's padding.
fn texture_bytes(format: TextureFormat, width: u32, height: u32, layers: u32, levels: u32) -> u64 {
    let (block_width, block_height) = format.block_dimensions();
    let block = u64::from(format.block_copy_size(None).unwrap_or(4));
    (0..levels)
        .map(|level| {
            let wide = (width >> level).max(1).div_ceil(block_width);
            let high = (height >> level).max(1).div_ceil(block_height);
            u64::from(wide) * u64::from(high) * u64::from(layers) * block
        })
        .sum()
}
