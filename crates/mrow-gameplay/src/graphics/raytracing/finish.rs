//! What Solari leaves out of its light (`finish.wesl`): point and spot
//! lights, and the fog of the air. A full-screen pass over the opaque
//! picture, with the pipeline of Bevy's own deferred lighting, which does not
//! run while Solari does.

use bevy::{
    asset::{embedded_asset, load_embedded_asset},
    core_pipeline::{
        Core3d, Core3dSystems, FullscreenShader,
        core_3d::{main_opaque_pass_3d, main_transparent_pass_3d},
    },
    pbr::{
        MeshPipelineKey, MeshViewBindGroup, ViewKeyCache, deferred::DeferredLightingLayout,
        main_transmissive_pass_3d,
    },
    platform::collections::HashMap,
    prelude::*,
    render::{
        Render, RenderApp, RenderStartup, RenderSystems,
        render_resource::{
            BlendState, CachedRenderPipelineId, PipelineCache, RenderPassDescriptor,
            SpecializedRenderPipeline,
        },
        renderer::{RenderContext, ViewQuery},
        view::{ExtractedView, ViewTarget},
    },
    shader::ShaderDefVal,
    solari::prelude::SolariLighting,
};

pub(super) fn plugin(app: &mut App) {
    embedded_asset!(app, "finish.wesl");
    let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
        return;
    };
    render_app
        .add_systems(RenderStartup, setup)
        .add_systems(Render, prepare.in_set(RenderSystems::Prepare))
        .add_systems(
            Core3d,
            finish
                .after(main_opaque_pass_3d)
                .before(main_transmissive_pass_3d)
                .before(main_transparent_pass_3d)
                .in_set(Core3dSystems::MainPass),
        );
}

#[derive(Resource)]
struct Finish {
    shader: Handle<Shader>,
    pipelines: HashMap<MeshPipelineKey, CachedRenderPipelineId>,
}

#[derive(Component)]
struct FinishPipeline(CachedRenderPipelineId);

fn setup(assets: Res<AssetServer>, mut commands: Commands) {
    commands.insert_resource(Finish {
        shader: load_embedded_asset!(assets.as_ref(), "finish.wesl"),
        pipelines: HashMap::default(),
    });
}

fn prepare(
    views: Query<(Entity, &ExtractedView), With<SolariLighting>>,
    keys: Res<ViewKeyCache>,
    lighting: Option<Res<DeferredLightingLayout>>,
    fullscreen: Res<FullscreenShader>,
    cache: Res<PipelineCache>,
    mut finish: ResMut<Finish>,
    mut commands: Commands,
) {
    let Some(lighting) = lighting else {
        return;
    };
    let Finish { shader, pipelines } = &mut *finish;
    for (view, extracted) in &views {
        let Some(key) = keys.get(&extracted.retained_view_entity) else {
            continue;
        };
        let id = *pipelines.entry(*key).or_insert_with(|| {
            let mut pipeline = lighting.specialize(*key);
            pipeline.label = Some("raytracing_finish".into());
            // The last group only says which pixels Bevy's own pass lights.
            pipeline.layout.truncate(2);
            pipeline.vertex = fullscreen.to_vertex_state();
            pipeline.depth_stencil = None;
            if let Some(fragment) = &mut pipeline.fragment {
                fragment.shader = shader.clone();
                fragment
                    .shader_defs
                    .retain(|def| *def != ShaderDefVal::from("STANDARD_MATERIAL_CLEARCOAT"));
                for target in fragment.targets.iter_mut().flatten() {
                    target.blend = Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING);
                }
            }
            cache.queue_render_pipeline(pipeline)
        });
        commands.entity(view).insert(FinishPipeline(id));
    }
}

fn finish(
    view: ViewQuery<(&MeshViewBindGroup, &ViewTarget, &FinishPipeline), With<SolariLighting>>,
    cache: Res<PipelineCache>,
    mut context: RenderContext,
) {
    let (bindings, target, pipeline) = view.into_inner();
    let Some(pipeline) = cache.get_render_pipeline(pipeline.0) else {
        return;
    };
    let mut pass = context.begin_tracked_render_pass(RenderPassDescriptor {
        label: Some("raytracing_finish"),
        color_attachments: &[Some(target.get_color_attachment())],
        ..default()
    });
    pass.set_render_pipeline(pipeline);
    pass.set_bind_group(0, &bindings.main, &bindings.main_offsets);
    pass.set_bind_group(1, &bindings.binding_array, &[]);
    pass.draw(0..3, 0..1);
}
