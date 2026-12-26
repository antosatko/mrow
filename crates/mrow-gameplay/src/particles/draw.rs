//! Draws the particles as one mesh of quads that `particles.wesl` places and
//! shades from a buffer, farthest first. Fire adds its light and smoke covers
//! what is behind it in the same pass (premultiplied colour), so they sort
//! among each other.

use bevy::{
    asset::{RenderAssetUsages, embedded_asset},
    camera::visibility::NoFrustumCulling,
    ecs::system::SystemParam,
    image::ImageLoaderSettings,
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::{
        render_resource::{
            AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
        },
        storage::ShaderBuffer,
    },
    shader::ShaderRef,
};
use mrow_core::state::AppState;

use super::{Look, MOST, Particles, lights::LAMPS};
use crate::{
    camera::GameplayCamera,
    draw_order,
    environment::{Lightning, MistUniform, Sun, daylight},
    tuning::tune,
    weather::Weather,
};

const SHADER: &str = "embedded://mrow_gameplay/particles/particles.wesl";
/// Seconds of its flight a spark's streak shows.
const STREAK: f32 = 0.028;

pub(super) fn plugin(app: &mut App) {
    embedded_asset!(app, "particles.wesl");
    app.add_plugins(MaterialPlugin::<ParticleMaterial>::default());
}

#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub(crate) struct ParticleMaterial {
    /// Four vectors for each particle; see `Particle` in the shader.
    #[storage(0, read_only)]
    particles: Handle<ShaderBuffer>,
    #[uniform(1)]
    light: LightUniform,
    #[texture(2)]
    #[sampler(3)]
    fire: Handle<Image>,
    #[texture(4)]
    sides: Handle<Image>,
    #[texture(5)]
    ends: Handle<Image>,
    /// Particles are drawn after the mist, but may be behind some of it.
    #[uniform(10)]
    mist: MistUniform,
}

#[derive(Clone, Copy, Default, ShaderType)]
struct LightUniform {
    /// The way to the sun, and how many particles there are.
    sun: Vec4,
    sunlight: Vec4,
    /// Light from the sky, and how many flares there are.
    sky: Vec4,
    /// Where each flare is and how far it reaches, and its colour.
    flares: [Vec4; LAMPS],
    shines: [Vec4; LAMPS],
}

impl Material for ParticleMaterial {
    fn vertex_shader() -> ShaderRef {
        SHADER.into()
    }

    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }

    fn depth_bias(&self) -> f32 {
        draw_order::PARTICLES
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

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

#[derive(Component)]
pub(super) struct Sheet;

/// Whether the particles' textures are there.
#[derive(SystemParam)]
pub(crate) struct ParticlesReady<'w, 's> {
    sheets: Query<'w, 's, &'static MeshMaterial3d<ParticleMaterial>, With<Sheet>>,
    materials: Res<'w, Assets<ParticleMaterial>>,
    images: Res<'w, Assets<Image>>,
}

impl ParticlesReady<'_, '_> {
    pub(crate) fn ready(&self) -> bool {
        self.sheets.iter().all(|sheet| {
            (self.materials.get(sheet)).is_some_and(|material| {
                [&material.fire, &material.sides, &material.ends]
                    .into_iter()
                    .all(|image| self.images.contains(image))
            })
        })
    }
}

pub(super) fn spawn_sheet(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
    mut materials: ResMut<Assets<ParticleMaterial>>,
) {
    // Which particle and which corner; the shader does the rest.
    let corners = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];
    let vertices: Vec<[f32; 3]> = (0..MOST)
        .flat_map(|index| corners.map(|[x, y]| [index as f32, x, y]))
        .collect();
    let indices = (0..MOST as u32)
        .flat_map(|index| [0, 1, 2, 0, 2, 3].map(|corner| index * 4 + corner))
        .collect();
    let mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vertices)
    .with_inserted_indices(Indices::U32(indices));
    let load = |path: &'static str, srgb: bool| {
        assets
            .load_builder()
            .with_settings(move |settings: &mut ImageLoaderSettings| settings.is_srgb = srgb)
            .load(path)
    };
    commands.spawn((
        Name::new("Particles"),
        Sheet,
        Mesh3d(meshes.add(mesh)),
        MeshMaterial3d(materials.add(ParticleMaterial {
            particles: buffers.add(ShaderBuffer::new(
                vec![Vec4::ZERO; 4],
                RenderAssetUsages::default(),
            )),
            light: default(),
            fire: load("textures/effects/fire.webp", true),
            sides: load("textures/effects/puff_sides.png", false),
            ends: load("textures/effects/puff_ends.png", false),
            mist: default(),
        })),
        // Drawn through loading, so its shader is compiled before the first
        // shot.
        Visibility::Visible,
        NoFrustumCulling,
        NotShadowCaster,
        NotShadowReceiver,
        DespawnOnExit::<AppState>(AppState::InGame),
    ));
}

