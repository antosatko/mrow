//! The gameplay camera: chase, far chase, and hood views of the car. The
//! mouse looks around (the cursor is captured while driving) and the wheel
//! zooms. The chase view aims above the car, so the crosshair points past
//! it. With the camera-follow setting on, the view also turns with the car
//! and swings back behind it once the mouse rests. Speed
//! widens the field of view, acceleration pulls the camera back, and
//! `CameraShake` shakes it on hard landings and impacts.

use avian3d::prelude::*;
use bevy::{
    anti_alias::taa::TemporalAntiAliasing,
    input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll},
    pbr::{ScreenSpaceAmbientOcclusion, ScreenSpaceAmbientOcclusionQualityLevel},
    prelude::*,
    transform::TransformSystems,
};

use crate::{
    car::Car,
    controls::{ActionInput, InputAction},
    settings::PlayerSettings,
    terrain::{Terrain, WATER_LEVEL},
    ui_stack::UiStack,
};
use mrow_core::state::AppState;

/// Background colour behind the menus, where no sky is rendered.
pub const SKY_COLOR: Color = Color::srgb(0.62, 0.78, 0.92);
/// Radians of orbit per pixel of mouse movement, at sensitivity 1.
const LOOK_SENSITIVITY: f32 = 0.0022;
/// Seconds the mouse must rest before the view swings back behind the car.
const LOOK_RETURN_DELAY: f32 = 1.2;
/// How fast the view swings back, per second.
const LOOK_RETURN: f32 = 3.0;
const ZOOM_RANGE: (f32, f32) = (0.6, 2.2);
/// Orbit pitch limits, in radians: up to `PITCH_RANGE.1` above the default
/// view and down to `PITCH_RANGE.0` below it. Below `EYE_LOWEST` the camera
/// stops sinking and tilts its view upward instead, so the crosshair can
/// aim high above the horizon.
const PITCH_RANGE: (f32, f32) = (-1.1, 1.2);
const EYE_LOWEST: f32 = -0.3;
/// The camera never goes below the sea surface plus this, in metres.
const ABOVE_WATER: f32 = 0.5;
/// Field of view at rest and at `FOV_FULL_SPEED` m/s, in degrees.
const FOV_REST: f32 = 62.0;
const FOV_FAST: f32 = 80.0;
const FOV_FULL_SPEED: f32 = 45.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CameraView {
    #[default]
    Chase,
    FarChase,
    Hood,
}

impl CameraView {
    pub const fn next(self) -> Self {
        match self {
            Self::Chase => Self::FarChase,
            Self::FarChase => Self::Hood,
            Self::Hood => Self::Chase,
        }
    }
}

#[derive(Component, Debug)]
pub struct GameplayCamera {
    pub view: CameraView,
    /// Orbit around the car added by the mouse, in radians.
    pub orbit_yaw: f32,
    pub orbit_pitch: f32,
    /// Multiplier on the chase distance, from the mouse wheel.
    pub zoom: f32,
    /// Seconds since the mouse last moved the view.
    idle: f32,
    /// Smoothed heading the chase view looks along.
    heading: Vec3,
    /// Smoothed forward acceleration, for the pull-back.
    acceleration: f32,
    last_forward_speed: f32,
}

impl Default for GameplayCamera {
    fn default() -> Self {
        Self {
            view: CameraView::default(),
            orbit_yaw: 0.0,
            orbit_pitch: 0.0,
            zoom: 1.0,
            idle: 0.0,
            heading: Vec3::ZERO,
            acceleration: 0.0,
            last_forward_speed: 0.0,
        }
    }
}

/// Camera shake. Systems add trauma (`0..=1`) for impacts; the shake is the
/// square of the trauma, kept small, and fades in under a second.
#[derive(Resource, Debug, Default)]
pub struct CameraShake {
    trauma: f32,
    /// A short push of the camera away from the car, as a gun fires.
    kick: f32,
}

impl CameraShake {
    pub fn add(&mut self, trauma: f32) {
        self.trauma = (self.trauma + trauma).min(1.0);
    }

    /// Pushes the camera back for a moment (`0..=1`), as recoil.
    pub fn kick(&mut self, amount: f32) {
        self.kick = (self.kick + amount).min(1.0);
    }
}

pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CameraShake>()
            // During loading, behind the loading screen, so the world's
            // shaders compile before play (`warmup`).
            .add_systems(OnEnter(AppState::Loading), spawn_camera)
            .add_systems(Update, view_start.run_if(in_state(AppState::Loading)))
            .add_systems(Update, camera_input.run_if(in_state(AppState::InGame)))
            .add_systems(
                PostUpdate,
                follow_car
                    .before(TransformSystems::Propagate)
                    .run_if(in_state(AppState::InGame)),
            );
    }
}

