//! The gameplay camera: chase, far chase, and hood views of the car. The
//! mouse looks around (the cursor is captured while driving) and the wheel
//! zooms. The view's direction comes from the mouse alone, whatever the car
//! and the ground do, and the camera's place follows from it. The chase view
//! looks above the car, so the crosshair points past it. Holding the aim action
//! brings any view in over the car's shoulder. With the camera-follow setting on, the view also turns with the car
//! and swings back behind it once the mouse rests. Speed
//! widens the field of view, acceleration pulls the camera back, and
//! `CameraShake` shakes it on hard landings and impacts, and `flash.rs` has the
//! picture answer blows to the car.

pub mod flash;
mod freecam;

use avian3d::prelude::*;
use bevy::{
    camera::ShadowLodOrigin,
    core_pipeline::prepass::{DepthPrepass, NormalPrepass},
    input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll},
    prelude::*,
    transform::TransformSystems,
};

use crate::{
    car::Car,
    controls::{ActionInput, InputAction},
    reefs::manned,
    settings::PlayerSettings,
    terrain::{TUNNEL_CROWN, TUNNEL_HALF_WIDTH, Terrain, WATER_LEVEL, vault},
    ui_stack::UiStack,
};
use mrow_core::state::AppState;

pub(crate) use freecam::flying;
pub use freecam::{Freecam, FreecamRequest};

/// Background colour behind the menus, where no sky is rendered.
pub const SKY_COLOR: Color = Color::srgb(0.62, 0.78, 0.92);
/// Radians of orbit per pixel of mouse movement, at sensitivity 1.
pub(crate) const LOOK_SENSITIVITY: f32 = 0.0022;
/// Seconds the mouse must rest before the view swings back behind the car.
const LOOK_RETURN_DELAY: f32 = 1.2;
/// How fast the view swings back, per second.
const LOOK_RETURN: f32 = 3.0;
const ZOOM_RANGE: (f32, f32) = (0.6, 2.2);
/// How far below the horizon the chase view looks with the mouse at rest, and
/// how far above the car's own level its camera sits, in radians. The camera
/// looks over the car by the difference.
const REST_DOWN: f32 = 0.14;
const REST_HEIGHT: f32 = 0.28;
/// Orbit pitch limits, in radians: up to `PITCH_RANGE.1` above the default
/// view and down to `PITCH_RANGE.0` below it. Below `EYE_LOWEST` the camera
/// stops sinking and only tilts its view upward, so the crosshair can
/// aim high above the horizon.
const PITCH_RANGE: (f32, f32) = (-1.1, 1.2);
const EYE_LOWEST: f32 = -0.3;
/// How far the camera keeps from a tunnel's walls and vault, in metres.
const WALL_ROOM: f32 = 0.5;
/// The camera never goes below the sea surface plus this, in metres.
const ABOVE_WATER: f32 = 0.5;
/// Degrees the field of view widens by from rest to `FOV_FULL_SPEED` m/s.
const FOV_WIDENING: f32 = 18.0;
const FOV_FULL_SPEED: f32 = 45.0;
/// Aiming: how many times it magnifies the view, how fast the camera gets
/// there, per second, the share of the chase distance it comes in to, and how
/// far over the car and to its right it looks past it (m).
const AIM_ZOOM: f32 = 1.6;
const AIM_RATE: f32 = 12.0;
const AIM_DISTANCE: f32 = 0.6;
const AIM_HEIGHT: f32 = 0.9;
const AIM_ASIDE: f32 = 1.5;
/// Metres the camera drops back per m/s of speed, and the most it does.
const TRAIL: f32 = 0.05;
const LONGEST_TRAIL: f32 = 4.0;
/// How far the camera's height may lag behind the car's, in metres.
const HEIGHT_LAG: f32 = 1.5;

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
    /// How far the view has come in to aim, from 0 to 1.
    aim: f32,
    aiming: bool,
    /// Seconds since the mouse last moved the view or the player shot or
    /// aimed.
    idle: f32,
    /// How far speed widens the view, from 0 to 1, smoothed.
    widening: f32,
    /// Smoothed heading the chase view looks along.
    heading: Vec3,
    /// Smoothed forward acceleration, for the pull-back.
    acceleration: f32,
    last_forward_speed: f32,
    /// Smoothed distance from the car, height of the car, and height the
    /// ground lifts the camera by.
    distance: f32,
    height: f32,
    lift: f32,
}

