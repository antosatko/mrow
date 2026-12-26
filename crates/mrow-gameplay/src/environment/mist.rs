//! The mist that lies on the water of the Spires and hangs in belts around
//! their shoulders, whatever the weather: a sheet over the whole view whose
//! shader (`mist.wesl`, `mist_air.wesl`) walks each pixel's line of sight through it. That needs the
//! depth of what is behind. On light settings (`GraphicsSettings::fog_banks`)
//! there is just the even haze of `air.rs`.

use bevy::{
    asset::embedded_asset,
    camera::visibility::NoFrustumCulling,
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{
        AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
    },
    shader::{ShaderRef, load_shader_library},
};
use mrow_core::state::AppState;

use super::{Sun, air::mist_light, lightning::Lightning};
use crate::{
    camera::GameplayCamera, draw_order, settings::PlayerSettings, terrain::Terrain, tuning::tune,
    weather::Weather,
};

const SHADER: &str = "embedded://mrow_gameplay/environment/mist.wesl";
/// How far from a crossing's middle its mist can be seen.
const SEEN: f32 = 2400.0;

pub(super) fn plugin(app: &mut App) {
    load_shader_library!(app, "mist_air.wesl");
    embedded_asset!(app, "mist.wesl");
    app.init_resource::<MistUniform>()
        .add_plugins(MaterialPlugin::<MistMaterial>::default());
}

#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub(crate) struct MistMaterial {
    #[uniform(10)]
    mist: MistUniform,
}

/// Most lamps and beams that show in the mist at once, the nearest first;
/// `mist_air.wesl` has the same numbers.
const LAMPS: usize = 40;
const BEAMS: usize = 4;
/// How far away they show.
const LIT: f32 = 800.0;

/// A lamp that glows in the mist about it.
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct MistLamp {
    pub tint: LinearRgba,
    pub strength: f32,
}

/// A beam that shows in the mist, along its entity's -Z.
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct MistBeam {
    pub tint: LinearRgba,
    /// Half its angle.
    pub spread: f32,
    pub length: f32,
}

/// The mist as it is now, also for what is drawn after it; none by default.
#[derive(Resource, Clone, Copy, PartialEq, ShaderType)]
pub(crate) struct MistUniform {
    /// The middle of the Spires, and the way their road runs.
    place: Vec4,
    /// The mist's colour, and how much of it there is, 0 to 1.
    color: Vec4,
    /// The way to the sun, and how strongly it glows through.
    sun: Vec4,
    /// How many lamps and beams there are.
    lights: Vec4,
    /// Where each lamp is and how strong, and its colour.
    lamps: [Vec4; LAMPS],
    tints: [Vec4; LAMPS],
    /// Where each beam starts and how long it is, its way and the cosine of
    /// half its angle, and its colour.
    beams: [Vec4; BEAMS],
    ways: [Vec4; BEAMS],
    shades: [Vec4; BEAMS],
}

impl Default for MistUniform {
    fn default() -> Self {
        Self {
            place: Vec4::ZERO,
            color: Vec4::ZERO,
            sun: Vec4::ZERO,
            lights: Vec4::ZERO,
            lamps: [Vec4::ZERO; LAMPS],
            tints: [Vec4::ZERO; LAMPS],
            beams: [Vec4::ZERO; BEAMS],
            ways: [Vec4::ZERO; BEAMS],
            shades: [Vec4::ZERO; BEAMS],
        }
    }
}

