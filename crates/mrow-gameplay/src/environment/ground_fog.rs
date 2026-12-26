//! The fog that lies low on the pools of the swamps, thick from dusk to dawn
//! and thin by day: a sheet over the whole view whose shader
//! (`ground_fog.wesl`) walks each pixel's line of sight through it. The
//! nearest `MistLamp`s, such as fireflies, light it from within, and beams of
//! the moon or the sun fall into it through gaps in the clouds and trees. Like the
//! mist of the Spires (`mist.rs`) it needs the depth of what is behind, and
//! is left out on light settings (`GraphicsSettings::fog_banks`).

use bevy::{
    asset::embedded_asset,
    camera::visibility::NoFrustumCulling,
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::MeshVertexBufferLayoutRef,
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{
        AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
    },
    shader::ShaderRef,
};
use mrow_core::state::AppState;

use crate::settings::PlayerSettings;

use super::{
    Sun,
    air::{daylight, fog_light},
    lightning::Lightning,
    mist::{MistLamp, nearest, whole_view},
};
use crate::{
    camera::GameplayCamera,
    terrain::{CHUNK_SIZE, Feature, Terrain},
    tuning::tune,
    weather::Weather,
};

const SHADER: &str = "embedded://mrow_gameplay/environment/ground_fog.wesl";
/// Most pools with fog at once, and lamps in it, those that show most;
/// `ground_fog.wesl` has the same numbers.
const POOLS: usize = 12;
const LAMPS: usize = 12;
/// How far from the eye there is fog, in metres.
const SEEN: f32 = 220.0;
/// Share of the night's fog there is by day, and that rain washes out.
const BY_DAY: f32 = 0.1;
const WASHED: f32 = 0.6;
/// How strongly beams show at night, and by day, when there is far more light.
const BEAMS: (f32, f32) = (9.0, 0.35);

pub(super) fn plugin(app: &mut App) {
    embedded_asset!(app, "ground_fog.wesl");
    app.add_plugins(MaterialPlugin::<FogMaterial>::default());
}

#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub(crate) struct FogMaterial {
    #[uniform(0)]
    fog: FogUniform,
}

#[derive(Clone, Copy, Default, PartialEq, ShaderType)]
struct FogUniform {
    /// The fog's colour, and how much of it there is, 0 to 1.
    color: Vec4,
    /// How many pools and lamps there are, how strongly it takes their light,
    /// and how far it is drawn.
    many: Vec4,
    /// The way to the moon or the sun, and its light in the beams.
    moon: Vec4,
    moonlight: Vec4,
    /// Middle, radius and water level of each pool.
    pools: [Vec4; POOLS],
    /// Where each lamp is and how strong, and its colour.
    lamps: [Vec4; LAMPS],
    tints: [Vec4; LAMPS],
}

impl Material for FogMaterial {
    fn vertex_shader() -> ShaderRef {
        SHADER.into()
    }

    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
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
pub(super) struct GroundFog;

pub(super) fn spawn_fog(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<FogMaterial>>,
) {
    commands.spawn((
        Name::new("Ground fog"),
        GroundFog,
        Mesh3d(meshes.add(whole_view())),
        MeshMaterial3d(materials.add(FogMaterial { fog: default() })),
        // Drawn through loading, so its shader is compiled before it is
        // needed.
        Visibility::Visible,
        NoFrustumCulling,
        NotShadowCaster,
        NotShadowReceiver,
        DespawnOnExit::<AppState>(AppState::InGame),
    ));
}

/// The marsh pools about `eye`, the nearest first.
fn pools(terrain: &Terrain, eye: Vec2) -> Vec<Vec4> {
    // A pool is listed in every cell it shapes, well beyond its shore.
    let cell = |at: Vec2| (at / CHUNK_SIZE).floor().as_ivec2();
    let (low, high) = (cell(eye - SEEN * 0.6), cell(eye + SEEN * 0.6));
    let mut pools: Vec<Vec4> = Vec::new();
    for x in low.x..=high.x {
        for z in low.y..=high.y {
            for feature in terrain.height.water_features(IVec2::new(x, z)).iter() {
                let Feature::Pool(pool) = feature else {
                    continue;
                };
                let place = Vec4::new(pool.center.x, pool.center.y, pool.radius, pool.level);
                if !pools.contains(&place) {
                    pools.push(place);
                }
            }
        }
    }
    let away = |pool: &Vec4| pool.xy().distance(eye) - pool.z;
    pools.retain(|pool| away(pool) < SEEN);
    pools.sort_by(|a, b| away(a).total_cmp(&away(b)));
    pools.truncate(POOLS);
    pools
}

pub(super) fn lay_fog(
    terrain: Res<Terrain>,
    weather: Res<Weather>,
    lightning: Res<Lightning>,
    cameras: Query<&GlobalTransform, With<GameplayCamera>>,
    settings: Res<PlayerSettings>,
    suns: Query<&GlobalTransform, With<Sun>>,
    lamps: Query<(&MistLamp, &GlobalTransform)>,
    mut sheets: Query<
        (
            &mut Transform,
            &mut Visibility,
            &MeshMaterial3d<FogMaterial>,
        ),
        With<GroundFog>,
    >,
    mut materials: ResMut<Assets<FogMaterial>>,
) {
    let (Ok(camera), Ok((mut sheet, mut visibility, material))) =
        (cameras.single(), sheets.single_mut())
    else {
        return;
    };
    let eye = camera.translation();
    let (look, day) = (weather.look(), weather.day());
    let much = (BY_DAY + (1.0 - BY_DAY) * day.night)
        * (1.0 - WASHED * look.rain)
        * tune("ground-fog", 1.0);
    let pools = if settings.graphics.fog_banks() && much > 0.0 {
        pools(&terrain, eye.xz())
    } else {
        Vec::new()
    };
    if pools.is_empty() {
        visibility.set_if_neq(Visibility::Hidden);
        return;
    }
    visibility.set_if_neq(Visibility::Visible);
    // Sorted as if behind the camera, so it is drawn over water, but before
    // the particles.
    sheet.translation = eye - camera.forward() * 61.0;
    let moon = suns.iter().next().map_or(Vec3::Y, |sun| *sun.back());
    let beams = BEAMS.1 + (BEAMS.0 - BEAMS.1) * day.night;
    let moonlight = daylight(&weather, &lightning).0 * beams * tune("moonbeams", 1.0);
    let mut fog = FogUniform {
        moon: moon.extend(0.0),
        moonlight: moonlight.extend(0.0),
        color: fog_light(&look, &day, lightning.flash()).extend(much),
        many: Vec4::new(pools.len() as f32, 0.0, tune("ground-fog-glow", 1.0), SEEN),
        ..default()
    };
    fog.pools[..pools.len()].copy_from_slice(&pools);
    let mut lit = nearest(eye, &lamps);
    lit.retain(|(lamp, _)| lamp.strength > 0.0);
    // A great swarm far off shows more than a mushroom nearby.
    let shows = |(lamp, place): &(&MistLamp, &GlobalTransform)| {
        lamp.strength / (1.0 + place.translation().distance_squared(eye) / 900.0)
    };
    lit.sort_by(|a, b| shows(b).total_cmp(&shows(a)));
    for (i, (lamp, place)) in lit.into_iter().take(LAMPS).enumerate() {
        fog.lamps[i] = place.translation().extend(lamp.strength);
        fog.tints[i] = lamp.tint.to_vec4();
        fog.many.y += 1.0;
    }
    if materials.get(material).is_some_and(|now| now.fog != fog)
        && let Some(mut material) = materials.get_mut(material)
    {
        material.fog = fog;
    }
}