fn spawn_camera(mut commands: Commands) {
    commands.spawn((
        Name::new("Gameplay camera"),
        Camera3d::default(),
        Camera {
            order: 0,
            ..default()
        },
        Projection::Perspective(PerspectiveProjection {
            fov: FOV_REST.to_radians(),
            // The cloud layer reaches far past the land.
            far: 20_000.0,
            ..default()
        }),
        // SSAO grounds the car and props with contact shadows; TAA removes
        // its noise. Both need MSAA off.
        Msaa::Off,
        ScreenSpaceAmbientOcclusion {
            quality_level: ScreenSpaceAmbientOcclusionQualityLevel::High,
            radius: 1.2,
            ..default()
        },
        TemporalAntiAliasing::default(),
        Transform::from_xyz(0.0, 10.0, 10.0).looking_at(Vec3::ZERO, Vec3::Y),
        GameplayCamera::default(),
        DespawnOnExit::<AppState>(AppState::InGame),
    ));
}

/// While loading, looks at the start point the way the chase view will, so
/// what gets compiled and loaded is what the first frame shows.
fn view_start(
    focus: Res<crate::terrain::TerrainFocus>,
    mut cameras: Query<&mut Transform, With<GameplayCamera>>,
) {
    for mut camera in &mut cameras {
        let target = focus.0 + Vec3::Y;
        *camera = Transform::from_translation(target + Vec3::new(0.0, 3.0, 8.0))
            .looking_at(target, Vec3::Y);
    }
}

fn camera_input(
    input: ActionInput,
    ui: Res<UiStack>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    settings: Res<PlayerSettings>,
    time: Res<Time>,
    cars: Query<&LinearVelocity, With<Car>>,
    mut cameras: Query<&mut GameplayCamera>,
) {
    let Ok(mut camera) = cameras.single_mut() else {
        return;
    };
    // The cursor is free while a window is open; the view stays put.
    if !ui.is_empty() {
        return;
    }
    if input.just_pressed(InputAction::CameraView) {
        camera.view = camera.view.next();
    }
    if scroll.delta.y != 0.0 {
        camera.zoom =
            (camera.zoom * (1.0 - scroll.delta.y * 0.1)).clamp(ZOOM_RANGE.0, ZOOM_RANGE.1);
    }

    let dt = time.delta_secs();
    if motion.delta != Vec2::ZERO {
        camera.idle = 0.0;
        let sensitivity = LOOK_SENSITIVITY * settings.mouse_sensitivity;
        camera.orbit_yaw -= motion.delta.x * sensitivity;
        camera.orbit_yaw = wrap_angle(camera.orbit_yaw);
        camera.orbit_pitch =
            (camera.orbit_pitch + motion.delta.y * sensitivity).clamp(PITCH_RANGE.0, PITCH_RANGE.1);
        return;
    }
    camera.idle += dt;
    // Swing back behind the car once the mouse rests, but only while
    // driving, so the car can be looked at standing still.
    let moving = cars
        .single()
        .is_ok_and(|velocity| velocity.0.length() > 2.0);
    if settings.camera_follow && camera.idle > LOOK_RETURN_DELAY && moving {
        let keep = (-LOOK_RETURN * dt).exp();
        camera.orbit_yaw *= keep;
        camera.orbit_pitch *= keep;
        if camera.orbit_yaw.abs() < 1e-3 && camera.orbit_pitch.abs() < 1e-3 {
            camera.orbit_yaw = 0.0;
            camera.orbit_pitch = 0.0;
        }
    }
}

/// `angle` in `-PI..=PI`.
fn wrap_angle(angle: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (angle + PI).rem_euclid(TAU) - PI
}

/// Exponential smoothing factor for `rate` per second over `dt`.
fn smoothing(rate: f32, dt: f32) -> f32 {
    1.0 - (-rate * dt).exp()
}

