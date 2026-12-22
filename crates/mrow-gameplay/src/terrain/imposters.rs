//! Imposters: far trees, bushes and rocks drawn as one camera-facing quad that
//! samples a sprite sheet of the model seen from `VIEWS` sides, instead of
//! the full mesh. The sheets are baked once at startup from whatever looks
//! the props have (`bake.rs`); a prop's mesh dithers over into its imposter
//! at the kind's handoff distance.

mod bake;
mod sheet;

use bevy::{
    asset::{RenderAssetUsages, embedded_asset},
    camera::visibility::VisibilityRange,
    mesh::{Indices, PrimitiveTopology},
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
    shader::ShaderRef,
};

use super::PropKind;
use crate::settings::PlayerSettings;

const SHADER: &str = "embedded://mrow_gameplay/terrain/imposters/imposter.wesl";
const PREPASS_SHADER: &str = "embedded://mrow_gameplay/terrain/imposters/imposter_prepass.wesl";

/// Views baked around each model, evenly spaced in yaw, laid out
/// `COLUMNS` to a row in the sheet.
const VIEWS: u32 = 16;
const COLUMNS: u32 = 4;
/// Metres over which a mesh and its imposter dither into each other.
pub(super) const BAND: f32 = 10.0;

/// What each kind bakes: texels per view (a side of its square cell) and
/// the distance from the camera where its imposter takes over.
struct KindSpec {
    kind: PropKind,
    cell: u32,
    handoff: f32,
}

const KINDS: [KindSpec; 3] = [
    KindSpec {
        kind: PropKind::Tree,
        cell: 160,
        handoff: 40.0,
    },
    KindSpec {
        kind: PropKind::Bush,
        cell: 64,
        handoff: 25.0,
    },
    KindSpec {
        kind: PropKind::Rock,
        cell: 80,
        handoff: 30.0,
    },
];

pub type ImposterMaterial = ExtendedMaterial<StandardMaterial, ImposterExtension>;

#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub struct ImposterExtension {
    #[uniform(100)]
    sheet: SheetUniform,
    #[texture(101, dimension = "2d_array")]
    #[sampler(102)]
    albedo: Handle<Image>,
    #[texture(103, dimension = "2d_array")]
    #[sampler(104)]
    normal: Handle<Image>,
}

#[derive(Clone, Copy, ShaderType)]
struct SheetUniform {
    /// Views, columns and rows of the sheet, and the variant's layer.
    grid: Vec4,
}

impl MaterialExtension for ImposterExtension {
    fn vertex_shader() -> ShaderRef {
        SHADER.into()
    }

    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn prepass_vertex_shader() -> ShaderRef {
        PREPASS_SHADER.into()
    }

    fn prepass_fragment_shader() -> ShaderRef {
        PREPASS_SHADER.into()
    }

    fn deferred_vertex_shader() -> ShaderRef {
        PREPASS_SHADER.into()
    }

    fn deferred_fragment_shader() -> ShaderRef {
        SHADER.into()
    }
}

/// Which side of the handoff a mesh under a prop draws: the model up close,
/// or the imposter beyond. Holds the handoff distance. Meshes without it
/// draw the whole way out to the view-distance fade.
#[derive(Component, Clone, Copy, PartialEq)]
pub enum Detail {
    Model(f32),
    Imposter(f32),
}

impl Detail {
    /// The range this side draws in, when the land itself fades out
    /// between `fade.x` and `fade.y`. With too short a view for a handoff,
    /// the model draws the whole way and the imposter never.
    pub(super) fn range(self, fade: Vec2) -> Option<VisibilityRange> {
        let (handoff, model) = match self {
            Self::Model(handoff) => (handoff, true),
            Self::Imposter(handoff) => (handoff, false),
        };
        let fits = handoff + BAND <= fade.x;
        Some(match (model, fits) {
            (true, false) => return None,
            (true, true) => VisibilityRange {
                start_margin: 0.0..0.0,
                end_margin: handoff..handoff + BAND,
                use_aabb: false,
            },
            (false, true) => VisibilityRange {
                start_margin: handoff..handoff + BAND,
                end_margin: fade.x..fade.y,
                use_aabb: false,
            },
            (false, false) => VisibilityRange {
                start_margin: 0.0..0.0,
                end_margin: 0.0..0.0,
                use_aabb: false,
            },
        })
    }
}