impl GameplayCamera {
    /// Whether the player aims.
    pub fn aiming(&self) -> bool {
        self.aiming
    }
}

impl Default for GameplayCamera {
    fn default() -> Self {
        Self {
            view: CameraView::default(),
            orbit_yaw: 0.0,
            orbit_pitch: 0.0,
            zoom: 1.0,
            aim: 0.0,
            aiming: false,
            idle: 0.0,
            widening: 0.0,
            heading: Vec3::ZERO,
            acceleration: 0.0,
            last_forward_speed: 0.0,
            distance: 0.0,
            height: 0.0,
            lift: 0.0,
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

    /// How strongly blasts, landings and the gun are felt now, from 0 to 1.
    pub(crate) fn felt(&self) -> f32 {
        (self.trauma * self.trauma).max(self.kick * 0.5)
    }

    /// Pushes the camera back for a moment (`0..=1`), as recoil.
    pub fn kick(&mut self, amount: f32) {
        self.kick = (self.kick + amount).min(1.0);
    }
}

pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((freecam::plugin, flash::plugin))
            .init_resource::<CameraShake>()
            // During loading, behind the loading screen, so the world's
            // shaders compile before play (`warmup`).
            .add_systems(OnEnter(AppState::Loading), spawn_camera)
            .add_systems(Update, view_start.run_if(in_state(AppState::Loading)))
            .add_systems(
                Update,
                camera_input
                    .run_if(in_state(AppState::InGame))
                    .run_if(not(manned))
                    .run_if(not(freecam::flying)),
            )
            .add_systems(
                PostUpdate,
                follow_car
                    .before(TransformSystems::Propagate)
                    .run_if(in_state(AppState::InGame))
                    .run_if(not(manned))
                    .run_if(not(freecam::flying)),
            );
    }
}

