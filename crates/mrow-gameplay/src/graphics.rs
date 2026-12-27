//! `GraphicsSettings`: how the picture is drawn, its presets, and the systems
//! that apply it to the camera, the sun's shadows, the grass and the window.

mod cinematic;
mod mirrors;
#[cfg(feature = "raytracing")]
mod raytracing;

use std::ops::RangeInclusive;

use bevy::{
    anti_alias::{
        contrast_adaptive_sharpening::ContrastAdaptiveSharpening,
        fxaa::Fxaa,
        smaa::{Smaa, SmaaPreset},
        taa::TemporalAntiAliasing,
    },
    asset::RenderAssetUsages,
    camera::Exposure,
    core_pipeline::prepass::MotionVectorPrepass,
    light::{
        AtmosphereEnvironmentMapLight, CascadeShadowConfig, CascadeShadowConfigBuilder,
        DirectionalLightShadowMap,
    },
    pbr::{
        ScreenSpaceAmbientOcclusion, ScreenSpaceAmbientOcclusionQualityLevel,
        ScreenSpaceTransmission,
    },
    post_process::{bloom::Bloom, motion_blur::MotionBlur},
    prelude::*,
    render::view::{ColorGrading, ColorGradingGlobal, ColorGradingSection},
    window::{MonitorSelection, PresentMode, PrimaryWindow, WindowMode},
};

use crate::{camera::GameplayCamera, environment::Sun, settings::PlayerSettings};

pub(crate) use mirrors::redraw_with_mirrors;
#[cfg(feature = "raytracing")]
pub use raytracing::prepare as prepare_raytracing;
#[cfg(feature = "raytracing")]
pub(crate) use raytracing::{RaySource, flat_mesh, rays_see};

/// Where meshes built in code are kept: on the graphics card, and for
/// raytracing also here, where they are copied from.
pub(crate) const BUILT_MESH: RenderAssetUsages = if cfg!(feature = "raytracing") {
    RenderAssetUsages::all()
} else {
    RenderAssetUsages::RENDER_WORLD
};

/// How many terrain chunks are kept around the car in each direction.
pub const VIEW_DISTANCE_RANGE: RangeInclusive<f32> = 3.0..=12.0;
/// In metres. bevy_grass draws at most 256 fields, which the longest fills.
pub const GRASS_DISTANCE_RANGE: RangeInclusive<f32> = 50.0..=350.0;
// Percent of the usual.
pub const GRASS_DENSITY_RANGE: RangeInclusive<f32> = 10.0..=150.0;
pub const SHARPENING_RANGE: RangeInclusive<f32> = 0.0..=100.0;
pub const MOTION_BLUR_RANGE: RangeInclusive<f32> = 0.0..=100.0;
/// Percent of the window's pixels the 3D view is drawn at (`render_scale.rs`).
pub const RENDER_SCALE_RANGE: RangeInclusive<f32> = 50.0..=100.0;
/// Field of view at rest, in degrees; speed widens it.
pub const FIELD_OF_VIEW_RANGE: RangeInclusive<f32> = 45.0..=95.0;
// Percent, 100 being as designed.
pub const BRIGHTNESS_RANGE: RangeInclusive<f32> = 50.0..=200.0;
pub const GAMMA_RANGE: RangeInclusive<f32> = 70.0..=140.0;
pub const CONTRAST_RANGE: RangeInclusive<f32> = 70.0..=130.0;
pub const SATURATION_RANGE: RangeInclusive<f32> = 0.0..=150.0;

/// How bright the picture is, in EV100 (lower is brighter). By the book
/// sunlight is 15, but that is for sunlit white; our grass and the sky came
/// out dark and grey.
const EXPOSURE: f32 = 13.7;
/// How much stronger than real the colours are, before and after the
/// tonemapper, which takes some of them away.
const SATURATION: (f32, f32) = (1.12, 1.15);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AntiAliasing {
    Off,
    Fxaa,
    Smaa,
    /// Also takes the noise off ambient occlusion and the shimmer off grass.
    #[default]
    Taa,
}

impl AntiAliasing {
    pub const ALL: [Self; 4] = [Self::Off, Self::Fxaa, Self::Smaa, Self::Taa];

    pub const fn key(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Fxaa => "fxaa",
            Self::Smaa => "smaa",
            Self::Taa => "taa",
        }
    }
}

/// How well an effect is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quality {
    Off,
    Low,
    Medium,
    High,
    Ultra,
}

impl Quality {
    pub const ALL: [Self; 5] = [Self::Off, Self::Low, Self::Medium, Self::High, Self::Ultra];
    /// For what cannot be turned off.
    pub const ON: [Self; 4] = [Self::Low, Self::Medium, Self::High, Self::Ultra];