/// Marks the imposter quad under a prop.
#[derive(Component)]
struct Imposter;

/// One baked variant: its quad and material, and where it takes over.
pub(super) struct ImposterVariant {
    mesh: Handle<Mesh>,
    material: Handle<ImposterMaterial>,
    pub(super) handoff: f32,
}

impl ImposterVariant {
    /// Spawns the imposter quad under the prop `root`.
    pub(super) fn spawn(&self, commands: &mut Commands, root: Entity) {
        commands.spawn((
            Mesh3d(self.mesh.clone()),
            MeshMaterial3d(self.material.clone()),
            super::DistanceFade,
            Detail::Imposter(self.handoff),
            Imposter,
            ChildOf(root),
        ));
    }
}

/// The baked imposters of each kind, by variant; `None` where a bake came
/// out empty.
#[derive(Resource, Default)]
pub struct Imposters {
    done: bool,
    kinds: Vec<(PropKind, Vec<Option<ImposterVariant>>)>,
}

impl Imposters {
    /// Whether baking has finished, so props spawn with their imposters.
    pub fn ready(&self) -> bool {
        self.done
    }

    pub(super) fn get(&self, kind: PropKind, variant: usize) -> Option<&ImposterVariant> {
        self.kinds
            .iter()
            .find(|(k, _)| *k == kind)
            .and_then(|(_, variants)| variants.get(variant))
            .and_then(Option::as_ref)
    }
}

/// The square a variant's views are drawn in, in model space: its side and
/// the height of its centre.
#[derive(Clone, Copy, Debug)]
struct Frame {
    side: f32,
    center: f32,
}

/// The imposter quad of a model framed by `frame`: upright, facing +Z, with
/// two unused points in front and behind so its bounds hold it at any turn
/// (the vertex shader turns it to the camera). The normals and second UV
/// set are placeholders: the vertex shader sets the normal and hands the
/// view and yaw on in the second UV set.
fn quad(frame: Frame) -> Mesh {
    let half = frame.side * 0.5;
    let (bottom, top) = (frame.center - half, frame.center + half);
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_POSITION,
        vec![
            [-half, bottom, 0.0],
            [half, bottom, 0.0],
            [half, top, 0.0],
            [-half, top, 0.0],
            [0.0, frame.center, -half],
            [0.0, frame.center, half],
        ],
    )
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_UV_0,
        vec![
            [0.0, 1.0],
            [1.0, 1.0],
            [1.0, 0.0],
            [0.0, 0.0],
            [0.5, 0.5],
            [0.5, 0.5],
        ],
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0f32, 0.0, 1.0]; 6])
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, vec![[0.0f32, 0.0]; 6])
    .with_inserted_indices(Indices::U16(vec![0, 1, 2, 0, 2, 3]))
}

/// A knocked-over prop keeps its model to the end: an upright imposter
/// would stand back up as it passes the handoff. Its meshes get the plain fade
/// rather than no range at all: Bevy keeps drawing a mesh with the crossfading
/// pipeline it had, which hides whatever has lost its range.
pub(super) fn drop_imposter(world: &mut World, root: Entity) {
    let view = world.resource::<PlayerSettings>().graphics.view_chunks();
    let fade = super::fade_range(view, None, None);
    let parts: Vec<Entity> = world
        .get::<Children>(root)
        .map(|children| children.iter().collect())
        .unwrap_or_default();
    for part in parts {
        if world.get::<Imposter>(part).is_some() {
            world.despawn(part);
        } else if let Ok(mut entity) = world.get_entity_mut(part)
            && entity.contains::<Detail>()
        {
            entity.remove::<Detail>().insert(fade.clone());
        }
    }
}

pub(super) fn plugin(app: &mut App) {
    embedded_asset!(app, "imposters/imposter.wesl");
    embedded_asset!(app, "imposters/imposter_prepass.wesl");
    app.add_plugins((MaterialPlugin::<ImposterMaterial>::default(), bake::plugin))
        .init_resource::<Imposters>();
}
