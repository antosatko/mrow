//! Bakes the imposter sheets once the prop looks are in: every variant is
//! set up `VIEWS` times on its own render layers far below the world, each
//! copy turned a step further, and two orthographic cameras draw the
//! grid of copies into a sheet, unlit colour and object-space normals.
//! Once no pipeline is waiting to compile the sheets are read back, checked
//! for being drawn at all, finished on the task pool (`textures/cutout.rs`) and
//! uploaded as one texture array per kind, a layer per variant.

use std::f32::consts::TAU;

use bevy::{
    asset::{RenderAssetUsages, embedded_asset},
    camera::{RenderTarget, ScalingMode, visibility::RenderLayers},
    core_pipeline::tonemapping::{DebandDither, Tonemapping},
    image::{ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::{MeshVertexBufferLayoutRef, VertexAttributeValues},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::{
        gpu_readback::{ReadbackComplete, ReadbackOnce},
        render_resource::{
            AsBindGroup, Extent3d, RenderPipelineDescriptor, ShaderType,
            SpecializedMeshPipelineError, TextureDataOrder, TextureDimension, TextureFormat,
            TextureUsages,
        },
    },
    shader::ShaderRef,
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
};

use super::{
    COLUMNS, Frame, ImposterExtension, ImposterMaterial, ImposterVariant, Imposters, KINDS,
    SheetUniform, VIEWS, cards,
};
use crate::{
    terrain::{PropAssets, PropKind, prop_models::Part},
    textures::{cutout, on_card},
    warmup::PipelinesIdle,
};

const BAKE_SHADER: &str = "embedded://mrow_gameplay/terrain/imposters/bake.wesl";
/// The bake draws this many texels per finished texel, each way.
const SUPERSAMPLE: u32 = 2;
/// Frames after the bake scene spawns, and frames in a row with no pipeline
/// waiting to compile, before the sheets are read back.
const SETTLE_FRAMES: u32 = 4;
/// Read-backs tried before a sheet that drew nothing is given up.
const ATTEMPTS: u32 = 5;
/// Where the bake scenes stand, far below the world.
const BAKE_ORIGIN: Vec3 = Vec3::new(0.0, -20_000.0, 0.0);
const ROWS: u32 = VIEWS / COLUMNS;

/// Draws a model part unlit as its colour (`params.y` 0) or as its
/// object-space normal (1), cut at its alpha cutoff.
#[derive(Asset, AsBindGroup, TypePath, Clone)]
struct BakeMaterial {
    #[uniform(0)]
    bake: BakeUniform,
    #[texture(1)]
    #[sampler(2)]
    color_texture: Option<Handle<Image>>,
}

#[derive(Clone, Copy, ShaderType)]
struct BakeUniform {
    color: Vec4,
    /// Alpha cutoff, mode, views.
    params: Vec4,
    /// The top-left corner of the copies' grid in world X and Y, the side
    /// of a cell, and columns.
    grid: Vec4,
}

impl Material for BakeMaterial {
    fn fragment_shader() -> ShaderRef {
        BAKE_SHADER.into()
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    /// Leaves are often single-sided cards; both faces are drawn.
    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

/// One variant's sheet being baked.
struct Sheet {
    kind: PropKind,
    variant: usize,
    frame: Frame,
    /// Albedo then normals.
    targets: [Handle<Image>; 2],
    data: [Option<Vec<u8>>; 2],
}

/// A bake in progress: what is drawn, and how far it has come.
#[derive(Resource)]
struct Bake {
    sheets: Vec<Sheet>,
    entities: Vec<Entity>,
    frames: u32,
    idle: u32,
    requested: bool,
    attempts: u32,
    task: Option<Task<Vec<Finished>>>,
}

/// One kind's finished texture arrays.
struct Finished {
    kind: PropKind,
    width: u32,
    height: u32,
    levels: u32,
    layers: u32,
    albedo: Vec<u8>,
    normal: Vec<u8>,
    /// Each variant's frame and layer, `None` where nothing was drawn.
    frames: Vec<Option<(Frame, u32)>>,
}

pub(super) fn plugin(app: &mut App) {
    embedded_asset!(app, "bake.wesl");
    app.add_plugins(MaterialPlugin::<BakeMaterial>::default())
        .add_systems(Update, (start_bake, run_bake).chain());
}

/// The square a look is framed in: wide enough for it at any turn, tall
/// enough for all of it. `None` when it has no points.
fn frame_of(parts: &[Part], meshes: &Assets<Mesh>) -> Option<Frame> {
    let (mut radius, mut low, mut high) = (0.0f32, f32::MAX, f32::MIN);
    for (mesh, _, place) in parts {
        let Some(VertexAttributeValues::Float32x3(points)) = meshes
            .get(mesh)
            .and_then(|mesh| mesh.attribute(Mesh::ATTRIBUTE_POSITION))
        else {
            continue;
        };
        for point in points {
            let p = place.transform_point(Vec3::from(*point));
            radius = radius.max(p.xz().length());
            low = low.min(p.y);
            high = high.max(p.y);
        }
    }
    (high > low).then(|| Frame {
        // A little margin so filtering never reaches the next cell.
        side: (2.0 * radius).max(high - low) * 1.04,
        center: (low + high) * 0.5,
    })
}

fn bake_material(source: Option<&StandardMaterial>, mode: u32, grid: Vec4) -> BakeMaterial {
    let (color, cutoff, texture) = match source {
        Some(material) => (
            material.base_color.to_linear().to_vec4(),
            match material.alpha_mode {
                AlphaMode::Opaque => 0.0,
                AlphaMode::Mask(cutoff) => cutoff,
                _ => 0.5,
            },
            material.base_color_texture.clone(),
        ),
        None => (Vec4::ONE, 0.0, None),
    };
    BakeMaterial {
        bake: BakeUniform {
            color,
            params: Vec4::new(cutoff, mode as f32, VIEWS as f32, 0.0),
            grid,
        },
        color_texture: texture,
    }
}

fn target(images: &mut Assets<Image>, width: u32, height: u32) -> Handle<Image> {
    let mut image = Image::new_target_texture(width, height, TextureFormat::Rgba8UnormSrgb, None);
    image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    images.add(image)
}

/// Sets up every variant's copies and cameras once the prop looks are in.
#[expect(clippy::too_many_arguments, reason = "a one-off setup system")]
fn start_bake(
    mut commands: Commands,
    mut imposters: ResMut<Imposters>,
    bake: Option<Res<Bake>>,
    props: Res<PropAssets>,
    meshes: Res<Assets<Mesh>>,
    sources: Res<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<BakeMaterial>>,
) {
    if imposters.done || bake.is_some() || !props.ready() {
        return;
    }
    let looks: Vec<(PropKind, u32, usize, &Vec<Part>)> = KINDS
        .iter()
        .flat_map(|spec| {
            props
                .looks(spec.kind)
                .iter()
                .enumerate()
                .map(|(variant, parts)| (spec.kind, spec.cell, variant, parts))
        })
        .collect();
    let waits = |(mesh, look, _): &Part| {
        let texture = (sources.get(look)).and_then(|look| look.base_color_texture.as_ref());
        !meshes.contains(mesh)
            || (texture.and_then(|texture| images.get(texture)))
                .is_some_and(|texture| !on_card(texture))
    };
    if looks.iter().flat_map(|(.., parts)| parts.iter()).any(waits) {
        return;
    }
    let mut sheets = Vec::new();
    let mut entities = Vec::new();
    let mut offset = 0.0;
    for (kind, cell, variant, parts) in looks {
        let Some(frame) = frame_of(parts, &meshes) else {
            continue;
        };
        let side = frame.side;
        let origin = BAKE_ORIGIN + Vec3::X * (offset + COLUMNS as f32 * side * 0.5);
        offset += COLUMNS as f32 * side + 10.0;
        let top_left = origin + Vec3::new(-0.5 * COLUMNS as f32, 0.5 * ROWS as f32, 0.0) * side;
        let grid = Vec4::new(top_left.x, top_left.y, side, COLUMNS as f32);
        let (width, height) = (COLUMNS * cell * SUPERSAMPLE, ROWS * cell * SUPERSAMPLE);
        let targets = [
            target(&mut images, width, height),
            target(&mut images, width, height),
        ];
        let index = sheets.len();
        for (mode, image) in targets.iter().enumerate() {
            let layer = RenderLayers::layer(1 + 2 * index + mode);
            let looks: Vec<(Handle<Mesh>, Handle<BakeMaterial>, Transform)> = parts
                .iter()
                .map(|(mesh, source, place)| {
                    let material = bake_material(sources.get(source), mode as u32, grid);
                    (mesh.clone(), materials.add(material), *place)
                })
                .collect();
            for view in 0..VIEWS {
                let (column, row) = (view % COLUMNS, view / COLUMNS);
                let cell_center =
                    top_left + Vec3::new(column as f32 + 0.5, -(row as f32 + 0.5), 0.0) * side;
                let yaw = view as f32 * TAU / VIEWS as f32;
                let root = commands
                    .spawn((
                        Transform::from_translation(cell_center - Vec3::Y * frame.center)
                            .with_rotation(Quat::from_rotation_y(yaw)),
                        Visibility::default(),
                    ))
                    .id();
                entities.push(root);
                for (mesh, material, place) in &looks {
                    commands.spawn((
                        Mesh3d(mesh.clone()),
                        MeshMaterial3d(material.clone()),
                        *place,
                        layer.clone(),
                        NotShadowCaster,
                        NotShadowReceiver,
                        ChildOf(root),
                    ));
                }
            }
            let camera = commands.spawn((
                Name::new("Imposter bake camera"),
                Camera3d::default(),
                Camera {
                    order: -100 - (2 * index + mode) as isize,
                    clear_color: ClearColorConfig::Custom(Color::NONE),
                    ..default()
                },
                RenderTarget::Image(image.clone().into()),
                Projection::Orthographic(OrthographicProjection {
                    near: 0.0,
                    far: side * 3.0,
                    scaling_mode: ScalingMode::Fixed {
                        width: COLUMNS as f32 * side,
                        height: ROWS as f32 * side,
                    },
                    ..OrthographicProjection::default_3d()
                }),
                Tonemapping::None,
                DebandDither::Disabled,
                Msaa::Off,
                layer,
                Transform::from_translation(origin + Vec3::Z * side * 1.5)
                    .looking_to(Vec3::NEG_Z, Vec3::Y),
            ));
            entities.push(camera.id());
        }
        sheets.push(Sheet {
            kind,
            variant,
            frame,
            targets,
            data: [None, None],
        });
    }
    if sheets.is_empty() {
        imposters.done = true;
        return;
    }
    commands.insert_resource(Bake {
        sheets,
        entities,
        frames: 0,
        idle: 0,
        requested: false,
        attempts: 0,
        task: None,
    });
}

/// Reads the sheets back once they can have been drawn, finishes them on
/// the task pool, and hands the result to `Imposters`.
fn run_bake(
    mut commands: Commands,
    bake: Option<ResMut<Bake>>,
    pipelines: Res<PipelinesIdle>,
    mut imposters: ResMut<Imposters>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ImposterMaterial>>,
) {
    let Some(bake) = bake else {
        return;
    };
    let bake = bake.into_inner();
    if let Some(task) = &mut bake.task {
        if let Some(finished) = block_on(poll_once(task)) {
            for entity in bake.entities.drain(..) {
                commands.entity(entity).despawn();
            }
            for sheet in &bake.sheets {
                for target in &sheet.targets {
                    images.remove(target);
                }
            }
            imposters.kinds = finished
                .into_iter()
                .map(|kind| upload(kind, &mut images, &mut meshes, &mut materials))
                .collect();
            imposters.done = true;
            let baked = imposters
                .kinds
                .iter()
                .map(|(kind, variants)| {
                    let n = variants.iter().flatten().count();
                    format!("{n} of {} {kind:?}", variants.len())
                })
                .collect::<Vec<_>>()
                .join(", ");
            info!(
                "Baked imposters for {baked} variants in {} reads",
                bake.attempts
            );
            commands.remove_resource::<Bake>();
        }
        return;
    }
    bake.frames += 1;
    bake.idle = if pipelines.idle() { bake.idle + 1 } else { 0 };
    if !bake.requested {
        if bake.frames >= SETTLE_FRAMES && bake.idle >= SETTLE_FRAMES {
            bake.requested = true;
            bake.attempts += 1;
            for index in 0..bake.sheets.len() {
                for mode in 0..2 {
                    let image = bake.sheets[index].targets[mode].clone();
                    let reader = commands
                        .spawn(ReadbackOnce::texture(image))
                        .observe(
                            move |read: On<ReadbackComplete>, bake: Option<ResMut<Bake>>| {
                                if let Some(mut bake) = bake {
                                    bake.sheets[index].data[mode] = Some(read.data.clone());
                                }
                            },
                        )
                        .id();
                    bake.entities.push(reader);
                }
            }
        }
        return;
    }
    if bake
        .sheets
        .iter()
        .any(|sheet| sheet.data.iter().any(Option::is_none))
    {
        return;
    }
    let blank = bake
        .sheets
        .iter()
        .any(|sheet| !cutout::drew(sheet.data[0].as_deref().unwrap_or_default()));
    if blank && bake.attempts < ATTEMPTS {
        // Something was not drawn yet: wait and read again.
        for sheet in &mut bake.sheets {
            sheet.data = [None, None];
        }
        bake.requested = false;
        bake.idle = 0;
        return;
    }
    let jobs: Vec<Job> = bake
        .sheets
        .iter_mut()
        .map(|sheet| {
            let size = images
                .get(&sheet.targets[0])
                .map(|image| image.size())
                .unwrap_or_default();
            Job {
                kind: sheet.kind,
                variant: sheet.variant,
                frame: sheet.frame,
                size,
                albedo: sheet.data[0].take().unwrap_or_default(),
                normal: sheet.data[1].take().unwrap_or_default(),
            }
        })
        .collect();
    bake.task = Some(AsyncComputeTaskPool::get().spawn(async move { finish_all(jobs) }));
}

/// One read-back sheet waiting to be finished.
struct Job {
    kind: PropKind,
    variant: usize,
    frame: Frame,
    size: UVec2,
    albedo: Vec<u8>,
    normal: Vec<u8>,
}

/// Finishes every sheet and stacks each kind's into one array, a layer per
/// variant that drew. A variant that drew nothing is still finished, so
/// every layer holds the same number of bytes, but gets no imposter.
fn finish_all(jobs: Vec<Job>) -> Vec<Finished> {
    let mut out: Vec<Finished> = Vec::new();
    for job in jobs {
        let drew = cutout::drew(&job.albedo) && job.size.x > 0;
        let (albedo, normal, levels) = if drew {
            cutout::finish(
                &job.albedo,
                &job.normal,
                job.size.x,
                job.size.y,
                SUPERSAMPLE,
            )
        } else {
            let length = job.size.x * job.size.y * 4;
            let empty = vec![0; length as usize];
            cutout::finish(&empty, &empty, job.size.x, job.size.y, SUPERSAMPLE)
        };
        let index = match out.iter().position(|kind| kind.kind == job.kind) {
            Some(index) => index,
            None => {
                out.push(Finished {
                    kind: job.kind,
                    width: job.size.x / SUPERSAMPLE,
                    height: job.size.y / SUPERSAMPLE,
                    levels,
                    layers: 0,
                    albedo: Vec::new(),
                    normal: Vec::new(),
                    frames: Vec::new(),
                });
                out.len() - 1
            }
        };
        let kind = &mut out[index];
        kind.frames.resize(job.variant, None);
        kind.frames.push(drew.then_some((job.frame, kind.layers)));
        kind.layers += 1;
        kind.albedo.extend(albedo);
        kind.normal.extend(normal);
    }
    out
}

/// Uploads one kind's arrays and makes each variant's cards and material.
fn upload(
    finished: Finished,
    images: &mut Assets<Image>,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<ImposterMaterial>,
) -> (PropKind, Vec<Option<ImposterVariant>>) {
    let layers = finished.layers;
    let mut array = |data: Vec<u8>, format: TextureFormat| {
        let mut image = Image::new_uninit(
            Extent3d {
                width: finished.width,
                height: finished.height,
                depth_or_array_layers: layers,
            },
            TextureDimension::D2,
            format,
            RenderAssetUsages::RENDER_WORLD,
        );
        image.data = Some(data);
        image.data_order = TextureDataOrder::LayerMajor;
        image.texture_descriptor.mip_level_count = finished.levels;
        image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
            mag_filter: ImageFilterMode::Linear,
            min_filter: ImageFilterMode::Linear,
            mipmap_filter: ImageFilterMode::Linear,
            ..default()
        });
        images.add(image)
    };
    let albedo = array(finished.albedo, TextureFormat::Rgba8UnormSrgb);
    let normal = array(finished.normal, TextureFormat::Rgba8Unorm);
    let handoff = KINDS
        .iter()
        .find(|spec| spec.kind == finished.kind)
        .map_or(0.0, |spec| spec.handoff);
    let variants = finished
        .frames
        .iter()
        .map(|frame| {
            let (frame, layer) = (*frame)?;
            let material = materials.add(ImposterMaterial {
                base: StandardMaterial {
                    perceptual_roughness: 0.9,
                    reflectance: 0.3,
                    // Makes the prepass run the imposter's fragment shader,
                    // which cuts the silhouette out.
                    alpha_mode: AlphaMode::Mask(0.5),
                    ..default()
                },
                extension: ImposterExtension {
                    sheet: SheetUniform {
                        layer: Vec4::new(layer as f32, 0.0, 0.0, 0.0),
                    },
                    albedo: albedo.clone(),
                    normal: normal.clone(),
                },
            });
            Some(ImposterVariant {
                mesh: meshes.add(cards(frame)),
                material,
                handoff,
            })
        })
        .collect();
    (finished.kind, variants)
}