impl Material for MistMaterial {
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
        draw_order::MIST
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
pub(super) struct Mist;

/// One triangle over the whole screen.
pub(super) fn whole_view() -> Mesh {
    let corners = vec![[-1.0, -1.0, 0.0], [3.0, -1.0, 0.0], [-1.0, 3.0, 0.0]];
    Mesh::new(PrimitiveTopology::TriangleList, default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, corners)
        .with_inserted_indices(Indices::U32(vec![0, 1, 2]))
}

pub(super) fn spawn_mist(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<MistMaterial>>,
) {
    commands.spawn((
        Name::new("Mist"),
        Mist,
        Mesh3d(meshes.add(whole_view())),
        MeshMaterial3d(materials.add(MistMaterial { mist: default() })),
        // Drawn through loading, so its shader is compiled before it is
        // needed.
        Visibility::Visible,
        NoFrustumCulling,
        NotShadowCaster,
        NotShadowReceiver,
        DespawnOnExit::<AppState>(AppState::InGame),
    ));
}

pub(super) fn lay_mist(
    terrain: Res<Terrain>,
    weather: Res<Weather>,
    lightning: Res<Lightning>,
    cameras: Query<&GlobalTransform, With<GameplayCamera>>,
    settings: Res<PlayerSettings>,
    suns: Query<&GlobalTransform, With<Sun>>,
    lamps: Query<(&MistLamp, &GlobalTransform)>,
    beams: Query<(&MistBeam, &GlobalTransform)>,
    mut sheets: Query<(&mut Visibility, &MeshMaterial3d<MistMaterial>), With<Mist>>,
    mut materials: ResMut<Assets<MistMaterial>>,
    mut now: ResMut<MistUniform>,
) {
    let (Ok(camera), Ok((mut visibility, material))) = (cameras.single(), sheets.single_mut())
    else {
        return;
    };
    let eye = camera.translation();
    let near = (terrain.height.biomes.crossings(eye.xz(), eye.xz(), SEEN))
        .into_iter()
        .map(|(_, crossing)| crossing)
        .filter(|_| settings.graphics.fog_banks())
        .min_by(|a, b| {
            let away = |at: Vec2| at.distance(eye.xz());
            away(a.center()).total_cmp(&away(b.center()))
        });
    let Some(crossing) = near else {
        visibility.set_if_neq(Visibility::Hidden);
        now.set_if_neq(default());
        return;
    };
    visibility.set_if_neq(Visibility::Visible);
    let look = weather.look();
    let day = weather.day();
    let color = mist_light(&look, &day, lightning.flash());
    let sun = suns.iter().next().map_or(Vec3::Y, |sun| *sun.back());
    let mut mist = MistUniform {
        place: crossing
            .center()
            .extend(crossing.ahead().x)
            .extend(crossing.ahead().y),
        color: color.extend(1.0),
        sun: sun.extend((1.0 - look.gloom).max(0.0) * day.tint.y),
        ..default()
    };
    let gain = tune("mist-lamps", 1.0);
    let lamps = nearest(eye, &lamps);
    for (i, (lamp, place)) in lamps.into_iter().take(LAMPS).enumerate() {
        mist.lamps[i] = place.translation().extend(lamp.strength * gain);
        mist.tints[i] = lamp.tint.to_vec4();
        mist.lights.x += 1.0;
    }
    let gain = tune("mist-beams", 1.0);
    let beams = nearest(eye, &beams);
    for (i, (beam, place)) in beams.into_iter().take(BEAMS).enumerate() {
        mist.beams[i] = place.translation().extend(beam.length);
        mist.ways[i] = place.forward().extend(beam.spread.cos());
        mist.shades[i] = beam.tint.to_vec4() * gain;
        mist.lights.y += 1.0;
    }
    now.set_if_neq(mist);
    if materials.get(material).is_some_and(|now| now.mist != mist)
        && let Some(mut material) = materials.get_mut(material)
    {
        material.mist = mist;
    }
}

/// Lights within `LIT` of `eye`, the nearest first.
pub(super) fn nearest<'a, T: Component>(
    eye: Vec3,
    lights: &'a Query<(&T, &GlobalTransform)>,
) -> Vec<(&'a T, &'a GlobalTransform)> {
    let away = |place: &GlobalTransform| place.translation().distance_squared(eye);
    let mut near: Vec<_> = (lights.iter())
        .filter(|(_, place)| away(place) < LIT * LIT)
        .collect();
    near.sort_by(|a, b| away(a.1).total_cmp(&away(b.1)));
    near
}
