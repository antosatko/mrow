//! Imposters: far trees, bushes and rocks drawn as three upright cards that
//! cross in the middle, instead of the full mesh. Each side of a card shows
//! the model as seen from there, out of a sheet of `VIEWS` views, and a card
//! seen nearly edge-on fades out. The sheets are baked once at startup from whatever looks
//! the props have (`bake.rs`); a prop's mesh dithers over into its imposter
//! at the kind's handoff distance.

mod bake;

use std::f32::consts::TAU;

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
/// `COLUMNS` to a row in the sheet: one for each side of the three cards.
const VIEWS: u32 = 6;
const COLUMNS: u32 = 3;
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
        cell: 256,
        handoff: 50.0,
    },
    KindSpec {
        kind: PropKind::Bush,
        cell: 112,
        handoff: 30.0,
    },
    KindSpec {
        kind: PropKind::Rock,
        cell: 128,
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
    /// The variant's layer in the arrays, in x.
    layer: Vec4,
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
    /// The lighter model (`thin.rs`), from the end of the full one to the
    /// imposter's handoff, or to the fade where there is none.
    Middle(f32, Option<f32>),
    Imposter(f32),
}

impl Detail {
    /// The range this side draws in, when the land itself fades out
    /// between `fade.x` and `fade.y`. With too short a view for a handoff,
    /// the model draws the whole way and the imposter never.
    pub(super) fn range(self, fade: Vec2) -> Option<VisibilityRange> {
        let fits = |handoff: f32| handoff + BAND <= fade.x;
        let out = |handoff: f32| handoff..handoff + BAND;
        let (start_margin, end_margin) = match self {
            Self::Model(handoff) if fits(handoff) => (0.0..0.0, out(handoff)),
            Self::Model(_) => return None,
            Self::Middle(near, far) if fits(near) => (
                out(near),
                far.filter(|&far| fits(far)).map_or(fade.x..fade.y, out),
            ),
            Self::Imposter(handoff) if fits(handoff) => (out(handoff), fade.x..fade.y),
            Self::Middle(..) | Self::Imposter(_) => (0.0..0.0, 0.0..0.0),
        };
        Some(VisibilityRange {
            start_margin,
            end_margin,
            use_aabb: false,
        })
    }
}

/// Marks what stands in for a prop's model further off: its imposter, and the
/// parts of its lighter model.
#[derive(Component)]
pub(super) struct StandIn;

/// One baked variant: its cards and material, and where it takes over.
pub(super) struct ImposterVariant {
    mesh: Handle<Mesh>,
    material: Handle<ImposterMaterial>,
    pub(super) handoff: f32,
}

impl ImposterVariant {
    /// Spawns the imposter under the prop `root`.
    pub(super) fn spawn(&self, commands: &mut Commands, root: Entity) {
        commands.spawn((
            Mesh3d(self.mesh.clone()),
            MeshMaterial3d(self.material.clone()),
            super::DistanceFade,
            Detail::Imposter(self.handoff),
            StandIn,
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

/// The crossed cards of a model framed by `frame`: for each view a quad
/// through the model's axis that faces where the view was seen from, so the
/// two sides of a card are two quads. The second UV set holds the quad's yaw.
fn cards(frame: Frame) -> Mesh {
    let half = frame.side * 0.5;
    let (bottom, top) = (frame.center - half, frame.center + half);
    let cell = Vec2::new(COLUMNS as f32, (VIEWS / COLUMNS) as f32).recip();
    let (mut positions, mut normals) = (Vec::new(), Vec::new());
    let (mut uvs, mut yaws, mut indices) = (Vec::new(), Vec::new(), Vec::new());
    for view in 0..VIEWS {
        // The bake turned the model by the view's step under a fixed camera,
        // so the camera saw it from the step back.
        let yaw = -(view as f32) * TAU / VIEWS as f32;
        let turn = Quat::from_rotation_y(yaw);
        let corner = Vec2::new((view % COLUMNS) as f32, (view / COLUMNS) as f32);
        let first = positions.len() as u16;
        for (x, y, u, v) in [
            (-half, bottom, 0.0, 1.0),
            (half, bottom, 1.0, 1.0),
            (half, top, 1.0, 0.0),
            (-half, top, 0.0, 0.0),
        ] {
            positions.push((turn * Vec3::new(x, y, 0.0)).to_array());
            normals.push((turn * Vec3::Z).to_array());
            uvs.push(((corner + Vec2::new(u, v)) * cell).to_array());
            yaws.push([yaw, 0.0]);
        }
        indices.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, yaws)
    .with_inserted_indices(Indices::U16(indices))
}

/// A knocked-over prop keeps its model to the end, and stands still in the
/// wind: an upright imposter would stand back up as it passes the handoff. Its meshes get the plain fade
/// rather than no range at all: Bevy keeps drawing a mesh with the crossfading
/// pipeline it had, which hides whatever has lost its range.
pub(super) fn drop_imposter(world: &mut World, root: Entity) {
    let view = world.resource::<PlayerSettings>().graphics.view_chunks();
    let fade = super::fade::fade_range(view, None, None);
    let parts: Vec<Entity> = world
        .get::<Children>(root)
        .map(|children| children.iter().collect())
        .unwrap_or_default();
    for part in parts {
        if world.get::<StandIn>(part).is_some() {
            world.despawn(part);
            continue;
        }
        super::wind::calm(world, part);
        if let Ok(mut entity) = world.get_entity_mut(part)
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
