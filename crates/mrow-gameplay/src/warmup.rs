//! Holds the loading screen until the world can actually be drawn. The
//! camera, sky, and nearby land exist behind the loading screen from the
//! start of loading, so the GPU compiles their shaders and pipelines there;
//! loading ends once nothing has been waiting to compile for a run of
//! frames and the ground and cloud textures, prop models and imposters are
//! ready.
//!
//! The loading screen itself needs `prepare_overlay_blit`: Bevy stops a
//! frame until a camera's copy to the window has its pipeline, and one
//! first asked for while loading would wait behind all the world's.

use bevy::{
    core_pipeline::blit::{BlitPipeline, BlitPipelineKey},
    prelude::*,
    render::{
        ExtractSchedule, MainWorld, Render, RenderApp, RenderSystems,
        render_resource::{BlendState, PipelineCache, SpecializedRenderPipelines},
        view::ViewTarget,
    },
};
use mrow_core::state::AppState;

use crate::{
    environment::CloudsReady,
    particles::ParticlesReady,
    terrain::{Imposters, PropAssets, TerrainMaterial},
    textures::Packing,
};

/// Frames in a row everything must be ready before play begins: pipelines
/// are queued only once something drawn needs them, so a single quiet frame
/// is not proof.
const STEADY_FRAMES: u32 = 20;

/// Whether the render world has no pipelines waiting to compile, mirrored
/// from the render world each frame.
#[derive(Resource, Default, PartialEq)]
pub(crate) struct PipelinesIdle(bool);

impl PipelinesIdle {
    pub(crate) fn idle(&self) -> bool {
        self.0
    }
}

/// Frames in a row the world has been ready to draw.
#[derive(Resource, Default)]
pub(crate) struct Warmth(u32);

impl Warmth {
    /// From 0 to 1; falls back to 0 whenever something new has to compile.
    pub(crate) fn share(&self) -> f32 {
        self.0 as f32 / STEADY_FRAMES as f32
    }

    pub(crate) fn ready(&self) -> bool {
        self.0 >= STEADY_FRAMES
    }
}

pub(crate) struct WarmupPlugin;

impl Plugin for WarmupPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PipelinesIdle>()
            .init_resource::<Warmth>()
            .add_systems(OnEnter(AppState::Loading), |mut warmth: ResMut<Warmth>| {
                warmth.0 = 0;
            })
            .add_systems(Update, track_warmth.run_if(in_state(AppState::Loading)));
        if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
            render_app
                .add_systems(ExtractSchedule, mirror_pipelines)
                .add_systems(Render, prepare_overlay_blit.in_set(RenderSystems::Queue));
        }
    }
}

/// Compiles the pipeline that copies a second camera (the loading screen,
/// the HUD) over the first one's image, while the first menu shows. Its key
/// must match the one Bevy's `prepare_view_upscaling_pipelines` asks for.
fn prepare_overlay_blit(
    cache: Res<PipelineCache>,
    blit: Res<BlitPipeline>,
    mut pipelines: ResMut<SpecializedRenderPipelines<BlitPipeline>>,
    views: Query<&ViewTarget>,
    mut done: Local<bool>,
) {
    if *done {
        return;
    }
    let Some(target_format) = views.iter().find_map(ViewTarget::out_texture_view_format) else {
        return;
    };
    let key = BlitPipelineKey {
        target_format,
        blend_state: Some(BlendState::ALPHA_BLENDING),
        samples: 1,
        source_space: None,
    };
    pipelines.specialize(&cache, &blit, key);
    *done = true;
}

fn mirror_pipelines(mut main_world: ResMut<MainWorld>, cache: Res<PipelineCache>) {
    let idle = cache.waiting_pipelines().next().is_none();
    if let Some(mut mirrored) = main_world.get_resource_mut::<PipelinesIdle>() {
        mirrored.set_if_neq(PipelinesIdle(idle));
    }
}

fn track_warmth(
    idle: Res<PipelinesIdle>,
    terrain: Res<TerrainMaterial>,
    clouds: CloudsReady,
    particles: ParticlesReady,
    props: Res<PropAssets>,
    imposters: Res<Imposters>,
    packing: Res<Packing>,
    mut warmth: ResMut<Warmth>,
) {
    if idle.0
        && terrain.textures_ready()
        && clouds.ready()
        && particles.ready()
        && props.ready()
        && imposters.ready()
        && packing.idle()
    {
        warmth.0 += 1;
    } else {
        warmth.0 = 0;
    }
}
