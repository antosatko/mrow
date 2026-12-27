//! Icons drawn from SVG files while the game runs, at the very size they are
//! shown, so that they are sharp on every screen and at every UI scale.

use bevy::{
    asset::{AssetLoader, LoadContext, RenderAssetUsages, io::Reader},
    platform::collections::HashMap,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use resvg::{tiny_skia, usvg};

/// An SVG file.
#[derive(Asset, TypePath)]
pub struct Drawing(usvg::Tree);

#[derive(Default, TypePath)]
pub(crate) struct DrawingLoader;

impl AssetLoader for DrawingLoader {
    type Asset = Drawing;
    type Settings = ();
    type Error = BevyError;

    async fn load(
        &self,
        reader: &mut dyn Reader,
        _settings: &(),
        _context: &mut LoadContext<'_>,
    ) -> Result<Drawing, BevyError> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        let tree = usvg::Tree::from_data(
            &bytes,
            &usvg::Options::default(),
            &usvg::Resolvers::default(),
        )?;
        Ok(Drawing(tree))
    }

    fn extensions(&self) -> &[&str] {
        &["svg"]
    }
}

/// Shows a part of a drawing in its `ImageNode`, whose colour tints it.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
#[require(ImageNode)]
pub struct DrawnIcon {
    /// Path of the SVG file.
    pub sheet: &'static str,
    /// The part, in the file's own units.
    pub rect: Rect,
}

/// Keeps the files loaded that icons were asked from.
#[derive(Resource, Default)]
pub struct Drawings(HashMap<&'static str, Handle<Drawing>>);

/// A file, the part of it, and the pixels it covers.
type Key = (&'static str, [u32; 4], UVec2);

/// What an icon's `ImageNode` shows now.
#[derive(Component, Clone, Copy, PartialEq)]
pub(crate) struct Shown(Key);

/// Pictures kept, past which those no longer shown are dropped: every size
/// of the window has its own.
const KEPT: usize = 400;

/// Gives each icon in sight its picture, after layout has set its size.
pub(crate) fn draw_icons(
    mut commands: Commands,
    assets: Res<AssetServer>,
    drawings: Res<Assets<Drawing>>,
    mut files: ResMut<Drawings>,
    mut images: ResMut<Assets<Image>>,
    mut drawn: Local<HashMap<Key, Handle<Image>>>,
    mut icons: Query<(
        Entity,
        &DrawnIcon,
        &ComputedNode,
        &mut ImageNode,
        Option<&Shown>,
    )>,
) {
    for (entity, icon, node, mut image, shown) in &mut icons {
        let size = node.size.round().as_uvec2();
        if size.min_element() == 0 || icon.sheet.is_empty() {
            continue;
        }
        let Rect { min, max } = icon.rect;
        let part = [min.x, min.y, max.x, max.y].map(f32::to_bits);
        let key = (icon.sheet, part, size);
        if shown == Some(&Shown(key)) {
            continue;
        }
        let picture = if let Some(picture) = drawn.get(&key) {
            picture.clone()
        } else {
            let file = files
                .0
                .entry(icon.sheet)
                .or_insert_with(|| assets.load(icon.sheet));
            let picture = drawings
                .get(&*file)
                .and_then(|drawing| draw(&drawing.0, icon.rect, size));
            let Some(picture) = picture else {
                continue;
            };
            if drawn.len() >= KEPT {
                // The nodes that show one hold it themselves.
                drawn.clear();
            }
            let picture = images.add(picture);
            drawn.insert(key, picture.clone());
            picture
        };
        image.image = picture;
        image.image_mode = NodeImageMode::Stretch;
        commands.entity(entity).insert(Shown(key));
    }
}

fn draw(tree: &usvg::Tree, part: Rect, size: UVec2) -> Option<Image> {
    let mut canvas = tiny_skia::Pixmap::new(size.x, size.y)?;
    let scale = size.as_vec2() / part.size();
    let place =
        tiny_skia::Transform::from_translate(-part.min.x, -part.min.y).post_scale(scale.x, scale.y);
    resvg::render(tree, place, &mut canvas.as_mut());
    let pixels = canvas
        .pixels()
        .iter()
        .flat_map(|pixel| {
            let straight = pixel.demultiply();
            [
                straight.red(),
                straight.green(),
                straight.blue(),
                straight.alpha(),
            ]
        })
        .collect();
    Some(Image::new(
        Extent3d {
            width: size.x,
            height: size.y,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    ))
}

/// Starts loading `sheets`, so that the first icons need not wait.
pub fn load_drawings(
    sheets: &'static [&'static str],
) -> impl Fn(Res<AssetServer>, ResMut<Drawings>) {
    move |assets, mut files| {
        for sheet in sheets {
            files.0.insert(sheet, assets.load(*sheet));
        }
    }
}
