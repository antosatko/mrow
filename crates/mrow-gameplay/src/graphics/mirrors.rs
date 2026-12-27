//! Screen-space reflections (`GraphicsSettings::screen_reflections`) on wet
//! roads, mud, car paint and whatever else is smooth, and the deferred drawing
//! they need. Water mirrors the screen by itself (`environment/sea.wesl`).

use bevy::{
    anti_alias::fxaa::Fxaa,
    core_pipeline::prepass::{DeferredPrepass, DepthPrepass},
    pbr::{DefaultOpaqueRendererMethod, ScreenSpaceReflections},
    prelude::*,
    shader::{Shader, Source},
};

use crate::{
    camera::GameplayCamera,
    car::preview::PreviewCamera,
    settings::PlayerSettings,
    terrain::{GroundMaterial, ImposterMaterial, WindMaterial},
    tuning::tune,
};

/// Whether opaque things are drawn deferred, for these reflections or for
/// raytracing.
#[derive(Resource, Default, PartialEq)]
struct Deferred(bool);

/// Frames a camera goes on drawing deferred after that was switched off. Bevy
/// panics at a material still prepared for it on a camera that no longer does.
#[derive(Component)]
struct Leaving(u32);

const LEAVING: u32 = 30;

/// Bevy's shader of the reflections, and the line after which it should leave
/// alone what is too rough or too smooth. It does not, and what the lighting
/// pass gave the sky's reflection already gets it a second time: grass turned
/// grey, and paint blotchy where its roughness crosses the limit.
const SHADER: &str = "embedded://bevy_pbr/ssr.wesl";
const AFTER: &str = "let perceptual_roughness = pbr_input.material.perceptual_roughness;";
const LEAVE_ALONE: &str = "
    if (perceptual_roughness > ssr_settings.max_perceptual_roughness
        || perceptual_roughness < ssr_settings.min_perceptual_roughness) {
        return fragment;
    }";

pub(super) fn plugin(app: &mut App) {
    // After `Update`, where raytracing switches on and off: it draws deferred
    // too, and this has the last word on how things are drawn.
    app.init_resource::<Deferred>()
        .add_systems(PostUpdate, ((leave, mirror).chain(), mend));
    redraw_with_mirrors::<StandardMaterial>(app);
    redraw_with_mirrors::<GroundMaterial>(app);
    redraw_with_mirrors::<ImposterMaterial>(app);
    redraw_with_mirrors::<WindMaterial>(app);
}

/// Has materials of this kind follow when drawing turns deferred or back.
pub(crate) fn redraw_with_mirrors<M: Material>(app: &mut App) {
    app.add_systems(
        PostUpdate,
        // What is iterated so is prepared again, for the other way of drawing.
        (|mut materials: ResMut<Assets<M>>| materials.iter_mut().for_each(drop))
            .after(mirror)
            .run_if(resource_exists_and_changed::<Deferred>),
    );
}

fn mirror(
    settings: Res<PlayerSettings>,
    #[cfg(feature = "raytracing")] rays: Res<super::raytracing::Raytracing>,
    mut method: ResMut<DefaultOpaqueRendererMethod>,
    mut deferred: ResMut<Deferred>,
    added: Query<(), Or<(Added<GameplayCamera>, Added<PreviewCamera>)>>,
    cameras: Query<(Entity, Has<DeferredPrepass>), With<GameplayCamera>>,
    previews: Query<(Entity, Has<DeferredPrepass>), With<PreviewCamera>>,
    mut commands: Commands,
) {
    #[cfg(feature = "raytracing")]
    let raytraced = rays.0;
    #[cfg(not(feature = "raytracing"))]
    let raytraced = false;
    if !settings.is_changed() && !method.is_changed() && added.is_empty() {
        return;
    }
    let mirrored = settings.graphics.screen_reflections && !raytraced;
    let wanted = mirrored || raytraced;
    if wanted {
        method.set_to_deferred();
    } else {
        method.set_to_forward();
    }
    deferred.set_if_neq(Deferred(wanted));
    for (camera, drawn_deferred) in &cameras {
        let mut camera = commands.entity(camera);
        if mirrored {
            camera
                .remove::<Leaving>()
                .insert((DeferredPrepass, reflections()));
        } else {
            camera.remove::<ScreenSpaceReflections>();
            if raytraced {
                camera.remove::<Leaving>();
            } else if drawn_deferred {
                camera.insert(Leaving(LEAVING));
            }
        }
    }
    // It gets no reflections, but draws the same materials, which a camera
    // that is not deferred would miss.
    for (camera, drawn_deferred) in &previews {
        let mut camera = commands.entity(camera);
        if wanted {
            camera.remove::<Leaving>().insert((
                DepthPrepass,
                DeferredPrepass,
                Msaa::Off,
                Fxaa::default(),
            ));
        } else if drawn_deferred {
            camera.insert(Leaving(LEAVING));
        }
    }
}

/// Adds `LEAVE_ALONE` to Bevy's shader once that is loaded.
fn mend(mut done: Local<bool>, server: Res<AssetServer>, mut shaders: ResMut<Assets<Shader>>) {
    if *done {
        return;
    }
    let Some(handle) = server.get_handle::<Shader>(SHADER) else {
        return;
    };
    let Some(mut shader) = shaders.get_mut(&handle) else {
        return;
    };
    *done = true;
    let mended = match &shader.source {
        Source::Wesl(text) if text.matches(AFTER).count() == 1 => {
            text.replace(AFTER, &format!("{AFTER}{LEAVE_ALONE}"))
        }
        _ => {
            error!("Bevy's {SHADER} has changed: check whether it still needs mending");
            return;
        }
    };
    shader.source = Source::Wesl(mended.into());
}

fn leave(mut cameras: Query<(Entity, &mut Leaving, Has<PreviewCamera>)>, mut commands: Commands) {
    for (camera, mut left, preview) in &mut cameras {
        left.0 = left.0.saturating_sub(1);
        if left.0 > 0 {
            continue;
        }
        let mut camera = commands.entity(camera);
        camera.remove::<(Leaving, DeferredPrepass)>();
        if preview {
            camera
                .remove::<(DepthPrepass, Fxaa)>()
                .insert(Msaa::default());
        }
    }
}

/// Set for a wide landscape, in numbers to try out (`tuning.rs`).
fn reflections() -> ScreenSpaceReflections {
    ScreenSpaceReflections {
        // Bevy takes the sky's reflection off see-through things in this range
        // without giving them another, so it starts above glass (0.1). Gloss
        // paint is 0.12, a wet road 0.16.
        min_perceptual_roughness: 0.105..0.12,
        max_perceptual_roughness: 0.45..0.6,
        // How deep what is seen is taken to be, in metres.
        thickness: tune("mirror-depth", 1.5),
        linear_steps: tune("mirror-steps", 24.0).max(1.0) as u32,
        // Closer steps near the surface, where most of what it mirrors is.
        linear_march_exponent: 2.0,
        edge_fadeout: 0.0..0.08,
        ..default()
    }
}
