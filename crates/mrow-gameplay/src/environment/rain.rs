//! Rain, and snow high in the mountains: one mesh of quads that `rain.wesl`
//! places in a box around the camera. Drops keep their place in the world as
//! the camera moves through them, and streak along their motion past it, so
//! rain comes at the windscreen at speed.

use avian3d::prelude::{Physics, PhysicsTime};
use bevy::{
    anti_alias::taa::TemporalAntiAliasing,
    asset::{RenderAssetUsages, embedded_asset},
    camera::visibility::NoFrustumCulling,
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{
        AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
    },
    shader::ShaderRef,
};
use mrow_core::state::AppState;

use super::{air::haze_color, lightning::Lightning};
use crate::{
    camera::GameplayCamera,
    draw_order,
    graphics::rain_strength,
    terrain::{SNOW_LINE, SplitMix, Terrain, smoothstep},
    weather::Weather,
};

const SHADER: &str = "embedded://mrow_gameplay/environment/rain.wesl";
const DROPS: usize = 16_000;
/// The box of air around the camera that drops fill, in metres.
const BOX: Vec3 = Vec3::new(26.0, 16.0, 26.0);
/// How rain and snow fall, in metres per second.
const RAIN_FALL: Vec3 = Vec3::new(2.5, -17.0, 1.0);
const SNOW_FALL: Vec3 = Vec3::new(1.8, -2.4, 0.8);

pub(super) fn plugin(app: &mut App) {
    embedded_asset!(app, "rain.wesl");
    app.add_plugins(MaterialPlugin::<RainMaterial>::default());
}

#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub(crate) struct RainMaterial {
    #[uniform(0)]
    rain: RainUniform,
}

#[derive(Clone, Copy, Default, ShaderType)]
struct RainUniform {
    /// Colour, and how many of the drops fall (0 to 1) in `w`.
    color: Vec4,
    /// The box's size, and the share of drops that are snow in `w`.
    size: Vec4,
    /// How far rain and snow have fallen, wrapped to the box, and how
    /// strongly they show in the first `w`.
    rain_fallen: Vec4,
    snow_fallen: Vec4,
    /// How rain and snow move past the camera, in metres per second.
    rain_past: Vec4,
    snow_past: Vec4,
}

impl Material for RainMaterial {
    fn vertex_shader() -> ShaderRef {
        SHADER.into()
    }

    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }

    fn depth_bias(&self) -> f32 {
        draw_order::RAIN
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    /// The shader turns the quads, so either side may face the camera.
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
pub(super) struct Rain;

pub(super) fn spawn_rain(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<RainMaterial>>,
) {
    let mut rng = SplitMix::from_key(0x7A1);
    let mut positions = Vec::with_capacity(DROPS * 4);
    let mut corners = Vec::with_capacity(DROPS * 4);
    let mut indices = Vec::with_capacity(DROPS * 6);
    for drop in 0..DROPS as u32 {
        let place = [rng.unit(), rng.unit(), rng.unit()];
        for corner in [[-0.5, -0.5], [0.5, -0.5], [0.5, 0.5], [-0.5, 0.5]] {
            positions.push(place);
            corners.push(corner);
        }
        indices.extend([0, 1, 2, 0, 2, 3].map(|i| drop * 4 + i));
    }
    let mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, corners)
    .with_inserted_indices(Indices::U32(indices));
    commands.spawn((
        Name::new("Rain"),
        Rain,
        Mesh3d(meshes.add(mesh)),
        MeshMaterial3d(materials.add(RainMaterial {
            rain: RainUniform::default(),
        })),
        // Drawn through loading, so its shader is compiled before it rains.
        Visibility::Visible,
        NoFrustumCulling,
        NotShadowCaster,
        NotShadowReceiver,
        DespawnOnExit::<AppState>(AppState::InGame),
    ));
}

/// What the drops remember between frames.
#[derive(Default)]
pub(super) struct Fall {
    rain: Vec3,
    snow: Vec3,
    camera: Vec3,
    /// The camera's smoothed velocity.
    motion: Vec3,
}

pub(super) fn fall(
    time: Res<Time>,
    physics: Res<Time<Physics>>,
    weather: Res<Weather>,
    lightning: Res<Lightning>,
    terrain: Res<Terrain>,
    cameras: Query<(&GlobalTransform, Has<TemporalAntiAliasing>), With<GameplayCamera>>,
    mut rains: Query<
        (
            &MeshMaterial3d<RainMaterial>,
            &mut Transform,
            &mut Visibility,
        ),
        With<Rain>,
    >,
    mut materials: ResMut<Assets<RainMaterial>>,
    mut state: Local<Fall>,
) {
    let (Ok((camera, blended)), Ok((material, mut transform, mut visibility))) =
        (cameras.single(), rains.single_mut())
    else {
        return;
    };
    let look = weather.look();
    let at = camera.translation();
    // None falls under a hill.
    let sheltered = look.rain > 0.0
        && (terrain.height.bore(at.xz())).is_some_and(|bore| bore.inside > 0.0 && bore.holds(at.y));
    let shown = if look.rain > 0.0 && !sheltered {
        Visibility::Visible
    } else {
        Visibility::Hidden
    };
    visibility.set_if_neq(shown);
    let dt = time.delta_secs();
    // Paused drops hang in the air.
    if dt <= 0.0 || physics.is_paused() {
        return;
    }
    let moved = (at - state.camera) / dt;
    state.camera = at;
    // A teleport is not motion.
    if moved.length() < 150.0 {
        let follow = 1.0 - (-12.0 * dt).exp();
        state.motion = state.motion.lerp(moved, follow);
    }
    if look.rain <= 0.0 {
        return;
    }
    state.rain = (state.rain + RAIN_FALL * dt).rem_euclid(BOX);
    state.snow = (state.snow + SNOW_FALL * dt).rem_euclid(BOX);
    transform.translation = at;
    let snow = smoothstep(SNOW_LINE - 18.0, SNOW_LINE - 2.0, at.y);
    let Some(mut material) = materials.get_mut(&material.0) else {
        return;
    };
    let day = weather.day();
    let color = haze_color(&look, &day, lightning.flash()) * 2.2 + 0.08 * (0.2 + 0.8 * day.tint.y);
    material.rain = RainUniform {
        color: color.extend(look.rain),
        size: BOX.extend(snow),
        rain_fallen: state.rain.extend(rain_strength(blended)),
        snow_fallen: state.snow.extend(0.0),
        rain_past: (RAIN_FALL - state.motion).extend(0.0),
        snow_past: (SNOW_FALL - state.motion).extend(0.0),
    };
}
