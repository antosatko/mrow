//! The cinematic look (`GraphicsSettings::cinematic`): what a film camera and
//! real air add to the picture. Sunbeams, an eye that adapts, contact
//! shadows, lens effects, and focus while the camera flies free.

use avian3d::prelude::*;
use bevy::{
    curve::cubic_splines::LinearSpline,
    light::{FogVolume, VolumetricFog, VolumetricLight},
    math::vec2,
    pbr::ContactShadows,
    post_process::{
        auto_exposure::{AutoExposure, AutoExposureCompensationCurve, AutoExposurePlugin},
        dof::{DepthOfField, DepthOfFieldMode},
        effect_stack::{ChromaticAberration, Vignette},
    },
    prelude::*,
};
use mrow_core::state::AppState;

use crate::{
    camera::{Freecam, GameplayCamera},
    environment::Sun,
    settings::PlayerSettings,
    tuning::tune,
};

/// Size of the air that shows sunbeams, in metres, about as far as the sun's
/// shadows reach.
const AIR: Vec3 = Vec3::new(900.0, 260.0, 900.0);
/// How thick that air is, per metre.
const AIR_DENSITY: f32 = 0.0002;
/// The picture's usual brightness, in log2 of luminance, which the exposure
/// leaves alone.
const USUAL: f32 = -1.2;
/// The share of a difference from `USUAL` that stays: storms remain darker
/// than sunshine.
const KEPT: f32 = 0.65;
/// How far off the picture may focus, in metres.
const FARTHEST_FOCUS: f32 = 400.0;
/// How fast the focus moves, per second.
const FOCUS_EASE: f32 = 5.0;

/// The air around the camera that sunbeams show in.
#[derive(Component)]
pub(super) struct Beams;

pub(super) fn plugin(app: &mut App) {
    app.add_plugins(AutoExposurePlugin).add_systems(
        Update,
        (dress, move_air, focus)
            .chain()
            .run_if(in_state(AppState::InGame).or_else(in_state(AppState::Loading))),
    );
}

/// Gives the camera, the sun and the air the look, or takes it off them.
pub(super) fn dress(
    settings: Res<PlayerSettings>,
    added: Query<(), Or<(Added<GameplayCamera>, Added<Sun>)>>,
    cameras: Query<Entity, With<GameplayCamera>>,
    mut suns: Query<(Entity, &mut DirectionalLight), With<Sun>>,
    air: Query<Entity, With<Beams>>,
    mut curves: ResMut<Assets<AutoExposureCompensationCurve>>,
    mut commands: Commands,
) {
    if !settings.is_changed() && added.is_empty() {
        return;
    }
    let on = settings.graphics.cinematic;
    for (sun, mut light) in &mut suns {
        if light.contact_shadows_enabled != on {
            light.contact_shadows_enabled = on;
        }
        if on {
            commands.entity(sun).insert(VolumetricLight);
        } else {
            commands.entity(sun).remove::<VolumetricLight>();
        }
    }
    if !on {
        for air in &air {
            commands.entity(air).despawn();
        }
        for camera in &cameras {
            commands.entity(camera).remove::<(
                ContactShadows,
                VolumetricFog,
                AutoExposure,
                ChromaticAberration,
                Vignette,
            )>();
        }
        return;
    }
    if air.is_empty() {
        commands.spawn((
            Name::new("Sunlit air"),
            Beams,
            FogVolume {
                density_factor: AIR_DENSITY,
                absorption: 0.0,
                scattering: 1.0,
                scattering_asymmetry: 0.7,
                ..default()
            },
            Transform::from_scale(AIR),
            DespawnOnExit::<AppState>(AppState::InGame),
        ));
    }
    for camera in &cameras {
        commands.entity(camera).insert((
            ContactShadows {
                linear_steps: 24,
                thickness: 0.15,
                length: 0.5,
            },
            VolumetricFog {
                // The sky's own haze already stands for what is not sunbeams.
                ambient_intensity: 0.0,
                // Smoothed out by TAA.
                jitter: 4.0,
                step_count: 96,
                ..default()
            },
            AutoExposure {
                filter: 0.1..=0.95,
                compensation_curve: adaptation(&mut curves),
                ..default()
            },
            ChromaticAberration {
                intensity: 0.002,
                ..default()
            },
            Vignette {
                intensity: 0.25,
                ..default()
            },
        ));
    }
}

/// Exposure that makes up for part of what the picture is brighter or darker
/// than usual.
fn adaptation(
    curves: &mut Assets<AutoExposureCompensationCurve>,
) -> Handle<AutoExposureCompensationCurve> {
    let kept = |luminance: f32| {
        vec2(
            luminance,
            tune("usual", USUAL) + (luminance - tune("usual", USUAL)) * KEPT,
        )
    };
    match AutoExposureCompensationCurve::from_curve(LinearSpline::new([kept(-8.0), kept(8.0)])) {
        Ok(curve) => curves.add(curve),
        Err(error) => {
            warn!("No exposure curve: {error}");
            Handle::default()
        }
    }
}

fn move_air(
    cameras: Query<&Transform, (With<GameplayCamera>, Without<Beams>)>,
    mut air: Query<&mut Transform, With<Beams>>,
) {
    let Ok(camera) = cameras.single() else {
        return;
    };
    for mut air in &mut air {
        if air.translation != camera.translation {
            air.translation = camera.translation;
        }
    }
}

/// Focuses the free camera on what is in the middle of the picture. Driving
/// needs everything sharp.
fn focus(
    settings: Res<PlayerSettings>,
    freecam: Res<Freecam>,
    time: Res<Time<Real>>,
    spatial: SpatialQuery,
    mut cameras: Query<(Entity, &Transform, Option<&mut DepthOfField>), With<GameplayCamera>>,
    mut commands: Commands,
) {
    let on = settings.graphics.cinematic && freecam.flying();
    for (camera, place, lens) in &mut cameras {
        if !on {
            if lens.is_some() {
                commands.entity(camera).remove::<DepthOfField>();
            }
            continue;
        }
        let seen = spatial
            .cast_ray(
                place.translation,
                place.forward(),
                FARTHEST_FOCUS,
                true,
                &SpatialQueryFilter::default(),
            )
            .map_or(FARTHEST_FOCUS, |hit| hit.distance.max(0.3));
        match lens {
            Some(mut lens) => {
                // Evenly by eye: as fast from 1 m to 2 m as from 100 to 200.
                let ease = 1.0 - (-FOCUS_EASE * time.delta_secs()).exp();
                let step = (seen / lens.focal_distance).powf(ease);
                lens.focal_distance *= step;
            }
            None => {
                commands.entity(camera).insert(DepthOfField {
                    mode: DepthOfFieldMode::Bokeh,
                    focal_distance: seen,
                    aperture_f_stops: 0.4,
                    max_circle_of_confusion_diameter: 28.0,
                    max_depth: 1000.0,
                    ..default()
                });
            }
        }
    }
}
