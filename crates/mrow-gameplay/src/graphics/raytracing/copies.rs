//! Copies of meshes and materials in the form rays can hit: Solari takes
//! four vertex attributes and `StandardMaterial` only, and knows neither
//! vertex colours nor cut-out leaves.

use bevy::{
    asset::RenderAssetUsages,
    image::ImageSampler,
    mesh::{Indices, PrimitiveTopology, VertexAttributeValues},
    platform::collections::HashMap,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

/// Side of the palette, a texture with every colour at 5, 6 and 5 bits.
const PALETTE: u32 = 256;
/// The share of a cut-out leaf's triangles that is leaf. Rays hit whole
/// triangles, so each is shrunk to that share instead.
const LEAFINESS: f32 = 0.45;
/// Size of a tree crown's copy. The leaves drawn lie around it, as they would
/// otherwise all be in each other's shade and black: real ones let light
/// through.
const CROWN: f32 = 0.75;
/// How far vertex colours may lie from their average for it to stand for
/// them all.
const ALIKE: f32 = 0.06;

/// What a ray copy's mesh leaves to its material.
#[derive(Clone, Copy, Debug)]
pub(super) enum Tint {
    /// Multiplies the material's own colour.
    Whole(Vec3),
    /// The mesh's texture coordinates pick its colours from the palette.
    Palette,
}

#[derive(Resource)]
pub(super) struct Copies {
    palette: Handle<Image>,
    meshes: HashMap<AssetId<Mesh>, Option<(Handle<Mesh>, Tint)>>,
    paints: HashMap<(AssetId<StandardMaterial>, [u8; 4]), Handle<StandardMaterial>>,
}

impl FromWorld for Copies {
    fn from_world(world: &mut World) -> Self {
        let mut images = world.resource_mut::<Assets<Image>>();
        Self {
            palette: images.add(palette()),
            meshes: HashMap::default(),
            paints: HashMap::default(),
        }
    }
}

impl Copies {
    /// Lets go of the copies of meshes that are no more.
    pub fn forget_gone(&mut self, meshes: &Assets<Mesh>) {
        self.meshes.retain(|source, _| meshes.contains(*source));
    }

    /// The copy of the mesh `source`, drawn with `material`; `None` if rays
    /// cannot hit it.
    pub fn mesh(
        &mut self,
        source: AssetId<Mesh>,
        material: &StandardMaterial,
        meshes: &mut Assets<Mesh>,
    ) -> Option<(Handle<Mesh>, Tint)> {
        if let Some(known) = self.meshes.get(&source) {
            return known.clone();
        }
        let textured = material.base_color_texture.is_some();
        let cut = matches!(material.alpha_mode, AlphaMode::Mask(_)) && textured;
        let copy = meshes
            .get(source)
            .and_then(|mesh| copy(mesh, textured, cut))
            .map(|(mesh, tint)| (meshes.add(mesh), tint));
        self.meshes.insert(source, copy.clone());
        copy
    }

    /// The copy of the material `source` for a mesh with this `tint`.
    pub fn paint(
        &mut self,
        source: AssetId<StandardMaterial>,
        tint: Tint,
        materials: &mut Assets<StandardMaterial>,
    ) -> Option<Handle<StandardMaterial>> {
        let key = match tint {
            Tint::Whole(tint) => {
                let [r, g, b] = (tint * 32.0).to_array().map(|part| part as u8);
                [r, g, b, 0]
            }
            Tint::Palette => [0, 0, 0, 1],
        };
        if let Some(known) = self.paints.get(&(source, key)) {
            return Some(known.clone());
        }
        let original = materials.get(source)?;
        let color = original.base_color.to_linear();
        let (texture, tint) = match tint {
            Tint::Whole(tint) => (original.base_color_texture.clone(), tint),
            Tint::Palette => (Some(self.palette.clone()), Vec3::ONE),
        };
        let paint = StandardMaterial {
            base_color: Color::linear_rgb(
                color.red * tint.x,
                color.green * tint.y,
                color.blue * tint.z,
            ),
            base_color_texture: texture,
            perceptual_roughness: original.perceptual_roughness,
            metallic: original.metallic,
            reflectance: original.reflectance,
            ..default()
        };
        let paint = materials.add(paint);
        self.paints.insert((source, key), paint.clone());
        Some(paint)
    }

    /// The material of ground and town copies: colours from the palette.
    pub fn plain(&self, materials: &mut Assets<StandardMaterial>) -> Handle<StandardMaterial> {
        materials.add(StandardMaterial {
            base_color_texture: Some(self.palette.clone()),
            perceptual_roughness: 0.9,
            ..default()
        })
    }
}

/// Every 5, 6 and 5 bit colour, as `on_palette` finds them.
fn palette() -> Image {
    let mut texels = Vec::with_capacity((PALETTE * PALETTE * 4) as usize);
    for index in 0..PALETTE * PALETTE {
        let spread = |bits: u32, shift: u32| {
            let most = (1 << bits) - 1;
            (((index >> shift) & most) * 255 / most) as u8
        };
        texels.extend([spread(5, 11), spread(6, 5), spread(5, 0), 255]);
    }
    let mut image = Image::new(
        Extent3d {
            width: PALETTE,
            height: PALETTE,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        texels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::nearest();
    image
}

/// Where the palette has `color`, in linear light.
fn on_palette(color: Vec3) -> [f32; 2] {
    let color = Srgba::from(LinearRgba::rgb(color.x, color.y, color.z));
    let bits = |part: f32, most: f32| (part.clamp(0.0, 1.0) * most).round() as u32;
    let index = bits(color.red, 31.0) << 11 | bits(color.green, 63.0) << 5 | bits(color.blue, 31.0);
    let texel = |at: u32| (at as f32 + 0.5) / PALETTE as f32;
    [texel(index % PALETTE), texel(index / PALETTE)]
}

/// A mesh of separate triangles, each of one colour in linear light.
pub(crate) fn flat_mesh(
    positions: &[[f32; 3]],
    normals: &[[f32; 3]],
    indices: &[u32],
    color: impl Fn([usize; 3]) -> Vec3,
) -> Mesh {
    let mut out = Triangles::default();
    for corners in indices.chunks_exact(3) {
        let corners = [corners[0], corners[1], corners[2]].map(|at| at as usize);
        let uv = on_palette(color(corners));
        for at in corners {
            out.push(positions[at], normals[at], uv);
        }
    }
    out.into_mesh()
}

#[derive(Default)]
struct Triangles {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
}

impl Triangles {
    fn push(&mut self, position: [f32; 3], normal: [f32; 3], uv: [f32; 2]) {
        self.positions.push(position);
        self.normals.push(normal);
        self.uvs.push(uv);
    }

    fn into_mesh(self) -> Mesh {
        let count = self.positions.len();
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs)
        // Asked for, but only used with normal maps.
        .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, vec![[1.0, 0.0, 0.0, 1.0]; count])
        .with_inserted_indices(Indices::U32((0..count as u32).collect()))
    }
}

/// `mesh` for rays. Its colours, if they vary, move into the palette, unless
/// it needs its texture coordinates for a texture.
fn copy(mesh: &Mesh, textured: bool, cut: bool) -> Option<(Mesh, Tint)> {
    if mesh.primitive_topology() != PrimitiveTopology::TriangleList {
        return None;
    }
    // Errors say the mesh went to the graphics card and left no copy here.
    let floats = |attribute| mesh.try_attribute(attribute).ok()?.as_float3();
    let positions = floats(Mesh::ATTRIBUTE_POSITION)?;
    let normals = floats(Mesh::ATTRIBUTE_NORMAL)?;
    let uvs = match mesh.try_attribute(Mesh::ATTRIBUTE_UV_0) {
        Ok(VertexAttributeValues::Float32x2(uvs)) => Some(uvs),
        _ => None,
    };
    let colors: Option<Vec<Vec3>> = match mesh.try_attribute(Mesh::ATTRIBUTE_COLOR) {
        Ok(VertexAttributeValues::Float32x4(colors)) => {
            Some(colors.iter().map(|c| Vec3::new(c[0], c[1], c[2])).collect())
        }
        _ => None,
    };
    let indices: Vec<u32> = match mesh.try_indices() {
        Ok(indices) => indices.iter().map(|at| at as u32).collect(),
        Err(_) => (0..positions.len() as u32).collect(),
    };
    let average = colors.as_ref().map_or(Vec3::ONE, |colors| {
        colors.iter().sum::<Vec3>() / colors.len().max(1) as f32
    });
    let varied = colors
        .iter()
        .flatten()
        .any(|color| (*color - average).abs().max_element() > ALIKE);
    if let Some(colors) = colors.filter(|_| varied && !textured) {
        let color = |[a, b, c]: [usize; 3]| (colors[a] + colors[b] + colors[c]) / 3.0;
        return Some((
            flat_mesh(positions, normals, &indices, color),
            Tint::Palette,
        ));
    }
    if !cut {
        let count = positions.len();
        let whole = Triangles {
            positions: positions.to_vec(),
            normals: normals.to_vec(),
            uvs: uvs.map_or_else(|| vec![[0.0; 2]; count], Clone::clone),
        };
        let mesh = whole
            .into_mesh()
            .with_inserted_indices(Indices::U32(indices));
        return Some((mesh, Tint::Whole(average)));
    }
    let mut out = Triangles::default();
    let shrink = LEAFINESS.sqrt();
    let crown = crown(positions, normals);
    let size = CROWN;
    for corners in indices.chunks_exact(3) {
        let corners = [corners[0], corners[1], corners[2]].map(|at| at as usize);
        let places = corners.map(|at| {
            let place = Vec3::from(positions[at]);
            crown.map_or(place, |centre| centre.lerp(place, size))
        });
        let spots = corners.map(|at| uvs.map_or(Vec2::ZERO, |uvs| Vec2::from(uvs[at])));
        let middle = (places[0] + places[1] + places[2]) / 3.0;
        let spot = (spots[0] + spots[1] + spots[2]) / 3.0;
        for corner in 0..3 {
            out.push(
                middle.lerp(places[corner], shrink).to_array(),
                normals[corners[corner]],
                spot.lerp(spots[corner], shrink).to_array(),
            );
        }
    }
    Some((out.into_mesh(), Tint::Whole(average)))
}

/// The centre of the leaves of a tree or bush, whose normals all point away
/// from it (`terrain/leaf_normals.rs`); `None` for other cut-outs.
fn crown(positions: &[[f32; 3]], normals: &[[f32; 3]]) -> Option<Vec3> {
    let places = || positions.iter().map(|&at| Vec3::from(at));
    let low = places().reduce(Vec3::min)?;
    let high = places().reduce(Vec3::max)?;
    let centre = low.midpoint(high);
    let outward: f32 = places()
        .zip(normals)
        .map(|(place, &normal)| (place - centre).normalize_or_zero().dot(normal.into()))
        .sum();
    (outward / positions.len() as f32 > 0.7).then_some(centre)
}