fn spawn_camera(mut commands: Commands, settings: Res<PlayerSettings>) {
    commands.spawn((
        Name::new("Gameplay camera"),
        Camera3d::default(),
        Camera {
            order: 0,
            ..default()
        },
        Projection::Perspective(PerspectiveProjection {
            fov: settings.graphics.field_of_view.to_radians(),
            // The cloud layer reaches far past the land.
            far: 20_000.0,
            ..default()
        }),
        // Ambient occlusion and TAA (`graphics`) need MSAA off.
        Msaa::Off,
        // Depth first, so that what is hidden is never shaded: the ground
        // and leaves cost far more per pixel than drawing them twice.
        // Without normals Bevy skips the prepass fragment shader of opaque
        // materials, and what fades out between levels of detail would leave
        // its depth behind as holes in the ground.
        (DepthPrepass, NormalPrepass),
        Transform::from_xyz(0.0, 10.0, 10.0).looking_at(Vec3::ZERO, Vec3::Y),
        GameplayCamera::default(),
        // The HUD's camera also draws to the window; without this the sun's
        // shadows could judge visibility ranges from it, at the world origin,
        // and leave out every tree, fence and rock that fades with distance.
        ShadowLodOrigin,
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
    camera.aiming = ui.is_empty()
        && if settings.aim_toggle {
            camera.aiming != input.just_pressed(InputAction::Aim)
        } else {
            input.pressed(InputAction::Aim)
        };
    if !ui.is_empty() {
        return;
    }
    if input.just_pressed(InputAction::CameraView) {
        camera.view = camera.view.next();
    }
    if scroll.delta.y != 0.0 && !camera.aiming {
        camera.zoom =
            (camera.zoom * (1.0 - scroll.delta.y * 0.1)).clamp(ZOOM_RANGE.0, ZOOM_RANGE.1);
    }

    let dt = time.delta_secs();
    let turn = motion.delta + input.look(dt);
    if turn != Vec2::ZERO {
        camera.idle = 0.0;
        // Magnified, the same movement crosses the same part of the screen.
        let sensitivity =
            LOOK_SENSITIVITY * settings.mouse_sensitivity / 1.0_f32.lerp(AIM_ZOOM, camera.aim);
        camera.orbit_yaw -= turn.x * sensitivity;
        camera.orbit_yaw = wrap_angle(camera.orbit_yaw);
        camera.orbit_pitch =
            (camera.orbit_pitch + turn.y * sensitivity).clamp(PITCH_RANGE.0, PITCH_RANGE.1);
        return;
    }
    camera.idle += dt;
    if camera.aiming || input.pressed(InputAction::FireMain) {
        camera.idle = 0.0;
    }
    // Swing back behind the car once the mouse or stick rests, but only while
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

pub fn follow_car(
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
    let wanted_aim = if camera.aiming { 1.0 } else { 0.0 };
    camera.aim += (wanted_aim - camera.aim) * smoothing(AIM_RATE, dt);
    camera.widening += (speed_share * speed_share - camera.widening) * smoothing(4.0, dt);
    if let Projection::Perspective(perspective) = projection.as_mut() {
        let wide = settings.graphics.field_of_view + FOV_WIDENING * camera.widening;
        let zoom = 1.0_f32.lerp(AIM_ZOOM, camera.aim);
        perspective.fov = 2.0 * ((wide.to_radians() / 2.0).tan() / zoom).atan();
    }

    // Shake: trauma squared, as a small jitter of position.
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
        let look =
            Quat::from_rotation_y(camera.orbit_yaw) * Quat::from_rotation_x(-camera.orbit_pitch);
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
    // Without camera follow, and while aiming, the heading stays put and only
    // the mouse turns the view.
    let heading = if settings.camera_follow && !camera.aiming {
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
    let trail = (velocity.0.length() * TRAIL).min(LONGEST_TRAIL);
    // Aiming comes in just as near from every view, and speed counts less.
    let near = settings.camera_distance * AIM_DISTANCE + trail * 0.3;
    let distance = (distance + trail).lerp(near, camera.aim);
    if camera.distance == 0.0 {
        camera.distance = distance;
        camera.height = car.translation.y;
    }
    camera.distance += (distance - camera.distance) * smoothing(8.0, dt);
    // Bumps move the car in the view rather than the view.
    let car_height = car.translation.y;
    camera.height += (car_height - camera.height) * smoothing(12.0, dt);
    camera.height = camera
        .height
        .clamp(car_height - HEIGHT_LAG, car_height + HEIGHT_LAG);

    let yaw = Quat::from_rotation_y((-heading.x).atan2(-heading.z) + camera.orbit_yaw);
    let down = REST_DOWN + camera.orbit_pitch;
    let above = REST_HEIGHT + camera.orbit_pitch.max(EYE_LOWEST);
    let offset = yaw * Vec3::new(0.0, above.sin(), above.cos()) * camera.distance;
    let pivot = car
        .translation
        .with_y(camera.height + 1.2 + AIM_HEIGHT * camera.aim)
        + yaw * Vec3::X * AIM_ASIDE * camera.aim;
    let mut eye = pivot + offset;

    // The ground lifts the camera without turning it: quickly, and gently
    // back down, so rough ground does not shake the view.
    // In a tunnel its walls and vault hold the camera instead.
    let kept = in_tunnel(&terrain, car.translation, eye);
    let ground = if let Some((kept, road)) = kept {
        eye = kept;
        road
    } else {
        terrain.height.height(eye.x, eye.z)
    };
    let lift = (ground + 0.8 - eye.y).max(0.0);
    let rate = if lift > camera.lift { 20.0 } else { 4.0 };
    camera.lift += (lift - camera.lift) * smoothing(rate, dt);
    eye.y = (eye.y + camera.lift)
        .max(ground + 0.3)
        .max(WATER_LEVEL + ABOVE_WATER);

    transform.translation = eye + jitter;
    transform.rotation = yaw * Quat::from_rotation_x(-down);
}

/// Where the camera stays inside the tunnel the car at `car` drives in, for
/// one that wants to be at `eye`, and the road's height there. `None` where
/// the camera is in the open.
fn in_tunnel(terrain: &Terrain, car: Vec3, eye: Vec3) -> Option<(Vec3, f32)> {
    let around = terrain.height.bore(car.xz())?;
    let below = car.y < around.height + TUNNEL_CROWN;
    if !below || around.distance > TUNNEL_HALF_WIDTH {
        return None;
    }
    let bore = terrain.height.bore(eye.xz())?;
    if bore.inside <= 0.0 {
        return None;
    }
    let off = eye.xz() - bore.road;
    let at = bore.road + off.clamp_length_max(TUNNEL_HALF_WIDTH - WALL_ROOM);
    let vault = bore.height + vault(at.distance(bore.road)) - WALL_ROOM;
    Some((at.extend(eye.y.min(vault)).xzy(), bore.height))
}

fn flat(vector: Vec3) -> Vec3 {
    Vec3::new(vector.x, 0.0, vector.z).normalize_or_zero()
}