    pub const fn key(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Ultra => "ultra",
        }
    }
}

/// A ready-made set of everything that trades looks for speed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    Low,
    Medium,
    High,
    Ultra,
    /// For looking at, not for speed.
    Cinematic,
}

impl Preset {
    pub const ALL: [Self; 5] = [
        Self::Low,
        Self::Medium,
        Self::High,
        Self::Ultra,
        Self::Cinematic,
    ];

    pub const fn key(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Ultra => "ultra",
            Self::Cinematic => "cinematic",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GraphicsSettings {
    // What a preset sets.
    pub antialiasing: AntiAliasing,
    pub ambient_occlusion: Quality,
    pub shadows: Quality,
    pub bloom: bool,
    pub view_distance: f32,
    /// Grass and crops are drawn at all.
    pub grass: bool,
    pub grass_distance: f32,
    pub grass_density: f32,
    pub grass_shadows: bool,
    /// How fine the sky's reflection map is, which also lights the scene.
    /// It is drawn again every frame. Never `Off`.
    pub reflections: Quality,
    /// What is smooth mirrors what is on the screen (`graphics/mirrors.rs`).
    pub screen_reflections: bool,
    /// Sunbeams, adapting exposure and a film camera's lens
    /// (`graphics/cinematic.rs`).
    pub cinematic: bool,
    // What is a matter of taste or of the screen.
    pub raindrops: bool,
    pub sharpening: f32,
    pub motion_blur: f32,
    /// Percent of the window's resolution the 3D view is drawn at; the
    /// interface stays sharp.
    pub render_scale: f32,
    pub field_of_view: f32,
    pub brightness: f32,
    pub gamma: f32,
    pub contrast: f32,
    pub saturation: f32,
    pub fullscreen: bool,
    pub vsync: bool,
}

impl Default for GraphicsSettings {
    fn default() -> Self {
        Self {
            antialiasing: AntiAliasing::Taa,
            ambient_occlusion: Quality::Low,
            shadows: Quality::Medium,
            bloom: true,
            view_distance: 12.0,
            grass: true,
            grass_distance: 150.0,
            grass_density: 70.0,
            grass_shadows: true,
            reflections: Quality::High,
            screen_reflections: true,
            cinematic: false,
            raindrops: true,
            sharpening: 20.0,
            motion_blur: 10.0,
            render_scale: 100.0,
            field_of_view: 62.0,
            brightness: 100.0,
            gamma: 100.0,
            contrast: 100.0,
            saturation: 100.0,
            fullscreen: true,
            vsync: true,
        }
    }
}

impl GraphicsSettings {
    /// These settings with everything `preset` covers as it has it.
    pub fn with_preset(self, preset: Preset) -> Self {
        let high = Self {
            antialiasing: AntiAliasing::Taa,
            ambient_occlusion: Quality::High,
            shadows: Quality::High,
            bloom: true,
            view_distance: 7.0,
            grass: true,
            grass_distance: 250.0,
            grass_density: 100.0,
            grass_shadows: true,
            reflections: Quality::High,
            screen_reflections: true,
            cinematic: false,
            ..self
        };
        let ultra = Self {
            ambient_occlusion: Quality::Ultra,
            shadows: Quality::Ultra,
            view_distance: 10.0,
            grass_distance: 325.0,
            reflections: Quality::Ultra,
            ..high
        };
        match preset {
            Preset::Low => Self {
                antialiasing: AntiAliasing::Fxaa,
                ambient_occlusion: Quality::Off,
                shadows: Quality::Low,
                bloom: false,
                view_distance: 4.0,
                grass_distance: 75.0,
                grass_density: 40.0,
                grass_shadows: false,
                reflections: Quality::Low,
                screen_reflections: false,
                ..high
            },
            Preset::Medium => Self {
                ambient_occlusion: Quality::Low,
                shadows: Quality::Medium,
                view_distance: 6.0,
                grass_distance: 150.0,
                grass_density: 70.0,
                grass_shadows: false,
                reflections: Quality::Medium,
                screen_reflections: false,
                ..high
            },
            Preset::High => high,
            Preset::Ultra => ultra,
            Preset::Cinematic => Self {
                view_distance: *VIEW_DISTANCE_RANGE.end(),
                grass_distance: *GRASS_DISTANCE_RANGE.end(),
                // Denser grass looks no different and costs frames.
                grass_density: 40.0,
                cinematic: true,
                ..ultra
            },
        }
    }

    /// The preset these settings match, if they match one.
    pub fn preset(&self) -> Option<Preset> {
        Preset::ALL
            .into_iter()
            .find(|preset| self.with_preset(*preset) == *self)
    }

    /// Whether banks of fog and mist are drawn, which shade much of the
    /// screen many times over. Any of the costlier effects brings them.
    pub fn fog_banks(&self) -> bool {
        self.ambient_occlusion != Quality::Off
            || self.antialiasing == AntiAliasing::Taa
            || self.motion_blur > 0.0
            || self.cinematic
    }

    /// How far from the camera grass is drawn, in metres.
    pub fn grass_reach(&self) -> f32 {
        if self.grass { self.grass_distance } else { 0.0 }
    }

    /// Chunks of view distance.
    pub fn view_chunks(&self) -> u32 {
        self.view_distance.round() as u32
    }
}

pub(super) fn plugin(app: &mut App) {
    #[cfg(feature = "raytracing")]
    app.add_plugins(raytracing::plugin);
    app.add_systems(PreUpdate, retune);
    app.add_plugins((cinematic::plugin, mirrors::plugin))
        .add_systems(
            Update,
            (
                draw_camera,
                draw_shadows,
                draw_reflections,
                mirror_in_water,
                show_window,
                crate::terrain::set_grass,
            ),
        );
}

/// How strongly falling rain and drops on the lens show, on a camera with TAA
/// or without. TAA blends them over frames; else they would cover the view.
pub(crate) fn rain_strength(blended: bool) -> f32 {
    if blended { 1.0 } else { 0.4 }
}

/// Gives the gameplay camera the chosen effects, as it spawns and whenever
/// the settings change. Ambient occlusion and TAA need MSAA off, so it
/// always is (`camera`).
fn draw_camera(
    settings: Res<PlayerSettings>,
    added: Query<(), Added<GameplayCamera>>,
    cameras: Query<Entity, With<GameplayCamera>>,
    mut commands: Commands,
) {
    if !settings.is_changed() && added.is_empty() {
        return;
    }
    let graphics = &settings.graphics;
    for camera in &cameras {
        let mut camera = commands.entity(camera);
        camera.insert((
            Exposure {
                ev100: EXPOSURE - (graphics.brightness / 100.0).log2(),
            },
            colors(graphics),
        ));
        let smaa = Smaa {
            preset: SmaaPreset::High,
        };
        // Each goes before another comes: they do not work together.
        match graphics.antialiasing {
            AntiAliasing::Off => camera.remove::<(TemporalAntiAliasing, Smaa, Fxaa)>(),
            AntiAliasing::Fxaa => camera
                .remove::<(TemporalAntiAliasing, Smaa)>()
                .insert(Fxaa::default()),
            AntiAliasing::Smaa => camera.remove::<(TemporalAntiAliasing, Fxaa)>().insert(smaa),
            AntiAliasing::Taa => camera
                .remove::<(Smaa, Fxaa)>()
                .insert_if_new(TemporalAntiAliasing::default()),
        };
        let level = match graphics.ambient_occlusion {
            Quality::Off => None,
            Quality::Low => Some(ScreenSpaceAmbientOcclusionQualityLevel::Low),
            Quality::Medium => Some(ScreenSpaceAmbientOcclusionQualityLevel::Medium),
            Quality::High => Some(ScreenSpaceAmbientOcclusionQualityLevel::High),
            Quality::Ultra => Some(ScreenSpaceAmbientOcclusionQualityLevel::Ultra),
        };
        match level {
            Some(quality_level) => camera.insert(ScreenSpaceAmbientOcclusion {
                quality_level,
                radius: 1.2,
                ..default()
            }),
            None => camera.remove::<ScreenSpaceAmbientOcclusion>(),
        };
        if graphics.bloom {
            // Only what is brighter than white glows: the sun and its glints.
            camera.insert(Bloom {
                intensity: if graphics.cinematic { 0.14 } else { 0.08 },
                ..Bloom::NATURAL
            });
        } else {
            camera.remove::<Bloom>();
        }
        if graphics.motion_blur > 0.0 {
            camera.insert(MotionBlur {
                shutter_angle: graphics.motion_blur / 100.0,
                ..default()
            });
        } else {
            camera.remove::<MotionBlur>();
        }
        // Effects bring the motion prepass, but leave it behind.
        if graphics.motion_blur <= 0.0
            && graphics.antialiasing != AntiAliasing::Taa
            && !graphics.cinematic
        {
            camera.remove::<MotionVectorPrepass>();
        }
        if graphics.sharpening > 0.0 {
            camera.insert(ContrastAdaptiveSharpening {
                enabled: true,
                sharpening_strength: graphics.sharpening / 100.0,
                ..default()
            });
        } else {
            camera.remove::<ContrastAdaptiveSharpening>();
        }
    }
}

/// Colours a little richer than real, for a bright, friendly world, then as
/// the player wants them.
pub(crate) fn colors(graphics: &GraphicsSettings) -> ColorGrading {
    let saturation = graphics.saturation / 100.0;
    let section = ColorGradingSection {
        saturation: SATURATION.0,
        contrast: graphics.contrast / 100.0
            * if graphics.cinematic {
                crate::tuning::tune("contrast", 1.0)
            } else {
                1.0
            },
        gamma: graphics.gamma / 100.0,
        ..default()
    };
    ColorGrading {
        global: ColorGradingGlobal {
            post_saturation: SATURATION.1 * saturation,
            ..default()
        },
        shadows: section,
        midtones: section,
        highlights: section,
    }
}

/// The sun's shadows: how far they reach, in how many cascades, and how fine.
fn draw_shadows(
    settings: Res<PlayerSettings>,
    added: Query<(), Added<Sun>>,
    mut suns: Query<(&mut DirectionalLight, &mut CascadeShadowConfig), With<Sun>>,
    mut map: ResMut<DirectionalLightShadowMap>,
) {
    if !settings.is_changed() && added.is_empty() {
        return;
    }
    let (size, num_cascades, maximum_distance) = match settings.graphics.shadows {
        Quality::Off | Quality::Low => (1024, 2, 100.0),
        Quality::Medium => (2048, 3, 180.0),
        Quality::High => (2048, 4, 300.0),
        Quality::Ultra => (4096, 4, 450.0),
    };
    if map.size != size {
        map.size = size;
    }
    let shadows = settings.graphics.shadows != Quality::Off;
    for (mut light, mut cascades) in &mut suns {
        if light.shadow_maps_enabled != shadows {
            light.shadow_maps_enabled = shadows;
        }
        // Tight first cascades keep the car's shadow sharp under it.
        *cascades = CascadeShadowConfigBuilder {
            num_cascades,
            minimum_distance: 0.1,
            first_cascade_far_bound: 12.0,
            maximum_distance,
            ..default()
        }
        .build();
    }
}

impl GraphicsSettings {
    /// The sky's reflection map, in pixels a side.
    pub(crate) fn reflection_side(&self) -> u32 {
        match self.reflections {
            Quality::Off | Quality::Low => 64,
            Quality::Medium => 256,
            Quality::High => 512,
            Quality::Ultra => 1024,
        }
    }
}

/// Resizes the sky's reflection map when the setting changes. The sky's own
/// setup (`environment::sky`) gives a new camera the set size, as Bevy
/// fails if the map is resized in the frame it is first made.
fn draw_reflections(
    settings: Res<PlayerSettings>,
    cameras: Query<(Entity, &AtmosphereEnvironmentMapLight), With<GameplayCamera>>,
    mut commands: Commands,
) {
    if !settings.is_changed() {
        return;
    }
    let side = settings.graphics.reflection_side();
    for (camera, light) in &cameras {
        // Inserting it again rebuilds the map, so only when it changes.
        if light.size.x != side {
            commands
                .entity(camera)
                .insert(AtmosphereEnvironmentMapLight {
                    size: UVec2::splat(side),
                    ..*light
                });
        }
    }
}

/// Has water mirror the world, not only the sky (`environment/sea.wesl`).
fn mirror_in_water(
    settings: Res<PlayerSettings>,
    added: Query<(), Added<GameplayCamera>>,
    cameras: Query<Entity, With<GameplayCamera>>,
    mut commands: Commands,
) {
    if !settings.is_changed() && added.is_empty() {
        return;
    }
    for camera in &cameras {
        let mut camera = commands.entity(camera);
        if matches!(settings.graphics.reflections, Quality::Off | Quality::Low) {
            camera.remove::<ScreenSpaceTransmission>();
        } else {
            camera.insert(ScreenSpaceTransmission::default());
        }
    }
}

fn show_window(
    settings: Res<PlayerSettings>,
    mut last: Local<Option<(bool, bool)>>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
) {
    let GraphicsSettings {
        fullscreen, vsync, ..
    } = settings.graphics;
    if *last == Some((fullscreen, vsync)) {
        return;
    }
    let Ok(mut window) = windows.single_mut() else {
        return;
    };
    // Left alone until asked for: the window starts as the system made it.
    if last.is_some_and(|(before, _)| before != fullscreen) || fullscreen {
        window.mode = if fullscreen {
            WindowMode::BorderlessFullscreen(MonitorSelection::Current)
        } else {
            WindowMode::Windowed
        };
    }
    window.present_mode = if vsync {
        PresentMode::AutoVsync
    } else {
        PresentMode::AutoNoVsync
    };
    *last = Some((fullscreen, vsync));
}

/// Has everything set up anew after the console changed a number.
fn retune(mut seen: Local<u32>, mut settings: ResMut<PlayerSettings>) {
    let changes = crate::tuning::changes();
    if *seen != changes {
        *seen = changes;
        settings.set_changed();
    }
}