pub(super) fn show(
    particles: Res<Particles>,
    weather: Res<Weather>,
    lightning: Res<Lightning>,
    mist: Res<MistUniform>,
    cameras: Query<&GlobalTransform, With<GameplayCamera>>,
    suns: Query<&GlobalTransform, (With<Sun>, Without<GameplayCamera>)>,
    sheets: Query<&MeshMaterial3d<ParticleMaterial>, With<Sheet>>,
    mut materials: ResMut<Assets<ParticleMaterial>>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
    mut order: Local<Vec<(f32, usize)>>,
    mut data: Local<Vec<Vec4>>,
) {
    let (Ok(camera), Ok(material)) = (cameras.single(), sheets.single()) else {
        return;
    };
    let Some(mut material) = materials.get_mut(material) else {
        return;
    };
    let (eye, ahead) = (camera.translation(), camera.forward().as_vec3());

    order.clear();
    for (index, live) in particles.live.iter().enumerate() {
        let particle = &live.particle;
        let depth = (particle.at - eye).dot(ahead);
        let reach = particle.size.0.max(particle.size.1) + particle.axis.length();
        if live.age >= 0.0 && depth > -reach {
            order.push((depth, index));
        }
    }
    // Glints are numbered on from the particles.
    let first = particles.live.len();
    for (index, glint) in particles.glints.iter().enumerate() {
        let mut depth = (glint.at - eye).dot(ahead);
        if glint.look == Look::Mirror {
            // It shows on the water, nearer than the light it mirrors.
            let (over, high) = (eye.y - glint.floor, glint.at.y - glint.floor);
            depth *= (over / (over + high).max(1e-3)).clamp(0.0, 1.0);
        }
        if depth > -glint.size && order.len() < MOST {
            order.push((depth, first + index));
        }
    }
    order.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));

    data.clear();
    for &(_, index) in order.iter() {
        let Some(live) = particles.live.get(index) else {
            let glint = &particles.glints[index - first];
            data.push(glint.at.extend(glint.size));
            data.push(Vec4::ZERO);
            data.push(glint.tint.extend(glint.core));
            let look = glint.look as u32 as f32;
            data.push(Vec4::new(look, 0.0, glint.floor, glint.glow));
            continue;
        };
        let particle = &live.particle;
        let t = (live.age / particle.life).clamp(0.0, 1.0);
        // Swells fast at first, as what bursts does.
        let grown = 1.0 - (1.0 - t) * (1.0 - t) * (1.0 - t);
        let size = particle.size.0 + (particle.size.1 - particle.size.0) * grown;
        let axis = match particle.look {
            Look::Spark => {
                let way = particle.velocity.normalize_or(Vec3::Y);
                way * (particle.velocity.length() * STREAK).max(size * 1.5)
            }
            _ => particle.axis,
        };
        data.push(particle.at.extend(size));
        data.push(axis.extend(live.angle));
        data.push(particle.tint.extend(particle.alpha));
        data.push(Vec4::new(
            particle.look as u32 as f32,
            t,
            live.seed,
            particle.glow,
        ));
    }

    let (sunlight, sky) = daylight(&weather, &lightning);
    // What is all around lights it too, which is less blue than the sky.
    let sky = sky.lerp(Vec3::splat(sky.dot(Vec3::new(0.21, 0.72, 0.07))), 0.55) * 1.6;
    let sun = suns.iter().next().map_or(Vec3::Y, |sun| *sun.back());
    let mut light = LightUniform {
        sun: sun.extend(order.len() as f32),
        sunlight: (sunlight * tune("fx-sun", 1.0)).extend(0.0),
        sky: (sky * tune("fx-sky", 1.0)).extend(particles.flares.len().min(LAMPS) as f32),
        ..default()
    };
    for (index, flare) in particles.flares.iter().take(LAMPS).enumerate() {
        light.flares[index] = flare.at.extend(flare.reach);
        light.shines[index] = (flare.tint * flare.left()).extend(0.0);
    }
    material.light = light;
    material.mist = *mist;
    if data.is_empty() {
        // A buffer cannot be empty.
        data.extend([Vec4::ZERO; 4]);
    }
    if let Some(mut buffer) = buffers.get_mut(&material.particles) {
        buffer.clear();
        buffer.extend_from_slice(&data);
    }
}
