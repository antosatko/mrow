//! Raytraced light for the cinematic look: sunlight, bounced light and
//! reflections by Bevy's Solari, its noise taken off by DLSS Ray
//! Reconstruction. Built only with the `raytracing` feature, and used only
//! where the graphics card can.
//!
//! Solari lights what is drawn deferred, so turning it on also turns every
//! opaque material deferred. What rays hit is a scene of its own
//! (`scene.rs`).

mod copies;
mod finish;
mod lamps;
mod scene;
mod shader;
mod sky;
mod tints;

use bevy::{
    anti_alias::{
        dlss::{
            Dlss, DlssPerfQualityMode, DlssProjectId, DlssRayReconstructionFeature,
            DlssRayReconstructionSupported,
        },
        taa::TemporalAntiAliasing,
    },
    asset::uuid::uuid,
    camera::{CameraMainTextureUsages, Hdr},
    core_pipeline::prepass::DeferredPrepass,
    pbr::{
        ContactShadows, DefaultOpaqueRendererMethod, ScreenSpaceAmbientOcclusion,
        ScreenSpaceReflections,
    },
    prelude::*,
    render::{render_resource::TextureUsages, renderer::RenderDevice},
    solari::prelude::{SolariLighting, SolariPlugins},
};
use mrow_core::state::AppState;

use crate::{
    camera::GameplayCamera,
    environment::{self, SeaMaterial},
    settings::PlayerSettings,
    terrain::{GroundMaterial, ImposterMaterial},
    tuning::{self, tune},
};

pub(crate) use copies::flat_mesh;
pub(crate) use scene::RaySource;
pub(crate) use tints::rays_see;

/// Must be in the app before Bevy's renderer is.
pub fn prepare(app: &mut App) {
    // Names this game to DLSS.
    app.insert_resource(DlssProjectId(uuid!("0c1f5d0e-6d0b-4b52-9a37-5f0a2be0d7c4")));
}

/// Whether light is raytraced now.
#[derive(Resource, Debug, Default, PartialEq)]
pub(crate) struct Raytracing(pub bool);

/// Finding what rays see of materials they do not know (`tints.rs`).
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Tinting;

pub(super) fn plugin(app: &mut App) {
    app.add_plugins(SolariPlugins)
        // Solari's plugin makes it deferred for good; `switch` decides.
        .insert_resource(DefaultOpaqueRendererMethod::forward())
        .init_resource::<Raytracing>()
        .add_plugins((
            finish::plugin,
            scene::plugin,
            lamps::plugin,
            shader::plugin,
            sky::plugin,
        ))
        .add_systems(
            Update,
            (
                switch
                    .after(super::draw_camera)
                    .after(super::cinematic::dress)
                    // Every material turns deferred or back at once.
                    .before(Tinting),
                (share_picture, set_quality, tell_water),
            )
                .chain(),
        )
        // After whatever else may take `DeferredPrepass` off the camera.
        .add_systems(Last, stop_deferring);
}