fn follow_car(
    time: Res<Time>,
    settings: Res<PlayerSettings>,
    terrain: Res<Terrain>,
    mut shake: ResMut<CameraShake>,
    cars: Query<(&Transform, &LinearVelocity), With<Car>>,
    mut cameras: Query<(&mut Transform, &mut GameplayCamera, &mut Projection), Without<Car>>,
) {
    let Ok((car, velocity)) = cars.single() else {
        return;
    };
    let Ok((mut transform, mut camera, mut projection)) = cameras.single_mut() else {
        return;
    };
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    let car_forward = car.rotation * Vec3::NEG_Z;

    // Speed widens the view; acceleration is smoothed for the pull-back.
    let forward_speed = velocity.0.dot(car_forward);
    let raw_acceleration = (forward_speed - camera.last_forward_speed) / dt;
    camera.last_forward_speed = forward_speed;
    camera.acceleration += (raw_acceleration - camera.acceleration) * smoothing(3.0, dt);
    let speed_share = (velocity.0.length() / FOV_FULL_SPEED).clamp(0.0, 1.0);
    if let Projection::Perspective(perspective) = projection.as_mut() {
        let fov = (FOV_REST + (FOV_FAST - FOV_REST) * speed_share * speed_share).to_radians();
        perspective.fov += (fov - perspective.fov) * smoothing(4.0, dt);
    }

    // Shake: trauma squared, as a small jitter of position and aim.
    shake.trauma = (shake.trauma - dt * 1.6).max(0.0);
    let t = time.elapsed_secs();
    let amount = shake.trauma * shake.trauma;
    shake.kick = (shake.kick - dt * 6.0).max(0.0);
    let away = (transform.translation - car.translation).normalize_or_zero();
    let jitter = Vec3::new(
        (t * 31.0).sin() + (t * 47.0).sin() * 0.5,
        (t * 37.0).sin() + (t * 53.0).cos() * 0.5,
        (t * 41.0).cos(),
    ) * amount
        * 0.08
        + (away + Vec3::Y * 0.3) * shake.kick * shake.kick * 0.3;

    if camera.view == CameraView::Hood {
        let eye = car.translation + car.rotation * Vec3::new(0.0, 0.75, -0.6);
        let look = Quat::from_rotation_y(camera.orbit_yaw)
            * Quat::from_rotation_x(-camera.orbit_pitch * 0.5);
        transform.translation =
            Vec3::new(eye.x, eye.y.max(WATER_LEVEL + ABOVE_WATER), eye.z) + jitter * 0.3;
        transform.rotation = car.rotation * look;
        camera.heading = flat(car_forward);
        return;
    }

    // Look along the direction of travel when moving, else along the car.
    let flat_velocity = flat(velocity.0);
    let wanted = if velocity.0.length() > 3.0 && flat_velocity.dot(flat(car_forward)) > -0.2 {
        flat_velocity
    } else {
        flat(car_forward)
    };
    if camera.heading == Vec3::ZERO {
        camera.heading = flat(car_forward);
    }
    // Without camera follow the heading stays put and only the mouse turns
    // the view.
    let heading = if settings.camera_follow {
        camera
            .heading
            .lerp(wanted, smoothing(4.0, dt))
            .normalize_or(wanted)
    } else {
        camera.heading
    };
    camera.heading = heading;

    // Accelerating pulls the camera back, braking pushes it in.
    let surge = 1.0 + (camera.acceleration / 40.0).clamp(-0.1, 0.2);
    let distance = match camera.view {
        CameraView::FarChase => settings.camera_distance * 1.8,
        _ => settings.camera_distance,
    } * camera.zoom
        * surge;
    let base_pitch = 0.28 + camera.orbit_pitch.max(EYE_LOWEST);
    // Looking up past where the eye stops sinking tilts the view upward.
    let look_up = (EYE_LOWEST - camera.orbit_pitch).max(0.0);
    let behind = Quat::from_rotation_y(camera.orbit_yaw) * -heading;
    let offset = (behind * base_pitch.cos() + Vec3::Y * base_pitch.sin()) * distance;
    let target = car.translation + Vec3::Y * 1.2;
    let mut eye = target + offset;
    // Aim above the car so the screen centre (the crosshair) looks past it
    // rather than at it.
    let aim = target + Vec3::Y * (0.14 + look_up.tan()) * distance;
    let ground = terrain.height.height(eye.x, eye.z) + 0.8;
    eye.y = eye.y.max(ground);

    // Smooth horizontally, but snap up out of the water at once.
    transform.translation = transform.translation.lerp(eye, smoothing(12.0, dt));
    transform.translation.y = transform.translation.y.max(WATER_LEVEL + ABOVE_WATER);

    let look_at = transform.looking_at(aim + jitter, Vec3::Y).rotation;
    transform.rotation = look_at;
    transform.translation += jitter;
}

fn flat(vector: Vec3) -> Vec3 {
    Vec3::new(vector.x, 0.0, vector.z).normalize_or_zero()
}