/// Turns raytracing on and off with the setting, once the game is loaded:
/// the imposters are baked by then, which needs forward drawing.
fn switch(
    settings: Res<PlayerSettings>,
    state: Res<State<AppState>>,
    denoiser: Option<Res<DlssRayReconstructionSupported>>,
    device: Option<Res<RenderDevice>>,
    added: Query<(), Added<GameplayCamera>>,
    cameras: Query<Entity, With<GameplayCamera>>,
    mut on: ResMut<Raytracing>,
    mut method: ResMut<DefaultOpaqueRendererMethod>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    (mut grounds, mut imposters): (
        ResMut<Assets<GroundMaterial>>,
        ResMut<Assets<ImposterMaterial>>,
    ),
    mut commands: Commands,
) {
    let able = denoiser.is_some()
        && device.is_some_and(|device| {
            device
                .features()
                .contains(SolariPlugins::required_wgpu_features())
        });
    let wanted = settings.graphics.cinematic && able && *state.get() == AppState::InGame;
    let turned = on.0 != wanted;
    if turned {
        info!("Raytracing {}", if wanted { "on" } else { "off" });
        on.0 = wanted;
        if wanted {
            method.set_to_deferred();
        } else {
            method.set_to_forward();
        }
        // What is iterated so is prepared again, for the other way of drawing.
        materials.iter_mut().for_each(drop);
        grounds.iter_mut().for_each(drop);
        imposters.iter_mut().for_each(drop);
    }
    if !turned && !settings.is_changed() && added.is_empty() {
        return;
    }
    for camera in &cameras {
        let mut camera = commands.entity(camera);
        if wanted {
            // DLSS smooths edges itself, and rays find the occlusion.
            camera
                .remove::<(
                    TemporalAntiAliasing,
                    ScreenSpaceAmbientOcclusion,
                    ContactShadows,
                )>()
                .insert_if_new((
                    SolariLighting::default(),
                    Dlss::<DlssRayReconstructionFeature> {
                        // At full resolution: grass knows no upscaling.
                        perf_quality_mode: DlssPerfQualityMode::Dlaa,
                        ..default()
                    },
                ));
        } else if turned {
            camera
                .remove::<(SolariLighting, Dlss<DlssRayReconstructionFeature>)>()
                .insert(Deferring(LINGER));
        }
    }
}

/// Frames a camera goes on drawing deferred after raytracing ends. Bevy
/// panics at a material still prepared for that when the camera has stopped,
/// and some may take more than a frame to be prepared again.
const LINGER: u32 = 30;

#[derive(Component)]
struct Deferring(u32);

fn stop_deferring(
    on: Res<Raytracing>,
    mut cameras: Query<(Entity, &mut Deferring, Has<ScreenSpaceReflections>)>,
    mut commands: Commands,
) {
    // Bevy's own reflections need it too, then it stays.
    for (camera, mut left, mirrors) in &mut cameras {
        left.0 = left.0.saturating_sub(1);
        let mut camera = commands.entity(camera);
        if on.0 || mirrors {
            camera.remove::<Deferring>().insert(DeferredPrepass);
        } else if left.0 == 0 {
            camera.remove::<(Deferring, DeferredPrepass)>();
        } else {
            camera.insert(DeferredPrepass);
        }
    }
}

/// Lets Solari write to the picture. The interface's camera draws over the
/// same one, and Bevy shares it only between cameras that use it alike.
fn share_picture(on: Res<Raytracing>, mut cameras: Query<&mut CameraMainTextureUsages, With<Hdr>>) {
    let mut usages = CameraMainTextureUsages::default();
    if on.0 {
        usages = usages.with(TextureUsages::STORAGE_BINDING);
    }
    for mut camera in &mut cameras {
        if camera.0 != usages.0 {
            *camera = usages;
        }
    }
}

fn tell_water(on: Res<Raytracing>, mut waters: ResMut<Assets<SeaMaterial>>) {
    environment::tell_water(on.0, &mut waters);
}

/// How hard Solari works, in numbers to try out (`tuning.rs`).
fn set_quality(mut seen: Local<Option<u32>>, mut cameras: Query<&mut SolariLighting>) {
    let changes = tuning::changes();
    let added = cameras.iter_mut().any(|solari| solari.is_added());
    if *seen == Some(changes) && !added {
        return;
    }
    *seen = Some(changes);
    let whole = |name, usual: u32| tune(name, usual as f32).max(1.0) as u32;
    for mut solari in &mut cameras {
        let usual = SolariLighting::default();
        // Reusing light between pixels blackens grass, whose normals all differ.
        solari.restir = tune("restir", 0.0) > 0.0;
        solari.primary_di_samples = whole("light-samples", usual.primary_di_samples);
        solari.max_bounces = whole("bounces", usual.max_bounces);
        solari.world_cache_max_gi_ray_distance =
            tune("bounce-reach", usual.world_cache_max_gi_ray_distance);
        solari.world_cache_position_base_cell_size =
            tune("cache-cell", usual.world_cache_position_base_cell_size);
    }
}
